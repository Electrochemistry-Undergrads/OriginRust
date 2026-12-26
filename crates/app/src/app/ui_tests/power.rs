//! Statistics > Power and Sample Size (T770): the numbers are those printed in OriginLab's tutorial "Power and Sample
//! Size" (docs.originlab.com).

use super::*;

fn open(h: &mut Harness<'static, ArgosApp>, item: &str) {
    show_window(h, "Book1 - sample.csv");
    menu_path(h, &["Statistics", "Power and Sample Size", item]);
}

/// Types into the field named by its label, in place of what it holds.
fn fill(h: &mut Harness<'static, ArgosApp>, name: &str, value: &str) {
    let at = h.query_all_by_label(name).last().expect("the field exists").rect().center();
    double_click_at(h, at);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(value.into()));
    h.key_press(egui::Key::Enter);
    settle(h);
}

fn pick(h: &mut Harness<'static, ArgosApp>, field: &str, value: &str) {
    let at = h.query_all_by_label(field).last().expect("the list exists").rect().center();
    click_at(h, at);
    settle(h);
    click(h, value);
}

/// The columns of the first sheet of the newest workbook: their long names and values.
fn table(h: &Harness<'static, ArgosApp>) -> Vec<(String, Vec<f64>)> {
    let b = project(h).workbooks().last().unwrap();
    b.sheets[0].columns.iter().map(|c| (c.long_name.clone(), c.numeric().unwrap().to_vec())).collect()
}

#[test]
fn a_poisson_rate_sample_size_with_two_alternatives_and_a_curve() {
    let mut h = start(vec![data_file("power-rate")]);
    let (books, graphs) = (project(&h).workbooks().count(), project(&h).graphs().count());
    open(&mut h, "One-Sample Poisson Rate Test...");
    click(&mut h, "Sample Size");
    fill(&mut h, "Alternative Rate(s)", "8 9");
    pick(&mut h, "Alternative Hypothesis", "Greater Than");
    click(&mut h, "Power Curve");
    // The defaults: null rate 5, alpha 0.05, powers 0.9 0.95 0.99.
    click(&mut h, "OK");
    assert!(h.state().power.is_none(), "OK runs and closes");
    let t = table(&h);
    let names: Vec<&str> = t.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(names, ["Alternative Rate", "Target Power", "Sample Size", "Actual Power"]);
    assert_eq!(t[0].1, [8.0, 8.0, 8.0, 9.0, 9.0, 9.0]);
    assert_eq!(t[2].1[..2], [6.0, 8.0]);
    assert!((t[3].1[0] - 0.90281).abs() < 5.1e-6 && (t[3].1[1] - 0.9554).abs() < 5.1e-6, "{t:?}");
    assert_eq!((project(&h).workbooks().count(), project(&h).graphs().count()), (books + 1, graphs + 1));
    // The book and its graph are one undo step.
    h.state_mut().doc.undo();
    assert_eq!((project(&h).workbooks().count(), project(&h).graphs().count()), (books, graphs));
}

#[test]
fn a_test_for_the_other_side_says_so_and_stays_open() {
    let mut h = start(vec![data_file("power-side")]);
    open(&mut h, "Two-Sample Poisson Rate Test...");
    let books = project(&h).workbooks().count();
    click(&mut h, "Sample Size");
    pick(&mut h, "Alternative Hypothesis", "Less Than");
    click(&mut h, "OK");
    assert!(h.state().power.is_some() && project(&h).workbooks().count() == books);
    // The first group has the larger rate: the other side works, with the second exposure too.
    pick(&mut h, "Alternative Hypothesis", "Greater Than");
    fill(&mut h, "2nd group", "2");
    click(&mut h, "OK");
    assert!(h.state().power.is_none());
    let want = argos_core::analysis::power_analysis(&argos_core::analysis::PowerSpec {
        kind: argos_core::analysis::PowerKind::TwoPoissonRates,
        mean1: 6.0,
        mean2: 5.0,
        two_sided: false,
        exposure: (1.0, 2.0),
        goal: argos_core::analysis::PowerGoal::SampleSize(vec![0.9, 0.95, 0.99]),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(table(&h), want.columns);
}

#[test]
fn two_variances_give_a_column_for_each_ticked_method() {
    let mut h = start(vec![data_file("power-var")]);
    open(&mut h, "Two-Sample Variance Test...");
    fill(&mut h, "1st Group Variance", "0.75");
    click(&mut h, "OK");
    let t = table(&h);
    assert_eq!((t[1].0.as_str(), t[2].0.as_str()), ("Levene's Power", "F Test Power"));
    // 50 per group is the first of the default sizes.
    assert!((t[1].1[0] - 0.15164).abs() < 5.1e-6 && (t[2].1[0] - 0.16783).abs() < 5.1e-6, "{t:?}");
    open(&mut h, "Two-Sample Variance Test...");
    click(&mut h, "Levene's");
    click(&mut h, "OK");
    let t = table(&h);
    assert_eq!((t.len(), t[1].0.as_str()), (2, "Power"));
}

#[test]
fn sample_size_for_estimation_from_the_menu() {
    let mut h = start(vec![data_file("estimation-size")]);
    open(&mut h, "Sample Size for Estimation...");
    fill(&mut h, "Standard Deviation", "200");
    fill(&mut h, "Margins of error", "25");
    click(&mut h, "OK");
    assert!(h.state().estimation_size.is_none(), "OK runs and closes");
    assert_eq!(table(&h)[1], ("Sample Size".to_string(), vec![249.0]));
    assert_eq!(h.state().doc.undo_label(), Some("Sample size for estimation"));
    // Margins of a rate with an exposure; the field for the known deviation is gone.
    open(&mut h, "Sample Size for Estimation...");
    pick(&mut h, "Parameter", "Rate (Poisson)");
    assert!(has_label(&h, "Exposure") && !has_label(&h, "Assume population standard deviation is known"));
    click(&mut h, "Margins of Error");
    click(&mut h, "OK");
    let t = table(&h);
    assert_eq!((t[0].1.clone(), t.len()), (vec![50.0, 100.0, 200.0], 4));
    open(&mut h, "Sample Size for Estimation...");
    click(&mut h, "Cancel");
    assert!(h.state().estimation_size.is_none());
}
