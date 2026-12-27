//! Statistics > Statistical Process Control > Control Chart... (T792): the window's chart list, subgroup column and
//! test boxes.

use super::*;
use egui::accesskit::Role;

fn combo(h: &mut Harness<'static, ArgosApp>, shown: &str, pick: &str) {
    h.get(By::new().role(Role::ComboBox).value(shown)).click();
    settle(h);
    click(h, pick);
}

/// Six days of four diameters each; day 5 is high, so test 1 fails there.
fn diameters(tag: &str) -> PathBuf {
    let mut text = String::from("Day,Diameter\n");
    for day in 0..6 {
        for k in 0..4 {
            let shift = if day == 4 { 0.5 } else { 0.0 };
            text.push_str(&format!("d{},{}\n", day + 1, 10.0 + shift + 0.01 * f64::from(k) + 0.002 * f64::from(day)));
        }
    }
    csv_file(tag, "nuts", &text)
}

#[test]
fn the_control_chart_window_makes_an_xbar_r_chart_from_a_subgroup_column() {
    let mut h = start(vec![diameters("control-chart")]);
    show_window(&mut h, "Book1 - nuts.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Control Chart..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Control chart graph"));
    combo(&mut h, "A fixed size", "A  Day");
    click(&mut h, "Perform All Tests");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, failed) = result_column(&h, "Failed points");
    assert!(sheet.starts_with("ControlChart"), "{sheet}");
    assert_eq!(failed.len(), 1);
    assert!(failed[0] >= 1.0, "{failed:?}");
    let (_, samples) = result_column(&h, "Samples");
    assert_eq!(samples, [6.0]);
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers.len(), 2, "the mean chart above the range chart");
    assert!(g.layers[0].frame.top < g.layers[1].frame.top);
    assert_eq!(h.state().doc.undo_label(), Some("Control chart"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs_before);
}

#[test]
fn the_control_chart_window_offers_the_options_of_the_chosen_chart() {
    let mut h =
        start(vec![csv_file("control-chart-imr", "one", "t,y\n1,1\n2,2\n3,1.5\n4,9\n5,1\n6,2\n7,1.4\n8,1.8\n")]);
    show_window(&mut h, "Book1 - one.csv");
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Control Chart..."]);
    assert!(has_label(&h, "Subgroup size") && !has_label(&h, "Length of moving range"));
    combo(&mut h, "Xbar-R", "CUSUM");
    assert!(has_label(&h, "Decision interval h") && has_label(&h, "Point(s) beyond control limits"));
    combo(&mut h, "CUSUM", "I-MR");
    assert!(has_label(&h, "Length of moving range") && !has_label(&h, "Subgroup size"));
    click(&mut h, "K Points in a Row on Same Side of Center Line");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (_, sigma) = result_column(&h, "Sigma within");
    // The mean moving range of the eight values over 1.128.
    let ranges: f64 = [1.0, 0.5, 7.5, 8.0, 1.0, 0.6, 0.4].iter().sum();
    assert!((sigma[0] - ranges / 7.0 / 1.128).abs() < 1e-12, "{sigma:?}");
    assert_eq!(project(&h).graphs().last().unwrap().layers.len(), 2);
}

/// Subgroups of 2, 3, 4, 5, 2 and 4 parts, the counts of an NP chart beside their sizes.
fn unequal(tag: &str) -> PathBuf {
    let mut text = String::from("Lot,Defects,Size\n");
    for (lot, (d, n)) in [(4, 50), (9, 80), (7, 60), (12, 80), (3, 50), (8, 60)].into_iter().enumerate() {
        text.push_str(&format!("{},{d},{n}\n", lot + 1));
    }
    csv_file(tag, "np", &text)
}

#[test]
fn a_control_chart_graph_writes_three_decimals_and_steps_a_varying_centre() {
    let mut h = start(vec![unequal("control-chart-np")]);
    show_window(&mut h, "Book1 - np.csv");
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Control Chart..."]);
    combo(&mut h, "Xbar-R", "NP");
    combo(&mut h, "A fixed size", "C  Size");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let layer = &project(&h).graphs().last().unwrap().layers[0];
    // 43 defectives of 380 items; the last subgroup has 60: centre 6.789, limits 6.789 -+ 3 sqrt(6.789 (1 - p)).
    let texts: Vec<&str> = layer.labels.iter().map(|l| l.text.as_str()).collect();
    for want in ["UCL=14.151", "NP=6.789", "LCL=0"] {
        assert!(texts.contains(&want), "{want}: {texts:?}");
    }
    let stepped = layer.plots.iter().filter(|p| p.line.connect == argos_core::graph::Connect::StepHorizontalCenter);
    assert_eq!(stepped.count(), 3, "the limits and the centre line");
}

#[test]
fn a_historical_value_that_the_window_no_longer_shows_is_not_used() {
    let mut h = start(vec![diameters("control-chart-hidden")]);
    show_window(&mut h, "Book1 - nuts.csv");
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Control Chart..."]);
    // A mean set on the Xbar-R chart, then CUSUM, which shows no such box.
    click(&mut h, "Historical mean");
    combo(&mut h, "Xbar-R", "CUSUM");
    assert!(!has_label(&h, "Historical mean") && has_label(&h, "Target"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    // About the mean of the data, which lies above 10, not about the hidden 0: the first days are below it.
    let (_, lower) = result_column(&h, "Lower sum");
    assert!(lower[0] < 0.0, "{lower:?}");
    // A sigma set while its box shows, then a C chart, which has no such box.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    show_window(&mut h, "Book1 - nuts.csv");
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Control Chart..."]);
    click(&mut h, "Historical sigma");
    combo(&mut h, "Xbar-R", "C");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    assert_eq!(h.state().doc.undo_label(), Some("Control chart"));
    let (_, counts) = result_column(&h, "Samples");
    assert_eq!(counts, [24.0], "the C chart was made");
}

fn set_number(h: &mut Harness<'static, ArgosApp>, label: &str, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, label).click();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.into()));
    settle(h);
    h.key_press(egui::Key::Enter);
    settle(h);
}

#[test]
fn the_length_of_moving_range_is_shown_wherever_it_is_used() {
    const LENGTH: &str = "Length of moving range";
    let mut h =
        start(vec![csv_file("control-chart-length", "one", "t,y\n1,1\n2,2\n3,1.5\n4,9\n5,1\n6,2\n7,1.4\n8,1.8\n")]);
    show_window(&mut h, "Book1 - one.csv");
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Control Chart..."]);
    // Subgroups of five estimate from the subgroups; with a size of one the values are single.
    combo(&mut h, "Xbar-R", "EWMA");
    assert!(!has_label(&h, LENGTH));
    set_number(&mut h, "Subgroup size", "1");
    assert!(has_label(&h, LENGTH));
    set_number(&mut h, "Subgroup size", "5");
    assert!(!has_label(&h, LENGTH));
    combo(&mut h, "Automatic", "Median moving range");
    assert!(has_label(&h, LENGTH));
    combo(&mut h, "Median moving range", "Automatic");
    // A length set for I-MR stays in sight for the Individuals chart, which uses it too.
    combo(&mut h, "EWMA", "I-MR");
    set_number(&mut h, LENGTH, "4");
    combo(&mut h, "I-MR", "Individuals");
    assert!(has_label(&h, LENGTH));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (_, sigma) = result_column(&h, "Sigma within");
    // The ranges of four neighbours are 8, 8, 8, 8 and 1; d2(4) = 2.059.
    assert!((sigma[0] - 33.0 / 5.0 / 2.059).abs() < 1e-3, "{sigma:?}");
}
