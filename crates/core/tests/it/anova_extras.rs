//! T773 through `Project::analyze`: the added blocks of the one-way and two-way ANOVA, the indexed input, and Welch's
//! ANOVA with its Multiple Comparisons Plot. The numbers are those of `crates/calc/tests/it/anova_variance_reference.rs`.

use argos_core::analysis::{
    AnalysisError, AnovaExtras, AnovaSpec, EqualVarianceTest, MAX_COMPARED_LEVELS, MeansComparison, OutputTarget,
    Request, RowRange, Tool, TwoWayAnovaSpec,
};
use argos_core::compplot::{ComparisonPlotOptions, read_pairs};
use argos_core::{ColumnData, ColumnId, Designation, Project, WindowId};

const GROUPS: [&[f64]; 4] = [
    &[4.1, 5.3, 3.8, 4.9, 6.2],
    &[7.4, 9.9, 4.2, 12.1, 8.8, 6.0, 10.7],
    &[5.0, 5.4, 5.1],
    &[2.2, 8.9, 14.3, 6.6, 0.7, 11.8, 3.9, 9.5],
];
const NAMES: [&str; 4] = ["oak", "ash", "elm", "fir"];

fn add(p: &mut Project, book: WindowId, name: &str, data: ColumnData) -> ColumnId {
    let id = p.add_column(book, 0, Designation::Y, data).unwrap();
    p.column_mut(id).unwrap().long_name = name.into();
    id
}

/// One column per group, and the same numbers as a factor column and a data column, the groups row by row in turn.
fn raw() -> (Project, WindowId, Vec<ColumnId>) {
    let mut p = Project::new();
    let book = p.add_workbook("raw");
    let ids = GROUPS.iter().zip(NAMES).map(|(g, n)| add(&mut p, book, n, ColumnData::numeric(g.to_vec()))).collect();
    (p, book, ids)
}

fn indexed_rows() -> (Vec<String>, Vec<f64>) {
    let (mut level, mut y) = (Vec::new(), Vec::new());
    for row in 0..8 {
        for (g, name) in GROUPS.iter().zip(NAMES) {
            if let Some(v) = g.get(row) {
                level.push(name.to_string());
                y.push(*v);
            }
        }
    }
    (level, y)
}

fn indexed() -> (Project, WindowId, Vec<ColumnId>) {
    let (mut level, mut y) = indexed_rows();
    // A row without a level and one without a number are left out.
    level.extend([String::new(), "oak".to_string()]);
    y.extend([99.0, f64::NAN]);
    let mut p = Project::new();
    let book = p.add_workbook("indexed");
    let ids =
        vec![add(&mut p, book, "tree", ColumnData::text(level)), add(&mut p, book, "height", ColumnData::numeric(y))];
    (p, book, ids)
}

fn all_extras() -> AnovaExtras {
    AnovaExtras {
        variance_tests: EqualVarianceTest::ALL.to_vec(),
        effect_size: true,
        power_actual: true,
        power_sizes: vec![50.0, 100.0],
        ..Default::default()
    }
}

/// The report sheet as `(title, texts, numbers)` of its columns, and the notes.
type Sheet = Vec<(String, Vec<String>, Vec<f64>)>;

fn run(p: &mut Project, book: WindowId, ids: &[ColumnId], tool: Tool) -> Result<(Sheet, Vec<String>), AnalysisError> {
    let r = p.analyze_to(&Request { columns: ids.to_vec(), rows: RowRange::All, tool }, &OutputTarget::NewSheet)?;
    let sheet = p.workbook(book).unwrap().sheets.last().unwrap();
    let columns = sheet
        .columns
        .iter()
        .map(|c| {
            (
                c.long_name.clone(),
                c.text().map(<[String]>::to_vec).unwrap_or_default(),
                c.numeric().map(<[f64]>::to_vec).unwrap_or_default(),
            )
        })
        .collect();
    Ok((columns, r.notes))
}

