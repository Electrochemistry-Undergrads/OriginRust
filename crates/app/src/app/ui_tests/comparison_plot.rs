use super::*;
use argos_core::analysis::{AnovaSpec, OutputTarget, Request, RowRange, Tool};

/// Runs a one-way ANOVA of the sample's `up` and `down` columns (a Tukey comparison, one pair) and shows its
/// report sheet. Returns the workbook.
fn anova_report(h: &mut Harness<'static, ArgosApp>) -> argos_core::WindowId {
    let book = project(h).workbooks().next().unwrap().id;
    let cols: Vec<_> =
        ["B", "C"].iter().map(|n| project(h).workbook(book).unwrap().sheet().column_by_name(n).unwrap().id).collect();
    let sheet = h
        .state_mut()
        .doc
        .apply("ANOVA", |p| {
            p.analyze_to(
                &Request { columns: cols, rows: RowRange::All, tool: Tool::Anova(AnovaSpec::default()) },
                &OutputTarget::NewSheet,
            )
        })
        .unwrap()
        .new_sheet
        .unwrap();
    h.state_mut().doc.adjust_view(|p| p.workbook_mut(book).unwrap().active_sheet = sheet);
    show_window(h, "Title Book1 - sample.csv");
    settle(h);
    book
}

#[test]
fn the_report_sheet_offers_the_plot_and_ok_makes_one_graph_in_one_undo_step() {
    let mut h = start(vec![data_file("comparison-plot")]);
    let book = anova_report(&mut h);
    let graphs = project(&h).graphs().count();
    h.get_by_label("Multiple Comparisons Plot...").click();
    settle(&mut h);
    // The dialog: untick Significant only so that the (not significant) pair is bracketed.
    h.get_by_label("Significant only").click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let g = project(&h).graphs().last().unwrap();
    let l = &g.layers[0];
    assert_eq!(l.brackets.len(), 1);
    // The p-value is the report's "Prob" of the pair.
    let ws = project(&h).workbook(book).unwrap().sheets.iter().find(|s| s.comparison_source.is_some()).unwrap();
    let report_p = ws.columns.iter().find(|c| c.long_name == "Prob").unwrap().numeric().unwrap()[0];
    assert_eq!(l.brackets[0].p, report_p);
    assert!(l.comparison.as_ref().unwrap().pairs.len() == 1 && !l.comparison.as_ref().unwrap().significant_only);
    assert_eq!(h.state().doc.undo_label(), Some("Multiple comparisons plot"));
    menu(&mut h, "Edit", "Undo Multiple comparisons plot");
    assert_eq!(project(&h).graphs().count(), graphs);
}

#[test]
fn the_statistics_menu_entry_needs_a_report_sheet() {
    let mut h = start(vec![data_file("comparison-menu")]);
    // On the plain data sheet there is nothing to plot: a message, no dialog.
    show_window(&mut h, "Title Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Multiple Comparisons Plot..."]);
    assert!(h.state().status.contains("report sheet"), "{}", h.state().status);
    assert!(h.query_by_label("Plot Type").is_none());
    anova_report(&mut h);
    menu_path(&mut h, &["Statistics", "Multiple Comparisons Plot..."]);
    assert!(h.query_by_label("Plot Type").is_some());
}

/// A one-sample t-test report offers its Significance Plot (T519): the button and the dialog are named for it, OK makes
/// one graph with one mark per column and a dashed line at the hypothesized mean, in one undo step.
#[test]
fn a_one_sample_report_offers_the_significance_plot() {
    use argos_core::analysis::{TTestKind, TTestSpec};
    let mut h = start(vec![data_file("significance-plot")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let cols: Vec<_> =
        ["B", "C"].iter().map(|n| project(&h).workbook(book).unwrap().sheet().column_by_name(n).unwrap().id).collect();
    let spec = TTestSpec { kind: TTestKind::OneSample { mean: 0.0 }, ..Default::default() };
    let sheet = h
        .state_mut()
        .doc
        .apply("t-test", |p| {
            p.analyze_to(
                &Request { columns: cols, rows: RowRange::All, tool: Tool::TTest(spec) },
                &OutputTarget::NewSheet,
            )
        })
        .unwrap()
        .new_sheet
        .unwrap();
    h.state_mut().doc.adjust_view(|p| p.workbook_mut(book).unwrap().active_sheet = sheet);
    show_window(&mut h, "Title Book1 - sample.csv");
    settle(&mut h);
    let graphs = project(&h).graphs().count();
    h.get_by_label("Significance Plot...").click();
    settle(&mut h);
    h.get_by_label("Significant only").click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.long_name, "Significance Plot");
    let l = &g.layers[0];
    assert_eq!(l.brackets.iter().map(|b| (b.group_a, b.group_b)).collect::<Vec<_>>(), [(0, 0), (1, 1)]);
    assert_eq!(l.plots.last().unwrap().line.dash, argos_core::graph::Dash::Dash);
    assert_eq!(h.state().doc.undo_label(), Some("Significance plot"));
}

/// A two-way ANOVA report offers its plot with a Factor choice (T520): the groups are the chosen factor's levels.
#[test]
fn a_two_way_report_plots_the_chosen_factor() {
    use argos_core::analysis::TwoWayAnovaSpec;
    let mut h = start(vec![data_file("comparison-two-way")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let mut ids = Vec::new();
    h.state_mut()
        .doc
        .apply("data", |p| {
            let fa: Vec<String> = (0..12).map(|i| ["lo", "hi"][i / 6].to_string()).collect();
            let fb: Vec<String> = (0..12).map(|i| ["x", "y", "z"][(i / 2) % 3].to_string()).collect();
            let y: Vec<f64> =
                (0..12).map(|i| 3.0 + 2.0 * (i / 6) as f64 + ((i / 2) % 3) as f64 + 0.1 * (i % 2) as f64).collect();
            use argos_core::{ColumnData, Designation};
            for (data, name) in
                [(ColumnData::text(fa), "Dose"), (ColumnData::text(fb), "Strain"), (ColumnData::numeric(y), "Y")]
            {
                let id = p.add_column(book, 0, Designation::Y, data)?;
                p.column_mut(id).unwrap().long_name = name.to_string();
                ids.push(id);
            }
            Ok::<(), argos_core::project::ProjectError>(())
        })
        .unwrap();
    let spec = TwoWayAnovaSpec { interaction: false, ..Default::default() };
    let sheet = h
        .state_mut()
        .doc
        .apply("ANOVA", |p| {
            p.analyze_to(
                &Request { columns: ids, rows: RowRange::All, tool: Tool::TwoWayAnova(spec) },
                &OutputTarget::NewSheet,
            )
        })
        .unwrap()
        .new_sheet
        .unwrap();
    h.state_mut().doc.adjust_view(|p| p.workbook_mut(book).unwrap().active_sheet = sheet);
    show_window(&mut h, "Title Book1 - sample.csv");
    settle(&mut h);
    h.get_by_label("Multiple Comparisons Plot...").click();
    settle(&mut h);
    assert!(has_label(&h, "Factor"));
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Dose")).click();
    settle(&mut h);
    // The list's item is drawn last (the sheet also shows the name).
    h.query_all_by_label("Strain").last().unwrap().click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    let g = project(&h).graphs().last().unwrap();
    let l = &g.layers[0];
    assert_eq!(l.comparison.as_ref().unwrap().factor, 1);
    // Factor B has three levels: three pairs, at most three brackets.
    assert_eq!(l.comparison.as_ref().unwrap().pairs.len(), 3);
}
