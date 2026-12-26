//! Statistics > Multivariate Analysis > Discriminant Analysis... (T778). The numbers are checked in
//! `crates/calc/tests/it/discriminant_reference.rs`; here the window and the sheets it writes.

use super::*;

#[test]
fn the_menu_runs_a_discriminant_analysis_with_cross_validation_and_test_data() {
    let mut h =
        start(vec![csv_file("discriminant", "iris", include_str!("../../../../calc/tests/data/iris_fisher.csv"))]);
    show_window(&mut h, "Book1 - iris.csv");
    // Columns A (an X column) to E: the variables, then the group.
    click_text(&mut h, "A(X1)");
    click_text_with(&mut h, "E(L)", egui::Modifiers::SHIFT);
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Multivariate Analysis", "Discriminant Analysis..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "Cross Validation");
    click(&mut h, "Predict Membership for Test Data");
    // Ticked out of order: the columns are matched in sheet order.
    for name in ["Test: D  Petal Width", "Test: B  Sepal Width", "Test: C  Petal Length", "Test: A  Sepal Length"] {
        click(&mut h, name);
    }
    // The box is below the fold of the options.
    h.get_by_label("Classification Summary Plot").scroll_to_me();
    settle(&mut h);
    click(&mut h, "Classification Summary Plot");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let sheets = &project(&h).workbooks().next().unwrap().sheets;
    let names: Vec<&str> = sheets.iter().map(|s| s.name.as_str()).collect();
    for name in ["Discrim1", "Training Result1", "Test Result1", "Canonical Scores1"] {
        assert!(names.contains(&name), "{name}: {names:?}");
    }
    let training = sheets.iter().find(|s| s.name == "Training Result1").unwrap();
    let allocated = training.columns[0].text().unwrap();
    assert_eq!(allocated[83], "virginica*", "row 84 is misclassified, as in Origin");
    assert_eq!(allocated[0], "setosa");
    let p = training.columns[3].numeric().unwrap();
    assert!((p[83] - 0.856608092).abs() < 1e-8, "{}", p[83]);
    let tested = sheets.iter().find(|s| s.name == "Test Result1").unwrap();
    assert_eq!(tested.columns[0].text().unwrap()[0], "setosa", "row 1 of the test data");
    assert_eq!(project(&h).graphs().count(), graphs_before + 2);
    assert_eq!(h.state().doc.undo_label(), Some("Discriminant analysis"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs_before);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
}

/// The group may stand first in the table: the window starts with the text column as the group, and another one can be
/// chosen in the list.
#[test]
fn the_window_takes_the_group_column_from_its_own_list() {
    // Species, then the four measurements.
    let table: String = include_str!("../../../../calc/tests/data/iris_fisher.csv")
        .lines()
        .map(|line| {
            let (values, group) = line.rsplit_once(',').unwrap();
            format!("{group},{values}\n")
        })
        .collect();
    let mut h = start(vec![csv_file("discriminant-group", "iris", &table)]);
    show_window(&mut h, "Book1 - iris.csv");
    menu_path(&mut h, &["Statistics", "Multivariate Analysis", "Discriminant Analysis..."]);
    let combo = |h: &Harness<'static, ArgosApp>, shown: &str| {
        h.query(By::new().role(egui::accesskit::Role::ComboBox).value(shown)).is_some()
    };
    // Nothing selected: the Y and Label columns, and the text column although it is the X column.
    assert!(combo(&h, "A  Species"));
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("A  Species")).click();
    settle(&mut h);
    click(&mut h, "B  Sepal Length");
    assert!(combo(&h, "B  Sepal Length"));
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("B  Sepal Length")).click();
    settle(&mut h);
    click(&mut h, "A  Species");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let sheets = &project(&h).workbooks().next().unwrap().sheets;
    let training = sheets.iter().find(|s| s.name == "Training Result1").unwrap();
    let allocated = training.columns[0].text().unwrap();
    assert_eq!(allocated[0], "setosa", "the groups are the species");
    assert_eq!(allocated[150 - 1], "virginica");
}

/// Choosing the variables with "..." after the group keeps the group of the list, ticked or not.
#[test]
fn the_column_picker_keeps_the_group_of_the_window() {
    let mut h = start(vec![csv_file(
        "discriminant-picker",
        "iris",
        include_str!("../../../../calc/tests/data/iris_fisher.csv"),
    )]);
    show_window(&mut h, "Book1 - iris.csv");
    menu_path(&mut h, &["Statistics", "Multivariate Analysis", "Discriminant Analysis..."]);
    let combo = |h: &Harness<'static, ArgosApp>, shown: &str| {
        h.query(By::new().role(egui::accesskit::Role::ComboBox).value(shown)).is_some()
    };
    assert!(combo(&h, "E  Species"));
    // Untick the group itself: only the four measurements stay ticked.
    click(&mut h, "...");
    h.query_all_by_label("E  Species").last().expect("E in the picker").click();
    settle(&mut h);
    h.query_all_by_label("OK").last().expect("the picker's OK").click();
    settle(&mut h);
    assert!(combo(&h, "E  Species"), "the group is still the species");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let sheets = &project(&h).workbooks().next().unwrap().sheets;
    let training = sheets.iter().find(|s| s.name == "Training Result1").unwrap();
    let allocated = training.columns[0].text().unwrap();
    assert_eq!(allocated[0], "setosa", "the groups are the species");
    assert_eq!(allocated[83], "virginica*");
    assert_eq!(allocated[150 - 1], "virginica");
}
