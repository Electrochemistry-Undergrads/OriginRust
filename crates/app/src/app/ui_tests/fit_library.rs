//! The fit functions of OriginLab's published reference (T780) in the windows that list the library: the Fit window,
//! Simulate Curve and the Fitting Function Organizer.

use super::*;

/// Opens the drop-down that shows `from` and chooses `to`.
fn choose(h: &mut Harness<'static, ArgosApp>, from: &str, to: &str) {
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value(from)).click();
    settle(h);
    h.get_by_label(to).scroll_to_me();
    settle(h);
    click(h, to);
    settle(h);
}

/// A dose-response curve with an asymmetry: DoseResp5P with A1 = 3, A2 = 94, LogEC50 = -5, p = 0.9, s = 1.6.
fn dose_file() -> PathBuf {
    let mut text = String::from("logdose,response\n");
    for i in 0..91 {
        let x = -9.0 + 0.1 * f64::from(i);
        let shape = 1.0 + 10f64.powf(0.9 * (-5.0 - x)) * (2f64.powf(1.0 / 1.6) - 1.0);
        text.push_str(&format!("{x},{}\n", 3.0 + 91.0 / shape.powf(1.6) + 0.01 * (37.0 * f64::from(i)).sin()));
    }
    csv_file("documented", "dose", &text)
}

#[test]
fn a_five_parameter_dose_response_is_chosen_and_fitted_in_the_fit_window() {
    let mut h = start(vec![dose_file()]);
    let before = project(&h).clone();
    menu_path(&mut h, &["Analysis", "Fitting", "Nonlinear Curve Fit..."]);
    choose(&mut h, "Peak Functions", "Dose Response");
    let (first, offered, _) = h.state().fit.as_ref().unwrap().function_for_test();
    assert_eq!(offered.len(), 15, "{offered:?}");
    if first != "DoseResp5P" {
        choose(&mut h, &first, "DoseResp5P");
    }
    let names: Vec<String> = h.state().fit.as_ref().unwrap().rows_for_test().into_iter().map(|r| r.0).collect();
    assert_eq!(names, ["A1", "A2", "LogEC50", "p", "s"]);
    click(&mut h, "Fit until converged");
    let d = h.state().fit.as_ref().unwrap();
    assert!(d.message_for_test().contains("converged"), "{} {:?}", d.message_for_test(), d.problem_for_test());
    for ((name, _, value), want) in d.rows_for_test().into_iter().zip([3.0, 94.0, -5.0, 0.9, 1.6]) {
        assert!((value - want).abs() < 0.02 * f64::abs(want), "{name} = {value}, true {want}");
    }
    click(&mut h, "Done");
    assert!(h.state().fit.is_none());
    menu(&mut h, "Edit", "Undo Fit");
    assert_eq!(project(&h), &before);
}

#[test]
fn a_function_computed_by_code_shows_its_equation_in_the_fit_window() {
    let mut h = start(vec![data_file("documented-equation")]);
    menu_path(&mut h, &["Analysis", "Fitting", "Nonlinear Curve Fit..."]);
    choose(&mut h, "Peak Functions", "Enzyme Kinetics 2");
    let (first, offered, _) = h.state().fit.as_ref().unwrap().function_for_test();
    assert_eq!(offered.len(), 55, "{offered:?}");
    choose(&mut h, &first, "CompetitiveInhibition");
    let shown = argos_fit::library::equation("CompetitiveInhibition").unwrap();
    assert!(shown.contains("Kap = Ki*(S/Km + 1)"));
    assert!(h.query_all_by_label(&shown).count() > 0, "the equation is in the window");
}

#[test]
fn simulate_curve_offers_the_added_functions_with_their_sample_values() {
    let mut h = start(vec![data_file("documented-simulate")]);
    menu_path(&mut h, &["Analysis", "Fitting", "Simulate Curve..."]);
    choose(&mut h, "Peak Functions", "Growth");
    let first = h.state().simulate.as_ref().unwrap().function_name_for_test();
    choose(&mut h, &first, "LogisticGrowth");
    let d = h.state().simulate.as_ref().unwrap();
    assert_eq!(d.values_for_test(), [621.0, 23.96, 0.2]);
    assert_eq!(d.preview_for_test(), Some(Ok(200)));
    click(&mut h, "OK");
    let made = project(&h).workbooks().last().unwrap().sheets.last().unwrap();
    let (xs, ys) = (made.columns[0].numeric().unwrap(), made.columns[1].numeric().unwrap());
    assert_eq!((xs[0], xs[199]), (0.0, 50.0));
    assert!((ys[0] - 23.96).abs() < 1e-12 && ys[199] > 610.0, "{} {}", ys[0], ys[199]);
}

#[test]
fn the_organizer_lists_the_new_categories_and_draws_their_sample_curve() {
    let mut h = start(vec![data_file("documented-organizer")]);
    show_window(&mut h, "Book1 - sample.csv");
    h.key_press(egui::Key::F9);
    settle(&mut h);
    // The new categories come after the first ones: the tree scrolls.
    h.get_by_label("Binding").scroll_to_me();
    pause(&mut h);
    click(&mut h, "Binding");
    pause(&mut h);
    h.get_by_label("OneSiteTotalDepletion").scroll_to_me();
    pause(&mut h);
    click(&mut h, "OneSiteTotalDepletion");
    assert!(h.query_by_label("V,SA,KdnM,NS,Bmax").is_some(), "the parameter names show");
    let equation = argos_fit::library::equation("OneSiteTotalDepletion").unwrap();
    assert!(h.query_by_label(&equation).is_some(), "the equation shows");
    pause(&mut h);
    click(&mut h, "Sample Curve");
    let preview = h.state().fit_organizer.as_ref().unwrap().preview_for_test();
    assert_eq!(preview, Some(("OneSiteTotalDepletion", 200)));
}
