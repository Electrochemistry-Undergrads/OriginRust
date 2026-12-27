//! The one-way repeated measures ANOVA window: Dunnett's test and its Control Level.

use super::anova_extras::{means_graphs, tab, ticked};
use super::*;

#[test]
fn dunnett_shows_a_control_level_that_starts_at_the_first_level_of_the_sheet() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-rm-dunnett-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rm.csv");
    std::fs::write(&path, "dose,score,who\nlow,1,1\nlow,2,2\nhigh,3,1\nhigh,5,2\nmid,4,1\nmid,4.5,2\n").unwrap();
    let mut h = start(vec![path]);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().apply(Action::Analyze { book, columns: Vec::new(), kind: AnalysisKind::RmAnova1 }, &ctx);
    settle(&mut h);
    click(&mut h, "Means Comparison");
    assert!(h.query_by_label("Control Level").is_none(), "only Dunnett has a control");
    click(&mut h, "Dunnett");
    h.get_by_label("Control Level");
    // The levels in the order of the sheet, not sorted: the list shows the first one.
    let shown: Vec<_> =
        h.query_all_by_role(egui::accesskit::Role::ComboBox).filter_map(|n| n.accesskit_node().value()).collect();
    assert!(shown.iter().any(|v| v == "low"), "{shown:?}");
}

#[test]
fn the_control_levels_are_those_of_the_chosen_rows() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-rm-dunnett-rows-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rm.csv");
    std::fs::write(
        &path,
        "dose,score,who\nctrl,1,1\nctrl,2,2\nctrl,3,3\ndrugA,2,1\ndrugA,4,2\ndrugA,3,3\n\
         placebo,4,1\nplacebo,5,2\nplacebo,7,3\ndrugB,6,1\ndrugB,9,2\ndrugB,8,3\n",
    )
    .unwrap();
    let mut h = start(vec![path]);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().apply(Action::Analyze { book, columns: Vec::new(), kind: AnalysisKind::RmAnova1 }, &ctx);
    settle(&mut h);
    let shown = |h: &Harness<'static, ArgosApp>| -> Vec<String> {
        h.query_all_by_role(egui::accesskit::Role::ComboBox).filter_map(|n| n.accesskit_node().value()).collect()
    };
    click(&mut h, "From row");
    type_into_number(&mut h, 0, "7");
    click(&mut h, "Means Comparison");
    click(&mut h, "Dunnett");
    assert!(shown(&h).iter().any(|v| v == "placebo"), "{:?}", shown(&h));
    h.query_all_by_role(egui::accesskit::Role::ComboBox)
        .find(|n| n.accesskit_node().value().is_some_and(|v| v == "placebo"))
        .expect("the Control Level list")
        .click();
    settle(&mut h);
    assert!(
        h.query_by_role_and_label(egui::accesskit::Role::Button, "ctrl").is_none(),
        "a level outside the rows is not offered"
    );
    h.get_by_role_and_label(egui::accesskit::Role::Button, "drugB").click();
    settle(&mut h);
    assert!(shown(&h).iter().any(|v| v == "drugB"), "{:?}", shown(&h));
    click(&mut h, "OK");
    // The report compares the other level of rows 7 to 12 with the one picked.
    let labels: Vec<String> = project(&h)
        .workbooks()
        .flat_map(|b| &b.sheets)
        .flat_map(|s| &s.columns)
        .filter(|c| c.long_name == "Dunnett comparison")
        .flat_map(|c| (0..c.data.len()).map(|r| c.cell_text(r)).collect::<Vec<_>>())
        .collect();
    assert_eq!(labels, ["placebo drugB"]);
}

