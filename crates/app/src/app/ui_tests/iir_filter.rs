//! Signal Processing > IIR Filter: Minimum order and Output Results; Apply IIR Filter from the sheets it writes (T802).

use super::*;
use argos_core::Project;
use egui::accesskit::Role;

fn combo(h: &mut Harness<'static, ArgosApp>, value: &str, item: &str) {
    let node = h.get(egui_kittest::kittest::By::new().role(Role::ComboBox).value(value));
    node.scroll_to_me();
    settle(h);
    h.get(egui_kittest::kittest::By::new().role(Role::ComboBox).value(value)).click();
    settle(h);
    click(h, item);
}

fn press(h: &mut Harness<'static, ArgosApp>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    settle(h);
    click(h, label);
}

fn sheets(p: &Project) -> Vec<String> {
    p.workbooks().next().unwrap().sheets.iter().map(|s| s.name.clone()).collect()
}

/// The values of the filtered columns beside the inputs, in the order of the sheet.
fn filtered(p: &Project) -> Vec<(String, Vec<f64>)> {
    let sheet = &p.workbooks().next().unwrap().sheets[0];
    let done = sheet.columns.iter().filter(|c| c.long_name.ends_with("IIR filtered"));
    done.map(|c| (c.comments.clone(), c.numeric().unwrap().to_vec())).collect()
}

#[test]
fn the_window_starts_with_the_minimum_order_and_writes_the_ticked_forms() {
    let mut h = start(vec![long_data_file("iirsheets")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "IIR Filter..."]);
    assert!(has_label(&h, "The smallest order is 13."), "Minimum is on");
    // A band pass has an even order; the warning goes when it is even.
    combo(&mut h, "Low Pass", "Band Pass");
    assert!(!has_label(&h, "The smallest order is 13."));
    combo(&mut h, "Band Pass", "Low Pass");
    press(&mut h, "Zeros Poles and Gain");
    press(&mut h, "State-Space Form");
    press(&mut h, "Coefficients");
    press(&mut h, "Forward-Backward Filtering");
    click(&mut h, "OK");
    let p = project(&h);
    assert_eq!(sheets(p)[1..], ["SOS Matrix1", "ZPK1", "State Space1", "Coefficients1"]);
    let out = filtered(p);
    assert_eq!(out.len(), 2);
    assert!(out[0].0.contains("(minimum order 13, "), "{}", out[0].0);
    assert!(out[0].0.contains("forward-backward"), "{}", out[0].0);
    assert_eq!(p.workbooks().next().unwrap().sheets[3].columns.len(), 14);
    assert_eq!(p.workbooks().next().unwrap().active_sheet, 0, "the filtered columns stay in view");
}

#[test]
fn a_filter_is_applied_from_the_sheet_of_its_sections_and_from_its_coefficients() {
    let mut h = start(vec![long_data_file("iirapply")]);
    show_window(&mut h, "Book1 - sample.csv");
    // Without a filter in the project the window says how to make one.
    menu_path(&mut h, &["Analysis", "Signal Processing", "Apply IIR Filter..."]);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_some(), "nothing to apply: the window stays");
    assert!(filtered(project(&h)).is_empty());
    click(&mut h, "Cancel");

    menu_path(&mut h, &["Analysis", "Signal Processing", "IIR Filter..."]);
    press(&mut h, "Minimum");
    press(&mut h, "Coefficients");
    click(&mut h, "OK");
    assert_eq!(sheets(project(&h))[1..], ["SOS Matrix1", "Coefficients1"]);
    let direct = filtered(project(&h));

    menu_path(&mut h, &["Analysis", "Signal Processing", "Apply IIR Filter..."]);
    click(&mut h, "OK");
    let out = filtered(project(&h));
    let applied: Vec<_> = out.iter().filter(|c| c.0.contains("SOS matrix in SOS Matrix1, order 10")).collect();
    assert!(!applied.is_empty(), "{:?}", out.iter().map(|c| &c.0).collect::<Vec<_>>());
    for (a, b) in applied[0].1.iter().zip(&direct[0].1) {
        assert!((a - b).abs() < 1e-12, "{a} vs {b}");
    }

    menu_path(&mut h, &["Analysis", "Signal Processing", "Apply IIR Filter..."]);
    combo(&mut h, "SOS Matrix", "Coefficients");
    press(&mut h, "Forward-Backward Filtering");
    click(&mut h, "OK");
    let out = filtered(project(&h));
    let want = "(coefficients in Coefficients1, order 10, forward-backward)";
    assert!(out.iter().any(|c| c.0.contains(want)), "{:?}", out.iter().map(|c| &c.0).collect::<Vec<_>>());
    assert_eq!(h.state().doc.undo_label(), Some("Apply IIR filter"));
}
