//! T810: the Custom Display of Column Properties and the Custom format of tick labels.
use super::*;
use crate::dialogs::graph_axis::AxisTab;
use argos_core::format::NumberFormat;
use argos_core::graph::TickFormat;

/// Replaces the text of the box labelled "Custom Format".
fn type_format(h: &mut Harness<'static, ArgosApp>, text: &str) {
    h.get(By::new().role(egui::accesskit::Role::TextInput).label("Custom Format")).focus();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    settle(h);
}

fn pick_display(h: &mut Harness<'static, ArgosApp>, from: &str, to: &str) {
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value(from)).click();
    settle(h);
    click(h, to);
}

#[test]
fn column_properties_takes_a_custom_display_and_refuses_what_it_cannot_read() {
    let mut h = start(vec![data_file("custom-format-column")]);
    let b = open_column_props(&mut h, "B");
    pick_display(&mut h, "Automatic", "Custom Display");
    type_format(&mut h, "*3 \"km\"");
    h.get_by_label_contains("2.5 shows as 2.50 km");
    click(&mut h, "Apply");
    let c = project(&h).column(b).unwrap();
    assert!(matches!(c.format, NumberFormat::Custom(f) if f.as_str() == "*3 \"km\""), "{:?}", c.format);
    assert_eq!(c.cell_text(0), "2.50 km");

    // A string that is no format: the reason is shown, OK keeps the window and the column.
    type_format(&mut h, "0.00");
    h.get_by_label_contains("Not used: this is not a custom format Argos knows.");
    click(&mut h, "OK");
    assert!(h.state().column_props.is_some(), "the window stays open");
    h.get_by_label_contains("Custom Format: this is not a custom format");
    assert_eq!(project(&h).column(b).unwrap().cell_text(0), "2.50 km");

    type_format(&mut h, "#.0%");
    click(&mut h, "OK");
    assert!(h.state().column_props.is_none());
    assert_eq!(project(&h).column(b).unwrap().cell_text(0), "250.0%");
    // The window opens again on the stored text.
    open_column_props(&mut h, "B");
    let text = h.get(By::new().role(egui::accesskit::Role::TextInput).label("Custom Format"));
    assert_eq!(text.accesskit_node().value().as_deref(), Some("#.0%"));
}

#[test]
fn axis_tick_labels_take_a_custom_format() {
    let mut h = start(vec![data_file("custom-format-axis")]);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["Format", "Axis Tick Labels", "Y Axis Tick Labels..."]);
    assert_eq!(h.state().graph_props.as_ref().expect("open").axis_tab(), Some(AxisTab::TickLabels));
    pick_display(&mut h, "Automatic", "Custom");
    type_format(&mut h, "#/4 \"pi\"");
    // Unreadable text is refused and the last format stays.
    type_format(&mut h, "#/4 \"pi");
    h.get_by_label_contains("Not used: a quote is not closed.");
    type_format(&mut h, "*4 \"V\"");
    click(&mut h, "OK");
    let graph = project(&h).graphs().next().unwrap();
    let format = graph.layers[0].y_axis.tick_format;
    assert!(matches!(format, TickFormat::Custom(f) if f.as_str() == "*4 \"V\""), "{format:?}");
}
