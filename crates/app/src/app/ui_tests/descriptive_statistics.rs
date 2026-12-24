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
    assert_eq!((result("Sum of Weights"), result("Mode"), result("Index of Maximum")), (62.0, 2.5, 4.0));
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
