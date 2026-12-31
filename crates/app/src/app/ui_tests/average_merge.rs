//! Analysis > Mathematics > Average/Merge Multiple Curves (Merge, Custom X, Follow Curve Trace, tolerance, SD
//! times 2), XYZ Trace Interpolation and Level Crossing's Deadtime Points, clicked through their windows (T804).

use super::*;
use egui::accesskit::Role;

fn type_into(h: &mut Harness<'static, ArgosApp>, role: Role, label: &str, text: &str) {
    h.get_by_role_and_label(role, label).click();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    h.key_press(egui::Key::Tab);
    settle(h);
}

fn choose(h: &mut Harness<'static, ArgosApp>, current: &str, entry: &str) {
    h.get(By::new().role(Role::ComboBox).value(current)).click();
    settle(h);
    click(h, entry);
}

/// The window on `up` and `down` of the sample: t 1..4, up 2.5 to 8.5, down 30.5 to 0.5.
fn open(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    open_analysis_on(&mut h, AnalysisKind::AverageCurves, &["B", "C"]);
    h
}

#[test]
fn merge_joins_the_two_curves_sorted_as_chosen() {
    let mut h = open("merge");
    click(&mut h, "Merge");
    assert!(!has_label(&h, "Averaged X") && !has_label(&h, "Std Dev"), "the average's rows are gone");
    choose(&mut h, "Ascending", "Descending");
    click(&mut h, "OK");
    let (sheet, x) = result_column(&h, "Merged X");
    assert!(sheet.starts_with("MergeResult"), "{sheet}");
    assert_eq!(x, [4.0, 4.0, 3.0, 3.0, 2.0, 2.0, 1.0, 1.0]);
    let (_, y) = result_column(&h, "Merged Y");
    assert_eq!(y, [8.5, 0.5, 6.5, 10.5, 4.5, 20.5, 2.5, 30.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Average/merge multiple curves"));
}

#[test]
fn custom_x_takes_the_typed_minimum_and_b_spline_is_offered() {
    let mut h = open("custom");
    choose(&mut h, "Full X Range", "Custom");
    click(&mut h, "Auto X Minimum");
    type_into(&mut h, Role::SpinButton, "X Minimum", "0");
    choose(&mut h, "Linear", "B-Spline");
    choose(&mut h, "B-Spline", "Linear");
    click(&mut h, "SD times 2");
    click(&mut h, "OK");
    let (_, x) = result_column(&h, "Averaged X");
    assert_eq!((x.len(), x[0], x[19]), (20, 0.0, 4.0));
    let (_, mean) = result_column(&h, "Averaged Y");
    // Both lines continued to t = 0: 0.5 and 40.5.
    assert!((mean[0] - 20.5).abs() < 1e-12, "{mean:?}");
    let (_, sd2) = result_column(&h, "SD times 2");
    assert!((sd2[0] - 2.0 * 40.0 / 2.0_f64.sqrt()).abs() < 1e-9, "{sd2:?}");
}

#[test]
fn follow_curve_trace_and_the_tolerance_of_same_as_source_x() {
    let mut h = open("trace");
    choose(&mut h, "Full X Range", "Follow Curve Trace");
    assert!(has_label_containing(&h, "a flat start or end is shortened"));
    click(&mut h, "OK");
    let (_, x) = result_column(&h, "Averaged X");
    assert_eq!(x.len(), 20);
    assert!((x[0] - 1.0).abs() < 1e-12 && (x[19] - 4.0).abs() < 1e-12, "{x:?}");

    let mut h = open("tolerance");
    choose(&mut h, "Full X Range", "Same as Source X");
    type_into(&mut h, Role::TextInput, "Tolerance for Common X Values", "soon");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_some() && has_label_containing(&h, "is not a number for the tolerance"));
    type_into(&mut h, Role::TextInput, "Tolerance for Common X Values", "1e-6");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
}

#[test]
fn xyz_trace_interpolation_runs_from_the_mathematics_menu() {
    let data = csv_file("xyztrace", "path", "x,y,z\n0,0,0\n1,2,2\n3,6,6\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - path.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "XYZ", "XYZ Trace Interpolation..."]);
    assert!(has_label(&h, "Number of Points") && has_label(&h, "Method"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (_, z) = result_column(&h, "InterpolatedZ1");
    assert_eq!((z.len(), z[0], z[99]), (100, 0.0, 6.0));
    assert_eq!(h.state().doc.undo_label(), Some("XYZ trace interpolation"));
}

#[test]
fn level_crossing_deadtime_is_typed_in_the_window() {
    let data = csv_file("deadtime", "zig", "x,y\n0,0\n1,2\n2,0\n3,2\n4,0\n5,2\n6,0\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - zig.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Level Crossing..."]);
    h.state_mut().analysis.as_mut().unwrap().set_crossing_level(1.0);
    type_into(&mut h, Role::SpinButton, "Deadtime Points", "2");
    click(&mut h, "OK");
    let (_, x) = result_column(&h, "CrossingX1");
    assert_eq!(x, [0.5, 3.5]);
}
