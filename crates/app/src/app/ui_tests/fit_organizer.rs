//! Tools > Fitting Function Organizer (F9, T105, fitting.md "Fitting Function Organizer").

use super::*;

#[test]
fn f9_opens_the_organizer_and_a_function_shows_its_definition() {
    let mut h = start(vec![data_file("fit-organizer")]);
    show_window(&mut h, "Book1 - sample.csv");
    h.key_press(egui::Key::F9);
    settle(&mut h);
    assert!(h.state().fit_organizer.is_some(), "F9 opens the organizer");
    h.state_mut().fit_organizer.as_mut().unwrap().selected = Some("Gauss".into());
    settle(&mut h);
    assert!(h.query_by_label("y0,xc,w,A").is_some(), "the parameter names show");
    // Escape closes it, as the Close button does.
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.state().fit_organizer.is_none());
}

#[test]
fn sample_curve_follows_the_selected_function_without_editing_the_project() {
    let mut h = start(vec![data_file("fit-organizer-preview")]);
    show_window(&mut h, "Book1 - sample.csv");
    let revision = h.state().doc.revision();
    h.key_press(egui::Key::F9);
    settle(&mut h);
    click(&mut h, "Peak Functions");
    // Wait for the category to finish expanding before locating its rows.
    pause(&mut h);
    click(&mut h, "Gauss");
    assert_eq!(h.state().fit_organizer.as_ref().unwrap().selected.as_deref(), Some("Gauss"));
    assert!(h.state().fit_organizer.as_ref().unwrap().preview_for_test().is_none());
    pause(&mut h);
    click(&mut h, "Sample Curve");
    assert_eq!(h.state().fit_organizer.as_ref().unwrap().preview_for_test(), Some(("Gauss", 200)));
    pause(&mut h);
    click(&mut h, "GaussAmp");
    assert_eq!(h.state().fit_organizer.as_ref().unwrap().preview_for_test(), Some(("GaussAmp", 200)));
    assert_eq!(h.state().doc.revision(), revision);
}
