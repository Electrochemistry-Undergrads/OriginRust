use super::*;
use crate::text_format::{Change, Snapshot};
use sheaf_core::graph::{Font, TextLabel};

fn start_graph(tag: &str) -> Harness<'static, SheafApp> {
    let mut h = start(vec![data_file(tag)]);
    let id = graph(&h).id;
    let title = project(&h).windows.iter().find(|w| w.id() == id).unwrap().title();
    show_window(&mut h, &title);
    h
}

fn select(h: &mut Harness<'static, SheafApp>, object: ObjectKind) {
    let at = on(h, 0, object);
    click_at(h, at);
    assert_eq!(graph_ui(h).selected, Some((0, object)));
}

fn enter_size(h: &mut Harness<'static, SheafApp>, text: &str) {
    click(h, "Format toolbar: Font Size");
    ctrl(h, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    h.run();
    h.key_press(egui::Key::Enter);
    settle(h);
}

#[test]
fn format_toolbar_controls_follow_graph_text_selection() {
    let mut h = start(vec![data_file("format-toolbar-selection")]);
    let id = graph(&h).id;
    let title = project(&h).windows.iter().find(|w| w.id() == id).unwrap().title();
    show_window(&mut h, &title);
    assert!(h.get_by_label("Format toolbar: Bold").accesskit_node().is_disabled());
    assert_eq!(h.get_by_label("Format toolbar: Font Size").accesskit_node().role(), egui::accesskit::Role::ComboBox);

    let at = on(&h, 0, ObjectKind::Legend);
    click_at(&mut h, at);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Legend)));
    assert!(!h.get_by_label("Format toolbar: Bold").accesskit_node().is_disabled());

    let at = on(&h, 0, ObjectKind::Plot(0));
    click_at(&mut h, at);
    assert!(h.get_by_label("Format toolbar: Bold").accesskit_node().is_disabled());
}

#[test]
fn whole_legend_styles_toggle_and_undo_without_rewriting_text_or_data() {
    let mut h = start_graph("format-toolbar-toggle");
    select(&mut h, ObjectKind::Legend);
    let before = project(&h).clone();
    let old_history = h.state().doc.undo_label().map(str::to_owned);
    click(&mut h, "Format toolbar: Bold");
    assert!(graph(&h).layers[0].legend.font.bold);
    assert_eq!(h.state().doc.undo_label(), Some("Format graph text"));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.undo_label(), old_history.as_deref());
    menu(&mut h, "Edit", "Redo");
    assert!(graph(&h).layers[0].legend.font.bold);
    click(&mut h, "Format toolbar: Bold");
    assert!(!graph(&h).layers[0].legend.font.bold, "pressed Bold can toggle off");
    click(&mut h, "Format toolbar: Italic");
    assert!(graph(&h).layers[0].legend.font.italic);
    assert_eq!(graph(&h).layers[0].legend.text, before.graph(graph(&h).id).unwrap().layers[0].legend.text);
    assert_eq!(project(&h).workbooks().collect::<Vec<_>>(), before.workbooks().collect::<Vec<_>>());
}

#[test]
fn font_size_family_and_color_apply_through_the_shared_controls() {
    let mut h = start_graph("format-toolbar-font");
    select(&mut h, ObjectKind::Legend);
    enter_size(&mut h, "18");
    assert_eq!(graph(&h).layers[0].legend.font.size_pt, 18.0);
    click(&mut h, "Format toolbar: Increase Font Size");
    assert_eq!(graph(&h).layers[0].legend.font.size_pt, 22.0);
    click(&mut h, "Format toolbar: Decrease Font Size");
    assert_eq!(graph(&h).layers[0].legend.font.size_pt, 18.0);
    click(&mut h, "Format toolbar: Font Color");
    click(&mut h, "Font Color: Red");
    assert_eq!(graph(&h).layers[0].legend.font.color, sheaf_core::Color::rgb(255, 0, 0));
    click(&mut h, "Format toolbar: Font Color");
    click(&mut h, "Font Color: Blue");
    assert_eq!(graph(&h).layers[0].legend.font.color, sheaf_core::Color::rgb(0, 0, 255));
    let old_family = graph(&h).layers[0].legend.font.family.clone();
    let first_family = sheaf_plot::SystemFonts::shared()
        .database()
        .faces()
        .flat_map(|f| f.families.iter().map(|(n, _)| n.clone()))
        .filter(|name| name != &old_family)
        .min()
        .unwrap();
    click(&mut h, "Format toolbar: Font");
    click(&mut h, &first_family);
    assert_eq!(graph(&h).layers[0].legend.font.family, first_family);
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    for text in ["0", "-2", "NaN", "inf", "1001", "bad", "18"] {
        enter_size(&mut h, text);
        assert_eq!(project(&h), &before, "invalid or unchanged input: {text}");
        assert_eq!(h.state().doc.revision(), revision);
    }
}

