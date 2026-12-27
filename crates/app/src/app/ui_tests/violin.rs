use super::*;
use argos_core::graph::PlotKind;

#[test]
fn the_statistics_menu_has_live_violin_items_that_make_one_violin_per_y_column() {
    for (item, kind) in [
        ("Violin Plot", PlotKind::Violin),
        ("Violin with Box", PlotKind::ViolinBox),
        ("Violin with Point", PlotKind::ViolinPoint),
        ("Violin with Quartile", PlotKind::ViolinQuartile),
        ("Violin with Stick", PlotKind::ViolinStick),
        ("Half Violin", PlotKind::HalfViolin),
    ] {
        let mut h = start(vec![data_file("violin-menu")]);
        show_window(&mut h, "Book1 - sample.csv");
        let before = project(&h).graphs().count();
        select_b_and_c(&mut h);
        menu_path(&mut h, &["Plot"]);
        // The Plot menu's Statistics submenu, not the Statistics menu of the bar (which lies further right).
        not_toolbar(&h, "Statistics")
            .into_iter()
            .min_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
            .expect("the Statistics submenu")
            .click();
        settle(&mut h);
        menu_path(&mut h, &[item]);
        let graphs: Vec<_> = project(&h).graphs().collect();
        assert_eq!(graphs.len(), before + 1, "{item}");
        let layer = &graphs[before].layers[0];
        assert_eq!(layer.default_kind, kind, "{item}");
        assert_eq!(layer.plots.len(), 2, "{item}: one violin per Y column");
        assert!(layer.plots.iter().all(|p| p.kind == kind), "{item}");
    }
}

fn make_ridgeline(h: &mut Harness<'static, ArgosApp>) -> argos_core::WindowId {
    show_window(h, "Book1 - sample.csv");
    let before = project(h).graphs().count();
    select_b_and_c(h);
    menu_path(h, &["Plot"]);
    not_toolbar(h, "Statistics")
        .into_iter()
        .min_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
        .expect("the Statistics submenu")
        .click();
    settle(h);
    menu_path(h, &["Ridgeline Chart"]);
    let graphs: Vec<_> = project(h).graphs().collect();
    assert_eq!(graphs.len(), before + 1);
    assert_eq!(graphs[before].layers[0].default_kind, PlotKind::Ridgeline);
    assert_eq!(graphs[before].layers[0].plots.len(), 2, "one ridge per Y column");
    graphs[before].id
}

#[test]
fn the_statistics_menu_makes_a_ridgeline_chart() {
    let mut h = start(vec![data_file("ridge-menu")]);
    make_ridgeline(&mut h);
}

#[test]
fn plot_details_has_the_ridgeline_display_and_distribution_controls_with_undo() {
    use argos_core::graph::{RidgeBandwidth, RidgeDisplay};
    let mut h = start(vec![data_file("ridge-details")]);
    let id = make_ridgeline(&mut h);
    let ridge =
        |h: &Harness<'static, ArgosApp>, i: usize| project(h).graph(id).unwrap().layers[0].plots[i].ridge.clone();
    let ctx = h.ctx.clone();
    let open = |h: &mut Harness<'static, ArgosApp>| {
        h.state_mut().apply(Action::GraphProperties { graph: id, layer: 0, tab: PropsTab::Plots, plot: Some(0) }, &ctx);
        settle(h);
    };
    open(&mut h);
    click(&mut h, "Distribution");
    assert!(has_label(&h, "Bandwidth"));
    h.get_by_value("Scott").click();
    settle(&mut h);
    click(&mut h, "Silverman");
    click(&mut h, "Display");
    click(&mut h, "Quantile Lines");
    h.get_by_value("Distribution Curve").click();
    settle(&mut h);
    click(&mut h, "Single Block Bar");
    click(&mut h, "OK");
    for i in 0..2 {
        let r = ridge(&h, i);
        assert_eq!(r.bandwidth, RidgeBandwidth::Silverman, "shared by the ridges of the layer");
        assert!(r.quantile_lines);
        assert_eq!(r.display, RidgeDisplay::SingleBlockBar);
    }
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(ridge(&h, 0), argos_core::graph::RidgelineStyle::default());
}