/// The numbers of the column `name` of the block that starts with the label column `block`.
fn of<'a>(sheet: &'a Sheet, block: &str, name: &str) -> &'a [f64] {
    let at = sheet.iter().position(|c| c.0 == block).unwrap_or_else(|| panic!("no block {block}"));
    &sheet[at + 1..].iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("no {name} in {block}")).2
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-8 * want.abs(), "{got} is not {want}");
}

#[test]
fn the_one_way_report_gets_the_blocks_that_are_switched_on_after_its_own() {
    let (mut p, book, ids) = raw();
    let (plain, _) = run(&mut p, book, &ids, Tool::Anova(AnovaSpec::default())).unwrap();
    let spec = AnovaSpec { extras: all_extras(), ..Default::default() };
    let (sheet, notes) = run(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    assert_eq!(format!("{:?}", &sheet[..plain.len()]), format!("{plain:?}"), "the old columns stay as they are");
    for (test, f, prob) in [
        (EqualVarianceTest::LeveneAbsolute, 5.841719290924015, 0.005283430632602758),
        (EqualVarianceTest::LeveneSquared, 3.656387465770453, 0.03102442885032361),
        (EqualVarianceTest::BrownForsythe, 5.390919400812432, 0.007429678402240604),
    ] {
        assert_eq!(of(&sheet, test.label(), "DF"), [3.0, 19.0]);
        close(of(&sheet, test.label(), "F Value")[0], f);
        close(of(&sheet, test.label(), "Prob>F")[0], prob);
        assert!(of(&sheet, test.label(), "F Value")[1].is_nan());
    }
    assert!(notes.iter().any(|n| n.starts_with("Brown-Forsythe") && n.contains("are significantly different")));
    let (ssm, sse) = (47.23848395445135, 207.79455952380954);
    close(of(&sheet, "Effect Size", "Eta-squared")[0], ssm / (ssm + sse));
    close(of(&sheet, "Effect Size", "Cohen's f")[0], (ssm / sse).sqrt());
    close(of(&sheet, "Effect Size", "Omega-squared")[0], (ssm - 3.0 * sse / 19.0) / (ssm + sse + sse / 19.0));
    assert_eq!(of(&sheet, "Power Analysis", "Sample Size"), [23.0, 50.0, 100.0]);
    for (got, want) in
        of(&sheet, "Power Analysis", "Power").iter().zip([0.31945174636078005, 0.6907067638619799, 0.9593326622227131])
    {
        close(*got, want);
    }
    // Hypothetical sizes only: no row for the actual one.
    let extras = AnovaExtras { power_sizes: vec![50.0], power_alpha: 0.01, ..Default::default() };
    let (sheet, _) = run(&mut p, book, &ids, Tool::Anova(AnovaSpec { extras, ..Default::default() })).unwrap();
    assert_eq!(of(&sheet, "Power Analysis", "Sample Size"), [50.0]);
    assert_eq!(of(&sheet, "Power Analysis", "Alpha"), [0.01]);
    for bad in [vec![0.0], vec![-3.0], vec![f64::NAN]] {
        let extras = AnovaExtras { power_sizes: bad, ..Default::default() };
        assert!(run(&mut p, book, &ids, Tool::Anova(AnovaSpec { extras, ..Default::default() })).is_err());
    }
}

#[test]
fn indexed_data_give_the_report_of_the_same_groups_in_columns() {
    let (mut p, book, ids) = raw();
    let (mut q, book2, ids2) = indexed();
    for equal_variance in [true, false] {
        let extras = AnovaExtras { variance_tests: EqualVarianceTest::ALL.to_vec(), ..Default::default() };
        let spec = AnovaSpec { equal_variance, extras, ..Default::default() };
        let (a, _) = run(&mut p, book, &ids, Tool::Anova(spec.clone())).unwrap();
        let (b, notes) = run(&mut q, book2, &ids2, Tool::Anova(AnovaSpec { indexed: true, ..spec })).unwrap();
        assert_eq!(b[0].1, NAMES, "the levels as they first appear");
        for (x, y) in a.iter().zip(&b).skip(1) {
            assert_eq!((&x.0, &x.1), (&y.0, &y.1));
            assert_eq!(format!("{:?}", x.2), format!("{:?}", y.2), "{}", x.0);
        }
        assert!(notes.iter().any(|n| n.starts_with("2 rows with a missing")), "{notes:?}");
    }
    assert_eq!(q.one_way_levels(ids2[0], ids2[1], RowRange::All).unwrap(), NAMES);
    // Dunnett's control is a level.
    let spec =
        AnovaSpec { indexed: true, comparison: Some(MeansComparison::Dunnett), control: 2, ..Default::default() };
    let (sheet, _) = run(&mut q, book2, &ids2, Tool::Anova(spec)).unwrap();
    let block = sheet.iter().find(|c| c.0 == "Dunnett comparison").unwrap();
    assert_eq!(block.1, ["oak elm", "ash elm", "fir elm"]);
    // A row range, and what is refused.
    let one = |rows, columns: &[ColumnId], q: &mut Project| {
        let tool = Tool::Anova(AnovaSpec { indexed: true, ..Default::default() });
        q.analyze(&Request { columns: columns.to_vec(), rows, tool }).map(|r| r.table.unwrap().rows[2].1[0])
    };
    assert_eq!(one(RowRange::Rows(1, 8), &ids2, &mut q).unwrap(), 7.0);
    for (rows, columns) in [
        (RowRange::XBetween(0.0, 3.0), ids2.clone()),
        (RowRange::All, vec![ids2[1]]),
        (RowRange::All, vec![ids2[1], ids2[1]]),
        (RowRange::All, vec![ids2[1], ids2[0]]),
    ] {
        assert!(one(rows, &columns, &mut q).is_err());
    }
}

/// Levels that differ only in case are one level: from the fifth row on, some levels are written in capitals.
#[test]
fn indexed_levels_ignore_case_as_origin_reads_them() {
    let (mut p, book, ids) = raw();
    let (a, _) = run(&mut p, book, &ids, Tool::Anova(AnovaSpec::default())).unwrap();
    let (mut level, y) = indexed_rows();
    for (i, l) in level.iter_mut().enumerate() {
        if i >= 4 && i % 2 == 1 {
            *l = l.to_uppercase();
        }
    }
    let mut q = Project::new();
    let book2 = q.add_workbook("spelled");
    let ids2 =
        vec![add(&mut q, book2, "tree", ColumnData::text(level)), add(&mut q, book2, "height", ColumnData::numeric(y))];
    let spec = AnovaSpec { indexed: true, ..Default::default() };
    let (b, _) = run(&mut q, book2, &ids2, Tool::Anova(spec)).unwrap();
    assert_eq!(b[0].1, NAMES, "one level per name, spelled as it first appears");
    for (x, y) in a.iter().zip(&b).skip(1) {
        assert_eq!(format!("{:?}", x.2), format!("{:?}", y.2), "{}", x.0);
    }
}

/// Many different levels: the grouping looks each name up in a table, so 50,000 levels finish quickly.
#[test]
fn indexed_data_with_many_levels_group_quickly() {
    let n = 50_000;
    let level: Vec<String> = (0..2 * n).map(|i| format!("L{}", i / 2)).collect();
    let y: Vec<f64> = (0..2 * n).map(|i| (i % 7) as f64).collect();
    let mut p = Project::new();
    let book = p.add_workbook("many");
    let ids =
        vec![add(&mut p, book, "tree", ColumnData::text(level)), add(&mut p, book, "height", ColumnData::numeric(y))];
    let spec = AnovaSpec { indexed: true, comparison: None, ..Default::default() };
    let (b, _) = run(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    assert_eq!(b[0].1.len(), n, "one level per name");
    assert_eq!(b[0].1[n - 1], format!("L{}", n - 1));
}

#[test]
fn indexed_data_leave_out_masked_cells() {
    let (mut p, book, ids) = indexed();
    let tool = || Tool::Anova(AnovaSpec { indexed: true, comparison: None, ..Default::default() });
    let (all, _) = run(&mut p, book, &ids, tool()).unwrap();
    p.column_mut(ids[1]).unwrap().mask.insert(0);
    let (less, _) = run(&mut p, book, &ids, tool()).unwrap();
    // The first row was the first oak, so ash comes first now.
    assert_eq!((all[1].2[0], less[0].1[0].as_str()), (5.0, "ash"));
    assert_eq!(less[1].2.iter().sum::<f64>(), 22.0);
}

#[test]
fn a_factor_with_many_levels_is_not_compared_pair_by_pair() {
    let mut p = Project::new();
    let book = p.add_workbook("ids");
    let n = 2 * (MAX_COMPARED_LEVELS + 1);
    let ids = vec![
        add(&mut p, book, "id", ColumnData::numeric((0..n).map(|i| (i / 2) as f64).collect())),
        add(&mut p, book, "y", ColumnData::numeric((0..n).map(|i| ((i * 7) % 11) as f64).collect())),
    ];
    let spec = AnovaSpec { indexed: true, ..Default::default() };
    let e = run(&mut p, book, &ids, Tool::Anova(spec.clone())).unwrap_err().to_string();
    assert!(e.contains("65 levels"), "{e}");
    assert!(run(&mut p, book, &ids, Tool::Anova(AnovaSpec { comparison: None, ..spec })).is_ok());
}

#[test]
fn welchs_report_replaces_the_table_and_makes_a_comparison_plot() {
    let (mut p, book, ids) = raw();
    // The chosen method is not used, not even its step-down rule for the plot.
    let spec = AnovaSpec {
        equal_variance: false,
        comparison: Some(MeansComparison::HolmBonferroni),
        extras: AnovaExtras { effect_size: true, ..Default::default() },
        ..Default::default()
    };
    let (sheet, notes) = run(&mut p, book, &ids, Tool::Anova(spec.clone())).unwrap();
    assert!(!sheet.iter().any(|c| c.0 == "Source" || c.0 == "Statistic"));
    close(of(&sheet, "Test", "F")[0], 3.4566392031733812);
    close(of(&sheet, "Test", "Denominator DF")[0], 9.548036417549572);
    close(of(&sheet, "Test", "Prob>F")[0], 0.0615206734109971);
    let block = "Games-Howell comparison";
    close(of(&sheet, block, "MeanDiff")[2], -3.276190476190476);
    close(of(&sheet, block, "DF")[2], 6.156841112728063);
    close(of(&sheet, block, "Prob")[2], 0.07290980576626493);
    close(of(&sheet, block, "UCL")[2], -3.276190476190476 + 3.6087791405635734);
    assert!(notes[0].contains("equal variances not assumed") && notes.iter().any(|n| n.starts_with("Effect size")));
    let at = p.workbook(book).unwrap().sheets.len() - 1;
    let pairs = read_pairs(&p.workbook(book).unwrap().sheets[at]).unwrap();
    assert_eq!(pairs.len(), 6);
    close(pairs[2].p, 0.07290980576626493);
    p.comparison_plot(book, at, &ComparisonPlotOptions::default()).unwrap();

    let none = AnovaSpec { comparison: None, ..spec.clone() };
    let (sheet, _) = run(&mut p, book, &ids, Tool::Anova(none)).unwrap();
    assert!(!sheet.iter().any(|c| c.0 == block));
    let power = AnovaSpec { extras: AnovaExtras { power_actual: true, ..Default::default() }, ..spec.clone() };
    assert!(run(&mut p, book, &ids, Tool::Anova(power)).unwrap_err().to_string().contains("equal variances"));
    // One number, and no variance.
    let single = add(&mut p, book, "yew", ColumnData::numeric(vec![3.0]));
    let e = run(&mut p, book, &[ids[0], ids[1], single], Tool::Anova(spec.clone())).unwrap_err().to_string();
    assert!(e.contains("yew has 1"), "{e}");
    let flat = add(&mut p, book, "box", ColumnData::numeric(vec![0.1; 6]));
    let (sheet, notes) = run(&mut p, book, &[ids[0], flat, ids[1]], Tool::Anova(spec)).unwrap();
    assert!(of(&sheet, "Test", "F")[0].is_nan() && notes[0].contains("box has no variance"), "{notes:?}");
    assert!(of(&sheet, block, "Prob").iter().all(|p| p.is_finite()));
}

#[test]
fn the_two_way_report_tests_its_cells_and_rates_every_term() {
    let mut p = Project::new();
    let book = p.add_workbook("design");
    let text = |v: &str| ColumnData::text(v.split(' ').map(str::to_string).collect());
    let ids = vec![
        add(&mut p, book, "dose", text("lo lo lo lo lo lo hi hi hi hi hi hi hi")),
        add(&mut p, book, "site", text("x x x y y y x x x y y y y")),
        add(
            &mut p,
            book,
            "y",
            ColumnData::numeric(vec![1.0, 2.0, 2.5, 4.0, 5.5, 9.0, 3.0, 5.0, 4.1, 8.0, 9.0, 2.0, 6.5]),
        ),
    ];
    let (plain, _) = run(&mut p, book, &ids, Tool::TwoWayAnova(TwoWayAnovaSpec::default())).unwrap();
    let spec = TwoWayAnovaSpec { extras: all_extras(), ..Default::default() };
    let (sheet, notes) = run(&mut p, book, &ids, Tool::TwoWayAnova(spec.clone())).unwrap();
    assert_eq!(format!("{:?}", &sheet[..plain.len()]), format!("{plain:?}"));
    // scipy.stats.levene of the four cells, center="median".
    let bf = EqualVarianceTest::BrownForsythe.label();
    assert_eq!(of(&sheet, bf, "DF"), [3.0, 9.0]);
    close(of(&sheet, bf, "F Value")[0], 0.8908959075302298);
    let terms = &sheet.iter().find(|c| c.0 == "Effect Size").unwrap().1;
    assert_eq!(terms, &["dose", "site", "dose*site"]);
    // scipy ncf.sf with the table's F: dose, for 13, 50 and 100 numbers.
    assert_eq!(of(&sheet, "Power Analysis", "Sample Size")[..4], [13.0, 50.0, 100.0, 13.0]);
    let f = of(&plain, "Source", "F");
    for (got, want) in of(&sheet, "Power Analysis", "Power").iter().zip([
        0.13882677502412696,
        0.4559731480839219,
        0.7530838397571108,
        0.662240550720254,
        0.9992187079275537,
        0.999999960092267,
        0.11022616914273115,
        0.33361508812676144,
        0.5897205470010277,
    ]) {
        close(*got, want);
    }
    close(f[0], 0.9274443395702612);
    assert!(notes.iter().any(|n| n.starts_with("dose*site: Actual Power")), "{notes:?}");
    // Without the interaction there are two terms, and the cells are still the groups of the variance tests.
    let (sheet, _) =
        run(&mut p, book, &ids, Tool::TwoWayAnova(TwoWayAnovaSpec { interaction: false, ..spec })).unwrap();
    assert_eq!(sheet.iter().find(|c| c.0 == "Effect Size").unwrap().1, ["dose", "site"]);
    assert_eq!(of(&sheet, bf, "DF"), [3.0, 9.0]);
}

/// The text of the column `name` of the block that starts with the label column `block`.
fn text_of<'a>(sheet: &'a Sheet, block: &str, name: &str) -> &'a [String] {
    let at = sheet.iter().position(|c| c.0 == block).unwrap_or_else(|| panic!("no block {block}"));
    // The block's own label column comes first, so its name can be asked for too.
    &sheet[at..].iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("no {name} in {block}")).1
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn letters_on() -> AnovaExtras {
    AnovaExtras { letters: true, ..Default::default() }
}

