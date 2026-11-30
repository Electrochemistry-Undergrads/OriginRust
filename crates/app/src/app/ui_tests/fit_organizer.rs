//! Tools > Fitting Function Organizer (F9, T105, fitting.md "Fitting Function Organizer").

use super::*;

#[test]
fn f9_opens_the_organizer_and_a_function_shows_its_definition() {
    let mut h = start(vec![data_file("fit-organizer")]);
    show_window(&mut h, "Book1 - sample.csv");
    h.key_press(egui::Key::F9);
    settle(&mut h);
    assert!(h.state().fit_organizer.is_some(), "F9 opens the organizer");
    click(&mut h, "Peak Functions");
    pause(&mut h);
    click(&mut h, "Gauss");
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
    assert!(h.state().fit_organizer.as_ref().unwrap().preview_for_test().is_none());
    pause(&mut h);
    click(&mut h, "Sample Curve");
    assert_eq!(h.state().fit_organizer.as_ref().unwrap().preview_for_test(), Some(("Gauss", 200)));
    pause(&mut h);
    click(&mut h, "GaussAmp");
    assert_eq!(h.state().fit_organizer.as_ref().unwrap().preview_for_test(), Some(("GaussAmp", 200)));
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn the_organizer_browses_functions_saved_by_the_builder() {
    let dir = save_dir("organizer-user-functions");
    let startup = Startup {
        paths: vec![data_file("organizer-user-functions")],
        fit_functions_dir: Some(dir.clone()),
        ..Default::default()
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| SheafApp::new(cc, startup));
    settle(&mut h);
    let ctx = h.ctx.clone();
    let revision = h.state().doc.revision();
    h.state_mut().apply(Action::FitBuilder, &ctx);
    settle(&mut h);
    {
        let builder = h.state_mut().fit_builder.as_mut().unwrap();
        builder.name = "UserSlope".into();
        builder.description = "Calibration slope".into();
        builder.params = "slope=2".into();
        builder.formula = "slope*x".into();
    }
    click(&mut h, "Save");
    let path = dir.join("UserSlope.FDF");
    let saved = std::fs::read_to_string(&path).unwrap();
    click(&mut h, "Close");

    std::fs::write(dir.join("Broken.fdf"), "no function definition").unwrap();
    h.state_mut().apply(Action::FitOrganizer, &ctx);
    settle(&mut h);
    click(&mut h, "User Defined");
    pause(&mut h);
    h.query_by_label("UserSlope").expect("the saved function is listed").click();
    settle(&mut h);

    assert!(h.query_by_label("Broken").is_none());
    for value in ["User-defined", "Calibration slope", "slope"] {
        assert!(h.query_by_label(value).is_some(), "{value}");
    }
    assert!(h.query_by_label(path.to_string_lossy().as_ref()).is_some());
    assert!(h.get_by_label("Sample Curve").accesskit_node().is_disabled());
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(std::fs::read_to_string(path).unwrap(), saved);
}
