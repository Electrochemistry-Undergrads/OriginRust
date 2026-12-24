//! The title of a legend (T751, T747): Graph > Legend > Add Legend Title..., the same entry of the legend's
//! right-click menu, the legend editor and Plot Details > Legend.
use super::*;
use argos_core::graph::LegendScope;
use argos_core::template::Template;

const ENTRIES: &str = "\\l(1) %(1)\n\\l(2) %(2)";

fn from_graph_menu(h: &mut Harness<'static, ArgosApp>) {
    menu_path(h, &["Graph", "Legend", "Add Legend Title..."]);
}

fn from_legend_menu(h: &mut Harness<'static, ArgosApp>, layer: usize) {
    let at = on(h, layer, ObjectKind::Legend);
    right_click_at(h, at);
    menu_path(h, &["Legend", "Add Legend Title..."]);
}

fn text<'a>(h: &'a Harness<'static, ArgosApp>, layer: usize) -> Option<&'a str> {
    graph(h).layers[layer].legend.text.as_deref()
}

/// Changes the legend of layer 0 of the only graph.
fn set_legend(h: &mut Harness<'static, ArgosApp>, edit: impl FnOnce(&mut argos_core::graph::Legend)) {
    let id = graph(h).id;
    h.state_mut().doc.apply("Legend", |p| edit(&mut p.graph_mut(id).unwrap().layers[0].legend));
    settle(h);
}

/// Whether Graph > Legend > Add Legend Title... would open the editor now.
fn enabled(h: &Harness<'static, ArgosApp>) -> bool {
    menus::resolve(&menus::Cmd::AddLegendTitle { layer: None }, &h.state().menu_context()).is_ok()
}

fn title<'a>(h: &'a Harness<'static, ArgosApp>, layer: usize) -> Option<&'a str> {
    graph(h).layers[layer].legend.title.as_deref()
}

/// The title and the own text of the legend of layer 0.
fn both<'a>(h: &'a Harness<'static, ArgosApp>) -> (Option<&'a str>, Option<&'a str>) {
    (title(h, 0), text(h, 0))
}

fn from_menu(h: &mut Harness<'static, ArgosApp>, entry: &str) {
    menu_path(h, &["Graph", "Legend", entry]);
}

/// Types into the Title box of the open window; an empty text empties it.
fn type_title(h: &mut Harness<'static, ArgosApp>, text: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Title").click();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.step();
    h.key_press(egui::Key::Delete);
    h.step();
    if !text.is_empty() {
        h.event(egui::Event::Text(text.into()));
    }
    settle(h);
}

/// The texts drawn in the legend of layer 0.
fn drawn(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    let scene = argos_plot::graph_scene(project(h), graph(h).id).unwrap();
    let object = scene.layers[0].objects.iter().find(|o| o.kind == ObjectKind::Legend).expect("a legend");
    let texts = scene.layers[0].overlay[object.items.clone()].iter().filter_map(|i| match i {
        argos_plot::scene::Item::Text(t) => Some(t.text.clone()),
        _ => None,
    });
    texts.collect()
}

#[test]
fn both_menus_propose_a_title_that_typing_replaces_in_one_undo_step() {
    for from_graph in [true, false] {
        let mut h = start(vec![data_file("legend-title")]);
        let before = project(&h).clone();
        let open = |h: &mut Harness<'static, ArgosApp>| {
            if from_graph { from_graph_menu(h) } else { from_legend_menu(h, 0) }
        };
        open(&mut h);
        assert_eq!(project(&h), &before, "opening the editor changes nothing");
        type_into_text_window(&mut h, "Direction", false);
        assert_eq!(project(&h), &before, "nothing changes before OK");
        click(&mut h, "Cancel");
        assert_eq!(project(&h), &before);

        open(&mut h);
        type_into_text_window(&mut h, "Direction", false);
        click(&mut h, "OK");
        assert_eq!(both(&h), (Some("Direction"), None), "the entries stay automatic");
        ctrl(&mut h, egui::Key::Z);
        assert_eq!(project(&h), &before, "one undo step");
    }
}

