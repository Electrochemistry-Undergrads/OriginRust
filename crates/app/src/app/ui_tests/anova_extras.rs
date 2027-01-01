//! The windows Statistics > ANOVA > One-Way ANOVA... and Two-Way ANOVA... (T773): indexed input, Welch's test, the tabs
//! Tests for Equal Variance and Power Analysis, and Effect Size. The numbers are those of
//! `crates/calc/tests/it/anova_variance_reference.rs`.

use super::*;

const NAMES: [&str; 4] = ["oak", "ash", "elm", "fir"];
const GROUPS: [&[f64]; 4] = [
    &[4.1, 5.3, 3.8, 4.9, 6.2],
    &[7.4, 9.9, 4.2, 12.1, 8.8, 6.0, 10.7],
    &[5.0, 5.4, 5.1],
    &[2.2, 8.9, 14.3, 6.6, 0.7, 11.8, 3.9, 9.5],
];

/// A sheet of a text factor and the data, the groups row by row in turn.
fn trees(tag: &str) -> PathBuf {
    let mut text = "tree,height\n".to_string();
    for row in 0..8 {
        for (g, name) in GROUPS.iter().zip(NAMES) {
            if let Some(v) = g.get(row) {
                text += &format!("{name},{v}\n");
            }
        }
    }
    csv_file(tag, "trees", &text)
}

fn open(h: &mut Harness<'static, ArgosApp>, item: &str) {
    menu_path(h, &["Statistics", "ANOVA", item]);
    assert!(h.state().analysis.is_some(), "the window is open");
}

/// The tab, not the tree node of the same name above it.
fn input_tab(h: &mut Harness<'static, ArgosApp>) {
    h.query_all_by_label("Input").last().expect("the Input tab").click();
    settle(h);
}

fn pick(h: &mut Harness<'static, ArgosApp>, shown: &str, wanted: &str) {
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value(shown)).click();
    settle(h);
    h.query_all_by_label(wanted).last().expect("the choice is in the list").click();
    settle(h);
}

/// The column `name` of the block of the newest report sheet that starts with the label column `block`.
fn of(h: &Harness<'static, ArgosApp>, block: &str, name: &str) -> argos_core::Column {
    let sheet = project(h).workbooks().next().unwrap().sheets.last().unwrap();
    let at = sheet.columns.iter().position(|c| c.long_name == block).unwrap_or_else(|| panic!("no block {block}"));
    sheet.columns[at..].iter().find(|c| c.long_name == name).unwrap_or_else(|| panic!("no {name} in {block}")).clone()
}

fn close(c: &argos_core::Column, row: usize, want: f64) {
    let got = c.numeric().unwrap()[row];
    assert!((got - want).abs() <= 1e-8 * want.abs(), "{}: {got} is not {want}", c.long_name);
}

#[test]
fn a_factor_column_gives_the_groups_and_the_ticked_tables_are_added() {
    let mut h = start(vec![trees("anova-indexed")]);
    show_window(&mut h, "Book1 - trees.csv");
    open(&mut h, "One-Way ANOVA...");
    // A text column next to one column of numbers can only be indexed data.
    assert!(has_label(&h, "Factor") && has_label(&h, "Data") && !has_label(&h, "X from"));
    click(&mut h, "Effect Size");
    click(&mut h, "Tests for Equal Variance");
    assert!(!has_label(&h, "Means comparison"));
    click(&mut h, "Levene | |");
    click(&mut h, "Levene ( )^2");
    click(&mut h, "Brown-Forsythe");
    click(&mut h, "Power Analysis");
    click(&mut h, "Actual Power");
    click(&mut h, "Hypothetical Power");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK runs and closes");
    let sheet = project(&h).workbooks().next().unwrap().sheets.last().unwrap();
    assert_eq!(sheet.columns[0].text().unwrap(), NAMES);
    close(&of(&h, "Levene's Test (Absolute Deviations)", "F Value"), 0, 5.841719290924015);
    close(&of(&h, "Levene's Test (Squared Deviations)", "F Value"), 0, 3.656387465770453);
    close(&of(&h, "Brown-Forsythe Test", "Prob>F"), 0, 0.007429678402240604);
    let (ssm, sse) = (47.23848395445135_f64, 207.79455952380954);
    close(&of(&h, "Effect Size", "Cohen's f"), 0, (ssm / sse).sqrt());
    assert_eq!(of(&h, "Power Analysis", "Sample Size").numeric().unwrap(), [23.0, 50.0, 100.0, 200.0]);
    close(&of(&h, "Power Analysis", "Power"), 1, 0.6907067638619799);
    h.state_mut().doc.undo();
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
}

