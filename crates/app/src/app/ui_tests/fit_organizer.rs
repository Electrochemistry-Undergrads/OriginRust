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

#[test]
fn organizer_new_function_save_preserves_existing_files_and_project() {
    let dir = save_dir("organizer-create-function");
    let startup = Startup {
        paths: vec![data_file("organizer-create-function")],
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
    let project = serde_json::to_value(h.state().doc.project()).unwrap();
    h.state_mut().apply(Action::FitOrganizer, &ctx);
    settle(&mut h);
    assert!(h.query_by_label("New Function").is_some(), "Organizer needs a New Function entry");

    click(&mut h, "New Function");
    settle(&mut h);
    click(&mut h, "Cancel");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "Cancel writes no definition");

    click(&mut h, "New Function");
    settle(&mut h);
    click(&mut h, "Save");
    settle(&mut h);
    let path = dir.join("MyFunction.FDF");
    let saved = std::fs::read_to_string(&path).expect("Save creates the function in the profile folder");
    let definition = sheaf_fit::fdf::parse_fdf(&saved).unwrap();
    assert_eq!(definition.name, "MyFunction");
    assert_eq!(definition.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    assert!(definition.to_fit_function().is_ok());
    assert!(h.query_by_label("User-defined").is_some(), "the saved definition is selected");

    click(&mut h, "New Function");
    settle(&mut h);
    click(&mut h, "Save");
    settle(&mut h);
    assert!(h.query_by_label("A function named MyFunction already exists. Choose another name.").is_some());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), saved, "creation cannot replace an existing function");
    click(&mut h, "Cancel");
    click(&mut h, "Close");

    h.state_mut().apply(Action::FitOrganizer, &ctx);
    settle(&mut h);
    click(&mut h, "User Defined");
    pause(&mut h);
    click(&mut h, "MyFunction");
    assert!(h.query_by_label(path.to_string_lossy().as_ref()).is_some(), "reopening reads the saved file");
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(serde_json::to_value(h.state().doc.project()).unwrap(), project);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
}

#[test]
fn organizer_rejects_invalid_definitions_before_creating_the_folder_and_recovers() {
    let dir = save_dir("organizer-invalid-function").join("functions");
    let startup = Startup {
        paths: vec![data_file("organizer-invalid-function")],
        fit_functions_dir: Some(dir.clone()),
        ..Default::default()
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| SheafApp::new(cc, startup));
    settle(&mut h);
    let ctx = h.ctx.clone();
    let project = serde_json::to_value(h.state().doc.project()).unwrap();
    h.state_mut().apply(Action::FitOrganizer, &ctx);
    settle(&mut h);
    click(&mut h, "New Function");
    settle(&mut h);
    {
        let draft = h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap();
        draft.name = "Calibration".into();
        draft.params = "slope=2".into();
        draft.formula = "slope*x +".into();
    }
    click(&mut h, "Save");
    settle(&mut h);
    assert!(!dir.exists(), "an invalid draft creates no folder or file");
    {
        let draft = h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap();
        assert!(draft.problem.is_some());
        assert_eq!(draft.name, "Calibration", "the draft survives a failed Save");
        draft.formula = "slope*x".into();
    }
    click(&mut h, "Save");
    settle(&mut h);
    let saved = std::fs::read_to_string(dir.join("Calibration.FDF")).unwrap();
    let definition = sheaf_fit::fdf::parse_fdf(&saved).unwrap();
    assert_eq!(definition.name, "Calibration");
    assert_eq!(definition.params[0].name, "slope");
    assert!(definition.to_fit_function().is_ok());
    assert_eq!(serde_json::to_value(h.state().doc.project()).unwrap(), project);
}
