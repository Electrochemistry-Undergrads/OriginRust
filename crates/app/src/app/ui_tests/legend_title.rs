//! Graph > Legend > Add Legend Title... and the same entry of the legend's right-click menu (T751).
use super::*;
use sheaf_core::graph::LegendScope;
use sheaf_core::template::Template;

const ENTRIES: &str = "\\l(1) %(1)\n\\l(2) %(2)";

fn from_graph_menu(h: &mut Harness<'static, SheafApp>) {
    menu_path(h, &["Graph", "Legend", "Add Legend Title..."]);
}

fn from_legend_menu(h: &mut Harness<'static, SheafApp>, layer: usize) {
    let at = on(h, layer, ObjectKind::Legend);
    right_click_at(h, at);
    menu_path(h, &["Legend", "Add Legend Title..."]);
}

fn text<'a>(h: &'a Harness<'static, SheafApp>, layer: usize) -> Option<&'a str> {
    graph(h).layers[layer].legend.text.as_deref()
}

/// Changes the legend of layer 0 of the only graph.
fn set_legend(h: &mut Harness<'static, SheafApp>, edit: impl FnOnce(&mut sheaf_core::graph::Legend)) {
    let id = graph(h).id;
    h.state_mut().doc.apply("Legend", |p| edit(&mut p.graph_mut(id).unwrap().layers[0].legend));
    settle(h);
}

/// Whether Graph > Legend > Add Legend Title... would open the editor now.
fn enabled(h: &Harness<'static, SheafApp>) -> bool {
    menus::resolve(&menus::Cmd::AddLegendTitle { layer: None }, &h.state().menu_context()).is_ok()
}

#[test]
fn both_menus_propose_a_title_that_typing_replaces_in_one_undo_step() {
    for from_graph in [true, false] {
        let mut h = start(vec![data_file("legend-title")]);
        let before = project(&h).clone();
        let open = |h: &mut Harness<'static, SheafApp>| {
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
        assert_eq!(text(&h, 0), Some(format!("Direction\n{ENTRIES}").as_str()));
        ctrl(&mut h, egui::Key::Z);
        assert_eq!(project(&h), &before, "one undo step");
    }
}

#[test]
fn a_second_use_selects_the_title_that_is_there() {
    let mut h = start(vec![data_file("legend-title-twice")]);
    from_graph_menu(&mut h);
    click(&mut h, "OK");
    assert_eq!(text(&h, 0), Some(format!("Legend Title\n{ENTRIES}").as_str()));
    // `%(v/v)` is not a reference to a plot.
    for title in ["Water, 50 %(v/v)", "Loading"] {
        from_graph_menu(&mut h);
        type_into_text_window(&mut h, title, false);
        click(&mut h, "OK");
        assert_eq!(text(&h, 0), Some(format!("{title}\n{ENTRIES}").as_str()));
    }
    let titled = project(&h).clone();
    from_legend_menu(&mut h, 0);
    click(&mut h, "OK");
    assert_eq!(project(&h), &titled);
}

#[test]
fn update_legend_keeps_the_title_and_reconstruct_legend_removes_it() {
    let mut h = start(vec![data_file("legend-title-update")]);
    from_graph_menu(&mut h);
    type_into_text_window(&mut h, "Water, 50 %(v/v)", false);
    click(&mut h, "OK");
    let id = graph(&h).id;
    let set_plots = |h: &mut Harness<'static, SheafApp>, edit: &dyn Fn(&mut Vec<sheaf_core::graph::Plot>)| {
        h.state_mut().doc.apply("Plots", |p| edit(&mut p.graph_mut(id).unwrap().layers[0].plots));
        settle(h);
        menu_path(h, &["Graph", "Legend", "Update Legend"]);
    };
    set_plots(&mut h, &|plots| plots.push(plots[0].clone()));
    assert_eq!(
        text(&h, 0),
        Some(format!("Water, 50 %(v/v)\n{ENTRIES}\n\\l(3) %(3)").as_str()),
        "the new plot is added"
    );
    set_plots(&mut h, &|plots| plots.truncate(1));
    assert_eq!(text(&h, 0), Some("Water, 50 %(v/v)\n\\l(1) %(1)"), "the removed plots go");
    assert!(graph(&h).layers[0].legend.title_row);
    menu_path(&mut h, &["Graph", "Legend", "Reconstruct Legend"]);
    assert_eq!((text(&h, 0), graph(&h).layers[0].legend.title_row), (None, false));
}

