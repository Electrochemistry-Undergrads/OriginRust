//! Graph > New Color Scale and the scale objects (T80).

use super::*;
use argos_core::layer_scale::{LayerScale, LayerScaleKind};

fn scales(h: &Harness<'static, ArgosApp>) -> Vec<LayerScale> {
    graph(h).layers[0].scales.clone()
}

/// Makes the first plot's symbols take their colour from its own Y column (any numeric column will do).
fn map_colour(h: &mut Harness<'static, ArgosApp>) {
    let id = graph(h).id;
    h.state_mut().doc.apply("Test: map colour", |p| {
        let plot = &mut p.graph_mut(id).unwrap().layers[0].plots[0];
        plot.kind = argos_core::graph::PlotKind::Scatter;
        plot.color_from = Some(plot.y);
    });
    settle(h);
}

#[test]
fn new_color_scale_is_grey_until_a_plot_is_colour_mapped() {
    let mut h = start(vec![data_file("cscale-grey")]);
    menu_path(&mut h, &["Graph"]);
    assert!(!entry_enabled(&h, "New Color Scale"));
    close_menus(&mut h);
    map_colour(&mut h);
    menu_path(&mut h, &["Graph"]);
    assert!(entry_enabled(&h, "New Color Scale"));
    close_menus(&mut h);
}

#[test]
fn the_menu_adds_a_scale_in_one_undo_step_that_a_click_selects_and_delete_removes() {
    let mut h = start(vec![data_file("cscale-add")]);
    map_colour(&mut h);
    menu(&mut h, "Graph", "New Color Scale");
    assert_eq!(scales(&h), vec![LayerScale::added_from_menu(LayerScaleKind::Color)]);
    assert_eq!(h.state().doc.undo_label(), Some("Add color scale"));
    menu(&mut h, "Edit", "Undo Add color scale");
    assert!(scales(&h).is_empty());
    menu(&mut h, "Edit", "Redo Add color scale");
    assert_eq!(scales(&h).len(), 1);
    settle(&mut h);
    let at = on(&h, 0, ObjectKind::Scale(0));
    click_at(&mut h, at);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Scale(0))));
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(scales(&h).is_empty());
    assert_eq!(h.state().doc.undo_label(), Some("Delete scale"));
    menu(&mut h, "Edit", "Undo Delete scale");
    assert_eq!(scales(&h).len(), 1);
}

#[test]
fn dragging_a_color_or_bubble_scale_moves_only_that_scale_in_one_undo_step() {
    let mut h = start(vec![data_file("scale-drag")]);
    let id = graph(&h).id;
    map_colour(&mut h);
    h.state_mut().doc.apply("Test: add both scales", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        l.plots[0].size_from = Some(l.plots[0].y);
        l.scales = vec![LayerScale::new(LayerScaleKind::Color), LayerScale::new(LayerScaleKind::Bubble)];
    });
    settle(&mut h);
    let original = scales(&h);
    for scale in [0, 1] {
        let kind = ObjectKind::Scale(scale);
        let from = on(&h, 0, kind);
        let to = from + egui::vec2(-82.0, -9.0);
        drag(&mut h, from, to);
        let moved = scales(&h);
        assert!(moved[scale].position.is_some(), "dragged scale {scale}");
        assert_eq!(moved[1 - scale], original[1 - scale]);
        assert_eq!(graph_ui(&h).selected, Some((0, kind)));
        assert!(on(&h, 0, kind).distance(to) < 1.0, "scale {scale} stayed under the pointer");
        assert_eq!(h.state().doc.undo_label(), Some("Move scale"));
        menu(&mut h, "Edit", "Undo Move scale");
        assert_eq!(scales(&h), original);
        assert!(on(&h, 0, kind).distance(from) < 1.0);
        menu(&mut h, "Edit", "Redo Move scale");
        assert_eq!(scales(&h), moved);
        menu(&mut h, "Edit", "Undo Move scale");
    }
}