#[test]
fn a_second_use_selects_the_title_that_is_there() {
    let mut h = start(vec![data_file("legend-title-twice")]);
    from_graph_menu(&mut h);
    click(&mut h, "OK");
    assert_eq!(both(&h), (Some("Legend Title"), None));
    from_graph_menu(&mut h);
    type_into_text_window(&mut h, "Loading", false);
    click(&mut h, "OK");
    assert_eq!(both(&h), (Some("Loading"), None));
    let titled = project(&h).clone();
    from_legend_menu(&mut h, 0);
    click(&mut h, "OK");
    assert_eq!(project(&h), &titled);
}

#[test]
fn entries_below_a_title_follow_the_plots_and_update_and_reconstruct_keep_the_title() {
    let mut h = start(vec![data_file("legend-title-update")]);
    from_graph_menu(&mut h);
    type_into_text_window(&mut h, "Water, 50 %(v/v)", false);
    click(&mut h, "OK");
    assert_eq!(drawn(&h), ["Water, 50 %(v/v)", "up", "down"]);
    let id = graph(&h).id;
    let set_plots = |h: &mut Harness<'static, ArgosApp>, edit: &dyn Fn(&mut Vec<argos_core::graph::Plot>)| {
        h.state_mut().doc.apply("Plots", |p| edit(&mut p.graph_mut(id).unwrap().layers[0].plots));
        settle(h);
    };
    set_plots(&mut h, &|plots| plots.push(plots[0].clone()));
    assert_eq!(drawn(&h), ["Water, 50 %(v/v)", "up", "down", "up"], "without Update Legend");

    set_legend(&mut h, |l| l.text = Some("\\l(1) own".into()));
    from_menu(&mut h, "Update Legend");
    assert_eq!(both(&h), (Some("Water, 50 %(v/v)"), Some("\\l(1) own\n\\l(2) %(2)\n\\l(3) %(3)")));
    from_menu(&mut h, "Reconstruct Legend");
    assert_eq!(both(&h), (Some("Water, 50 %(v/v)"), None));
}

#[test]
fn a_title_is_saved_and_the_legend_editor_edits_and_removes_it() {
    let mut h = start(vec![data_file("legend-title-edit")]);
    let edit = |h: &mut Harness<'static, ArgosApp>| from_menu(h, "Edit Legend Text...");
    let first_line = format!("Heading\n{ENTRIES}");
    edit(&mut h);
    type_into_text_window(&mut h, &first_line, true);
    click(&mut h, "OK");
    assert_eq!(both(&h), (None, Some(first_line.as_str())), "a typed first line is no title");
    from_menu(&mut h, "Reconstruct Legend");

    from_graph_menu(&mut h);
    click(&mut h, "OK");
    let path = data_file("legend-title-saved").with_file_name("titled.argos");
    argos_io::save::save_project(project(&h), &path).unwrap();
    let back = argos_io::open_project(&path).unwrap().project;
    assert_eq!(back.graphs().next().unwrap().layers[0].legend, graph(&h).layers[0].legend);

    edit(&mut h);
    type_into_text_window(&mut h, "\\l(2) own", true);
    click(&mut h, "OK");
    assert_eq!(both(&h), (Some("Legend Title"), Some("\\l(2) own")), "an edit of the entries keeps it");
    edit(&mut h);
    click(&mut h, "Automatic text");
    click(&mut h, "OK");
    assert_eq!(both(&h), (Some("Legend Title"), None));
    edit(&mut h);
    type_title(&mut h, "");
    click(&mut h, "OK");
    assert_eq!(both(&h), (None, None));
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(both(&h), (Some("Legend Title"), None));
}

#[test]
fn the_format_buttons_work_on_the_box_with_the_caret() {
    let mut h = start(vec![data_file("legend-title-bold")]);
    from_graph_menu(&mut h);
    click(&mut h, "Bold selection");
    click(&mut h, "Apply");
    assert_eq!(both(&h), (Some("\\b(Legend Title)"), None));
    type_title(&mut h, "Run");
    click(&mut h, "OK");
    assert_eq!(both(&h), (Some("Run"), None));
    from_menu(&mut h, "Edit Legend Text...");
    type_into_text_window(&mut h, "note", true);
    ctrl(&mut h, egui::Key::A);
    click(&mut h, "Bold selection");
    click(&mut h, "OK");
    assert_eq!(both(&h), (Some("Run"), Some("\\b(note)")));
}

