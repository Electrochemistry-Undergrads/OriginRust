//! Plot > Specialized > Wind Rose - Raw Data... (T807, graphing spec 36).

use super::*;
use argos_core::windrose::CALM_CIRCLE;

/// Selects column B and opens the window from the menu.
fn open(tag: &str) -> Harness<'static, ArgosApp> {
    let path = data_file(tag);
    std::fs::write(&path, "dir,speed\n0,0\n90,7.6\n90,8.1\n45,10.6\n180,2\n").unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Plot"]);
    not_toolbar(&h, "Specialized").into_iter().last().expect("the Specialized submenu").click();
    settle(&mut h);
    menu_path(&mut h, &["Wind Rose - Raw Data..."]);
    assert!(h.state().wind_rose.is_some());
    h
}

/// Types into the number box or text box named `label`.
fn type_in(h: &mut Harness<'static, ArgosApp>, role: egui::accesskit::Role, label: &str, text: &str) {
    h.get_by_role_and_label(role, label).click();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    h.key_press(egui::Key::Tab);
    settle(h);
}

fn pick(h: &mut Harness<'static, ArgosApp>, list: &str, choice: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, list).click();
    settle(h);
    click(h, choice);
}

#[test]
fn ok_with_origins_defaults_makes_the_graph_and_the_sheet_in_one_undo_step() {
    let mut h = open("windrose-defaults");
    let graphs = project(&h).graphs().count();
    click(&mut h, "OK");
    assert!(h.state().wind_rose.is_none());
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let g = project(&h).graphs().last().unwrap();
    let spec = g.layers[0].plots[0].decor.wind_rose.unwrap();
    assert_eq!((spec.sectors, spec.labels, spec.percent, g.layers[0].plots.len()), (16, 16, false, 7));
    let sheets = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().sheets.len();
    assert_eq!(sheets(&h), 2);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!((project(&h).graphs().count(), sheets(&h)), (graphs, 1));
}

#[test]
fn every_setting_of_the_window_reaches_the_graph() {
    use egui::accesskit::Role;
    let mut h = open("windrose-settings");
    h.get_by_role_and_label(Role::Button, "8").click();
    settle(&mut h);
    pick(&mut h, "Direction Labels", "N-NE-E...");
    pick(&mut h, "Spoke Style", "Paddle");
    // The boxes are Auto for the minimum, the maximum and the increment.
    let auto = |h: &mut Harness<'static, ArgosApp>, k: usize| {
        h.get_all_by_label("Auto").nth(k).unwrap().click();
        settle(h);
    };
    auto(&mut h, 0);
    type_in(&mut h, Role::SpinButton, "Minimum Speed (Calm)", "7.5");
    auto(&mut h, 1);
    type_in(&mut h, Role::SpinButton, "Maximum Speed", "10.5");
    auto(&mut h, 2);
    type_in(&mut h, Role::SpinButton, "Increment", "0.6");
    assert!(h.query_by_label_contains("1 row(s) with a speed above 0 and below the minimum").is_some());
    click(&mut h, "Show Calm Circle");
    pick(&mut h, "Orientation", "Flow Vector (Blowing To)");
    pick(&mut h, "Quantity to Compute", "Percent Frequency");
    click(&mut h, "Subtotal Count for Each Speed Interval");
    click(&mut h, "OK");
    let g = project(&h).graphs().last().unwrap();
    let labels: Vec<_> = g.layers[0].plots.iter().map(|p| p.label.clone().unwrap()).collect();
    assert_eq!(labels, ["7.5 - 8.1", "8.1 - 8.7", "8.7 - 9.3", "9.3 - 9.9", "9.9 - 10.5", ">= 10.5"]);
    let spec = g.layers[0].plots[0].decor.wind_rose.unwrap();
    assert!(spec.paddle && spec.percent && spec.blowing_to && spec.calms);
    assert_eq!((spec.sectors, spec.labels), (8, 8));
    assert_eq!(g.layers[0].coords.polar().unwrap().hole, CALM_CIRCLE);
    let sheet = &project(&h).workbooks().next().unwrap().sheets[1];
    assert_eq!(sheet.columns.len(), 1 + 6 + 2 + 1);
}

#[test]
fn bin_ends_that_cannot_be_used_keep_ok_grey_and_cancel_makes_nothing() {
    use egui::accesskit::Role;
    let mut h = open("windrose-ends");
    let graphs = project(&h).graphs().count();
    pick(&mut h, "Bins", "Bin Ends");
    assert!(is_disabled(&h, "OK") && is_disabled(&h, "Maximum Speed"));
    type_in(&mut h, Role::TextInput, "Bin Ends", "5 x");
    assert!(has_label(&h, "x is not a number"));
    type_in(&mut h, Role::TextInput, "Bin Ends", "5 2");
    assert!(has_label(&h, "the bin ends must rise and be above the minimum speed"));
    assert!(is_disabled(&h, "OK"));
    type_in(&mut h, Role::TextInput, "Bin Ends", "2 8");
    assert!(!is_disabled(&h, "OK"));
    click(&mut h, "Cancel");
    assert!(h.state().wind_rose.is_none());
    assert_eq!(project(&h).graphs().count(), graphs);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
}
