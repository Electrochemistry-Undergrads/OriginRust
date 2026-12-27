//! T763: the further quantities, the weights and the variance divisor in Statistics on Columns and on Rows.
use super::*;

fn pick(h: &mut Harness<'static, ArgosApp>, from: &str, to: &str) {
    // The options scroll.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value(from)).scroll_to_me();
    h.run_steps(30);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value(from)).click();
    settle(h);
    click(h, to);
}

#[test]
fn statistics_on_columns_adds_quantities_weights_and_a_divisor() {
    let mut h = start(vec![data_file("descriptive-weights")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Statistics on Columns..."]);
    for quantity in ["Mode", "Geometric mean", "Sum of weights", "Corrected sum of squares", "Index of maximum"] {
        click(&mut h, quantity);
    }
    pick(&mut h, "No weighting", "Direct (the columns hold weights)");
    // Without a weighting range the window says what is missing and stays open.
    click(&mut h, "OK");
    assert!(h.state().analysis.is_some());
    pick(&mut h, "(none)", "C  down");
    // The list stays open for more columns: its box closes it.
    assert!(has_label(&h, "C  down"));
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("C")).click();
    settle(&mut h);
    assert!(!has_label(&h, "C  down"));
    pick(&mut h, "DF (degrees of freedom, N - 1)", "WS (sum of weights)");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let results = project(&h).workbooks().next().unwrap().sheets.last().unwrap();
    let result = |name| results.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap()[0];
    // Data 2.5, 4.5, 6.5, 8.5 with the weights 30.5, 20.5, 10.5, 0.5.
    let mean = (2.5 * 30.5 + 4.5 * 20.5 + 6.5 * 10.5 + 8.5 * 0.5) / 62.0;
    let css: f64 =
        [(2.5, 30.5), (4.5, 20.5), (6.5, 10.5), (8.5, 0.5)].map(|(x, w)| w * f64::powi(x - mean, 2)).iter().sum();
    assert_eq!((result("Sum of Weights"), result("Index of Maximum")), (62.0, 4.0));
    // No value occurs twice, so there is no mode, as in Origin.
    assert!(result("Mode").is_nan());
    assert!((result("Mean") - mean).abs() < 1e-12);
    assert!((result("Corrected Sum of Squares") - css).abs() < 1e-10);
    assert!((result("SD") - (css / 62.0).sqrt()).abs() < 1e-12);
    assert!((result("Geometric Mean") - (2.5f64 * 4.5 * 6.5 * 8.5).powf(0.25)).abs() < 1e-12);
}

#[test]
fn statistics_on_rows_offers_the_same_quantities() {
    let mut h = start(vec![data_file("descriptive-rows")]);
    show_window(&mut h, "Book1 - sample.csv");
    select_b_and_c(&mut h);
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Statistics on Rows..."]);
    click(&mut h, "Range");
    click(&mut h, "Index of minimum");
    click(&mut h, "OK");
    let named = |name| sheet(&h).columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
    assert_eq!(named("Range"), [28.0, 16.0, 4.0, 8.0]);
    assert_eq!(named("Index of Minimum"), [1.0, 1.0, 1.0, 2.0]);
}

/// T839: a sheet with a text group column `g` (one empty group cell, one missing value) and the numbers `y`.
fn grouped_file() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("argos-app-ui-groups-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    std::fs::write(&path, "g,y\na,5\nb,7.5\na,6\nb,9\na,4\nb,11\na,8\nb,\n,10\nb,3\n").unwrap();
    path
}

fn type_into(h: &mut Harness<'static, ArgosApp>, label: &str, text: &str) {
    h.get(By::new().role(egui::accesskit::Role::TextInput).label(label)).click();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.into()));
    settle(h);
}