#[test]
fn an_unticked_repeat_box_gives_the_mixed_design_with_its_comparisons() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-rm-mixed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rm.csv");
    let mut text = String::from("time,group,score,who\n");
    for (s, row) in
        [[1.0, 2.0, 4.0], [2.0, 2.5, 5.5], [1.5, 3.5, 4.0], [3.0, 3.0, 6.0], [2.5, 4.5, 5.0]].iter().enumerate()
    {
        for (t, v) in row.iter().enumerate() {
            let group = if s < 2 { "control" } else { "treated" };
            text.push_str(&format!("t{t},{group},{v},s{s}\n"));
        }
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().apply(Action::Analyze { book, columns: Vec::new(), kind: AnalysisKind::RmAnova2 }, &ctx);
    settle(&mut h);
    click(&mut h, "Factor B: Repeat");
    // The other box cannot be unticked as well.
    click(&mut h, "Factor A: Repeat");
    click(&mut h, "Interactions");
    click(&mut h, "Means Comparison");
    assert!(h.query_by_label("Dunnett").is_none(), "Dunnett is a one-way method here");
    h.get_by_label("Interaction Comparison Type");
    click(&mut h, "Bonferroni");
    click(&mut h, "OK");
    let columns: Vec<String> =
        project(&h).workbooks().flat_map(|b| &b.sheets).flat_map(|s| &s.columns).map(|c| c.long_name.clone()).collect();
    for name in [
        "Multivariate Tests",
        "Bonferroni comparison: time",
        "Bonferroni comparison: group",
        "Bonferroni comparison: group within time",
        "Bonferroni comparison: time within group",
    ] {
        assert!(columns.iter().any(|c| c == name), "{name} in {columns:?}");
    }
    // The between-subjects table has the group and its error.
    let between: Vec<String> = project(&h)
        .workbooks()
        .flat_map(|b| &b.sheets)
        .flat_map(|s| &s.columns)
        .filter(|c| c.long_name == "Between Subjects")
        .flat_map(|c| (0..c.data.len()).map(|r| c.cell_text(r)).filter(|t| !t.is_empty()).collect::<Vec<_>>())
        .collect();
    assert_eq!(between, ["Intercept", "group", "Error"]);
}

/// Eight subjects and four levels, as the report of the CLI test (the numbers of the core tests).
const RM_ROWS: [[f64; 4]; 8] = [
    [22.5244, 23.5244, 24.5244, 25.5244],
    [18.138, 19.677, 22.5219, 24.6265],
    [17.0564, 21.0059, 19.8137, 22.3672],
    [23.5919, 22.9043, 26.4075, 24.4996],
    [19.4001, 19.1614, 18.8032, 21.3784],
    [20.3396, 22.2064, 23.9391, 25.4933],
    [21.2722, 21.8676, 23.4055, 25.5475],
    [15.6833, 19.3813, 19.8708, 19.163],
];

/// Clicks the checkbox of this label (by its role, so that no other widget of the same name is hit).
fn tick_box(h: &mut Harness<'static, ArgosApp>, label: &str) {
    // The tab scrolls, and its last box can lie below the visible part.
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, label).scroll_to_me();
    settle(h);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, label).click();
    settle(h);
}

/// The one-way repeated measures data: a level column L0..L3, the data and the subject.
fn rm_text() -> String {
    let mut text = "level,Y,subject\n".to_string();
    for (s, row) in RM_ROWS.iter().enumerate() {
        for (l, v) in row.iter().enumerate() {
            text += &format!("L{l},{v},S{s}\n");
        }
    }
    text
}

/// Plots tab of the one-way repeated measures window: only the SE box, and one graph for it.
#[test]
fn the_one_way_repeated_measures_plots_tab_has_only_se_and_makes_one_graph() {
    let mut h = start(vec![csv_file("rm-means", "rm", &rm_text())]);
    show_window(&mut h, "Book1 - rm.csv");
    menu_path(&mut h, &["Statistics", "ANOVA", "One-Way Repeated Measures ANOVA..."]);
    tab(&mut h, "Plots");
    assert!(!has_label(&h, "Means Plot (SD as Error)"), "the SD is not offered");
    click(&mut h, "Means Plot (SE as Error)");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let graphs = means_graphs(project(&h));
    assert_eq!(graphs.len(), 1, "{graphs:?}");
    assert!(graphs[0].contains("(SE as Error)"));
}

