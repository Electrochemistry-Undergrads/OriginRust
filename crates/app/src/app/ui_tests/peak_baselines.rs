//! The Peak Analyzer's Baseline Modes XPS, Straight Line and Min&Max (T781).

use super::*;
use egui::accesskit::Role;

/// A peak at 288 on its own Shirley background (0.3 of its area below each X) over 2, 201 rows from 280.
fn spectrum() -> (String, Vec<f64>) {
    let (mut text, mut below, mut last) = (String::from("x,y\n"), 0.0, 0.0);
    let mut background = Vec::new();
    for k in 0..201 {
        let x = 280.0 + f64::from(k) * 0.1;
        let peak = 10.0 * (-(x - 288.0) * (x - 288.0) / 0.5).exp();
        below += 0.3 * 0.05 * (peak + last);
        last = peak;
        background.push(below);
        text.push_str(&format!("{x},{}\n", 2.0 + peak + below));
    }
    (text, background)
}

fn combo(h: &mut Harness<'static, ArgosApp>, shown: &str, entry: &str) {
    h.get(By::new().role(Role::ComboBox).value(shown)).scroll_to_me();
    settle(h);
    h.get(By::new().role(Role::ComboBox).value(shown)).click();
    settle(h);
    h.get_all_by_label(entry).last().unwrap().click();
    settle(h);
}

/// Unticks the `n`th Auto box of the page and types `value` in the box that appears.
fn type_value(h: &mut Harness<'static, ArgosApp>, n: usize, value: &str) {
    h.get_all(By::new().role(Role::CheckBox).label("Auto")).nth(n).unwrap().scroll_to_me();
    settle(h);
    h.get_all(By::new().role(Role::CheckBox).label("Auto")).nth(n).unwrap().click();
    settle(h);
    h.query_all_by_role(Role::SpinButton).last().expect("the number box").click();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(value.into()));
    h.key_press(egui::Key::Tab);
    settle(h);
}

/// Picks a goal; the last ones can lie below the visible part of the window.
fn choose_goal(h: &mut Harness<'static, ArgosApp>, goal: &str) {
    h.get_by_label(goal).scroll_to_me();
    settle(h);
    click(h, goal);
    assert!(label_containing(h, &format!("Goal - {goal}")), "the goal is {goal}");
}

/// Opens the Peak Analyzer on the spectrum, with `goal`, at its Baseline Mode page.
fn analyzer(tag: &str, goal: &str) -> (Harness<'static, ArgosApp>, Vec<f64>) {
    let (text, background) = spectrum();
    let mut h = start(vec![csv_file(tag, "xps", &text)]);
    show_window(&mut h, "Book1 - xps.csv");
    menu_path(&mut h, &["Analysis", "Peaks and Baseline", "Peak Analyzer..."]);
    choose_goal(&mut h, goal);
    click(&mut h, "Next");
    (h, background)
}

fn last_column(h: &Harness<'static, ArgosApp>) -> (String, Vec<f64>) {
    let b = project(h).workbooks().next().unwrap();
    let c = b.sheets[0].columns.last().unwrap();
    (c.long_name.clone(), c.numeric().unwrap().to_vec())
}

#[test]
fn an_xps_baseline_is_created_from_its_controls() {
    let (mut h, background) = analyzer("pa-xps", "Create Baseline");
    combo(&mut h, "User Defined", "XPS");
    // The Auto boxes show the ends of the data.
    assert!(has_label(&h, "Row 1") && has_label(&h, "Final Height"));
    assert!(label_containing(&h, "201"), "Row 2 is the last row");
    click(&mut h, "OK");
    let (name, base) = last_column(&h);
    assert_eq!(name, "Baseline_Data Y1");
    assert!(base.iter().zip(&background).all(|(a, b)| (a - b).abs() < 1e-8), "from 0, as Origin writes it");

    // Tougaard with a typed Adjustable Parameter, put under the data.
    menu_path(&mut h, &["Analysis", "Peaks and Baseline", "Peak Analyzer..."]);
    choose_goal(&mut h, "Create Baseline");
    click(&mut h, "Next");
    combo(&mut h, "User Defined", "XPS");
    combo(&mut h, "Shirley", "Tougaard");
    combo(&mut h, "Final Height", "Adjustable Parameter");
    type_value(&mut h, 2, "2866");
    let snap = "Baseline under the data (add the Final Height)";
    h.get_by_label(snap).scroll_to_me();
    settle(&mut h);
    click(&mut h, snap);
    combo(&mut h, "the lower end", "low X (binding energy)");
    click(&mut h, "OK");
    let (x, y, base) = {
        let b = project(&h).workbooks().next().unwrap();
        let c = |i: usize| b.sheets[0].columns[i].numeric().unwrap().to_vec();
        // The newest baseline goes next to the data.
        assert_eq!(b.sheets[0].columns[2].long_name, "Baseline_Data Y2");
        (c(0), c(1), c(2))
    };
    let o = argos_calc::xps::XpsOptions {
        method: argos_calc::xps::XpsMethod::TougaardParameter { parameter: Some(2866.0) },
        snap: true,
        start: argos_calc::xps::XpsStart::LowX,
        ..Default::default()
    };
    assert_eq!(base, argos_calc::xps::xps_baseline(&x, &y, &o).unwrap().baseline);
}