#[test]
fn the_legend_menu_enables_the_scales_that_apply() {
    use crate::menus::{Cmd, Entry, graph_legend_menu};
    let enabled = |can_color, can_bubble| {
        let items: Vec<(String, bool)> = graph_legend_menu(0, can_color, can_bubble, Some(false))
            .into_iter()
            .filter_map(|e| match e {
                Entry::Item(i) if i.label.contains("Scale") => {
                    Some((i.label, matches!(i.cmd, Some(Cmd::GraphEdit(_)))))
                }
                _ => None,
            })
            .collect();
        items
    };
    assert_eq!(enabled(false, false), vec![("Add Color Scale".into(), false), ("Add Bubble Scale".into(), false)]);
    assert_eq!(enabled(true, false), vec![("Add Color Scale".into(), true), ("Add Bubble Scale".into(), false)]);
    assert_eq!(enabled(false, true), vec![("Add Color Scale".into(), false), ("Add Bubble Scale".into(), true)]);
}

fn both_scales(h: &mut Harness<'static, ArgosApp>) {
    map_colour(h);
    let id = graph(h).id;
    h.state_mut().doc.apply("Test: both scales", |p| {
        let layer = &mut p.graph_mut(id).unwrap().layers[0];
        layer.plots[0].size_from = Some(layer.plots[0].y);
        layer.scales = vec![LayerScale::new(LayerScaleKind::Color), LayerScale::new(LayerScaleKind::Bubble)];
        layer.scales[1].position = Some((0.8, 0.3));
    });
    settle(h);
}

/// Opens the actual scale context menu, so command resolution and the modal guard are exercised too.
fn edit_title(h: &mut Harness<'static, ArgosApp>, scale: usize) {
    let at = on(h, 0, ObjectKind::Scale(scale));
    pause(h);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    settle(h);
    menu_path(h, &["Edit Title..."]);
    assert!(h.state().scale_title_dialog.is_some());
}

#[test]
fn color_and_bubble_scale_titles_edit_restore_and_export_with_one_undo_step() {
    let input = data_file("scale-title-edit");
    let mut h = start(vec![input.clone()]);
    both_scales(&mut h);
    let original = scales(&h);
    let plots = graph(&h).layers[0].plots.clone();
    for scale in [0, 1] {
        edit_title(&mut h, scale);
        click(&mut h, "Use mapped column name");
        let title = format!("ScaleTitle{scale}");
        type_into_text_window(&mut h, &title, true);
        click(&mut h, "OK");
        assert!(h.state().scale_title_dialog.is_none());
        let changed = scales(&h);
        assert_eq!(changed[scale].title.as_deref(), Some(title.as_str()));
        assert_eq!(changed[scale].position, original[scale].position);
        assert_eq!(changed[1 - scale], original[1 - scale]);
        assert_eq!(graph(&h).layers[0].plots, plots);
        assert_eq!(h.state().doc.undo_label(), Some("Edit scale title"));
        let saved = input.with_file_name(format!("scale-title-{scale}.argos"));
        argos_io::project_file::save(project(&h), &saved).unwrap();
        let loaded = argos_io::project_file::load(&saved).unwrap();
        assert_eq!(loaded.graph(graph(&h).id).unwrap().layers[0].scales, changed);
        let svg = argos_plot::render_svg(&loaded, graph(&h).id).unwrap();
        let exported = saved.with_extension("svg");
        std::fs::write(&exported, &svg).unwrap();
        assert!(svg.contains(&title), "saved title {title:?} reaches export at {}", exported.display());
        menu(&mut h, "Edit", "Undo Edit scale title");
        assert_eq!(scales(&h), original);
        menu(&mut h, "Edit", "Redo Edit scale title");
        assert_eq!(scales(&h), changed);
        edit_title(&mut h, scale);
        click(&mut h, "Use mapped column name");
        click(&mut h, "OK");
        assert_eq!(scales(&h), original, "automatic title restored");
        let svg = argos_plot::render_svg(project(&h), graph(&h).id).unwrap();
        assert!(!svg.contains(&title));
    }
}