/// The letters box of the one-way repeated measures window: grey with no method and with Dunnett alone; active with
/// Dunnett and Tukey.
#[test]
fn the_repeated_measures_letters_box_is_grey_without_all_pairs() {
    let mut h = start(vec![csv_file("rm-letters", "rm", &rm_text())]);
    show_window(&mut h, "Book1 - rm.csv");
    menu_path(&mut h, &["Statistics", "ANOVA", "One-Way Repeated Measures ANOVA..."]);
    tab(&mut h, "Means Comparison");
    let letters_grey = |h: &Harness<'static, ArgosApp>| {
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Grouping Letters Table")
            .accesskit_node()
            .is_disabled()
    };
    assert!(!letters_grey(&h), "Tukey alone: active");
    tick_box(&mut h, "Grouping Letters Table");
    assert!(ticked(&h, "Grouping Letters Table"), "the box is on");
    click(&mut h, "Tukey");
    assert!(letters_grey(&h), "no method: grey");
    click(&mut h, "Dunnett");
    assert!(letters_grey(&h), "Dunnett alone: grey");
    click(&mut h, "Tukey");
    assert!(!letters_grey(&h), "Dunnett and Tukey: active");
    assert!(ticked(&h, "Dunnett") && ticked(&h, "Tukey"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let names: Vec<String> = project(&h)
        .workbooks()
        .next()
        .unwrap()
        .sheets
        .iter()
        .flat_map(|s| s.columns.iter().map(|c| c.long_name.clone()))
        .collect();
    assert!(names.iter().any(|n| n == "Grouping Letters (Tukey)"), "the Tukey table: {names:?}");
}

/// The two-way repeated measures window has no Plots tab; its letters for A and B come with a note for the cells when
/// Interactions is on, and with one Repeat box unticked (the mixed design) only the mixed design note.
#[test]
fn the_two_way_repeated_measures_window_has_no_plots_and_notes_its_letters() {
    // The same eight subjects as the one-way data: level L0..L3 is a0 b0, a0 b1, a1 b0, a1 b1.
    let text = {
        let mut t = "a,b,y,subject\n".to_string();
        for (s, row) in RM_ROWS.iter().enumerate() {
            for (l, v) in row.iter().enumerate() {
                t += &format!("a{},b{},{v},S{s}\n", l / 2, l % 2);
            }
        }
        t
    };
    let mut h = start(vec![csv_file("rm2-letters", "rm2", &text)]);
    show_window(&mut h, "Book1 - rm2.csv");
    menu_path(&mut h, &["Statistics", "ANOVA", "Two-Way Repeated Measures ANOVA..."]);
    assert!(!has_label(&h, "Plots"), "no Plots tab in the two-way design");
    tab(&mut h, "Means Comparison");
    click(&mut h, "Tukey");
    tick_box(&mut h, "Grouping Letters Table");
    assert!(ticked(&h, "Grouping Letters Table"), "the letters box is on");
    h.query_all_by_label("Input").last().expect("the Input tab").click();
    settle(&mut h);
    click(&mut h, "Interactions");
    click(&mut h, "OK");
    assert!(
        h.state().analysis.is_none(),
        "{:?}",
        h.state().analysis.as_ref().and_then(|d| d.problem().map(str::to_string))
    );
    let notes: Vec<String> = h.state().logs.results.iter().flat_map(|r| r.lines.clone()).collect();
    assert!(notes.iter().any(|n| n == "Grouping letters are not made for the cells."), "{notes:?}");
    let sheet = project(&h).workbooks().next().unwrap().sheets.last().unwrap();
    let tables = sheet.columns.iter().filter(|c| c.long_name.starts_with("Grouping Letters (Tukey)")).count();
    assert!(tables >= 2, "the tables for A and B: {tables}");

    // The mixed design: one Repeat box unticked, and its note only.
    // B between subjects: each subject has the levels of one level of B only.
    let mixed_text = {
        let mut t = "a,b,y,subject\n".to_string();
        for (s, row) in RM_ROWS.iter().enumerate() {
            for (l, v) in row.iter().enumerate() {
                t += &format!("a{},b{},{v},S{s}-{}\n", l / 2, l % 2, l % 2);
            }
        }
        t
    };
    let mut mixed = start(vec![csv_file("rm2-mixed", "rm2", &mixed_text)]);
    show_window(&mut mixed, "Book1 - rm2.csv");
    menu_path(&mut mixed, &["Statistics", "ANOVA", "Two-Way Repeated Measures ANOVA..."]);
    tab(&mut mixed, "Means Comparison");
    click(&mut mixed, "Tukey");
    tick_box(&mut mixed, "Grouping Letters Table");
    mixed.query_all_by_label("Input").last().expect("the Input tab").click();
    settle(&mut mixed);
    click(&mut mixed, "Factor B: Repeat");
    click(&mut mixed, "OK");
    assert!(
        mixed.state().analysis.is_none(),
        "{:?}",
        mixed.state().analysis.as_ref().and_then(|d| d.problem().map(str::to_string))
    );
    let notes: Vec<String> = mixed.state().logs.results.iter().flat_map(|r| r.lines.clone()).collect();
    assert!(notes.iter().any(|n| n == "Grouping letters are not made for the mixed design."), "{notes:?}");
}