#[test]
fn the_straight_line_takes_a_typed_intercept_and_slope() {
    let (mut h, _) = analyzer("pa-line", "Fit Peaks");
    combo(&mut h, "Constant", "Straight Line");
    type_value(&mut h, 0, "-1");
    type_value(&mut h, 1, "0.01");
    let tool = h.state().analysis.as_ref().unwrap().repeat_tool().unwrap().0;
    let argos_core::analysis::Tool::PeakChain(spec) = tool else { panic!("the peak chain") };
    assert!(spec.fit.is_some(), "the goal is Fit Peaks");
    use argos_core::analysis::ChainBaseline;
    assert_eq!(spec.chain.baseline, ChainBaseline::Line { intercept: Some(-1.0), slope: Some(0.01) });
    // Auto again gives the line through the ends.
    for _ in 0..2 {
        let boxes: Vec<_> = h
            .get_all(By::new().role(Role::CheckBox).label("Auto"))
            .map(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
            .collect();
        let off = boxes.iter().position(|t| !t).expect("a typed value");
        h.get_all(By::new().role(Role::CheckBox).label("Auto")).nth(off).unwrap().click();
        settle(&mut h);
    }
    let tool = h.state().analysis.as_ref().unwrap().repeat_tool().unwrap().0;
    let argos_core::analysis::Tool::PeakChain(spec) = tool else { panic!("the peak chain") };
    assert_eq!(spec.chain.baseline, ChainBaseline::EndPoints);
}

#[test]
fn min_max_is_offered_by_find_and_integrate_peaks() {
    let (mut h, _) = analyzer("pa-minmax", "Fit Peaks");
    h.get(By::new().role(Role::ComboBox).value("Constant")).click();
    settle(&mut h);
    assert!(has_label(&h, "XPS") && !has_label(&h, "Min&Max"));
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    if h.state().analysis.is_none() {
        menu_path(&mut h, &["Analysis", "Peaks and Baseline", "Peak Analyzer..."]);
    } else {
        click(&mut h, "Prev");
    }
    choose_goal(&mut h, "Find Peaks");
    click(&mut h, "Next");
    combo(&mut h, "Constant", "Min&Max");
    click(&mut h, "OK");
    let (name, base) = last_column(&h);
    assert_eq!(name, "Baseline of y (negative peaks)");
    let b = project(&h).workbooks().next().unwrap();
    let top = b.sheets[0].columns[1].numeric().unwrap().iter().copied().fold(f64::MIN, f64::max);
    assert_eq!(base[0], top, "the maximum of the data");
}

#[test]
fn min_max_integrates_peaks_from_both_levels() {
    let (mut h, _) = analyzer("pa-minmax-area", "Integrate Peaks");
    combo(&mut h, "Constant", "Min&Max");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let data = b.sheets[0].columns[1].numeric().unwrap();
    let (lo, hi) = data.iter().fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let plot = b.sheets.iter().find(|s| s.name == "Plot_Data1").expect("Origin's sheets of this goal");
    assert_eq!(plot.columns[1].numeric().unwrap(), [lo, lo]);
    assert_eq!(plot.columns[3].numeric().unwrap(), [hi, hi]);
}