#[test]
fn statistics_on_columns_offers_groups_extreme_values_and_the_rule() {
    let mut h = start(vec![grouped_file()]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Statistics on Columns..."]);
    pick(&mut h, "(no group)", "A  g");
    // The list stays open for more columns: its box closes it.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("A")).click();
    settle(&mut h);
    // The box is at the end of a wrapped line: scroll the options to it first.
    h.get(By::new().label("Extreme values")).scroll_to_me();
    h.run_steps(30);
    click(&mut h, "Extreme values");
    pick(&mut h, "Empirical Distribution with Averaging", "Weighted Average Right");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let book = project(&h).workbooks().next().unwrap();
    let table = book.sheets.iter().find(|s| s.columns.iter().any(|c| c.long_name == "Mean")).unwrap();
    let named = |name: &str| table.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
    assert_eq!(table.columns[1].long_name, "g");
    assert_eq!(table.columns[1].data.text_cell(0), Some("a"));
    assert_eq!(table.columns[1].data.text_cell(1), Some("b"));
    assert_eq!(named("N"), [4.0, 4.0]);
    assert_eq!(named("Mean"), [5.75, 7.625]);
    // Weighted Average Right for group a (4, 5, 6, 8): position (n + 1) / 4 = 1.25, so 0.75 * 4 + 0.25 * 5.
    assert_eq!(named("Q1")[0], 4.25);
    // The Extreme Values sheet: the two lowest and two highest of each group (n / 2 = 2).
    let extremes = book.sheets.iter().find(|s| s.name.starts_with("ExtremeValues")).unwrap();
    let column =
        |name: &str| extremes.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
    assert_eq!(column("Lowest"), [4.0, 5.0, 3.0, 7.5]);
    assert_eq!(column("Highest"), [6.0, 8.0, 9.0, 11.0]);
    assert_eq!(extremes.columns[1].data.text_cell(2), Some("b"));
}

#[test]
fn statistics_on_rows_offers_limits_percentiles_and_the_rule() {
    let mut h = start(vec![data_file("descriptive-rows")]);
    show_window(&mut h, "Book1 - sample.csv");
    select_b_and_c(&mut h);
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Statistics on Rows..."]);
    click(&mut h, "Confidence limits of the mean, level");
    type_into(&mut h, "Percentiles (%)", "10 90");
    pick(&mut h, "Empirical Distribution with Averaging", "Nearest Neighbor");
    click(&mut h, "OK");
    let named =
        |name: &str| sheet(&h).columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
    let (lower, upper, mean) = (named("Lower 95% CL of Mean"), named("Upper 95% CL of Mean"), named("Mean"));
    assert_eq!(lower.len(), 4);
    for ((l, u), m) in lower.iter().zip(&upper).zip(&mean) {
        assert!(l < m && m < u, "{l} {m} {u}");
    }
    // Two numbers per row (B and C): the nearest rule gives the smaller for P10 and the larger for P90.
    assert_eq!(named("P10"), [2.5, 4.5, 6.5, 0.5]);
    assert_eq!(named("P90"), [30.5, 20.5, 10.5, 8.5]);
}

#[test]
fn statistics_on_columns_can_combine_the_columns_into_one_dataset() {
    let mut h = start(vec![data_file("descriptive-rows")]);
    show_window(&mut h, "Book1 - sample.csv");
    select_b_and_c(&mut h);
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Statistics on Columns..."]);
    pick(&mut h, "Independent Columns", "Combined as Single Dataset");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let book = project(&h).workbooks().next().unwrap();
    let table = book.sheets.iter().find(|s| s.columns.iter().any(|c| c.long_name == "Mean")).unwrap();
    let named = |name: &str| table.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
    // One row for B and C together: 8 numbers with the sum 84, so the mean is 10.5.
    assert_eq!(table.columns[0].data.text_cell(0), Some("B, C"));
    assert_eq!(table.columns[0].data.text_cell(1), None, "one row");
    assert_eq!((named("N"), named("Sum"), named("Mean")), (vec![8.0], vec![84.0], vec![10.5]));
}