#[test]
fn without_equal_variances_the_window_gives_welchs_test_and_games_howell() {
    let mut h = start(vec![trees("anova-welch")]);
    show_window(&mut h, "Book1 - trees.csv");
    open(&mut h, "One-Way ANOVA...");
    click(&mut h, "Power Analysis");
    click(&mut h, "Actual Power");
    input_tab(&mut h);
    click(&mut h, "Equal Variance Assumed");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Games-Howell"));
    click(&mut h, "Power Analysis");
    assert!(is_disabled(&h, "Actual Power") && is_disabled(&h, "Hypothetical Power"), "Welch's test has no power here");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "the ticked but grey box does not stop the run");
    close(&of(&h, "Test", "F"), 0, 3.4566392031733812);
    close(&of(&h, "Test", "Denominator DF"), 0, 9.548036417549572);
    close(&of(&h, "Games-Howell comparison", "Prob"), 2, 0.07290980576626493);
    let (_, f) = result_column(&h, "F");
    assert_eq!(f.len(), 1, "no ANOVA table beside it");
    // None leaves the comparison out.
    let mut h = start(vec![trees("anova-welch-none")]);
    show_window(&mut h, "Book1 - trees.csv");
    open(&mut h, "One-Way ANOVA...");
    click(&mut h, "Equal Variance Assumed");
    pick(&mut h, "Games-Howell", "None");
    click(&mut h, "OK");
    let sheet = project(&h).workbooks().next().unwrap().sheets.last().unwrap();
    assert!(sheet.columns.iter().any(|c| c.long_name == "Denominator DF"));
    assert!(!sheet.columns.iter().any(|c| c.long_name == "Games-Howell comparison"));
}

#[test]
fn dunnetts_control_is_a_level_of_the_factor() {
    let mut h = start(vec![trees("anova-control")]);
    show_window(&mut h, "Book1 - trees.csv");
    open(&mut h, "One-Way ANOVA...");
    pick(&mut h, "Tukey", "Dunnett");
    pick(&mut h, "oak", "elm");
    click(&mut h, "OK");
    let block = of(&h, "Dunnett comparison", "Dunnett comparison");
    assert_eq!(block.text().unwrap(), ["oak elm", "ash elm", "fir elm"]);
}

/// Three columns of numbers: a row number, the code of a group and the data.
fn codes(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![csv_file(tag, "code", "code,g,y\n1,1,4\n2,1,5\n3,2,8\n4,2,9.5\n5,3,1\n6,3,2\n")]);
    show_window(&mut h, "Book1 - code.csv");
    h
}

#[test]
fn columns_of_numbers_start_as_raw_data_and_can_be_read_as_indexed() {
    let mut h = codes("anova-raw");
    open_analysis_on(&mut h, AnalysisKind::Anova, &["B", "C"]);
    assert!(has_label(&h, "Every chosen column is a group.") && has_label(&h, "X from"));
    click(&mut h, "X from");
    click(&mut h, "Indexed");
    assert!(has_label(&h, "Factor") && !has_label(&h, "X from"), "the factor has no X column to limit");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (_, df) = result_column(&h, "DF");
    assert_eq!(df, [2.0, 3.0, 5.0], "three levels of two numbers");
    // The same column twice is refused with a reason.
    let mut h = codes("anova-twice");
    open_analysis_on(&mut h, AnalysisKind::Anova, &["B", "C"]);
    click(&mut h, "Indexed");
    pick(&mut h, "B  g", "C  y");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_some() && has_label_containing(&h, "two different columns"));
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
}

