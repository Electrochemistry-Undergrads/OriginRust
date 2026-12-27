//! T794: Statistics > Descriptive Statistics > Graphical Summary, with each Graph Arrangement chosen in the window.
//! The window's drop-down entries were greyed before T794; here each one is chosen and OK makes its graphs.

use super::*;

/// Twelve rows: one variable and three groups of unequal size.
fn grid_text() -> String {
    let mut text = String::from("n,value,grp\n");
    let rows = [("a", 7), ("b", 2), ("c", 3)];
    for (g, n) in rows {
        for i in 0..n {
            let v = 10.0 + (f64::from(i) * 1.7).sin() * 2.0 + f64::from(i) * 0.4 + g.len() as f64;
            text.push_str(&format!("{},{v:.3},{g}\n", text.lines().count()));
        }
    }
    text
}

/// Opens the window, ticks the group column "grp" and chooses `arrangement`, then OK. Returns the harness and the
/// number of graphs before the run.
fn run_with(tag: &str, arrangement: &str) -> (Harness<'static, ArgosApp>, usize) {
    // Each test has its own folder: csv_file clears the folder, and the tests run in parallel.
    let data = csv_file(&format!("gsum_arr_{tag}"), tag, &grid_text());
    let mut h = start(vec![data]);
    show_window(&mut h, &format!("Book1 - {tag}.csv"));
    let before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Graphical Summary..."]);
    assert!(h.state().analysis.is_some(), "the Graphical Summary window is open");
    // Groups: the drop-down of check boxes over the other columns; tick grp.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("(none)")).click();
    settle(&mut h);
    // The check box is named by the column's short and long names: "C  grp" (the third column).
    click(&mut h, "C  grp");
    // Graph Arrangement: every entry is enabled and the chosen one is taken.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Separate Graphs")).click();
    settle(&mut h);
    for label in ["Separate Graphs", "Per Variable", "Per Group", "All in One"] {
        assert!(!h.get_by_label(label).accesskit_node().is_disabled(), "{label} is enabled");
    }
    click(&mut h, arrangement);
    assert!(
        h.get(By::new().role(egui::accesskit::Role::ComboBox).value(arrangement)).accesskit_node().value().is_some()
    );
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    (h, before)
}

/// The layer count of each new graph, in order.
fn new_graph_layers(h: &Harness<'static, ArgosApp>, before: usize) -> Vec<usize> {
    project(h).graphs().skip(before).map(|g| g.layers.len()).collect()
}

#[test]
fn per_variable_is_chosen_in_the_window_and_makes_one_graph() {
    let (mut h, before) = run_with("pv", "Per Variable");
    // One variable with three groups: three panel rows of three layers, and the table's layer.
    assert_eq!(new_graph_layers(&h, before), [10], "one graph of three rows");
    assert_eq!(h.state().doc.undo_label(), Some("Graphical summary"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), before, "one undo removes the graph and the sheets");
}

#[test]
fn per_group_is_chosen_in_the_window_and_makes_a_graph_per_group() {
    let (mut h, before) = run_with("pg", "Per Group");
    assert_eq!(new_graph_layers(&h, before), [4, 4, 4], "three graphs, one panel row each");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), before);
}

#[test]
fn all_in_one_is_chosen_in_the_window_and_makes_one_graph() {
    let (h, before) = run_with("aio", "All in One");
    assert_eq!(new_graph_layers(&h, before), [10], "one graph with a row per group");
    let (sheet, _) = result_column(&h, "Value");
    assert!(sheet.starts_with("GraphSummary"), "{sheet}");
}