/// Types into the number box labelled `label`.
fn set_number(h: &mut Harness<'static, ArgosApp>, label: &str, text: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::SpinButton, label).click();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    h.key_press(egui::Key::Tab);
    settle(h);
}

/// Chooses `choice` in the Inner Split list.
fn pick_split(h: &mut Harness<'static, ArgosApp>, choice: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Inner Split by (2 Levels Only)").click();
    settle(h);
    // The list lies over the dialog: its row is drawn after anything else of that name.
    h.query_all_by_label(choice).last().expect("the choice is in the list").click();
    settle(h);
}

/// Opens Plot Details of plot `plot` of graph `id` and its Distribution tab.
fn open_distribution(h: &mut Harness<'static, ArgosApp>, id: WindowId, plot: usize) {
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::GraphProperties { graph: id, layer: 0, tab: PropsTab::Plots, plot: Some(plot) }, &ctx);
    settle(h);
    click(h, "Distribution");
}

#[test]
fn plot_details_has_the_violin_distribution_settings_with_undo() {
    use argos_core::graph_style::RidgeBandwidth;
    use argos_core::violin_style::ViolinScale;
    let mut h = start(vec![split_sample("settings")]);
    let (a, b, side) = (column_id(&h, "A"), column_id(&h, "B"), column_id(&h, "C"));
    let id = h
        .state_mut()
        .doc
        .apply("Violins", |p| p.plot_columns(argos_core::template::Template::Violin, &[a, b]).unwrap());
    let layer = |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].clone();
    open_distribution(&mut h, id, 0);
    h.get_by_value("Scott").click();
    settle(&mut h);
    click(&mut h, "Silverman");
    h.get_by_value("Width").click();
    settle(&mut h);
    click(&mut h, "Area");
    set_number(&mut h, "Extend (%bandwidth)", "350");
    set_number(&mut h, "Scale to Maximum(%)", "150");
    assert!(is_disabled(&h, "Scale within Plot/Panel"), "nothing to scale without a split");
    pick_split(&mut h, "side");
    click(&mut h, "Scale within Plot/Panel");
    // The colour button beside "Second Level Color", then the first number of its picker (red).
    let row = h.get_by_label("Second Level Color").rect().center().y;
    h.query_all_by_role(egui::accesskit::Role::ColorWell)
        .min_by(|a, b| (a.rect().center().y - row).abs().total_cmp(&(b.rect().center().y - row).abs()))
        .expect("the colour buttons")
        .click();
    settle(&mut h);
    let red = h
        .query_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|n| n.accesskit_node().value().is_some_and(|v| v.starts_with("R ")));
    red.expect("the red channel").click();
    settle(&mut h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("77".to_string()));
    h.key_press(egui::Key::Tab);
    settle(&mut h);
    click(&mut h, "OK");
    let v = layer(&h).plots[0].decor.violin.clone();
    assert_eq!(v.bandwidth, RidgeBandwidth::Silverman);
    assert_eq!((v.scale, v.extend_pct, v.scale_max_pct), (ViolinScale::Area, 350.0, 150.0));
    assert_eq!((v.split_by, v.scale_within_plot), (Some(side), true));
    let blue = argos_core::Color::BLUE;
    assert_eq!(v.split_colors, [argos_core::Color::RED, argos_core::Color { r: 77, ..blue }]);
    assert!(layer(&h).plots.iter().all(|p| p.decor.violin == v), "shared by the violins of the layer");
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(layer(&h).plots.iter().all(|p| p.decor.violin.is_default()), "one step undoes all of it");
}