/// The first column of the newest report sheet: the names of the groups.
fn groups_of(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    project(h).workbooks().next().unwrap().sheets.last().unwrap().columns[0].text().unwrap().to_vec()
}

#[test]
fn a_selected_text_and_number_column_are_factor_and_data_in_either_order() {
    // The selected factor is the second text column, not the first.
    for (tag, text, chosen) in [
        ("anova-selected", "g,h,y\nu,p,4\nu,q,5\nv,p,8\nv,q,9.5\nw,p,1\nw,q,2\n", ["B", "C"]),
        ("anova-selected-after", "y,g,h\n4,u,p\n5,u,q\n8,v,p\n9.5,v,q\n1,w,p\n2,w,q\n", ["A", "C"]),
    ] {
        let mut h = start(vec![csv_file(tag, "pairs", text)]);
        show_window(&mut h, "Book1 - pairs.csv");
        open_analysis_on(&mut h, AnalysisKind::Anova, &chosen);
        click(&mut h, "OK");
        assert_eq!(groups_of(&h), ["p", "q"], "{chosen:?}");
    }
}

/// The picker of the Input row gives its columns in the order of the sheet, here the data before the factor.
#[test]
fn the_input_picker_finds_the_factor_among_the_two_columns() {
    let text = "y,g,h\n4,u,p\n5,u,q\n8,v,p\n9.5,v,q\n1,w,p\n2,w,q\n";
    let mut h = start(vec![csv_file("anova-picker", "pairs", text)]);
    show_window(&mut h, "Book1 - pairs.csv");
    open_analysis_on(&mut h, AnalysisKind::Anova, &["A"]);
    click(&mut h, "...");
    h.query_all_by_label("C  h").last().expect("C in the picker").click();
    settle(&mut h);
    h.query_all_by_label("OK").last().expect("the picker's OK").click();
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(groups_of(&h), ["p", "q"]);
}

#[test]
fn the_two_way_window_tests_its_cells_and_adds_the_effect_sizes() {
    let text = "dose,site,y\nlo,x,1\nlo,x,2\nlo,x,2.5\nlo,y,4\nlo,y,5.5\nlo,y,9\nhi,x,3\nhi,x,5\nhi,x,4.1\nhi,y,8\nhi,y,9\nhi,y,2\nhi,y,6.5\n";
    let mut h = start(vec![csv_file("anova2-extras", "design", text)]);
    show_window(&mut h, "Book1 - design.csv");
    open(&mut h, "Two-Way ANOVA...");
    click(&mut h, "Effect Size");
    click(&mut h, "Tests for Equal Variance");
    click(&mut h, "Brown-Forsythe");
    click(&mut h, "Power Analysis");
    click(&mut h, "Actual Power");
    click(&mut h, "OK");
    close(&of(&h, "Brown-Forsythe Test", "F Value"), 0, 0.8908959075302298);
    close(&of(&h, "Power Analysis", "Power"), 0, 0.13882677502412696);
    assert_eq!(of(&h, "Effect Size", "Effect Size").text().unwrap(), ["dose", "site", "dose*site"]);
    assert_eq!(of(&h, "Effect Size", "Partial Eta-squared").numeric().unwrap().len(), 3);
}

/// The Grouping Letters Table box (T833): on with a means comparison of all pairs, grey for none and for Dunnett.
#[test]
fn the_grouping_letters_box_is_grey_for_none_and_for_dunnett() {
    let mut h = start(vec![trees("anova-letters")]);
    show_window(&mut h, "Book1 - trees.csv");
    open(&mut h, "One-Way ANOVA...");
    assert!(!is_disabled(&h, "Grouping Letters Table"), "Tukey makes the table");
    pick(&mut h, "Tukey", "Dunnett");
    assert!(is_disabled(&h, "Grouping Letters Table"), "Dunnett has one control group only");
    pick(&mut h, "Dunnett", "Tukey");
    click(&mut h, "Grouping Letters Table");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK runs and closes");
    // Four groups that do not differ: one letter each, the groups sorted by mean (ash 8.44 first, oak 4.86 last).
    assert_eq!(of(&h, "Grouping Letters", "Grouping Letters").text().unwrap(), ["ash", "fir", "elm", "oak"]);
    assert_eq!(of(&h, "Grouping Letters", "Letters").text().unwrap(), ["A", "A", "A", "A"]);
    close(&of(&h, "Grouping Letters", "Mean"), 0, 8.442857142857143);
    h.state_mut().doc.undo();
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
}

