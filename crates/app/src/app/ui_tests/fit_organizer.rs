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

#[test]
fn organizer_edits_a_saved_expression_without_renaming_or_editing_the_project() {
    let dir = save_dir("organizer-edit-saved-expression");
    let path = dir.join("stored-calibration.fdf");
    let original = sheaf_fit::fdf::write_fdf(
        "CalibrationEdit",
        "Original calibration",
        &[("gain".into(), 2.0), ("offset".into(), 1.0)],
        "gain*x + offset",
    );
    std::fs::write(&path, &original).unwrap();
    let other_path = dir.join("OtherFunction.FDF");
    let other = sheaf_fit::fdf::write_fdf("OtherFunction", "Do not edit", &[("p".into(), 5.0)], "p*x");
    std::fs::write(&other_path, &other).unwrap();
    let startup = Startup {
        paths: vec![data_file("organizer-edit-saved-expression")],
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
    click(&mut h, "User Defined");
    pause(&mut h);
    click(&mut h, "CalibrationEdit");
    h.query_by_label("Edit Function").expect("a saved expression needs an Edit Function entry").click();
    settle(&mut h);
    {
        let draft = h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap();
        assert_eq!(draft.name, "CalibrationEdit");
        assert_eq!(draft.formula, "gain*x + offset");
        draft.description = "Cancelled change".into();
    }
    click(&mut h, "Cancel");
    settle(&mut h);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original, "Cancel preserves the existing file");

    click(&mut h, "Edit Function");
    settle(&mut h);
    {
        let draft = h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap();
        draft.description = "Updated calibration".into();
        draft.params = "gain=3, offset=4".into();
        draft.formula = "gain*x^2 + offset".into();
    }
    click(&mut h, "Save");
    settle(&mut h);
    let updated = std::fs::read_to_string(&path).unwrap();
    assert_ne!(updated, original);
    let definition = sheaf_fit::fdf::parse_fdf(&updated).unwrap();
    assert_eq!(definition.name, "CalibrationEdit");
    assert_eq!(definition.description.as_deref(), Some("Updated calibration"));
    assert_eq!(
        definition.params.iter().map(|p| (p.name.as_str(), p.initial)).collect::<Vec<_>>(),
        [("gain", Some(3.0)), ("offset", Some(4.0)),]
    );
    assert_eq!(definition.formula.as_deref(), Some("gain*x^2 + offset"));
    assert_eq!(definition.to_fit_function().unwrap().eval(&[3.0, 4.0], 2.0), 16.0);
    assert_eq!(std::fs::read_to_string(&other_path).unwrap(), other);
    assert!(!dir.join("CalibrationEdit.FDF").exists(), "editing keeps the selected filename");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no renamed copy or temporary file remains");
    click(&mut h, "Close");
    h.state_mut().apply(Action::FitOrganizer, &ctx);
    settle(&mut h);
    if h.query_by_label("CalibrationEdit").is_none() {
        click(&mut h, "User Defined");
        pause(&mut h);
    }
    click(&mut h, "CalibrationEdit");
    assert!(h.query_by_label("Updated calibration").is_some(), "reopening reads the edited definition");
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(serde_json::to_value(h.state().doc.project()).unwrap(), project);
}
#[test]
fn organizer_edit_failures_preserve_the_saved_file_and_recover_after_reopening() {
    let dir = save_dir("organizer-edit-guards");
    let path = dir.join("Guarded.FDF");
    let original = sheaf_fit::fdf::write_fdf("Guarded", "Original", &[("a".into(), 2.0)], "a*x");
    std::fs::write(&path, &original).unwrap();
    let startup = Startup {
        paths: vec![data_file("organizer-edit-guards")],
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
    click(&mut h, "User Defined");
    pause(&mut h);
    click(&mut h, "Guarded");
    click(&mut h, "Edit Function");
    settle(&mut h);
    h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap().formula = "a*x +".into();
    click(&mut h, "Save");
    settle(&mut h);
    {
        let draft = h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap();
        assert!(draft.problem.is_some(), "an invalid formula keeps the draft open");
        draft.formula = "a*x".into();
        draft.name = "Renamed".into();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    click(&mut h, "Save");
    settle(&mut h);
    assert!(h.query_by_label("Editing preserves the function name and filename.").is_some());
    assert!(!dir.join("Renamed.FDF").exists());
    {
        let draft = h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap();
        draft.name = "Guarded".into();
        draft.description = "My edit".into();
    }
    let external = sheaf_fit::fdf::write_fdf("Guarded", "External edit", &[("a".into(), 7.0)], "a*x");
    std::fs::write(&path, &external).unwrap();
    click(&mut h, "Save");
    settle(&mut h);
    assert!(
        h.query_by_label("The saved function changed. Cancel and reopen the Organizer before editing it again.")
            .is_some()
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), external, "external changes survive a stale draft");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);

    std::fs::remove_file(&path).unwrap();
    click(&mut h, "Save");
    settle(&mut h);
    assert!(h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap().problem.is_some());
    assert!(!path.exists(), "editing never recreates a missing file");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    click(&mut h, "Cancel");
    click(&mut h, "Close");

    std::fs::write(&path, &external).unwrap();
    h.state_mut().apply(Action::FitOrganizer, &ctx);
    settle(&mut h);
    if h.query_by_label("Guarded").is_none() {
        click(&mut h, "User Defined");
        pause(&mut h);
    }
    click(&mut h, "Guarded");
    click(&mut h, "Edit Function");
    settle(&mut h);
    {
        let draft = h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap();
        assert_eq!(draft.description, "External edit");
        draft.description = "Recovered edit".into();
    }
    click(&mut h, "Save");
    settle(&mut h);
    assert_eq!(
        sheaf_fit::fdf::parse_fdf(&std::fs::read_to_string(&path).unwrap()).unwrap().description.as_deref(),
        Some("Recovered edit")
    );
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(serde_json::to_value(h.state().doc.project()).unwrap(), project);
}