/// A second sheet: numbers in D and E and the two levels "low" and "high" in F.
fn second_sample(tag: &str) -> std::path::PathBuf {
    let mut text = String::from("a,b,c,gamma,delta,group\n");
    for i in 0..30 {
        text.push_str(&format!("1,1,1,{},{},{}\n", i % 7, i % 5, if i % 3 == 0 { "low" } else { "high" }));
    }
    csv_file(tag, "second", &text)
}

/// The column `short` of the `n`th workbook.
fn column_of(h: &Harness<'static, ArgosApp>, n: usize, short: &str) -> ColumnId {
    project(h).workbooks().nth(n).unwrap().sheets[0].column_by_name(short).unwrap().id
}

/// Violins of alpha and beta of the first sheet split by its column, and of gamma of the second split by its own.
fn violins_of_two_sheets(tag: &str) -> (Harness<'static, ArgosApp>, WindowId, ColumnId, ColumnId) {
    let mut h = start(vec![split_sample(tag), second_sample(&format!("{tag}-second"))]);
    let [a, b, side] = ["A", "B", "C"].map(|c| column_of(&h, 0, c));
    let [gamma, group] = ["D", "F"].map(|c| column_of(&h, 1, c));
    let id = h.state_mut().doc.apply("Split Violin", |p| {
        let id = p.plot_columns(argos_core::template::Template::SplitViolin, &[a, b, side]).unwrap();
        p.add_plot(id, 0, gamma).unwrap();
        p.graph_mut(id).unwrap().layers[0].plots[2].decor.violin.split_by = Some(group);
        id
    });
    settle(&mut h);
    (h, id, side, group)
}

#[test]
fn the_split_column_of_one_sheet_does_not_change_the_violins_of_another_sheet() {
    let (mut h, id, side, group) = violins_of_two_sheets("two-sheets");
    let splits = |h: &Harness<'static, ArgosApp>| -> Vec<Option<ColumnId>> {
        project(h).graph(id).unwrap().layers[0].plots.iter().map(|p| p.decor.violin.split_by).collect()
    };
    assert_eq!(splits(&h), [Some(side), Some(side), Some(group)]);
    open_distribution(&mut h, id, 0);
    pick_split(&mut h, "None");
    assert_eq!(splits(&h), [None, None, Some(group)], "the violin of the other sheet keeps its split");
    pick_split(&mut h, "side");
    assert_eq!(splits(&h), [Some(side), Some(side), Some(group)]);
    // The other settings are the layer's: they go to the violins of every sheet and leave the splits alone.
    set_number(&mut h, "Extend (%bandwidth)", "120");
    click(&mut h, "OK");
    assert_eq!(splits(&h), [Some(side), Some(side), Some(group)]);
    assert!(project(&h).graph(id).unwrap().layers[0].plots.iter().all(|p| p.decor.violin.extend_pct == 120.0));
    // From the violin of the second sheet, only that one changes.
    open_distribution(&mut h, id, 2);
    pick_split(&mut h, "None");
    click(&mut h, "OK");
    assert_eq!(splits(&h), [Some(side), Some(side), None]);
}

#[test]
fn a_style_for_all_plots_and_an_added_column_keep_the_split_column_in_its_sheet() {
    let (mut h, id, side, group) = violins_of_two_sheets("style-all");
    let splits = |h: &Harness<'static, ArgosApp>| -> Vec<Option<ColumnId>> {
        project(h).graph(id).unwrap().layers[0].plots.iter().map(|p| p.decor.violin.split_by).collect()
    };
    h.state_mut().doc.apply("Unsplit beta", |p| {
        p.graph_mut(id).unwrap().layers[0].plots[1].decor.violin.split_by = None;
    });
    open_distribution(&mut h, id, 0);
    click(&mut h, "Group");
    click(&mut h, "Use this style for all plots");
    click(&mut h, "OK");
    assert_eq!(splits(&h), [Some(side), Some(side), Some(group)], "a violin of the other sheet keeps its own split");

    // Graph > Layer Contents: a column of the second sheet added beside the split violins.
    h.state_mut().active = Some(id);
    settle(&mut h);
    pause(&mut h);
    h.key_press(egui::Key::F12);
    settle(&mut h);
    click(&mut h, "E(Y)");
    click(&mut h, "=>");
    click(&mut h, "Close");
    let after = splits(&h);
    assert_eq!(after, [Some(side), Some(side), Some(group), Some(group)], "the new plot takes that of its own sheet");
}