#[test]
fn grouping_letters_of_the_one_way_tukey_follow_the_brief() {
    // T833 brief, case 2: P, Q, R with Tukey p-values 0.1497, 0.00519 (R-P) and 0.1233 (R-Q).
    let mut p = Project::new();
    let book = p.add_workbook("pqr");
    let ids = vec![
        add(&mut p, book, "P", ColumnData::numeric(vec![10.0, 11.0, 12.0, 13.0])),
        add(&mut p, book, "Q", ColumnData::numeric(vec![12.0, 13.0, 14.0, 15.0])),
        add(&mut p, book, "R", ColumnData::numeric(vec![14.0, 15.0, 16.0, 17.5])),
    ];
    let spec = AnovaSpec { comparison: Some(MeansComparison::Tukey), extras: letters_on(), ..Default::default() };
    let (sheet, notes) = run(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    assert_eq!(text_of(&sheet, "Grouping Letters", "Grouping Letters"), strings(&["R", "Q", "P"]));
    assert_eq!(of(&sheet, "Grouping Letters", "Mean"), [15.625, 13.5, 11.5]);
    assert_eq!(text_of(&sheet, "Grouping Letters", "Letters"), strings(&["A", "AB", "B"]));
    assert!(notes.iter().any(|n| n.starts_with("Grouping Letters (Tukey, 0.05 level):")), "{notes:?}");
    assert!(notes.iter().any(|n| n.starts_with("  R: mean 15.62, A")), "{notes:?}");
}

#[test]
fn grouping_letters_are_one_letter_when_no_pair_differs() {
    let (mut p, book, ids) = raw();
    let spec = AnovaSpec { comparison: Some(MeansComparison::Tukey), extras: letters_on(), ..Default::default() };
    let (sheet, _) = run(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    // The four groups of `raw` do not differ (Tukey p-values all above 0.28; see the test of the comparison block).
    assert_eq!(text_of(&sheet, "Grouping Letters", "Letters"), strings(&["A", "A", "A", "A"]));
    assert_eq!(text_of(&sheet, "Grouping Letters", "Grouping Letters"), strings(&["ash", "fir", "elm", "oak"]));
}

#[test]
fn grouping_letters_are_off_by_default_and_leave_the_sheet_as_it_was() {
    let (mut p, book, ids) = raw();
    let spec = AnovaSpec { comparison: Some(MeansComparison::Tukey), ..Default::default() };
    let (plain, plain_notes) = run(&mut p, book, &ids, Tool::Anova(spec.clone())).unwrap();
    assert!(!plain.iter().any(|c| c.0.starts_with("Grouping Letters")));
    let on = AnovaSpec { extras: letters_on(), ..spec.clone() };
    let (sheet, notes) = run(&mut p, book, &ids, Tool::Anova(on)).unwrap();
    assert_eq!(format!("{:?}", &sheet[..plain.len()]), format!("{plain:?}"), "the old columns stay as they are");
    assert_eq!(&notes[..plain_notes.len()], &plain_notes[..]);
    // With comparison none there is no table and no error.
    let none = AnovaSpec { comparison: None, extras: letters_on(), ..Default::default() };
    let (sheet, notes) = run(&mut p, book, &ids, Tool::Anova(none)).unwrap();
    assert!(!sheet.iter().any(|c| c.0.starts_with("Grouping Letters")), "{notes:?}");
}

#[test]
fn dunnett_gets_a_note_and_no_grouping_letters() {
    let (mut p, book, ids) = raw();
    let spec = AnovaSpec { comparison: Some(MeansComparison::Dunnett), extras: letters_on(), ..Default::default() };
    let (sheet, notes) = run(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    assert!(!sheet.iter().any(|c| c.0.starts_with("Grouping Letters")));
    assert!(
        notes.iter().any(|n| n == "Grouping letters need all pairs of means; Dunnett compares with the control only."),
        "{notes:?}"
    );
}

#[test]
fn welch_letters_agree_with_its_sig_column() {
    // P, Q, R of the brief (case 2). Games-Howell p-values (studentized range, Welch df, computed with scipy outside the
    // repository): P-Q 0.1514, P-R 0.01431, Q-R 0.1604. Only P and R differ, so the letters are R "A", Q "AB", P "B".
    let mut p = Project::new();
    let book = p.add_workbook("pqr_welch");
    let ids = vec![
        add(&mut p, book, "P", ColumnData::numeric(vec![10.0, 11.0, 12.0, 13.0])),
        add(&mut p, book, "Q", ColumnData::numeric(vec![12.0, 13.0, 14.0, 15.0])),
        add(&mut p, book, "R", ColumnData::numeric(vec![14.0, 15.0, 16.0, 17.5])),
    ];
    let spec = AnovaSpec { equal_variance: false, extras: letters_on(), ..Default::default() };
    let (sheet, notes) = run(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    assert_eq!(text_of(&sheet, "Grouping Letters", "Grouping Letters"), strings(&["R", "Q", "P"]));
    assert_eq!(text_of(&sheet, "Grouping Letters", "Letters"), strings(&["A", "AB", "B"]));
    assert!(notes.iter().any(|n| n.starts_with("Grouping Letters (Games-Howell, 0.05 level):")), "{notes:?}");
    let pairs = text_of(&sheet, "Games-Howell comparison", "Games-Howell comparison");
    let sig = of(&sheet, "Games-Howell comparison", "Sig");
    assert_eq!(pairs.len(), 3);
    assert!(sig.contains(&0.0) && sig.contains(&1.0), "both outcomes present: {sig:?}");
    let names = text_of(&sheet, "Grouping Letters", "Grouping Letters").to_vec();
    let letters = text_of(&sheet, "Grouping Letters", "Letters").to_vec();
    let of_name = |n: &str| letters[names.iter().position(|x| x == n).unwrap()].clone();
    for (row, label) in pairs.iter().enumerate() {
        let (a, b) = label.split_once(' ').unwrap();
        let shared = of_name(a).chars().any(|c| of_name(b).contains(c));
        assert_eq!(!shared, sig[row] == 1.0, "{label}: letters {} and {}", of_name(a), of_name(b));
    }
}

#[test]
fn two_way_grouping_letters_follow_the_brief() {
    // T833 brief, case 4: A = x, y; B = p, q, r; Tukey, with interaction.
    let mut p = Project::new();
    let book = p.add_workbook("two_way_letters");
    let a: Vec<&str> = std::iter::repeat_n("x", 9).chain(std::iter::repeat_n("y", 9)).collect();
    let b: Vec<&str> = ["p", "p", "p", "q", "q", "q", "r", "r", "r"].repeat(2);
    let y = vec![
        10.0, 11.0, 12.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 11.0, 12.0, 13.5, 13.0, 15.0, 16.0, 20.0, 21.0, 22.5,
    ];
    let ids = vec![
        add(&mut p, book, "A", ColumnData::text(a.iter().map(|s| s.to_string()).collect())),
        add(&mut p, book, "B", ColumnData::text(b.iter().map(|s| s.to_string()).collect())),
        add(&mut p, book, "y", ColumnData::numeric(y)),
    ];
    let spec = TwoWayAnovaSpec { comparison: Some(MeansComparison::Tukey), extras: letters_on(), ..Default::default() };
    let (sheet, _) = run(&mut p, book, &ids, Tool::TwoWayAnova(spec)).unwrap();
    assert_eq!(text_of(&sheet, "Grouping Letters: A", "Grouping Letters: A"), strings(&["y", "x"]));
    assert_eq!(text_of(&sheet, "Grouping Letters: A", "Letters"), strings(&["A", "B"]));
    assert_eq!(text_of(&sheet, "Grouping Letters: B", "Grouping Letters: B"), strings(&["r", "q", "p"]));
    assert_eq!(text_of(&sheet, "Grouping Letters: B", "Letters"), strings(&["A", "B", "C"]));
    assert_eq!(text_of(&sheet, "Grouping Letters: A*B", "Letters"), strings(&["A", "B", "BC", "BCD", "CD", "D"]));
    close(of(&sheet, "Grouping Letters: A*B", "Mean")[5], 11.0);
    // The Multiple Comparisons Plot still reads the report, with the letters after its comparison block.
    let at = p.workbook(book).unwrap().sheets.len() - 1;
    assert!(read_pairs(&p.workbook(book).unwrap().sheets[at]).is_ok());
    p.comparison_plot(book, at, &ComparisonPlotOptions::default()).unwrap();
}

#[test]
fn no_comparison_pairs_means_no_grouping_letters_table() {
    // The mean of all numbers overflows, so there is no error mean square and nothing is compared; both group means are finite.
    let mut p = Project::new();
    let book = p.add_workbook("huge");
    let ids = vec![
        add(&mut p, book, "huge", ColumnData::numeric(vec![1.7e308, 1.7e308, 1.7e308])),
        add(&mut p, book, "small", ColumnData::numeric(vec![1.0, 2.0, 3.0])),
    ];
    let spec = AnovaSpec { comparison: Some(MeansComparison::Tukey), extras: letters_on(), ..Default::default() };
    let (sheet, _) = run(&mut p, book, &ids, Tool::Anova(spec.clone())).unwrap();
    assert!(sheet.iter().all(|c| c.0 != "Tukey comparison" || c.1.is_empty()), "the comparison block has no rows");
    assert!(!sheet.iter().any(|c| c.0.starts_with("Grouping Letters")), "no pair, no table");
    let welch = AnovaSpec { equal_variance: false, ..spec };
    // Welch's test refuses infinite numbers; where it runs, it must not make a table either.
    if let Ok((sheet, _)) = run(&mut p, book, &ids, Tool::Anova(welch)) {
        assert!(!sheet.iter().any(|c| c.0.starts_with("Grouping Letters")), "Welch: no pair, no table");
    }
}

#[test]
fn grouping_letters_of_a_design_with_many_cells_give_factor_tables_only() {
    // 9 levels of A and of B, three numbers per cell: 81 cells, more than the cell comparison takes (64).
    let mut p = Project::new();
    let book = p.add_workbook("nine_by_nine");
    let (mut a, mut b, mut y) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..9 {
        for j in 0..9 {
            for r in 0..3 {
                a.push(format!("a{i}"));
                b.push(format!("b{j}"));
                y.push((i * 3 + j * 5) as f64 + 0.1 * r as f64 + ((i + j * j + r) % 4) as f64);
            }
        }
    }
    let ids = vec![
        add(&mut p, book, "A", ColumnData::text(a)),
        add(&mut p, book, "B", ColumnData::text(b)),
        add(&mut p, book, "y", ColumnData::numeric(y)),
    ];
    let spec = TwoWayAnovaSpec {
        comparison: Some(MeansComparison::Tukey),
        extras: letters_on(),
        interaction: true,
        ..Default::default()
    };
    let (sheet, _) = run(&mut p, book, &ids, Tool::TwoWayAnova(spec.clone())).unwrap();
    assert_eq!(text_of(&sheet, "Grouping Letters: A", "Letters").len(), 9, "a table for A");
    assert_eq!(text_of(&sheet, "Grouping Letters: B", "Letters").len(), 9, "a table for B");
    assert!(!sheet.iter().any(|c| c.0 == "Grouping Letters: A*B"), "no table for the cells");
    // Without the interaction there is no cells set at all.
    let (sheet, _) =
        run(&mut p, book, &ids, Tool::TwoWayAnova(TwoWayAnovaSpec { interaction: false, ..spec })).unwrap();
    assert!(sheet.iter().any(|c| c.0 == "Grouping Letters: A"));
    assert!(!sheet.iter().any(|c| c.0.starts_with("Grouping Letters: A*B")));
}
