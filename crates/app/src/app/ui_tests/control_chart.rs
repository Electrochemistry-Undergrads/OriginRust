//! Statistics > Control Chart... (T792): the window's chart list, subgroup column and test boxes.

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
    menu_path(&mut h, &["Statistics", "Control Chart..."]);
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
    menu_path(&mut h, &["Statistics", "Control Chart..."]);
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