#[test]
fn legend_font_color_auto_and_fixed_colors_switch_modes_with_undo() {
    let mut h = start_graph("legend-font-color-auto");
    select(&mut h, ObjectKind::Legend);
    click(&mut h, "Format toolbar: Font Color");
    click(&mut h, "Font Color: Blue");
    let fixed = project(&h).clone();
    let id = graph(&h).id;

    click(&mut h, "Format toolbar: Font Color");
    click(&mut h, "Font Color: Auto");
    let mut expected = fixed.clone();
    expected.graph_mut(id).unwrap().layers[0].legend.text_color_follows_plot = true;
    assert_eq!(project(&h), &expected);
    assert_eq!(h.state().doc.undo_label(), Some("Format graph text"));
    let revision = h.state().doc.revision();
    click(&mut h, "Format toolbar: Font Color");
    click(&mut h, "Font Color: Auto");
    assert_eq!(h.state().doc.revision(), revision);

    click(&mut h, "Format toolbar: Font Color");
    click(&mut h, "Font Color: Blue");
    assert_eq!(project(&h), &fixed);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &expected);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &fixed);
    menu(&mut h, "Edit", "Redo");
    assert_eq!(project(&h), &expected);

    select(&mut h, ObjectKind::XTitle);
    click(&mut h, "Format toolbar: Font Color");
    assert!(h.query_by_label("Font Color: Auto").is_none());
}

fn followed_titles(tag: &str) -> Harness<'static, SheafApp> {
    let mut h = start_graph(tag);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Seed followed titles", |p| {
        let layer = &mut p.graph_mut(id).unwrap().layers[0];
        layer.plots[0].line.color = sheaf_core::Color::rgb(17, 131, 67);
        layer.plots[0].symbol.color = sheaf_core::Color::rgb(17, 131, 67);
        for (axis, title) in [(&mut layer.x_axis, "Followed X title"), (&mut layer.y_axis, "Followed Y title")] {
            axis.title = Some(title.to_string());
            axis.title_font.color = sheaf_core::Color::RED;
            axis.title_color_follows_plot = true;
        }
    });
    settle(&mut h);
    h
}

fn rendered_title_colors(h: &Harness<'static, SheafApp>, kind: ObjectKind) -> Vec<sheaf_core::Color> {
    let scene = sheaf_plot::graph_scene(project(h), graph(h).id).unwrap();
    let layer = scene.layers.iter().find(|layer| layer.objects.iter().any(|o| o.layer == 0 && o.kind == kind)).unwrap();
    let object = layer.objects.iter().find(|o| o.layer == 0 && o.kind == kind).unwrap();
    layer.overlay[object.items.clone()]
        .iter()
        .filter_map(|item| match item {
            sheaf_plot::scene::Item::Text(text) => Some(text.color),
            _ => None,
        })
        .collect()
}

