//! Statistics > Nonparametric Tests with indexed input and the Multiple Comparisons group (T791). The mileage table is
//! the one of OriginLab's tutorial "Non-parametric Statistics Overview"; the comparisons' numbers are those of
//! `crates/calc/tests/it/reference_rank_comparisons.rs`.

use super::*;

/// A sheet of a text factor and the data.
fn cars(tag: &str) -> PathBuf {
    let groups: [(&str, &[f64]); 4] = [
        ("GMC", &[26.1, 28.4, 24.3, 26.2, 27.8, 30.6, 28.1]),
        ("Infiniti", &[32.2, 34.3, 29.5, 35.6, 32.5, 30.2]),
        ("Saab", &[24.5, 23.5, 26.4, 27.1, 29.9]),
        ("Kia", &[28.4, 34.2, 29.5, 32.2]),
    ];
    let mut text = "maker,mpg\n".to_string();
    for (name, values) in groups {
        for v in values {
            text += &format!("{name},{v}\n");
        }
    }
    csv_file(tag, "cars", &text)
}

fn column(h: &Harness<'static, ArgosApp>, name: &str) -> argos_core::Column {
    let sheet = project(h).workbooks().next().unwrap().sheets.last().unwrap();
    sheet.columns.iter().find(|c| c.long_name == name).unwrap_or_else(|| panic!("no column {name}")).clone()
}

#[test]
fn kruskal_wallis_reads_a_factor_column_and_runs_dunns_test() {
    let mut h = start(vec![cars("rank-kw")]);
    show_window(&mut h, "Book1 - cars.csv");
    menu_path(&mut h, &["Statistics", "Nonparametric Tests", "Kruskal-Wallis ANOVA..."]);
    // A text column next to one column of numbers can only be indexed data.
    assert!(has_label(&h, "Factor") && has_label(&h, "Data") && !has_label(&h, "X from"));
    click(&mut h, "Dunn's Test");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK runs and closes");
    let value = column(&h, "Value");
    assert_eq!(format!("{:.5}", value.numeric().unwrap()[0]), "12.59645");
    assert_eq!(column(&h, "Dunn comparison").text().unwrap()[0], "Infiniti GMC");
    let p = column(&h, "Prob").numeric().unwrap()[0];
    assert!((p - 0.032260150971206575).abs() < 1e-9, "Bonferroni is the default: {p}");
    // The report offers the Multiple Comparisons Plot of its pairs.
    let book = project(&h).workbooks().next().unwrap();
    assert!(project(&h).can_comparison_plot(book.id, book.sheets.len() - 1));
}

#[test]
fn the_median_test_window_offers_dunns_test_and_an_adjustment() {
    let mut h = start(vec![cars("rank-median")]);
    show_window(&mut h, "Book1 - cars.csv");
    menu_path(&mut h, &["Statistics", "Nonparametric Tests", "Mood's Median Test..."]);
    click(&mut h, "Dunn's Test");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Bonferroni")).click();
    settle(&mut h);
    h.query_all_by_label("Holm").last().expect("the choice is in the list").click();
    settle(&mut h);
    click(&mut h, "OK");
    let p = column(&h, "Prob").numeric().unwrap()[0];
    assert!((p - 0.02688345914267215).abs() < 1e-9, "{p}");
}

#[test]
fn friedman_reads_factor_data_and_subject_columns_and_runs_both_comparisons() {
    let mut text = "drug,score,who\n".to_string();
    let blocks = [[31, 27, 24], [31, 28, 18], [45, 29, 46], [21, 18, 48], [42, 36, 24], [32, 17, 40], [29, 29, 29]];
    for (who, row) in blocks.iter().enumerate() {
        for (drug, score) in ["a", "b", "c"].iter().zip(row) {
            text += &format!("{drug},{score},{}\n", who + 1);
        }
    }
    let mut h = start(vec![csv_file("rank-friedman", "blocks", &text)]);
    show_window(&mut h, "Book1 - blocks.csv");
    menu_path(&mut h, &["Statistics", "Nonparametric Tests", "Friedman ANOVA..."]);
    assert!(has_label(&h, "Factor") && has_label(&h, "Subject"));
    click(&mut h, "Dunn's Test");
    click(&mut h, "Wilcoxon-Nemenyi-McDonald-Thompson Test");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK runs and closes");
    assert_eq!(column(&h, "Dunn comparison").text().unwrap(), ["b a", "c a", "c b"]);
    assert_eq!(column(&h, "Nemenyi comparison").text().unwrap(), ["b a", "c a", "c b"]);
    assert_eq!(column(&h, "q Value").numeric().unwrap().len(), 3);
}

/// Raw stays the choice for columns of numbers, and the two-sample tests have the same input form.
#[test]
fn the_two_sample_tests_offer_indexed_input_and_start_raw_on_numbers() {
    for item in ["Mann-Whitney Test...", "Two Sample Kolmogorov-Smirnov Test..."] {
        let mut h = start(vec![data_file("rank-two")]);
        show_window(&mut h, "Book1 - sample.csv");
        menu_path(&mut h, &["Statistics", "Nonparametric Tests", item]);
        assert!(!has_label(&h, "Factor") && has_label(&h, "X from"), "{item}");
        click(&mut h, "Indexed");
        assert!(has_label(&h, "Factor") && !has_label(&h, "X from"), "{item}");
        assert!(has_label(&h, "Alternative (first group)"), "{item}");
    }
}

fn open(h: &mut Harness<'static, ArgosApp>, item: &str) {
    menu_path(h, &["Statistics", "Nonparametric Tests", item]);
    assert!(h.state().analysis.is_some(), "the window is open");
}