#[test]
fn the_two_way_window_makes_a_table_for_each_set_of_means() {
    let text = "dose,site,y\nlo,x,1\nlo,x,2\nlo,x,2.5\nlo,y,4\nlo,y,5.5\nlo,y,9\nhi,x,3\nhi,x,5\nhi,x,4.1\nhi,y,8\nhi,y,9\nhi,y,2\nhi,y,6.5\n";
    let mut h = start(vec![csv_file("anova2-letters", "design", text)]);
    show_window(&mut h, "Book1 - design.csv");
    open(&mut h, "Two-Way ANOVA...");
    click(&mut h, "Grouping Letters Table");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    assert_eq!(of(&h, "Grouping Letters: dose", "Grouping Letters: dose").text().unwrap().len(), 2);
    assert_eq!(of(&h, "Grouping Letters: site", "Letters").text().unwrap().len(), 2);
    assert_eq!(of(&h, "Grouping Letters: dose*site", "Letters").text().unwrap().len(), 4);
}

/// A tab of the window: the widget of that label that is not a checkbox (the tree beside it may name it too).
pub(super) fn tab(h: &mut Harness<'static, ArgosApp>, label: &str) {
    h.query_all_by_label(label)
        .find(|n| n.accesskit_node().role() != egui::accesskit::Role::CheckBox)
        .expect("the tab")
        .click();
    settle(h);
}

pub(super) fn ticked(h: &Harness<'static, ArgosApp>, label: &str) -> bool {
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, label).accesskit_node().toggled()
        == Some(egui::accesskit::Toggled::True)
}

/// The names of the means plot graphs of the project.
pub(super) fn means_graphs(p: &Project) -> Vec<String> {
    p.graphs().map(|g| g.long_name.clone()).filter(|n| n.starts_with("Means Plot")).collect()
}

/// The two-way data of the letters test: factor dose (lo, hi), site (x, y), 13 numbers.
const TWO_WAY_TEXT: &str = "dose,site,y\nlo,x,1\nlo,x,2\nlo,x,2.5\nlo,y,4\nlo,y,5.5\nlo,y,9\nhi,x,3\nhi,x,5\nhi,x,4.1\nhi,y,8\nhi,y,9\nhi,y,2\nhi,y,6.5\n";

/// Plots tab of the one-way window: both boxes make one graph each, and one undo removes both.
#[test]
fn the_one_way_plots_tab_makes_a_graph_per_box_and_one_undo_removes_them() {
    let mut h = start(vec![trees("anova-means-boxes")]);
    show_window(&mut h, "Book1 - trees.csv");
    open(&mut h, "One-Way ANOVA...");
    tab(&mut h, "Plots");
    click(&mut h, "Means Plot (SD as Error)");
    click(&mut h, "Means Plot (SE as Error)");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK runs and closes");
    let graphs = means_graphs(project(&h));
    assert_eq!(graphs.len(), 2, "{graphs:?}");
    assert!(graphs[0].contains("(SD as Error)") && graphs[1].contains("(SE as Error)"), "{graphs:?}");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 2);
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1, "the report sheet is gone");
    assert!(means_graphs(project(&h)).is_empty(), "both graphs are gone");
}

