//! Statistics > Descriptive Statistics > Cross Tabulation... (T772): the layer variable's tables, the branch Measures of
//! Association and the contingency table layout. The numbers are those of
//! `crates/calc/tests/it/crosstab_association_reference.rs`.

use super::*;

fn open(h: &mut Harness<'static, ArgosApp>, window: &str) {
    show_window(h, window);
    menu_path(h, &["Statistics", "Descriptive Statistics", "Cross Tabulation..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
}

/// A tab of the window, not the menu of the same name.
fn tab(h: &mut Harness<'static, ArgosApp>, name: &str) {
    h.query_all_by_label(name).last().expect("the tab").click();
    settle(h);
}

/// Opens the list that shows "(none)" for the `n`th time and ticks or chooses `wanted`.
fn choose(h: &mut Harness<'static, ArgosApp>, n: usize, wanted: &str) {
    h.query_all(By::new().role(egui::accesskit::Role::ComboBox).value("(none)")).nth(n).expect("the list").click();
    settle(h);
    h.query_all_by_label(wanted).last().expect("the choice is in the list").click();
    settle(h);
}

/// The number beside `row` in the block of the newest sheet named by `names`, in the layer `layer` ("" without).
fn at(h: &Harness<'static, ArgosApp>, layer: &str, names: &str, row: &str, value: &str) -> f64 {
    let sheet = project(h).workbooks().next().unwrap().sheets.last().unwrap();
    let c = sheet.columns.iter().position(|c| c.long_name == names).unwrap_or_else(|| panic!("no block {names}"));
    let labels = sheet.columns[c].text().unwrap();
    let i = (0..labels.len())
        .find(|&i| labels[i] == row && (layer.is_empty() || sheet.columns[c - 1].text().unwrap()[i] == layer))
        .unwrap_or_else(|| panic!("no {layer} {row}"));
    sheet.columns[c..].iter().find(|c| c.long_name == value).unwrap().numeric().unwrap()[i]
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want.abs(), "{got} is not {want}");
}

#[test]
fn a_layer_gives_its_own_tables_and_the_ticked_measures() {
    // Counts [[12, 5, 2], [3, 9, 8]] in layer u and [[21, 5, 0], [10, 15, 1]] in v.
    let mut rows = String::new();
    for (layer, t) in [("u", [[12, 5, 2], [3, 9, 8]]), ("v", [[21, 5, 0], [10, 15, 1]])] {
        for (i, a) in ["1", "2"].iter().enumerate() {
            for (j, b) in ["1", "2", "3"].iter().enumerate() {
                rows += &format!("{a},{b},{},{layer}\n", t[i][j]);
            }
        }
    }
    let mut h = start(vec![csv_file("crosstab-layers", "layers", &rows)]);
    open(&mut h, "Book1 - layers.csv");
    choose(&mut h, 0, "C");
    choose(&mut h, 0, "D");
    tab(&mut h, "Statistics");
    click(&mut h, "Contribution to Chi-Square");
    tab(&mut h, "Tests");
    click(&mut h, "Gamma");
    click(&mut h, "Cramer's V");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let measure = |row: &str, value: &str| at(&h, "D = u", "Measure of Association", row, value);
    close(measure("Gamma", "Estimate"), 0.7243816254416961);
    close(measure("Gamma", "SE"), 0.19126185819400863);
    close(measure("Gamma", "Asymptotic SE"), 0.14894654495661904);
    close(measure("Cramer's V", "Estimate"), 0.5094962867042444);
    close(at(&h, "D = u", "Statistic", "Pearson Chi-Square", "Value"), 10.12387218045113);
    assert!(at(&h, "D = Total", "Statistic", "Pearson Chi-Square", "Value") > 10.2);
    let sheet = project(&h).workbooks().next().unwrap().sheets.last().unwrap();
    let names = sheet.columns.iter().find(|c| c.long_name == "Measure of Association").unwrap();
    assert_eq!(names.text().unwrap(), ["Cramer's V", "Gamma"].repeat(3), "two measures in three tables");
    let (_, parts) = result_column(&h, "Contribution to Chi-Square");
    close(parts[..6].iter().sum(), 10.12387218045113);
    // The first layer, the second and the total, in rows of two levels and a total.
    let (_, total) = result_column(&h, "Total");
    assert_eq!(total, [19.0, 20.0, 39.0, 26.0, 26.0, 52.0, 45.0, 46.0, 91.0]);
}

#[test]
fn all_measures_switches_the_branch() {
    let mut h = start(vec![csv_file("crosstab-all", "all", "x,u\ny,v\nx,u\ny,v\nx,v\ny,u\n")]);
    open(&mut h, "Book1 - all.csv");
    tab(&mut h, "Tests");
    click(&mut h, "All measures");
    click(&mut h, "Apply");
    let count = |h: &Harness<'static, ArgosApp>| {
        let sheet = project(h).workbooks().next().unwrap().sheets.last().unwrap();
        sheet.columns.iter().find(|c| c.long_name == "Measure of Association").map_or(0, |c| c.data.len())
    };
    assert_eq!(count(&h), 15);
    // Counts 2 1 / 1 2: phi 1/3.
    close(at(&h, "", "Measure of Association", "Phi", "Estimate"), 1.0 / 3.0);
    click(&mut h, "All measures");
    click(&mut h, "OK");
    assert_eq!(count(&h), 0, "without the measures the block is gone");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 2, "the earlier sheet was replaced");
}

#[test]
fn a_contingency_table_is_read_from_columns_of_counts() {
    let mut h = start(vec![csv_file("crosstab-counts", "counts", "p,12,5,2\nq,3,9,8\n")]);
    open(&mut h, "Book1 - counts.csv");
    click(&mut h, "Contingency Table");
    assert!(has_label(&h, "Row Factor") && !has_label(&h, "Column variable") && !has_label(&h, "Frequencies"));
    // B alone is no table: the window stays open and says what is missing.
    click(&mut h, "OK");
    assert!(h.state().analysis.is_some(), "one column of counts is refused");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("B")).click();
    settle(&mut h);
    for column in ["D", "C"] {
        h.query_all_by_label(column).last().expect("the column is in the list").click();
        settle(&mut h);
    }
    // A click beside the list closes it.
    h.query_all_by_label("Input").last().expect("the tab").click();
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    close(at(&h, "", "Statistic", "Pearson Chi-Square", "Value"), 10.12387218045113);
    // The columns keep the order of the sheet, not that of the clicks.
    let sheet = project(&h).workbooks().next().unwrap().sheets.last().unwrap();
    let names: Vec<&str> = sheet.columns[..5].iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["A \\ Counts", "B", "C", "D", "Total"]);
}