fn run(h: &mut Harness<'static, ArgosApp>) {
    click(h, "OK");
    assert!(h.state().analysis.is_none(), "OK runs and closes");
}

fn treatments(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    column(h, "Treatment").text().unwrap().to_vec()
}

/// A selected text column is the factor, also when another text column stands before it.
#[test]
fn the_selected_factor_is_taken_and_not_the_first_text_column() {
    let text = "name,treatment,value\np,low,1\nq,low,2\nr,low,4\ns,high,3\nt,high,5\nu,high,6\n";
    for (tag, kind) in
        [("rank-selected-kw", AnalysisKind::KruskalWallis), ("rank-selected-mw", AnalysisKind::MannWhitney)]
    {
        let mut h = start(vec![csv_file(tag, "pick", text)]);
        show_window(&mut h, "Book1 - pick.csv");
        open_analysis_on(&mut h, kind, &["B", "C"]);
        run(&mut h);
        let sheet = project(&h).workbooks().next().unwrap().sheets.last().unwrap();
        let said: Vec<&String> = sheet.columns.iter().filter_map(|c| c.text()).flatten().collect();
        assert!(said.iter().any(|s| s.contains("low")) && said.iter().any(|s| s.contains("high")), "{said:?}");
    }
}

/// Text subjects, the factor and the data of 3 treatments in 6 blocks, subjects first.
const LONG: [(&str, [i32; 3]); 6] =
    [("S1", [1, 2, 3]), ("S2", [2, 1, 3]), ("S3", [1, 3, 2]), ("S4", [1, 2, 3]), ("S5", [3, 1, 2]), ("S6", [2, 3, 1])];

/// A long table of the data of `LONG`, its columns in the order `of` writes a row.
fn long(tag: &str, head: &str, of: impl Fn(usize, &str, &str, i32) -> String) -> Harness<'static, ArgosApp> {
    let mut text = format!("{head}\n");
    for (at, (who, row)) in LONG.iter().enumerate() {
        for (drug, score) in ["a", "b", "c"].iter().zip(row) {
            text += &of(at + 1, who, drug, 10 * score + at as i32);
            text += "\n";
        }
    }
    let mut h = start(vec![csv_file(tag, "long", &text)]);
    show_window(&mut h, "Book1 - long.csv");
    h
}

#[test]
fn friedman_takes_the_selected_columns_of_a_wider_sheet() {
    let mut h = long("rank-selected-fr", "note,drug,score,who", |_, who, drug, score| {
        format!("x{drug}{who},{drug},{score},{who}")
    });
    open_analysis_on(&mut h, AnalysisKind::Friedman, &["B", "C", "D"]);
    run(&mut h);
    assert_eq!(treatments(&h).len(), 3);
    assert!(treatments(&h)[0].starts_with('a'), "{:?}", treatments(&h));
}

/// Both text columns of a long table repeat: the factor is the one with the fewer levels, wherever it stands.
#[test]
fn friedman_does_not_take_the_subjects_for_the_factor() {
    let mut h = long("rank-subject-text", "who,drug,score", |_, who, drug, score| format!("{who},{drug},{score}"));
    open(&mut h, "Friedman ANOVA...");
    run(&mut h);
    assert_eq!(treatments(&h).len(), 3, "{:?}", treatments(&h));
    // Numbers for the subjects, before the data: they are not the data.
    let mut h = long("rank-subject-number", "who,drug,score", |n, _, drug, score| format!("{n},{drug},{score}"));
    open(&mut h, "Friedman ANOVA...");
    run(&mut h);
    assert_eq!(treatments(&h).len(), 3, "{:?}", treatments(&h));
    assert_eq!(column(&h, "N").numeric().unwrap(), [6.0; 3]);
}

/// As many subjects as treatments: the roles are not clear, so nothing is guessed to be indexed.
#[test]
fn friedman_starts_raw_when_factor_and_subject_look_alike() {
    let mut text = "who,drug,score\n".to_string();
    for who in ["p", "q", "r"] {
        for (i, drug) in ["a", "b", "c"].iter().enumerate() {
            text += &format!("{who},{drug},{i}.5\n");
        }
    }
    let mut h = start(vec![csv_file("rank-alike", "alike", &text)]);
    show_window(&mut h, "Book1 - alike.csv");
    open(&mut h, "Friedman ANOVA...");
    assert!(!has_label(&h, "Factor"));
}

/// Group codes in the X column: Indexed starts with them as the factor, not with the data in both boxes.
#[test]
fn numeric_codes_in_the_first_column_become_the_factor() {
    let text = "group,value\n1,1\n1,2\n1,4\n2,3\n2,5\n2,6\n";
    let mut h = start(vec![csv_file("rank-codes", "codes", text)]);
    show_window(&mut h, "Book1 - codes.csv");
    open(&mut h, "Kruskal-Wallis ANOVA...");
    click(&mut h, "Indexed");
    run(&mut h);
    let sheet = project(&h).workbooks().next().unwrap().sheets.last().unwrap();
    assert_eq!(sheet.columns[0].text().unwrap().len(), 2);

    let mut text = "drug,score,who\n".to_string();
    for who in 1..=4 {
        for drug in 1..=3 {
            text += &format!("{drug},{},{who}\n", 10 * drug + who);
        }
    }
    let mut h = start(vec![csv_file("rank-codes-fr", "codes", &text)]);
    show_window(&mut h, "Book1 - codes.csv");
    open(&mut h, "Friedman ANOVA...");
    click(&mut h, "Indexed");
    run(&mut h);
    assert_eq!(treatments(&h).len(), 3, "{:?}", treatments(&h));
    assert_eq!(column(&h, "N").numeric().unwrap(), [4.0; 3]);
}