#[test]
fn fixed_title_font_color_disables_follow_even_when_the_stored_rgb_is_unchanged() {
    let mut h = followed_titles("title-fixed-color");
    let id = graph(&h).id;
    for object in [ObjectKind::XTitle, ObjectKind::YTitle] {
        select(&mut h, object);
        let before = project(&h).clone();
        let followed = rendered_title_colors(&h, object);
        assert!(!followed.is_empty());
        assert!(followed.iter().all(|color| *color == sheaf_core::Color::rgb(17, 131, 67)));

        click(&mut h, "Format toolbar: Bold");
        let layer = &graph(&h).layers[0];
        let prior = &before.graph(id).unwrap().layers[0];
        assert_eq!(layer.x_axis.title_color_follows_plot, prior.x_axis.title_color_follows_plot);
        assert_eq!(layer.y_axis.title_color_follows_plot, prior.y_axis.title_color_follows_plot);
        menu(&mut h, "Edit", "Undo");
        assert_eq!(project(&h), &before);

        click(&mut h, "Format toolbar: Font Color");
        click(&mut h, "Font Color: Red");
        let mut expected = before.clone();
        let layer = &mut expected.graph_mut(id).unwrap().layers[0];
        match object {
            ObjectKind::XTitle => layer.x_axis.title_color_follows_plot = false,
            ObjectKind::YTitle => layer.y_axis.title_color_follows_plot = false,
            _ => unreachable!(),
        }
        assert_eq!(project(&h), &expected, "only the selected title's follow flag changes");
        assert_eq!(h.state().doc.undo_label(), Some("Format graph text"));
        let fixed = rendered_title_colors(&h, object);
        assert!(!fixed.is_empty() && fixed.iter().all(|color| *color == sheaf_core::Color::RED));
        let revision = h.state().doc.revision();
        click(&mut h, "Format toolbar: Font Color");
        click(&mut h, "Font Color: Red");
        assert_eq!(h.state().doc.revision(), revision);
        menu(&mut h, "Edit", "Undo");
        assert_eq!(project(&h), &before);
        assert_eq!(rendered_title_colors(&h, object), followed);
        menu(&mut h, "Edit", "Redo");
        assert_eq!(project(&h), &expected);
    }
}

#[test]
fn fixed_title_font_color_keeps_stale_requests_inert() {
    let mut h = followed_titles("title-fixed-stale");
    select(&mut h, ObjectKind::XTitle);
    let request = h.state().text_format().unwrap().request(Change::Color(sheaf_core::Color::RED));
    let before = project(&h).clone();
    let ctx = h.ctx.clone();
    select(&mut h, ObjectKind::YTitle);
    h.state_mut().apply(Action::FormatText(request.clone()), &ctx);
    assert_eq!(project(&h), &before);

    select(&mut h, ObjectKind::XTitle);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Other edit", |p| p.graph_mut(id).unwrap().name.push('x'));
    let changed = project(&h).clone();
    h.state_mut().apply(Action::FormatText(request.clone()), &ctx);
    assert_eq!(project(&h), &changed);
    h.state_mut().doc.replace(before.clone());
    h.state_mut().apply(Action::FormatText(request), &ctx);
    assert_eq!(project(&h), &before);
    assert!(h.state().doc.undo_label().is_none());
}

#[test]
fn fixed_title_font_colors_survive_project_and_companion_reopen() {
    let mut h = followed_titles("title-fixed-reopen");
    let ctx = h.ctx.clone();
    for (object, color) in
        [(ObjectKind::XTitle, sheaf_core::Color::rgb(17, 131, 213)), (ObjectKind::YTitle, sheaf_core::Color::RED)]
    {
        select(&mut h, object);
        let request = h.state().text_format().unwrap().request(Change::Color(color));
        h.state_mut().apply(Action::FormatText(request), &ctx);
        let colors = rendered_title_colors(&h, object);
        assert!(!colors.is_empty() && colors.iter().all(|actual| *actual == color));
    }
    let expected = graph(&h).clone();
    assert!(!expected.layers[0].x_axis.title_color_follows_plot);
    assert!(!expected.layers[0].y_axis.title_color_follows_plot);
    let svg = sheaf_plot::render_svg(project(&h), expected.id).unwrap();
    let dir = save_dir("title-fixed-reopen");
    for extension in ["sheaf", "opj"] {
        let file = dir.join(format!("fixed-titles.{extension}"));
        h.state_mut().save_to(file.clone());
        let back = start(vec![file]);
        assert_eq!(graph(&back), &expected, "{extension}");
        assert_eq!(sheaf_plot::render_svg(project(&back), expected.id).unwrap(), svg, "{extension}");
    }
}

