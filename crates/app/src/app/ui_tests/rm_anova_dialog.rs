//! The one-way repeated measures ANOVA window: Dunnett's test and its Control Level.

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