#[test]
fn plot_details_edits_and_removes_the_title() {
    let mut h = start(vec![data_file("legend-title-details")]);
    open_props(&mut h, 0, PropsTab::Legend, None);
    type_title(&mut h, "Run 7");
    click(&mut h, "Apply");
    assert_eq!(both(&h), (Some("Run 7"), None), "the entries stay automatic");
    set_legend(&mut h, |l| l.text = Some("own".into()));
    open_props(&mut h, 0, PropsTab::Legend, None);
    click(&mut h, "Reconstruct");
    assert_eq!(both(&h), (Some("Run 7"), None));
    type_title(&mut h, "");
    click(&mut h, "Apply");
    assert_eq!(both(&h), (None, None));
}

#[test]
fn a_first_line_that_can_be_a_title_becomes_it_and_a_hidden_legend_is_shown() {
    let mut h = start(vec![data_file("legend-title-line")]);
    set_legend(&mut h, |l| (l.text, l.visible) = (Some("\n\\l(2) second".into()), false));
    from_graph_menu(&mut h);
    type_into_text_window(&mut h, "T", false);
    click(&mut h, "OK");
    assert_eq!(both(&h), (Some("T"), Some("\\l(2) second")), "an empty line is the place of a title");
    assert!(graph(&h).layers[0].legend.visible);

    set_legend(&mut h, |l| (l.title, l.text) = (None, Some(format!("Water, 50 %(v/v)\n{ENTRIES}"))));
    from_graph_menu(&mut h);
    click(&mut h, "OK");
    assert_eq!(both(&h), (Some("Water, 50 %(v/v)"), None), "no second title, and the rest is automatic");
}

#[test]
fn the_title_is_copied_with_the_legend() {
    crate::shape_clip::clear();
    let mut h = start(vec![data_file("legend-title-copy")]);
    set_legend(&mut h, |l| l.set_title("Run 7"));
    let (graph_id, ctx) = (graph(&h).id, h.ctx.clone());
    h.state_mut().apply(Action::CopyLegend { graph: graph_id, layer: 0, cut: false }, &ctx);
    h.state_mut().apply(Action::PasteShape { graph: graph_id, layer: 0, page: (200.0, 200.0) }, &ctx);
    settle(&mut h);
    assert_eq!(graph(&h).layers[0].labels.last().unwrap().text, format!("Run 7\n{ENTRIES}"));
}

#[test]
fn plot_details_shows_the_entries_of_stacked_columns_in_the_drawn_order() {
    let mut h = start(vec![data_file("legend-title-stacked")]);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Stacked", |p| {
        let plots = &mut p.graph_mut(id).unwrap().layers[0].plots;
        plots.iter_mut().for_each(|p| p.kind = argos_core::graph::PlotKind::StackedColumn);
    });
    settle(&mut h);
    let before = drawn(&h);
    open_props(&mut h, 0, PropsTab::Legend, None);
    let shown = h.get_all_by_role(egui::accesskit::Role::MultilineTextInput).next().unwrap();
    assert_eq!(shown.value().as_deref(), Some("\\l(2) %(2)\n\\l(1) %(1)"));
    shown.click();
    settle(&mut h);
    ctrl(&mut h, egui::Key::End);
    h.event(egui::Event::Text("!".into()));
    settle(&mut h);
    click(&mut h, "Apply");
    assert_eq!(text(&h, 0), Some("\\l(2) %(2)\n\\l(1) %(1)!"), "an edit does not turn the entries round");
    assert_eq!(drawn(&h), [before[0].clone(), format!("{}!", before[1])]);
}

#[test]
fn the_title_goes_to_the_active_layer_and_from_the_legend_to_its_own_layer() {
    let mut h = start(vec![data_file("legend-title-layers")]);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Add layer", |p| {
        let g = p.graph_mut(id).unwrap();
        let mut layer = g.layers[0].clone();
        g.layers[0].frame.height = 0.3;
        layer.frame.top = 0.55;
        layer.frame.height = 0.3;
        g.layers.push(layer);
    });
    h.state_mut().graphs.get_mut(&id).unwrap().active_layer = 1;
    settle(&mut h);
    from_graph_menu(&mut h);
    type_into_text_window(&mut h, "Second", false);
    click(&mut h, "OK");
    assert_eq!((title(&h, 0), title(&h, 1)), (None, Some("Second")));
    from_legend_menu(&mut h, 0);
    type_into_text_window(&mut h, "First", false);
    click(&mut h, "OK");
    assert_eq!((title(&h, 0), title(&h, 1)), (Some("First"), Some("Second")));
    assert_eq!((text(&h, 0), text(&h, 1)), (None, None));
}