#[test]
fn title_context_follow_color_toggles_each_axis_and_fixed_font_color_restores_its_rgb() {
    let mut h = followed_titles("title-context-follow");
    let id = graph(&h).id;
    let ctx = h.ctx.clone();
    for (object, y) in [(ObjectKind::XTitle, false), (ObjectKind::YTitle, true)] {
        select(&mut h, object);
        let before = project(&h).clone();
        let at = on(&h, 0, object);
        right_click_at(&mut h, at);
        click(&mut h, "Text Color Follows Plot");
        let mut fixed = before.clone();
        let layer = &mut fixed.graph_mut(id).unwrap().layers[0];
        let axis = if y { &mut layer.y_axis } else { &mut layer.x_axis };
        axis.title_color_follows_plot = false;
        assert_eq!(project(&h), &fixed);
        assert_eq!(h.state().doc.undo_label(), Some("Text Color Follows Plot"));
        let colors = rendered_title_colors(&h, object);
        assert!(!colors.is_empty() && colors.iter().all(|color| *color == sheaf_core::Color::RED));

        let revision = h.state().doc.revision();
        h.state_mut().apply(
            Action::GraphEdit { graph: id, op: GraphOp::TitleTextColorFollowsPlot { layer: 0, y, enabled: false } },
            &ctx,
        );
        assert_eq!(h.state().doc.revision(), revision);
        menu(&mut h, "Edit", "Undo");
        assert_eq!(project(&h), &before);
        menu(&mut h, "Edit", "Redo");
        assert_eq!(project(&h), &fixed);

        let at = on(&h, 0, object);
        right_click_at(&mut h, at);
        click(&mut h, "Text Color Follows Plot");
        assert_eq!(project(&h), &before);
        let colors = rendered_title_colors(&h, object);
        assert!(!colors.is_empty() && colors.iter().all(|color| *color == sheaf_core::Color::rgb(17, 131, 67)));
        click(&mut h, "Format toolbar: Font Color");
        click(&mut h, "Font Color: Red");
        assert_eq!(project(&h), &fixed, "fixed toolbar colour turns off the context option");
    }
}

#[test]
fn title_context_follow_color_rejects_missing_targets_and_same_state_without_history() {
    let mut h = followed_titles("title-context-stale");
    let id = graph(&h).id;
    let ctx = h.ctx.clone();
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    let history = h.state().doc.undo_label().map(str::to_owned);
    for (graph, layer) in [(WindowId(id.0 + 1_000_000), 0), (id, usize::MAX), (id, 0)] {
        for y in [false, true] {
            h.state_mut().apply(
                Action::GraphEdit { graph, op: GraphOp::TitleTextColorFollowsPlot { layer, y, enabled: true } },
                &ctx,
            );
            assert_eq!(project(&h), &before);
            assert_eq!(h.state().doc.revision(), revision);
            assert_eq!(h.state().doc.undo_label(), history.as_deref());
        }
    }
}

#[test]
fn title_context_follow_color_reopens_with_its_fixed_rgb_backup_and_rendered_colour() {
    let mut h = followed_titles("title-context-reopen");
    for object in [ObjectKind::XTitle, ObjectKind::YTitle] {
        select(&mut h, object);
        for _ in 0..2 {
            let at = on(&h, 0, object);
            right_click_at(&mut h, at);
            click(&mut h, "Text Color Follows Plot");
        }
    }
    let expected = graph(&h).clone();
    let layer = &expected.layers[0];
    assert!(layer.x_axis.title_color_follows_plot && layer.y_axis.title_color_follows_plot);
    assert_eq!(layer.x_axis.title_font.color, sheaf_core::Color::RED);
    assert_eq!(layer.y_axis.title_font.color, sheaf_core::Color::RED);
    let svg = sheaf_plot::render_svg(project(&h), expected.id).unwrap();
    let dir = save_dir("title-context-reopen");
    for extension in ["sheaf", "opj"] {
        let file = dir.join(format!("followed-titles.{extension}"));
        h.state_mut().save_to(file.clone());
        let back = start(vec![file]);
        assert_eq!(graph(&back), &expected, "{extension}");
        assert_eq!(sheaf_plot::render_svg(project(&back), expected.id).unwrap(), svg, "{extension}");
    }
}

#[test]
fn labels_and_both_titles_use_only_the_selected_objects_font() {
    let mut h = start_graph("format-toolbar-targets");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Seed text", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        l.labels.push(TextLabel::new("panel \\i(a)", 0.2, 0.2, Font::new("Arial", 18.0)));
    });
    settle(&mut h);
    for object in [ObjectKind::XTitle, ObjectKind::YTitle, ObjectKind::Label(0)] {
        select(&mut h, object);
        let before = project(&h).clone();
        click(&mut h, "Format toolbar: Italic");
        let actual = Snapshot::graph(&h.state().doc, id, 0, object).unwrap();
        let prior = Snapshot::graph(&Document::new(before.clone()), id, 0, object).unwrap();
        assert_eq!(actual.font.italic, !prior.font.italic);
        assert_eq!(graph(&h).layers[0].legend, before.graph(id).unwrap().layers[0].legend);
        menu(&mut h, "Edit", "Undo");
        assert_eq!(project(&h), &before);
    }
}