/// The name a column head shows, as in the grey row of the sheet ("A(Y1)", "C(L)"...).
fn head_of(h: &Harness<'static, ArgosApp>, short: &str) -> String {
    let s = sheet(h);
    let position = s.columns.iter().position(|c| c.short_name == short).expect("the column");
    argos_core::sheet_print::head_name(s, position)
}

/// A sheet of alpha and beta (data) and side (text, two levels), in a folder of its own for each `tag`.
fn split_sample(tag: &str) -> std::path::PathBuf {
    let mut text = String::from("alpha,beta,side\n");
    for i in 0..30 {
        let side = if i % 2 == 0 { "left" } else { "right" };
        text.push_str(&format!("{},{},{side}\n", 5.0 + (i % 7) as f64 * 0.5, 2.0 + (i * i % 11) as f64 * 0.4));
    }
    csv_file(&format!("split-violin-{tag}"), "sample", &text)
}

#[test]
fn deleting_the_split_column_leaves_the_violins_unsplit() {
    let mut h = start(vec![split_sample("delete")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (a, b, side) = (column_id(&h, "A"), column_id(&h, "B"), column_id(&h, "C"));
    h.state_mut().doc.apply("Split Violin", |p| {
        p.plot_columns(argos_core::template::Template::SplitViolin, &[a, b, side]).unwrap();
    });
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.last().unwrap().layers[0].plots[0].decor.violin.split_by, Some(side));
    h.state_mut().doc.apply("Delete columns", |p| crate::app::delete_columns(p, &[side]));
    let graphs: Vec<_> = project(&h).graphs().collect();
    let layer = &graphs.last().unwrap().layers[0];
    assert_eq!(layer.plots.len(), 2, "the violins stay");
    assert!(layer.plots.iter().all(|p| p.decor.violin.split_by.is_none()), "no split column is left behind");
}

#[test]
fn split_violin_from_the_menu_takes_the_data_columns_and_the_two_level_column_last() {
    let mut h = start(vec![split_sample("menu")]);
    show_window(&mut h, "Book1 - sample.csv");
    let before = project(&h).graphs().count();

    // Only the data columns: the project refuses, and no graph is made.
    let (a, b, c) = (head_of(&h, "A"), head_of(&h, "B"), head_of(&h, "C"));
    click_text(&mut h, &a);
    click_text_with(&mut h, &b, egui::Modifiers::COMMAND);
    settle(&mut h);
    menu_path(&mut h, &["Plot"]);
    not_toolbar(&h, "Statistics")
        .into_iter()
        .min_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
        .expect("the Statistics submenu")
        .click();
    settle(&mut h);
    menu_path(&mut h, &["Split Violin"]);
    assert_eq!(project(&h).graphs().count(), before, "no split column, no graph");
    click(&mut h, "OK");

    // The two data columns and the text column of two levels last: one violin per data column.
    click_text_with(&mut h, &c, egui::Modifiers::COMMAND);
    settle(&mut h);
    let side = column_id(&h, "C");
    menu_path(&mut h, &["Plot"]);
    not_toolbar(&h, "Statistics")
        .into_iter()
        .min_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
        .expect("the Statistics submenu")
        .click();
    settle(&mut h);
    menu_path(&mut h, &["Split Violin"]);
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), before + 1, "a split violin graph");
    let layer = &graphs[before].layers[0];
    assert_eq!(layer.plots.len(), 2, "one violin for each data column");
    assert!(layer.plots.iter().all(|p| p.decor.violin.split_by == Some(side)), "split by the text column");
}
