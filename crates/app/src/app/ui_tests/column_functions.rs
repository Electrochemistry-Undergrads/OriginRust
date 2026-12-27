//! The column functions of T808 in Set Column Values.

use super::*;

#[test]
fn a_moving_average_and_a_condition_are_picked_and_applied() {
    let mut h = start(vec![data_file("column_functions")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    menu_path(&mut h, &["Function", "Moving and grouped", "movavg"]);
    assert!(h.query_all_by_value("movavg()").next().is_some(), "the picker inserts the function");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("movavg(col(B), 1, 0)".into()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().set_values.is_none(), "a valid formula closes the dialog");
    assert_eq!(column(&h, "C"), [2.5, 3.5, 5.5, 7.5]);
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(r#"countif(col(B), ">4")"#.into()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().set_values.is_none());
    assert_eq!(column(&h, "C"), [3.0; 4]);
}
