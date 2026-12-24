//! The Peak Analyzer's integration window and quantities, fit functions, bounds and properties (T800).

use super::*;
use egui::accesskit::Role;

/// Two Gauss peaks (centres 6 and 13, standard deviations 0.4 and 0.5) on a constant 0.1, and the open window.
fn open(tag: &str) -> Harness<'static, ArgosApp> {
    let mut text = String::from("t,i\n");
    for k in 0..400 {
        let x = f64::from(k) * 0.05;
        let g = |c: f64, s: f64, a: f64| a * (-(x - c) * (x - c) / (2.0 * s * s)).exp();
        text.push_str(&format!("{x},{}\n", 0.1 + g(6.0, 0.4, 1.0) + g(13.0, 0.5, 0.6)));
    }
    let mut h = start(vec![csv_file(tag, "peaks", &text)]);
    show_window(&mut h, "Book1 - peaks.csv");
    menu_path(&mut h, &["Analysis", "Peaks and Baseline", "Peak Analyzer..."]);
    h
}

/// Scrolls the control into view and clicks it.
fn pick(h: &mut Harness<'static, ArgosApp>, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).scroll_to_me();
    settle(h);
    h.get_by_role_and_label(role, label).click();
    settle(h);
}

/// Types into the `nth` number box of this name.
fn number(h: &mut Harness<'static, ArgosApp>, label: &str, nth: usize, text: &str) {
    let node = |h: &Harness<'static, ArgosApp>| {
        let n = h.query_all_by_role_and_label(Role::SpinButton, label).nth(nth).unwrap_or_else(|| panic!("{label}"));
        n.scroll_to_me();
        n.rect().center()
    };
    node(h);
    settle(h);
    let at = node(h);
    double_click_at(h, at);
    ctrl(h, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    settle(h);
    h.key_press(egui::Key::Tab);
    settle(h);
}

fn sheet_column(h: &Harness<'static, ArgosApp>, sheet: usize, name: &str) -> Vec<f64> {
    let s = &project(h).workbooks().next().unwrap().sheets[sheet];
    let c = s.columns.iter().find(|c| c.long_name == name);
    let names: Vec<&str> = s.columns.iter().map(|c| c.long_name.as_str()).collect();
    c.unwrap_or_else(|| panic!("no {name} in {names:?}")).numeric().unwrap().to_vec()
}

#[test]
fn the_integrate_page_sets_the_window_and_the_quantities() {
    let mut h = open("pa-window");
    for _ in 0..4 {
        pick(&mut h, Role::Button, "Next");
    }
    let anchors = h.get_by_role_and_label(Role::RadioButton, "Width by Anchor Points");
    assert!(anchors.accesskit_node().is_disabled(), "the constant baseline has no anchor points");
    pick(&mut h, Role::RadioButton, "Fix Width For All Peaks");
    number(&mut h, "Left Half Width", 0, "0.5");
    let right = h.get_by_role_and_label(Role::SpinButton, "Right Half Width");
    assert!(right.accesskit_node().is_disabled(), "Same is on");
    pick(&mut h, Role::CheckBox, "Same");
    number(&mut h, "Right Half Width", 0, "1");
    pick(&mut h, Role::RadioButton, "Y=0");
    for name in ["Curve Area", "Peak Left Half Width", "Peak Right Half Width", "Peak Centroid"] {
        pick(&mut h, Role::CheckBox, name);
    }
    pick(&mut h, Role::CheckBox, "All Peaks");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());

    // One peak; the window runs from 5.5 to 7 and the area counts the 0.1 under it.
    let get = |name: &str| sheet_column(&h, 1, name);
    assert_eq!((get("Beginning X").len(), get("Area").len()), (1, 1));
    assert!((get("Beginning X")[0] - 5.5).abs() < 1e-9 && (get("Ending X")[0] - 7.0).abs() < 1e-9);
    let sigma = 0.4 * (2.0 * std::f64::consts::PI).sqrt();
    // Phi(2.5) - Phi(-1.25).
    let area = 0.15 + sigma * (0.993_790_334_674_224 - 0.105_649_773_666_855);
    assert!((get("Area")[0] - area).abs() < 1e-3, "{:?} {area}", get("Area"));
    let half = 0.4 * (2.0 * 2.0f64.ln()).sqrt();
    assert!((get("Left Half Width")[0] - half).abs() < 2e-3 && (get("Right Half Width")[0] - half).abs() < 2e-3);
    let whole = 0.1 * 19.95 + sigma + 0.6 * 0.5 * (2.0 * std::f64::consts::PI).sqrt();
    assert!((get("Curve Area")[0] - whole).abs() < 1e-6, "{:?} {whole}", get("Curve Area"));
    assert!(get("Centroid")[0] > 6.0 && get("Centroid")[0] < 6.3, "{:?}", get("Centroid"));
}

/// The window's settings of the integration do not reach a fit: that goal does not show them.
#[test]
fn the_fit_page_sets_function_bounds_and_properties() {
    let mut h = open("pa-fit-properties");
    for _ in 0..4 {
        pick(&mut h, Role::Button, "Next");
    }
    pick(&mut h, Role::CheckBox, "All Peaks");
    for _ in 0..4 {
        pick(&mut h, Role::Button, "Prev");
    }
    pick(&mut h, Role::RadioButton, "Fit Peaks");
    for _ in 0..3 {
        pick(&mut h, Role::Button, "Next");
    }
    // Find Peaks page: the width may grow by 1 % and not shrink.
    pick(&mut h, Role::ComboBox, "Preset Bounds by");
    click(&mut h, "By Percentage");
    pick(&mut h, Role::CheckBox, "Width(%)");
    number(&mut h, "Width(%)", 0, "0");
    number(&mut h, "Width(%)", 1, "1");
    pick(&mut h, Role::Button, "Next");
    pick(&mut h, Role::ComboBox, "Function");
    h.get_by_label("Lorentz").scroll_to_me();
    settle(&mut h);
    click(&mut h, "Lorentz");
    for name in ["Peak Gravity Center", "Width At(% of peak maximum)", "Resolution with Next Adjacent Peak"] {
        pick(&mut h, Role::CheckBox, name);
    }
    number(&mut h, "Width At(% of peak maximum)", 0, "20");
    pick(&mut h, Role::CheckBox, "Parameters with standard errors in a sheet of their own");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());

    let names: Vec<String> = project(&h).workbooks().next().unwrap().sheets.iter().map(|s| s.name.clone()).collect();
    let results = names.iter().position(|n| n.starts_with("PeakAnalysis")).expect("the result sheet");
    let parameters = names.iter().position(|n| n.starts_with("Peak_Parameters")).expect("the parameter sheet");
    let width = sheet_column(&h, results, "Fit FWHM");
    let found = 0.4 * (8.0 * 2.0f64.ln()).sqrt();
    assert_eq!(width.len(), 2, "all peaks are fitted");
    assert!(width[0] > 0.99 * found && width[0] < 1.012 * found, "{width:?} {found}");
    // A Lorentz is 2 times its FWHM wide at 20 % of the height, and has no centre of gravity.
    let w20 = sheet_column(&h, results, "WidthAtP (20%)");
    assert!((w20[0] / width[0] - 2.0).abs() < 1e-6, "{w20:?} {width:?}");
    assert!(sheet_column(&h, results, "Center Grvty").iter().all(|v| v.is_nan()));
    assert!(sheet_column(&h, results, "Resolution")[0] > 1.0);
    // y0, the slope and three parameters per peak.
    assert_eq!(sheet_column(&h, parameters, "Value").len(), 8);
}