#[test]
fn empty_custom_scale_title_hides_the_title_and_is_distinct_from_automatic() {
    let mut h = start(vec![data_file("scale-title-empty")]);
    both_scales(&mut h);
    edit_title(&mut h, 0);
    click(&mut h, "Use mapped column name");
    click(&mut h, "OK");
    assert_eq!(scales(&h)[0].title.as_deref(), Some(""));
    assert_eq!(h.state().doc.undo_label(), Some("Edit scale title"));
    let revision = h.state().doc.revision();
    edit_title(&mut h, 0);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.revision(), revision, "unchanged custom title adds no history");
    menu(&mut h, "Edit", "Undo Edit scale title");
    assert_eq!(scales(&h)[0].title, None);
}

#[test]
fn scale_title_cancel_escape_and_unchanged_ok_preserve_history() {
    let mut h = start(vec![data_file("scale-title-cancel")]);
    both_scales(&mut h);
    let original = scales(&h);
    let revision = h.state().doc.revision();
    let undo = h.state().doc.undo_label().map(str::to_string);
    edit_title(&mut h, 0);
    click(&mut h, "OK");
    for escape in [false, true] {
        edit_title(&mut h, 0);
        click(&mut h, "Use mapped column name");
        type_into_text_window(&mut h, "discard this title", true);
        if escape {
            h.key_press(egui::Key::Escape);
            settle(&mut h);
        } else {
            click(&mut h, "Cancel");
        }
        assert!(h.state().scale_title_dialog.is_none());
    }
    assert_eq!(scales(&h), original);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(h.state().doc.undo_label().map(str::to_string), undo);
}

#[test]
fn stale_scale_title_dialog_closes_after_deletion_undo_or_project_replacement() {
    let mut h = start(vec![data_file("scale-title-stale")]);
    both_scales(&mut h);
    let id = graph(&h).id;
    for change in 0..3 {
        edit_title(&mut h, 0);
        click(&mut h, "Use mapped column name");
        type_into_text_window(&mut h, "stale title", true);
        let doc = &mut h.state_mut().doc;
        match change {
            0 => {
                doc.apply("Delete first scale", |p| {
                    p.graph_mut(id).unwrap().layers[0].scales.remove(0);
                });
            }
            1 => {
                doc.undo();
            }
            _ => {
                doc.replace(doc.project().clone());
            }
        }
        settle(&mut h);
        assert!(h.state().scale_title_dialog.is_none());
        assert!(scales(&h).iter().all(|s| s.title.is_none()));
    }
}

/// Right-clicks the scale and picks Properties..., which opens the Color Scale Control of a colour scale.
fn properties(h: &mut Harness<'static, ArgosApp>) {
    let at = on(h, 0, ObjectKind::Scale(0));
    pause(h);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    settle(h);
    menu_path(h, &["Properties..."]);
    assert!(h.state().color_scale_control.is_some());
}

#[test]
fn a_new_color_scale_stands_at_the_page_corner_and_leaves_the_frame() {
    let mut h = start(vec![data_file("cscale-corner")]);
    map_colour(&mut h);
    let id = graph(&h).id;
    let frame = |h: &Harness<'static, ArgosApp>| argos_plot::layout_geometry(project(h), id).unwrap().remove(0).frame;
    let before = frame(&h);
    menu(&mut h, "Graph", "New Color Scale");
    assert_eq!(frame(&h), before, "the layer frame is not resized");
    // The bar starts at the corner, so a click a few points inside it picks the scale.
    let at = on(&h, 0, ObjectKind::Scale(0));
    click_at(&mut h, at);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Scale(0))));
}

#[test]
fn color_scale_control_changes_the_scale_in_one_undo_step_and_cancel_discards() {
    let mut h = start(vec![data_file("cscale-props")]);
    map_colour(&mut h);
    menu(&mut h, "Graph", "New Color Scale");
    let original = scales(&h);
    properties(&mut h);
    click(&mut h, "Reverse Order");
    click(&mut h, "Cancel");
    assert!(h.state().color_scale_control.is_none());
    assert_eq!(scales(&h), original);

    properties(&mut h);
    click(&mut h, "Show Labels on Opposite Side");
    click(&mut h, "Title");
    click(&mut h, "Show");
    click(&mut h, "OK");
    assert!(h.state().color_scale_control.is_none());
    let changed = scales(&h);
    assert!(changed[0].settings.labels_opposite);
    assert!(changed[0].shows_title());
    assert_eq!(h.state().doc.undo_label(), Some("Color scale properties"));
    let svg = argos_plot::render_svg(project(&h), graph(&h).id).unwrap();
    let name = project(&h).column(graph(&h).layers[0].plots[0].y).unwrap().display_name().to_string();
    assert!(svg.contains(&format!(">{name}<")), "the title is the mapped column's name");
    menu(&mut h, "Edit", "Undo Color scale properties");
    assert_eq!(scales(&h), original);
}

