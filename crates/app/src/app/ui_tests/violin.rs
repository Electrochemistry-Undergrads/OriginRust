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

#[test]
fn plot_details_has_the_violin_distribution_settings_with_undo() {
    use argos_core::graph_style::RidgeBandwidth;
    use argos_core::violin_style::ViolinScale;
    let mut h = start(vec![data_file("violin-distribution")]);
    let (_, id) = window_ids(&h);
    h.state_mut().doc.apply("Plot type", |p| {
        for plot in &mut p.graph_mut(id).unwrap().layers[0].plots {
            plot.kind = PlotKind::Violin;
        }
    });
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Distribution");
    assert!(has_label(&h, "Extend (%bandwidth)"));
    assert!(has_label(&h, "Scale to Maximum(%)"));
    h.get_by_value("Scott").click();
    settle(&mut h);
    click(&mut h, "Silverman");
    h.get_by_value("Width").click();
    settle(&mut h);
    click(&mut h, "Area");
    // The extension is the first number box of the tab, the amplitude the second.
    let boxes: Vec<_> = h.get_all_by_role(egui::accesskit::Role::SpinButton).collect();
    assert!(boxes.len() >= 2, "the extension and the amplitude are number boxes");
    click(&mut h, "OK");
    let v = graph(&h).layers[0].plots[0].decor.violin.clone();
    assert_eq!(v.bandwidth, RidgeBandwidth::Silverman);
    assert_eq!(v.scale, ViolinScale::Area);
    assert!(graph(&h).layers[0].plots.iter().all(|p| p.decor.violin == v), "shared by the violins of the layer");
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(graph(&h).layers[0].plots[0].decor.violin.is_default());
}

/// The name a column head shows, as in the grey row of the sheet ("A(Y1)", "C(L)"...).
fn head_of(h: &Harness<'static, ArgosApp>, short: &str) -> String {
    let s = sheet(h);
    let position = s.columns.iter().position(|c| c.short_name == short).expect("the column");
    argos_core::sheet_print::head_name(s, position)
}

/// A sheet of alpha and beta (data) and side (text, two levels), written to a temporary folder.
fn split_sample() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-split-violin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    let mut text = String::from("alpha,beta,side\n");
    for i in 0..30 {
        let side = if i % 2 == 0 { "left" } else { "right" };
        text.push_str(&format!("{},{},{side}\n", 5.0 + (i % 7) as f64 * 0.5, 2.0 + (i * i % 11) as f64 * 0.4));
    }
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn deleting_the_split_column_leaves_the_violins_unsplit() {
    let mut h = start(vec![split_sample()]);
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
    let mut h = start(vec![split_sample()]);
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