#[test]
fn only_add_legend_title_makes_a_title_and_it_is_saved_edited_and_removed() {
    let mut h = start(vec![data_file("legend-title-flag")]);
    let title_row = |h: &Harness<'static, SheafApp>| graph(h).layers[0].legend.title_row;
    let edit = |h: &mut Harness<'static, SheafApp>| menu_path(h, &["Graph", "Legend", "Edit Legend Text..."]);
    let first_line = format!("Heading\n{ENTRIES}");
    edit(&mut h);
    type_into_text_window(&mut h, &first_line, true);
    click(&mut h, "OK");
    assert_eq!((text(&h, 0), title_row(&h)), (Some(first_line.as_str()), false), "typed text is no title");
    menu_path(&mut h, &["Graph", "Legend", "Reconstruct Legend"]);

    from_graph_menu(&mut h);
    click(&mut h, "OK");
    assert!(title_row(&h));
    let path = data_file("legend-title-saved").with_file_name("titled.sheaf");
    sheaf_io::save::save_project(project(&h), &path).unwrap();
    let back = sheaf_io::open_project(&path).unwrap().project;
    assert_eq!(back.graphs().next().unwrap().layers[0].legend, graph(&h).layers[0].legend);

    edit(&mut h);
    type_into_text_window(&mut h, &first_line, true);
    click(&mut h, "OK");
    assert_eq!((text(&h, 0), title_row(&h)), (Some(first_line.as_str()), true), "Edit Legend Text keeps it");
    edit(&mut h);
    type_into_text_window(&mut h, ENTRIES, true);
    click(&mut h, "OK");
    assert!(!title_row(&h), "the title line was deleted");
    ctrl(&mut h, egui::Key::Z);
    assert!(title_row(&h));
    edit(&mut h);
    click(&mut h, "Automatic text");
    click(&mut h, "OK");
    assert_eq!((text(&h, 0), title_row(&h)), (None, false));
}

#[test]
fn an_empty_first_line_becomes_the_title_and_a_hidden_legend_is_shown() {
    let mut h = start(vec![data_file("legend-title-empty")]);
    set_legend(&mut h, |l| (l.text, l.visible) = (Some("\n\\l(2) second".into()), false));
    from_graph_menu(&mut h);
    type_into_text_window(&mut h, "T", false);
    click(&mut h, "OK");
    assert_eq!(text(&h, 0), Some("T\n\\l(2) second"));
    assert!(graph(&h).layers[0].legend.visible);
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
    assert_eq!((text(&h, 0), text(&h, 1)), (None, Some(format!("Second\n{ENTRIES}").as_str())));
    from_legend_menu(&mut h, 0);
    type_into_text_window(&mut h, "First", false);
    click(&mut h, "OK");
    assert_eq!(text(&h, 0), Some(format!("First\n{ENTRIES}").as_str()));
    assert_eq!(text(&h, 1), Some(format!("Second\n{ENTRIES}").as_str()));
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
    assert_eq!(text(&h, 0), Some("Both\n\\l(1.1) %(1.1)\n\\l(2.1) %(2.1)"));
    assert!(text(&h, 1).is_none() && !graph(&h).layers[1].legend.visible, "no second legend");

    // With "Include data plots from all Layers" every legend is shared; the shown one is still meant.
    h.state_mut().doc.apply("All layers", |p| {
        p.graph_mut(id).unwrap().layers.iter_mut().for_each(|l| l.legend.scope = LegendScope::Graph);
    });
    settle(&mut h);
    from_graph_menu(&mut h);
    type_into_text_window(&mut h, "All", false);
    click(&mut h, "OK");
    assert_eq!(text(&h, 0), Some("All\n\\l(1.1) %(1.1)\n\\l(2.1) %(2.1)"));
    assert!(text(&h, 1).is_none() && !graph(&h).layers[1].legend.visible, "no second legend");

    // No legend is drawn for a hidden layer.
    h.state_mut().doc.apply("Hide", |p| p.graph_mut(id).unwrap().layers[0].display.hidden = true);
    settle(&mut h);
    assert!(!enabled(&h));
}

#[test]
fn every_layer_of_a_stock_3ys_graph_titles_its_one_legend() {
    let mut p = sheaf_core::Project::new();
    let book = p.add_workbook("data");
    let values = || sheaf_core::ColumnData::numeric(vec![1.0, 2.0, 3.0]);
    p.add_column(book, 0, sheaf_core::Designation::X, values()).unwrap();
    let ys: Vec<_> = (0..3).map(|_| p.add_column(book, 0, sheaf_core::Designation::Y, values()).unwrap()).collect();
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