#[test]
fn organizer_noop_or_escape_preserves_bytes_and_unreadable_code_stays_read_only() {
    let dir = save_dir("organizer-edit-browse-only");
    let path = dir.join("Editable.FDF");
    let original = sheaf_fit::fdf::write_fdf("Editable", "Editable expression", &[("a".into(), 2.0)], "a*x");
    std::fs::write(&path, &original).unwrap();
    let imported_path = dir.join("Imported.FDF");
    // A body the reader cannot turn into an expression.
    let imported = sheaf_fit::fdf::write_fdf("Imported", "Imported expression", &[("a".into(), 3.0)], "a*x")
        .replace("y=a*x;", "for(;;) y = a*x;");
    std::fs::write(&imported_path, &imported).unwrap();
    let startup = Startup {
        paths: vec![data_file("organizer-edit-browse-only")],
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
    let revision = h.state().doc.revision();
    h.state_mut().apply(Action::FitOrganizer, &ctx);
    settle(&mut h);
    assert!(h.get_by_label("Edit Function").accesskit_node().is_disabled());
    click(&mut h, "Peak Functions");
    pause(&mut h);
    click(&mut h, "Gauss");
    assert!(h.get_by_label("Edit Function").accesskit_node().is_disabled(), "built-ins are browse-only");
    click(&mut h, "User Defined");
    pause(&mut h);
    click(&mut h, "Imported");
    assert!(h.query_by_label("Imported expression").is_some(), "an imported definition remains browsable");
    assert!(
        h.get_by_label("Edit Function").accesskit_node().is_disabled(),
        "code that cannot be read cannot be edited"
    );
    click(&mut h, "Editable");
    assert!(!h.get_by_label("Edit Function").accesskit_node().is_disabled());
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    click(&mut h, "Edit Function");
    settle(&mut h);
    click(&mut h, "Save");
    settle(&mut h);
    assert!(h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().is_none());
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        modified,
        "an unchanged Save performs no replacement"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    click(&mut h, "Edit Function");
    settle(&mut h);
    h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap().description =
        "Discard on Escape".into();
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.state().fit_organizer.is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    assert_eq!(std::fs::read_to_string(&imported_path).unwrap(), imported);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(serde_json::to_value(h.state().doc.project()).unwrap(), project);
}

/// T742: a definition with bounds, a fixed parameter, comments, temporaries, derived parameters and start code.
#[test]
fn organizer_edits_an_imported_definition_inside_its_own_text() {
    let dir = save_dir("organizer-edit-in-place");
    let path = dir.join("Decay.FDF");
    let original = "[General Information]\r\nFunction Name=Decay\r\nBrief Description=Old\t; list text\r\n\
[Fitting Parameters]\r\nNames=y0,A,t\r\nLower Bounds=--,--,0.0(X,ON)\r\nInitial Values=0(F),--(V),1(V)\r\n\
[Formula]\r\n// note\r\ndouble u = x/t;\r\nf = y0 + A*exp(-u);\r\n\r\n\
[Parameters Initialization]\r\nstart( x_y_curve );\r\n[Independent Variables]\r\nx=\r\n\
[Dependent Variables]\r\nf=\r\n[Derived Parameters]\r\nk = 1/t;\r\n";
    std::fs::write(&path, original).unwrap();
    let startup = Startup {
        paths: vec![data_file("organizer-edit-in-place")],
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
    click(&mut h, "User Defined");
    pause(&mut h);
    click(&mut h, "Decay");
    click(&mut h, "Edit Function");
    settle(&mut h);
    assert!(h.query_by_label("f =").is_some(), "the file's dependent variable");

    // Renaming a parameter would break the file's other parts: refused, the file stays.
    {
        let d = h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap();
        assert_eq!((d.params.as_str(), d.formula.as_str()), ("y0=0, A, t=1", "y0 + A*exp(-(x/t))"));
        d.params = "y0=0, B, t=1".into();
    }
    click(&mut h, "Save");
    settle(&mut h);
    assert!(h.query_by_label("Keep the parameters y0, A, t in this order.").is_some());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

    {
        let d = h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap();
        d.params = "y0=0, A=2.5, t=1".into();
        d.description = "New".into();
    }
    click(&mut h, "Save");
    settle(&mut h);
    let first = original.replace("=Old\t", "=New\t").replace("0(F),--(V)", "0(F),2.5(V)");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first, "only the two values changed");
    assert!(h.query_by_label("New").is_some(), "the saved definition is shown");

    click(&mut h, "Edit Function");
    settle(&mut h);
    h.state_mut().fit_organizer.as_mut().unwrap().new_function_for_test().unwrap().formula = "y0 + A*x/t".into();
    click(&mut h, "Save");
    settle(&mut h);
    let code = "// note\r\ndouble u = x/t;\r\nf = y0 + A*exp(-u);";
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first.replace(code, "f = y0 + A*x/t;"));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    assert_eq!(serde_json::to_value(h.state().doc.project()).unwrap(), project);
}
