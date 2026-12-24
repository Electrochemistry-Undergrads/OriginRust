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