#[test]
fn a_typed_title_shows_again_after_title_show_was_unticked() {
    let mut h = start(vec![data_file("cscale-title-again")]);
    map_colour(&mut h);
    menu(&mut h, "Graph", "New Color Scale");
    edit_title(&mut h, 0);
    click(&mut h, "Use mapped column name");
    type_into_text_window(&mut h, "FirstTitle", true);
    click(&mut h, "OK");
    properties(&mut h);
    click(&mut h, "Title");
    click(&mut h, "Show");
    click(&mut h, "OK");
    assert_eq!(scales(&h)[0].settings.show_title, Some(false));
    edit_title(&mut h, 0);
    type_into_text_window(&mut h, "TypedScaleTitle", true);
    click(&mut h, "OK");
    assert!(scales(&h)[0].shows_title());
    let svg = argos_plot::render_svg(project(&h), graph(&h).id).unwrap();
    assert!(svg.contains(">TypedScaleTitle<"));
}

#[test]
fn separated_layout_greys_the_line_and_ticks_boxes_and_keeps_their_stored_choices() {
    let mut h = start(vec![data_file("cscale-separated")]);
    map_colour(&mut h);
    menu(&mut h, "Graph", "New Color Scale");
    let disabled = |h: &Harness<'static, ArgosApp>, label: &str| h.get_by_label(label).accesskit_node().is_disabled();
    let boxes = ["Show Line and Ticks on Right", "Show Line and Ticks on Left"];
    properties(&mut h);
    click(&mut h, "Line and Ticks");
    assert!(boxes.iter().all(|b| !disabled(&h, b)));
    click(&mut h, "Cancel");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Test: separated", |p| {
        p.graph_mut(id).unwrap().layers[0].scales[0].settings.separated = true;
    });
    settle(&mut h);
    properties(&mut h);
    click(&mut h, "Line and Ticks");
    assert!(boxes.iter().all(|b| disabled(&h, b)));
    click(&mut h, "Show Border");
    click(&mut h, "OK");
    let settings = &scales(&h)[0].settings;
    assert!(!settings.show_border && settings.ticks_right && !settings.ticks_left);
}

fn surface_scales(h: &Harness<'static, ArgosApp>, id: WindowId) -> Vec<LayerScale> {
    project(h).graph(id).unwrap().layers[0].scales.clone()
}

#[test]
fn a_colour_map_surface_takes_a_colour_scale_from_the_menu_in_one_undo_step() {
    // T166: a Color Map Surface is coloured by its Z column, so New Color Scale is on and adds one scale.
    let mut h = start(vec![data_file("cscale-surface")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    let plot = menus::Cmd::Plot(argos_core::template::Template::ColorMapSurface3d);
    let action = menus::resolve(&plot, &h.state().menu_context()).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    let id = project(&h).graphs().last().unwrap().id;
    h.state_mut().doc.apply("Test: surface z", |p| {
        let plot = &mut p.graph_mut(id).unwrap().layers[0].plots[0];
        plot.size_from = Some(plot.y);
    });
    settle(&mut h);
    menu_path(&mut h, &["Graph"]);
    assert!(entry_enabled(&h, "New Color Scale"));
    close_menus(&mut h);
    menu(&mut h, "Graph", "New Color Scale");
    assert_eq!(surface_scales(&h, id), vec![LayerScale::added_from_menu(LayerScaleKind::Color)]);
    assert_eq!(h.state().doc.undo_label(), Some("Add color scale"));
    menu(&mut h, "Edit", "Undo Add color scale");
    assert!(surface_scales(&h, id).is_empty());
}
