//! Worksheet and Analysis > Data Manipulation > Reduce by Group (T801). The date-time example is the one printed on
//! OriginLab's page of `reducexy`.

use super::*;

fn open(h: &mut Harness<'static, ArgosApp>, column: &str) {
    open_analysis_on(h, AnalysisKind::ReduceByGroup, &[column]);
}

fn pick(h: &mut Harness<'static, ArgosApp>, field: &str, value: &str) {
    let at = h.query_all_by_label(field).last().expect("the list exists").rect().center();
    click_at(h, at);
    settle(h);
    h.query_all_by_label(value).last().expect("the choice is in the list").click();
    settle(h);
}

/// Unticks the Auto box in the row of `field` and types `value` there.
fn fill(h: &mut Harness<'static, ArgosApp>, field: &str, value: &str) {
    let at = h.query_all_by_label(field).last().expect("the field exists").rect().center();
    let auto = h
        .query_all_by_label("Auto")
        .map(|n| n.rect().center())
        .filter(|c| (c.y - at.y).abs() < 8.0)
        .min_by(|a, b| (a.x - at.x).abs().total_cmp(&(b.x - at.x).abs()))
        .expect("the Auto box of the row");
    click_at(h, auto);
    settle(h);
    type_at(h, at, value);
}

/// Replaces the text of the number field at `at`.
fn type_at(h: &mut Harness<'static, ArgosApp>, at: egui::Pos2, value: &str) {
    double_click_at(h, at);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(value.into()));
    h.key_press(egui::Key::Enter);
    settle(h);
}

fn result(h: &Harness<'static, ArgosApp>, long_name: &str) -> argos_core::Column {
    let sheet = project(h).workbooks().next().unwrap().sheet();
    sheet.columns.iter().find(|c| c.long_name == long_name).unwrap_or_else(|| panic!("no {long_name}")).clone()
}

#[test]
fn the_printed_example_by_hours_from_the_worksheet_menu() {
    let times = [
        "01:05:30", "01:30:30", "01:59:30", "02:02:30", "02:27:30", "02:36:30", "02:55:30", "03:25:30", "03:53:30",
        "04:22:30", "04:31:30", "04:40:30", "05:49:30", "05:59:30", "06:01:30", "07:00:00",
    ];
    let mut text = "t,v\n".to_string();
    for (i, t) in times.iter().enumerate() {
        text += &format!("2022-02-02 {t},{}\n", i + 1);
    }
    let mut h = start(vec![csv_file("reducexy", "times", &text)]);
    show_window(&mut h, "Book1 - times.csv");
    menu_path(&mut h, &["Worksheet", "Reduce by Group..."]);
    assert!(h.state().analysis.is_some(), "the item opens its window");
    h.get_by_label("Input Number of Points: 16, Output Number of Points: 4");
    pick(&mut h, "SubGroup Method", "By X Increment");
    fill(&mut h, "X Increment", "1 hour");
    pick(&mut h, "Merged X by", "Subgroup Beginning");
    fill(&mut h, "X Start", "2022-02-02 01:00:00");
    h.get_by_label("Input Number of Points: 16, Output Number of Points: 7");
    click(&mut h, "Preview");
    let (rx, ry) = h.state().analysis.as_ref().unwrap().preview_result().expect("a preview");
    assert_eq!(ry, [2.5, 6.0, 8.5, 11.0, 14.0, 16.0, 0.0]);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Reduce by group"));
    let (x, y) = (result(&h, "ReducedX1"), result(&h, "ReducedY1"));
    assert_eq!(x.numeric().unwrap(), rx);
    assert_eq!(y.numeric().unwrap(), ry);
    let source = project(&h).workbooks().next().unwrap().sheet().columns[0].format;
    assert!(source.is_date_time() && x.format == source, "dates stay dates");
    // The same with Binning X.
    open(&mut h, "B");
    pick(&mut h, "SubGroup Method", "By X Increment");
    pick(&mut h, "Divide XY by", "Binning X");
    fill(&mut h, "X Increment", "60 min");
    pick(&mut h, "Merged X by", "Subgroup Beginning");
    fill(&mut h, "X Start", "2022-02-02 01:00:00");
    click(&mut h, "OK");
    assert_eq!(result(&h, "ReducedY2").numeric().unwrap(), [2.0, 5.5, 8.5, 11.0, 13.5, 15.0, 16.0]);
}

