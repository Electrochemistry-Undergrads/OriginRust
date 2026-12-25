//! Statistics > Nonparametric Tests with indexed input and the Multiple Comparisons group (T791). The mileage table is
//! the one of OriginLab's tutorial "Non-parametric Statistics Overview"; the comparisons' numbers are those of
//! `crates/calc/tests/reference_rank_comparisons.rs`.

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