/// Welch's test (Equal Variance Assumed unticked) with the SE box: one graph.
#[test]
fn welchs_test_with_the_se_box_makes_one_graph() {
    let mut h = start(vec![trees("anova-means-welch")]);
    show_window(&mut h, "Book1 - trees.csv");
    open(&mut h, "One-Way ANOVA...");
    click(&mut h, "Equal Variance Assumed");
    tab(&mut h, "Plots");
    click(&mut h, "Means Plot (SE as Error)");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let graphs = means_graphs(project(&h));
    assert_eq!(graphs.len(), 1, "{graphs:?}");
    assert!(graphs[0].contains("(SE as Error)"));
}

/// Two-way window: the error bar list is grey until Mean Plot is ticked and starts at SE; SD gives three graphs
/// (A, B and the interaction), and with Interaction off two.
#[test]
fn the_two_way_mean_plot_box_starts_at_se_and_makes_three_graphs_with_the_interaction() {
    let mut h = start(vec![csv_file("anova2-means", "design", TWO_WAY_TEXT)]);
    show_window(&mut h, "Book1 - design.csv");
    open(&mut h, "Two-Way ANOVA...");
    tab(&mut h, "Plots");
    assert!(h.get(By::new().role(egui::accesskit::Role::ComboBox).value("SE")).accesskit_node().is_disabled());
    click(&mut h, "Mean Plot");
    assert!(!h.get(By::new().role(egui::accesskit::Role::ComboBox).value("SE")).accesskit_node().is_disabled());
    pick(&mut h, "SE", "SD");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let graphs = means_graphs(project(&h));
    assert_eq!(graphs.len(), 3, "{graphs:?}");
    assert!(graphs.iter().all(|g| g.contains("(SD as Error)")), "{graphs:?}");
    assert!(graphs.iter().any(|g| g.ends_with("dose*site")), "the interaction graph: {graphs:?}");
    // The same window with the interaction off: A and B only.
    let mut off = start(vec![csv_file("anova2-means-off", "design", TWO_WAY_TEXT)]);
    show_window(&mut off, "Book1 - design.csv");
    open(&mut off, "Two-Way ANOVA...");
    click(&mut off, "Interaction of the two factors");
    tab(&mut off, "Plots");
    click(&mut off, "Mean Plot");
    click(&mut off, "OK");
    assert_eq!(means_graphs(project(&off)).len(), 2);
}

/// Refusal: the one-way window with numbers too large to square stays open and shows the message.
#[test]
fn a_number_too_large_to_square_keeps_the_one_way_window_open_and_says_so() {
    let text = "g,y\na,1e160\na,2e160\na,3e160\nb,5e160\nb,6e160\nb,8e160\n";
    let mut h = start(vec![csv_file("anova-huge", "huge", text)]);
    show_window(&mut h, "Book1 - huge.csv");
    open(&mut h, "One-Way ANOVA...");
    click(&mut h, "OK");
    let d = h.state().analysis.as_ref().expect("the window stays open");
    let problem = d.problem().unwrap_or_default().to_string();
    assert!(problem.contains("too large or too small for sums of squares"), "{problem}");
    assert!(has_label(&h, &problem), "the message is shown in the window");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1, "no report sheet");
}

/// The means comparison plot (T840): ticked on the Plots tab, OK makes one graph, one undo removes it.
#[test]
fn the_means_comparison_plot_box_makes_one_graph_and_one_undo_removes_it() {
    let mut h = start(vec![trees("anova-comparison-plot")]);
    show_window(&mut h, "Book1 - trees.csv");
    open(&mut h, "One-Way ANOVA...");
    tab(&mut h, "Plots");
    click(&mut h, "Means Comparison Plot");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK runs and closes");
    let comparison_graphs = |p: &Project| -> Vec<String> {
        p.graphs().map(|g| g.long_name.clone()).filter(|n| n.starts_with("Means Comparison Plot")).collect()
    };
    let graphs = comparison_graphs(project(&h));
    assert_eq!(graphs.len(), 1, "{graphs:?}");
    assert!(graphs[0].contains("(Tukey): Factor"), "{graphs:?}");
    h.state_mut().doc.undo();
    settle(&mut h);
    assert!(comparison_graphs(project(&h)).is_empty(), "the graph is gone");
}