#[test]
fn a_reference_column_and_an_auto_run_that_follows_it() {
    let text = "x,v,dose\n1,10,low\n2,20,high\n3,30,low\n4,40,high\n";
    let mut h = start(vec![csv_file("reducexy-ref", "ref", text)]);
    open(&mut h, "B");
    pick(&mut h, "SubGroup Method", "By Reference Column(s)");
    click(&mut h, "OK");
    let problem = h.state().analysis.as_ref().expect("the window stays open").problem().unwrap_or_default().to_string();
    assert!(problem.contains("reference column"), "{problem}");
    h.query_all_by_label_contains("dose").last().expect("the box of the column").click();
    settle(&mut h);
    pick(&mut h, "Merged Y by", "Max");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Manual")).click();
    settle(&mut h);
    click(&mut h, "Auto");
    click(&mut h, "OK");
    assert_eq!(result(&h, "ReducedX1").numeric().unwrap(), [2.0, 3.0]);
    assert_eq!(result(&h, "ReducedY1").numeric().unwrap(), [30.0, 40.0]);
    assert_eq!(result(&h, "ReducedY1").comments, "Reduction with Max of \"v\"");
    let sheet = project(&h).workbooks().next().unwrap().sheet().clone();
    let info = &sheet.columns[5];
    assert_eq!(
        (info.long_name.as_str(), info.data.text_cell(0), info.data.text_cell(1)),
        ("dose", Some("low"), Some("high"))
    );
    // The dose of the first row changes: the groups follow.
    let dose = column_id(&h, "C");
    let values = ["high", "high", "low", "high"].map(String::from).to_vec();
    let edit = |p: &mut argos_core::Project| -> Result<(), String> {
        p.column_mut(dose).unwrap().data = argos_core::ColumnData::text(values);
        Ok(())
    };
    h.state_mut().doc.edit("Edit", edit).unwrap();
    settle(&mut h);
    assert_eq!(result(&h, "ReducedY1").numeric().unwrap(), [40.0, 30.0]);
}

#[test]
fn groups_by_number_and_the_options_that_do_not_fit() {
    let mut h = start(vec![data_file("reducexy-groups")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Data Manipulation", "Reduce by Group..."]);
    click(&mut h, "Cancel");
    open(&mut h, "B");
    pick(&mut h, "SubGroup Method", "By Number of Groups");
    fill(&mut h, "Groups", "2");
    pick(&mut h, "Merged X by", "Subgroup Center");
    // t = 1..4 and up = 2.5, 4.5, 6.5, 8.5: two ranges 1.5 wide.
    h.get_by_label("Input Number of Points: 4, Output Number of Points: 2");
    // A centre belongs to X ranges; Every N Points goes back to the average.
    pick(&mut h, "SubGroup Method", "Every N Points");
    fill(&mut h, "N", "3");
    pick(&mut h, "Merged Y by", "Sum");
    click(&mut h, "OK");
    assert_eq!(result(&h, "ReducedX1").numeric().unwrap(), [2.0, 4.0]);
    assert_eq!(result(&h, "ReducedY1").numeric().unwrap(), [13.5, 8.5]);
}

/// The Auto values and the numbers of points are those of the rows the window is set to use.
#[test]
fn part_of_the_rows_changes_the_automatic_values() {
    let text: String =
        std::iter::once("x,v\n".to_string()).chain((0..100).map(|i| format!("{i},{}\n", i * 2))).collect();
    let mut h = start(vec![csv_file("reducexy-rows", "rows", &text)]);
    open(&mut h, "B");
    pick(&mut h, "SubGroup Method", "By Number of Groups");
    pick(&mut h, "Divide XY by", "Binning X");
    pick(&mut h, "Merged X by", "Subgroup End");
    h.get_by_label("Input Number of Points: 100, Output Number of Points: 20");
    click(&mut h, "From row");
    settle(&mut h);
    let row = h.query_all_by_label("From row").last().unwrap().rect().center().y;
    let to = h.query_all_by_label("to").map(|n| n.rect()).find(|r| (r.center().y - row).abs() < 8.0).unwrap();
    type_at(&mut h, egui::pos2(to.right() + 20.0, row), "50");
    h.get_by_label("Input Number of Points: 50, Output Number of Points: 10");
    // Unticking Auto keeps the value of these rows, so the result does not change.
    let row = h.query_all_by_label("X End").last().unwrap().rect().center().y;
    let auto = h.query_all_by_label("Auto").map(|n| n.rect().center()).find(|c| (c.y - row).abs() < 8.0).unwrap();
    click_at(&mut h, auto);
    settle(&mut h);
    click(&mut h, "OK");
    let x = result(&h, "ReducedX1");
    let x = x.numeric().unwrap();
    assert_eq!(x.len(), 10);
    assert!((x[9] - 49.0).abs() < 1e-12, "{x:?}");
}