#[test]
fn stale_selection_revision_and_dialog_requests_are_ignored() {
    let mut h = start_graph("format-toolbar-stale");
    select(&mut h, ObjectKind::Legend);
    let request = h.state().text_format().unwrap().request(Change::Bold(true));
    let before = project(&h).clone();
    select(&mut h, ObjectKind::XTitle);
    h.state_mut().apply(Action::FormatText(request.clone()), &egui::Context::default());
    assert_eq!(project(&h), &before);
    select(&mut h, ObjectKind::Legend);
    h.state_mut().doc.apply("Other change", |p| p.graph_mut(graph_id(&before)).unwrap().name.push('x'));
    let changed = project(&h).clone();
    h.state_mut().apply(Action::FormatText(request), &egui::Context::default());
    assert_eq!(project(&h), &changed);
    let request = h.state().text_format().unwrap().request(Change::Bold(true));
    let id = graph(&h).id;
    h.state_mut().text_dialog = TextDialog::new_label(&h.state().doc, id, 0, (0.5, 0.5));
    h.state_mut().apply(Action::FormatText(request), &egui::Context::default());
    assert_eq!(project(&h), &changed);
    settle(&mut h);
    assert!(h.get_by_label("Format toolbar: Bold").accesskit_node().is_disabled());
}

fn graph_id(project: &Project) -> WindowId {
    project.graphs().next().unwrap().id
}

#[test]
fn an_open_color_palette_cannot_follow_a_changed_selection_or_project() {
    let mut h = start_graph("format-toolbar-popup");
    select(&mut h, ObjectKind::Legend);
    click(&mut h, "Format toolbar: Font Color");
    let before = project(&h).clone();
    let id = graph(&h).id;
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::XTitle));
    settle(&mut h);
    click(&mut h, "Font Color: Red");
    assert_eq!(project(&h), &before, "palette keeps the target captured when opened");

    select(&mut h, ObjectKind::Legend);
    click(&mut h, "Format toolbar: Font Color");
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::XTitle));
    settle(&mut h);
    click(&mut h, "Font Color: Auto");
    assert_eq!(project(&h), &before);

    select(&mut h, ObjectKind::Legend);
    let request = h.state().text_format().unwrap().request(Change::Bold(true));
    h.state_mut().doc.replace(before.clone());
    h.state_mut().apply(Action::FormatText(request), &egui::Context::default());
    assert_eq!(project(&h), &before, "a replaced project cannot receive an old toolbar action");
    assert!(h.state().doc.undo_label().is_none());
}

#[test]
fn toolbar_fonts_survive_native_and_origin_companion_round_trips_and_export() {
    let mut h = start_graph("format-toolbar-save");
    select(&mut h, ObjectKind::Legend);
    click(&mut h, "Format toolbar: Bold");
    click(&mut h, "Format toolbar: Italic");
    enter_size(&mut h, "30");
    assert_eq!(graph(&h).layers[0].legend.font.size_pt, 30.0);
    click(&mut h, "Format toolbar: Font Color");
    click(&mut h, "Font Color: Blue");
    let expected = graph(&h).layers[0].legend.font.clone();
    let id = graph(&h).id;
    let svg = sheaf_plot::render_svg(project(&h), id).unwrap();
    assert!(svg.contains("font-weight=\"bold\"") && svg.contains("font-style=\"italic\""));
    assert!(svg.contains("#0000FF"));
    let dir = save_dir("format-toolbar-save");
    std::fs::write(dir.join("formatted.svg"), svg).unwrap();
    for extension in ["sheaf", "opj"] {
        let file = dir.join(format!("formatted.{extension}"));
        h.state_mut().save_to(file.clone());
        let back = start(vec![file]);
        assert_eq!(graph(&back).layers[0].legend.font, expected, "{extension}");
    }
}