#[test]
fn a_right_y_layer_titles_the_legend_that_lists_its_plots() {
    let mut h = start(vec![data_file("legend-title-double-y")]);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Right Y", |p| {
        p.graph_mut(id).unwrap().set_plot_y_axis(0, 1, true).unwrap();
    });
    assert_eq!(graph(&h).layers[0].legend.scope, LegendScope::Graph);
    assert!(!graph(&h).layers[1].legend.visible);
    h.state_mut().graphs.get_mut(&id).unwrap().active_layer = 1;
    settle(&mut h);
    from_graph_menu(&mut h);
    type_into_text_window(&mut h, "Both", false);
    click(&mut h, "OK");
    assert_eq!(both(&h), (Some("Both"), None));
    assert!(title(&h, 1).is_none() && !graph(&h).layers[1].legend.visible, "no second legend");

    // With "Include data plots from all Layers" every legend is shared; the shown one is still meant.
    h.state_mut().doc.apply("All layers", |p| {
        p.graph_mut(id).unwrap().layers.iter_mut().for_each(|l| l.legend.scope = LegendScope::Graph);
    });
    settle(&mut h);
    from_graph_menu(&mut h);
    type_into_text_window(&mut h, "All", false);
    click(&mut h, "OK");
    assert_eq!(both(&h), (Some("All"), None));
    assert!(title(&h, 1).is_none() && !graph(&h).layers[1].legend.visible, "no second legend");

    // The other entries of Graph > Legend mean the same legend.
    from_menu(&mut h, "Edit Legend Text...");
    type_into_text_window(&mut h, "\\l(1.1) own", true);
    click(&mut h, "OK");
    assert_eq!((text(&h, 0), text(&h, 1)), (Some("\\l(1.1) own"), None));
    from_menu(&mut h, "Update Legend");
    assert_eq!(text(&h, 0), Some("\\l(1.1) own\n\\l(2.1) %(2.1)"));
    from_menu(&mut h, "Reconstruct Legend");
    assert_eq!(both(&h), (Some("All"), None));

    // No legend is drawn for a hidden layer.
    h.state_mut().doc.apply("Hide", |p| p.graph_mut(id).unwrap().layers[0].display.hidden = true);
    settle(&mut h);
    assert!(!enabled(&h));
}

#[test]
fn every_layer_of_a_stock_3ys_graph_titles_its_one_legend() {
    let mut p = argos_core::Project::new();
    let book = p.add_workbook("data");
    let values = || argos_core::ColumnData::numeric(vec![1.0, 2.0, 3.0]);
    p.add_column(book, 0, argos_core::Designation::X, values()).unwrap();
    let ys: Vec<_> = (0..3).map(|_| p.add_column(book, 0, argos_core::Designation::Y, values()).unwrap()).collect();
    let id = p.plot_columns(Template::Multi3YYY, &ys).unwrap();
    let g = p.graph(id).unwrap();
    assert!(g.layers.len() == 3 && g.layers[0].legend.stock_multi_y);
    for layer in 0..3 {
        assert_eq!(crate::dialogs::text_object::legend_layer(g, layer), Some(0));
    }
}

#[test]
fn a_layer_without_plots_in_a_legend_keeps_the_entry_grey() {
    let mut h = start(vec![data_file("legend-title-grey")]);
    assert!(enabled(&h));
    let id = graph(&h).id;
    h.state_mut()
        .doc
        .apply("Hide", |p| p.graph_mut(id).unwrap().layers[0].plots.iter_mut().for_each(|p| p.visible = false));
    settle(&mut h);
    assert!(!enabled(&h), "hidden plots are not listed");
    h.state_mut().doc.apply("Clear", |p| p.graph_mut(id).unwrap().layers[0].plots.clear());
    settle(&mut h);
    assert!(!enabled(&h));
    // The legend of a parallel plot lists its groups and has no text.
    let live = |follows| {
        menus::graph_legend_menu(0, false, false, follows).iter().any(|e| match e {
            menus::Entry::Submenu(s) => s.entries.iter().any(
                |e| matches!(e, menus::Entry::Item(i) if i.cmd == Some(menus::Cmd::AddLegendTitle { layer: Some(0) })),
            ),
            _ => false,
        })
    };
    assert!(live(Some(false)) && !live(None));
}
