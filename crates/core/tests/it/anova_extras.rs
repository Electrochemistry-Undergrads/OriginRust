//! T773 through `Project::analyze`: the added blocks of the one-way and two-way ANOVA, the indexed input, and Welch's
//! ANOVA with its Multiple Comparisons Plot. The numbers are those of `crates/calc/tests/it/anova_variance_reference.rs`.

use argos_core::analysis::{
    AnalysisError, AnovaExtras, AnovaSpec, EqualVarianceTest, MAX_COMPARED_LEVELS, MeansComparison, OutputTarget,
    Request, RowRange, Tool, TwoWayAnovaSpec,
};
use argos_core::compplot::{ComparisonPlotOptions, read_pairs};
use argos_core::{ColumnData, ColumnId, Designation, Document, Project, WindowId};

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
    // An infinite number: there is no error mean square and nothing is compared.
    let mut p = Project::new();
    let book = p.add_workbook("huge");
    let ids = vec![
        add(&mut p, book, "huge", ColumnData::numeric(vec![1.7e308, f64::INFINITY, 1.7e308])),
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
    // Finite numbers whose mean overflows are refused with a reason (T840), so no table there either.
    let huge = add(&mut p, book, "finite", ColumnData::numeric(vec![1.7e308, 1.7e308, 1.7e308]));
    let spec = AnovaSpec { comparison: Some(MeansComparison::Tukey), extras: letters_on(), ..Default::default() };
    let e = run(&mut p, book, &[huge, ids[1]], Tool::Anova(spec)).expect_err("too large to square");
    assert!(e.to_string().contains("too large or too small"), "{e}");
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

// ----- T840: means plots, letters of the three-way and repeated measures ANOVA, refusals -------------------------

use argos_core::analysis::{MeansError, Report, RmAnovaSpec, RmTerm, ThreeWayAnovaSpec};

/// One column of the report sheet: long name, comments, texts and numbers.
type Col = (String, String, Vec<String>, Vec<f64>);

fn columns_of(p: &Project, book: WindowId) -> Vec<Col> {
    let sheet = p.workbook(book).unwrap().sheets.last().unwrap();
    sheet
        .columns
        .iter()
        .map(|c| {
            (
                c.long_name.clone(),
                c.comments.clone(),
                c.text().map(<[String]>::to_vec).unwrap_or_default(),
                c.numeric().map(<[f64]>::to_vec).unwrap_or_default(),
            )
        })
        .collect()
}

/// The first column called `name` after the label column `block`.
fn after<'a>(cols: &'a [Col], block: &str, name: &str) -> &'a Col {
    let at = cols.iter().position(|c| c.0 == block).unwrap_or_else(|| panic!("no block {block}"));
    cols[at + 1..].iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("no {name} after {block}"))
}

/// The graph ids of a report: the new graph, then the others.
fn graphs(r: &Report) -> Vec<WindowId> {
    r.new_graph.into_iter().chain(r.more_graphs.iter().copied()).collect()
}

/// The lines of a graph's first layer: (legend name, mean column, error bar column).
fn lines(p: &Project, graph: WindowId) -> Vec<(String, Vec<f64>, Vec<f64>)> {
    let g = p.graph(graph).expect("the graph exists");
    g.layers[0]
        .plots
        .iter()
        .map(|pl| {
            let mean = p.column(pl.y).unwrap().numeric().unwrap().to_vec();
            let err = p.column(pl.y_error.expect("an error bar")).unwrap().numeric().unwrap().to_vec();
            (pl.label.clone().unwrap_or_default(), mean, err)
        })
        .collect()
}

fn analyze(p: &mut Project, book: WindowId, ids: &[ColumnId], tool: Tool) -> Result<(Report, Vec<Col>), AnalysisError> {
    let r = p.analyze_to(&Request { columns: ids.to_vec(), rows: RowRange::All, tool }, &OutputTarget::NewSheet)?;
    Ok((r, columns_of(p, book)))
}

/// Two factors (x, y; p, q, r) and the data of the two-way ANOVA example (T840 reference table).
fn two_way_indexed(numeric_a: bool) -> (Project, WindowId, Vec<ColumnId>) {
    let data =
        [10.0, 11.0, 12.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 11.0, 12.0, 13.5, 13.0, 15.0, 16.0, 20.0, 21.0, 22.5];
    let bs = ["p", "p", "p", "q", "q", "q", "r", "r", "r"];
    let mut p = Project::new();
    let book = p.add_workbook("two-way");
    let a = if numeric_a {
        ColumnData::numeric((0..18).map(|i| if i < 9 { 1.0 } else { 2.0 }).collect())
    } else {
        ColumnData::text((0..18).map(|i| if i < 9 { "x".to_string() } else { "y".to_string() }).collect())
    };
    let b = ColumnData::text((0..18).map(|i| bs[i % 9].to_string()).collect());
    let ids = vec![
        add(&mut p, book, "A", a),
        add(&mut p, book, "B", b),
        add(&mut p, book, "Y", ColumnData::numeric(data.to_vec())),
    ];
    (p, book, ids)
}

/// The 24 rows of the three-way ANOVA test (`anova3.rs`), the levels named "L1", "L2", ...
fn three_way_indexed() -> (Project, WindowId, Vec<ColumnId>) {
    let rows: [[f64; 4]; 24] = [
        [1.0, 1.0, 1.0, 15.814],
        [1.0, 2.0, 2.0, 15.4569],
        [2.0, 1.0, 2.0, 17.6589],
        [2.0, 3.0, 1.0, 16.2762],
        [1.0, 2.0, 1.0, 14.8436],
        [1.0, 3.0, 2.0, 15.9664],
        [2.0, 2.0, 2.0, 20.2379],
        [1.0, 1.0, 1.0, 16.4812],
        [1.0, 3.0, 1.0, 14.5347],
        [2.0, 1.0, 2.0, 17.82],
        [2.0, 3.0, 2.0, 15.9952],
        [1.0, 2.0, 1.0, 13.867],
        [2.0, 1.0, 1.0, 17.812],
        [2.0, 2.0, 2.0, 20.4605],
        [1.0, 1.0, 2.0, 17.4733],
        [1.0, 3.0, 1.0, 15.7478],
        [2.0, 2.0, 1.0, 16.2572],
        [2.0, 3.0, 2.0, 15.4057],
        [1.0, 2.0, 2.0, 14.5925],
        [2.0, 1.0, 1.0, 16.4532],
        [2.0, 3.0, 1.0, 17.6181],
        [1.0, 1.0, 2.0, 16.3418],
        [1.0, 3.0, 2.0, 16.499],
        [2.0, 2.0, 1.0, 17.66],
    ];
    let mut p = Project::new();
    let book = p.add_workbook("three-way");
    let mut ids = Vec::new();
    for (k, name) in ["A", "B", "C"].into_iter().enumerate() {
        let text = rows.iter().map(|r| format!("L{}", r[k])).collect();
        ids.push(add(&mut p, book, name, ColumnData::text(text)));
    }
    ids.push(add(&mut p, book, "Y", ColumnData::numeric(rows.iter().map(|r| r[3]).collect())));
    (p, book, ids)
}

/// The ROWS of the repeated measures tests: 8 subjects, 4 levels (`rmanova.rs`).
const RM_ROWS: [[f64; 4]; 8] = [
    [22.5244, 23.5244, 24.5244, 25.5244],
    [18.138, 19.677, 22.5219, 24.6265],
    [17.0564, 21.0059, 19.8137, 22.3672],
    [23.5919, 22.9043, 26.4075, 24.4996],
    [19.4001, 19.1614, 18.8032, 21.3784],
    [20.3396, 22.2064, 23.9391, 25.4933],
    [21.2722, 21.8676, 23.4055, 25.5475],
    [15.6833, 19.3813, 19.8708, 19.163],
];

/// The one-way design: a level column "level" with L0..L3, the data and the subject.
fn rm_one_way() -> (Project, WindowId, Vec<ColumnId>) {
    let (mut level, mut y, mut subject) = (Vec::new(), Vec::new(), Vec::new());
    for (s, row) in RM_ROWS.iter().enumerate() {
        for (l, v) in row.iter().enumerate() {
            level.push(format!("L{l}"));
            y.push(*v);
            subject.push(format!("S{s}"));
        }
    }
    let mut p = Project::new();
    let book = p.add_workbook("rm1");
    let ids = vec![
        add(&mut p, book, "level", ColumnData::text(level)),
        add(&mut p, book, "Y", ColumnData::numeric(y)),
        add(&mut p, book, "subject", ColumnData::text(subject)),
    ];
    (p, book, ids)
}

/// The 2 x 2 design of the same rows: cell (a, b) is level 2a + b; interaction for the two-way tests.
fn rm_two_way() -> (Project, WindowId, Vec<ColumnId>) {
    let (mut a, mut b, mut y, mut s) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (subject, row) in RM_ROWS.iter().enumerate() {
        for (level, v) in row.iter().enumerate() {
            a.push(format!("a{}", level / 2));
            b.push(format!("b{}", level % 2));
            y.push(*v);
            s.push(format!("S{subject}"));
        }
    }
    let mut p = Project::new();
    let book = p.add_workbook("rm2");
    let ids = vec![
        add(&mut p, book, "A", ColumnData::text(a)),
        add(&mut p, book, "B", ColumnData::text(b)),
        add(&mut p, book, "Y", ColumnData::numeric(y)),
        add(&mut p, book, "subject", ColumnData::text(s)),
    ];
    (p, book, ids)
}

#[test]
fn means_plots_are_off_by_default() {
    let (mut p, book, ids) = raw();
    let (r, _) = analyze(&mut p, book, &ids, Tool::Anova(AnovaSpec::default())).unwrap();
    assert!(graphs(&r).is_empty());
    let (mut p, book, ids) = rm_one_way();
    let (r, _) = analyze(&mut p, book, &ids, Tool::RmAnova(RmAnovaSpec::new(false))).unwrap();
    assert!(graphs(&r).is_empty());
}

#[test]
fn one_way_means_plot_gives_sd_and_se_graphs_with_the_group_statistics() {
    let (mut p, book, ids) = raw();
    let spec = AnovaSpec {
        extras: AnovaExtras { means_plots: vec![MeansError::Sd, MeansError::Se], ..Default::default() },
        ..Default::default()
    };
    let (r, cols) = analyze(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    let g = graphs(&r);
    assert_eq!(g.len(), 2, "one graph per error kind");
    assert_eq!(p.graph(g[0]).unwrap().long_name, "Means Plot (SD as Error): Factor");
    assert_eq!(p.graph(g[1]).unwrap().long_name, "Means Plot (SE as Error): Factor");
    // The label column holds the group names; the means and their spread are those of each group (scipy).
    assert_eq!(after(&cols, "Means Plot (SD as Error): Factor", "Position").3, [1.0, 2.0, 3.0, 4.0]);
    let mean = &after(&cols, "Means Plot (SD as Error): Factor", "Mean").3;
    for (got, want) in mean.iter().zip([4.86, 8.442857142857145, 5.166666666666667, 7.2375]) {
        close(*got, want);
    }
    let sd = &after(&cols, "Means Plot (SD as Error): Factor", "SD").3;
    for (got, want) in sd.iter().zip([0.9607288899580361, 2.7621592657780996, 0.20816659994661352, 4.754527917079225]) {
        close(*got, want);
    }
    let se = &after(&cols, "Means Plot (SE as Error): Factor", "SE").3;
    for (got, want) in se.iter().zip([0.4296510211788167, 1.0439980712573733, 0.12018504251546645, 1.6809794657537356])
    {
        close(*got, want);
    }
    // The graph's plot: a line and symbol plot of the means with the spread as Y error bars.
    let plots = lines(&p, g[1]);
    assert_eq!(plots.len(), 1);
    for (got, want) in plots[0].2.iter().zip(se.iter()) {
        close(*got, *want);
    }
    let plot = &p.graph(g[0]).unwrap().layers[0].plots[0];
    assert!(matches!(plot.kind, argos_core::graph::PlotKind::LineSymbol));
    assert_eq!(plot.label.as_deref(), Some("Factor"));
}

#[test]
fn one_number_in_a_group_has_no_error_bar() {
    let mut p = Project::new();
    let book = p.add_workbook("single");
    let ids = vec![
        add(&mut p, book, "g1", ColumnData::numeric(vec![1.0, 2.0, 3.0])),
        add(&mut p, book, "g2", ColumnData::numeric(vec![5.0])),
    ];
    let spec = AnovaSpec {
        extras: AnovaExtras { means_plots: vec![MeansError::Sd], ..Default::default() },
        comparison: None,
        ..Default::default()
    };
    let (r, cols) = analyze(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    assert_eq!(graphs(&r).len(), 1);
    let sd = &after(&cols, "Means Plot (SD as Error): Factor", "SD").3;
    assert!(sd[0].is_finite() && sd[1].is_nan(), "{sd:?}");
    assert_eq!(after(&cols, "Means Plot (SD as Error): Factor", "Mean").3, [2.0, 5.0]);
}

#[test]
fn two_way_means_plots_are_main_effects_and_the_interaction_with_lines_of_b() {
    let (mut p, book, ids) = two_way_indexed(false);
    let spec = TwoWayAnovaSpec {
        comparison: None,
        extras: AnovaExtras { means_plots: vec![MeansError::Se], ..Default::default() },
        ..Default::default()
    };
    let (r, cols) = analyze(&mut p, book, &ids, Tool::TwoWayAnova(spec)).unwrap();
    let g = graphs(&r);
    assert_eq!(g.len(), 3, "A, B and A*B");
    assert_eq!(p.graph(g[2]).unwrap().long_name, "Means Plot (SE as Error): A*B");
    // A: the two levels; the reference table of T840 (scipy: means and SE of x and y).
    let a = lines(&p, g[0]);
    assert_eq!(a.len(), 1);
    close(a[0].1[0], 13.333333333333334);
    close(a[0].1[1], 16.0);
    close(a[0].2[0], 0.7817359599705717);
    close(a[0].2[1], 1.396921217853351);
    // A*B: X = x, y; one line per level of B (named "B = level"), the cells x/p = 11 and SE 0.5773502692.
    let ab = lines(&p, g[2]);
    assert_eq!(ab.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["B = p", "B = q", "B = r"]);
    close(ab[0].1[0], 11.0);
    close(ab[0].2[0], 0.5773502691896258);
    close(ab[1].1[1], 14.666666666666666);
    close(ab[2].1[0], 16.0);
    close(ab[2].1[1], 21.166666666666668);
    close(ab[2].2[1], 0.7264831572567789);
    // The data of the plot are at the end of the report, after the ANOVA table.
    let table = cols.iter().position(|c| c.0 == "Source").unwrap();
    let plot_block = cols.iter().position(|c| c.0 == "Means Plot (SE as Error): A").unwrap();
    assert!(plot_block > table);
    // Main effect of B: the three levels.
    close(lines(&p, g[1])[0].1[2], 18.583333333333332);
}

#[test]
fn two_way_numeric_factor_levels_are_named_by_their_numbers() {
    let (mut p, book, ids) = two_way_indexed(true);
    let spec = TwoWayAnovaSpec {
        comparison: None,
        extras: AnovaExtras { means_plots: vec![MeansError::Se], ..Default::default() },
        ..Default::default()
    };
    let (r, cols) = analyze(&mut p, book, &ids, Tool::TwoWayAnova(spec)).unwrap();
    assert_eq!(graphs(&r).len(), 3);
    // The level labels of the A axis are the numbers 1 and 2 as the sheet writes them.
    let block = cols.iter().find(|c| c.0 == "Means Plot (SE as Error): A").unwrap();
    assert_eq!(block.2, ["1", "2"]);
}

#[test]
fn three_way_means_plots_are_one_graph_per_effect_in_the_model() {
    let (mut p, book, ids) = three_way_indexed();
    let spec = ThreeWayAnovaSpec { means_plots: vec![MeansError::Se], ..Default::default() };
    let (r, cols) = analyze(&mut p, book, &ids, Tool::ThreeWayAnova(spec)).unwrap();
    let g = graphs(&r);
    assert_eq!(g.len(), 7, "A, B, C, A*B, A*C, B*C and A*B*C");
    // A: the two levels with the means and SE of the reference (scipy).
    let a = lines(&p, g[0]);
    close(a[0].1[0], 15.63485);
    close(a[0].1[1], 17.471241666666668);
    close(a[0].2[0], 0.2961543671240838);
    close(a[0].2[1], 0.45480446205573677);
    // B: three levels.
    close(lines(&p, g[1])[0].1[0], 16.9818);
    close(lines(&p, g[1])[0].1[2], 16.005387499999998);
    // A*B*C: X = the two levels of A, one line per B / C cell; cell L2 / L2 / L2 is 20.3492 with SE 0.1113.
    let abc = lines(&p, g[6]);
    assert_eq!(abc.len(), 6, "B has three levels and C two");
    let line = abc.iter().find(|l| l.0 == "L2 / L2").expect("the L2 / L2 line");
    close(line.1[1], 20.3492);
    close(line.2[1], 0.11129999999999994);
    assert_eq!(p.graph(g[6]).unwrap().long_name, "Means Plot (SE as Error): A*B*C");
    // The plot data are the last columns of the report.
    assert!(cols.iter().any(|c| c.0 == "Means Plot (SE as Error): A*B*C"));
}

#[test]
fn three_way_letters_follow_the_tukey_comparison_of_each_effect() {
    let (mut p, book, ids) = three_way_indexed();
    let spec = ThreeWayAnovaSpec { letters: true, ..Default::default() };
    let (_, cols) = analyze(&mut p, book, &ids, Tool::ThreeWayAnova(spec)).unwrap();
    // Sorted by mean, each with its letters (brief: Argos's Tukey convention of the three-way ANOVA).
    let table = |block: &str| {
        let texts = &cols.iter().find(|c| c.0 == block).unwrap().2;
        let letters = &after(&cols, block, "Letters").2;
        texts.iter().cloned().zip(letters.iter().cloned()).collect::<Vec<(String, String)>>()
    };
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(table("Grouping Letters (Tukey): A"), [pair("L2", "A"), pair("L1", "B")]);
    assert_eq!(table("Grouping Letters (Tukey): B"), [pair("L1", "A"), pair("L2", "A"), pair("L3", "B")]);
    assert_eq!(table("Grouping Letters (Tukey): C"), [pair("L2", "A"), pair("L1", "B")]);
    assert_eq!(
        table("Grouping Letters (Tukey): A*B"),
        [
            pair("L2 / L2", "A"),
            pair("L2 / L1", "B"),
            pair("L1 / L1", "BC"),
            pair("L2 / L3", "BC"),
            pair("L1 / L3", "CD"),
            pair("L1 / L2", "D"),
        ]
    );
}

#[test]
fn three_way_letters_are_not_made_without_a_method() {
    let (mut p, book, ids) = three_way_indexed();
    let spec = ThreeWayAnovaSpec { letters: true, comparisons: Vec::new(), ..Default::default() };
    let (_, cols) = analyze(&mut p, book, &ids, Tool::ThreeWayAnova(spec)).unwrap();
    assert!(!cols.iter().any(|c| c.0.starts_with("Grouping Letters")));
}

/// The one-way repeated measures ANOVA: the level means with their SE (scipy), and Tukey's letters with error DF 21.
#[test]
fn rm_one_way_means_plot_has_the_se_and_the_letters_of_tukey() {
    let (mut p, book, ids) = rm_one_way();
    let spec = RmAnovaSpec { letters: true, means_plots: vec![MeansError::Se], ..RmAnovaSpec::new(false) };
    let (r, cols) = analyze(&mut p, book, &ids, Tool::RmAnova(spec)).unwrap();
    let g = graphs(&r);
    assert_eq!(g.len(), 1);
    assert_eq!(p.graph(g[0]).unwrap().long_name, "Means Plot (SE as Error): level");
    let mean = &after(&cols, "Means Plot (SE as Error): level", "Mean").3;
    for (got, want) in mean.iter().zip([19.7507375, 21.2160375, 22.4107625, 23.5749875]) {
        close(*got, want);
    }
    let se = &after(&cols, "Means Plot (SE as Error): level", "SE").3;
    for (got, want) in se.iter().zip([0.9602521197837094, 0.5913771823154768, 0.9448137968361617, 0.8353881188314933]) {
        close(*got, want);
    }
    // Brief: L3 "A", L2 "AB", L1 "BC", L0 "C" (the standard Tukey test with error DF 21 gives these letters too).
    let texts = &cols.iter().find(|c| c.0 == "Grouping Letters (Tukey)").unwrap().2;
    let letters = &after(&cols, "Grouping Letters (Tukey)", "Letters").2;
    assert_eq!(texts, &["L3", "L2", "L1", "L0"]);
    assert_eq!(letters, &["A", "AB", "BC", "C"]);
}

#[test]
fn rm_one_way_refuses_sd_and_dunnett_gives_a_note_not_a_table() {
    let (mut p, book, ids) = rm_one_way();
    let spec = RmAnovaSpec { means_plots: vec![MeansError::Sd], ..RmAnovaSpec::new(false) };
    let err = analyze(&mut p, book, &ids, Tool::RmAnova(spec)).expect_err("refused");
    assert!(err.to_string().contains("standard error as error bar only"), "{err}");

    let spec = RmAnovaSpec { letters: true, comparisons: vec![MeansComparison::Dunnett], ..RmAnovaSpec::new(false) };
    let (r, cols) = analyze(&mut p, book, &ids, Tool::RmAnova(spec)).unwrap();
    assert!(!cols.iter().any(|c| c.0.starts_with("Grouping Letters")));
    assert!(r.notes.iter().any(|n| n.starts_with("Grouping letters need all pairs")), "{:?}", r.notes);
}

#[test]
fn rm_two_way_letters_for_factor_a_and_b_and_no_table_for_the_cells() {
    let (mut p, book, ids) = rm_two_way();
    let spec = RmAnovaSpec {
        interaction: true,
        letters: true,
        comparisons: vec![MeansComparison::Tukey],
        ..RmAnovaSpec::new(true)
    };
    let (r, cols) = analyze(&mut p, book, &ids, Tool::RmAnova(spec)).unwrap();
    // Brief: A: a1 22.992875 "A", a0 20.4833875 "B"; B: b1 22.3955125 "A", b0 21.08075 "B".
    let letters = |block: &str| {
        let texts = cols.iter().find(|c| c.0 == block).unwrap().2.clone();
        let l = after(&cols, block, "Letters").2.clone();
        texts.into_iter().zip(l).collect::<Vec<(String, String)>>()
    };
    assert_eq!(letters("Grouping Letters (Tukey): A"), [("a1".into(), "A".into()), ("a0".into(), "B".into())]);
    assert_eq!(letters("Grouping Letters (Tukey): B"), [("b1".into(), "A".into()), ("b0".into(), "B".into())]);
    assert!(r.notes.iter().any(|n| n == "Grouping letters are not made for the cells."), "{:?}", r.notes);
}

#[test]
fn rm_two_way_refuses_any_means_plot() {
    let (mut p, book, ids) = rm_two_way();
    let spec = RmAnovaSpec { means_plots: vec![MeansError::Se], ..RmAnovaSpec::new(true) };
    let err = analyze(&mut p, book, &ids, Tool::RmAnova(spec)).expect_err("refused");
    assert!(err.to_string().contains("one-way design only"), "{err}");
}

#[test]
fn rm_mixed_design_gets_a_note_for_its_letters() {
    // Between-subjects factor A: subjects 0 to 3 have the cells of a0, subjects 4 to 7 those of a1.
    let (mut a, mut b, mut y, mut s) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for subject in 0..8 {
        let (level_a, cells): (&str, [f64; 2]) = if subject < 4 {
            ("a0", [RM_ROWS[subject][0], RM_ROWS[subject][1]])
        } else {
            ("a1", [RM_ROWS[subject - 4][2], RM_ROWS[subject - 4][3]])
        };
        for (level_b, v) in ["b0", "b1"].into_iter().zip(cells) {
            a.push(level_a.to_string());
            b.push(level_b.to_string());
            y.push(v);
            s.push(format!("S{subject}"));
        }
    }
    let mut p = Project::new();
    let book = p.add_workbook("mixed");
    let ids = vec![
        add(&mut p, book, "A", ColumnData::text(a)),
        add(&mut p, book, "B", ColumnData::text(b)),
        add(&mut p, book, "Y", ColumnData::numeric(y)),
        add(&mut p, book, "subject", ColumnData::text(s)),
    ];
    let spec = RmAnovaSpec {
        between: Some(RmTerm::A),
        letters: true,
        comparisons: vec![MeansComparison::Tukey],
        ..RmAnovaSpec::new(true)
    };
    let (r, cols) = analyze(&mut p, book, &ids, Tool::RmAnova(spec)).unwrap();
    assert!(r.notes.iter().any(|n| n == "Grouping letters are not made for the mixed design."), "{:?}", r.notes);
    assert!(!cols.iter().any(|c| c.0.starts_with("Grouping Letters")));
}

#[test]
fn huge_numbers_are_refused_in_the_report_and_small_ones_are_not() {
    let mut p = Project::new();
    let book = p.add_workbook("huge");
    let ids = vec![
        add(&mut p, book, "g1", ColumnData::numeric(vec![1e160, 2e160, 3e160])),
        add(&mut p, book, "g2", ColumnData::numeric(vec![5e160, 6e160, 8e160])),
    ];
    let err = analyze(&mut p, book, &ids, Tool::Anova(AnovaSpec::default())).expect_err("refused");
    assert!(err.to_string().contains("too large or too small for sums of squares"), "{err}");
    let ids = vec![
        add(&mut p, book, "s1", ColumnData::numeric(vec![1e-60, 2e-60, 3e-60])),
        add(&mut p, book, "s2", ColumnData::numeric(vec![5e-60, 6e-60, 8e-60])),
    ];
    let (_, cols) = analyze(&mut p, book, &ids, Tool::Anova(AnovaSpec::default())).unwrap();
    let f = cols.iter().flat_map(|c| c.3.iter()).any(|v| (*v - 16.9).abs() < 1e-9);
    assert!(f, "the F of 1, 2, 3 and 5, 6, 8 is 16.9 (scipy)");
}

#[test]
fn more_than_thirty_lines_give_no_graph_and_a_note() {
    // Factor B with 31 levels, two numbers per cell: the A*B graph would need 31 lines.
    let (mut a, mut b, mut y) = (Vec::new(), Vec::new(), Vec::new());
    for level_b in 0..31 {
        for level_a in ["x", "y"] {
            for rep in 0..2 {
                a.push(level_a.to_string());
                b.push(format!("b{level_b}"));
                y.push((level_b * 3 + rep) as f64 + if level_a == "y" { 1.0 } else { 0.0 });
            }
        }
    }
    let mut p = Project::new();
    let book = p.add_workbook("many");
    let ids = vec![
        add(&mut p, book, "A", ColumnData::text(a)),
        add(&mut p, book, "B", ColumnData::text(b)),
        add(&mut p, book, "Y", ColumnData::numeric(y)),
    ];
    let spec = TwoWayAnovaSpec {
        comparison: None,
        extras: AnovaExtras { means_plots: vec![MeansError::Se], ..Default::default() },
        ..Default::default()
    };
    let (r, _) = analyze(&mut p, book, &ids, Tool::TwoWayAnova(spec)).unwrap();
    assert_eq!(graphs(&r).len(), 2, "A and B; the A*B graph is left out");
    assert!(r.notes.iter().any(|n| n.contains("has 31 lines") && n.contains("no graph is made")), "{:?}", r.notes);
}

#[test]
fn the_multiple_comparisons_plot_still_reads_a_report_with_a_means_plot() {
    let (mut p, book, ids) = raw();
    let spec = AnovaSpec {
        extras: AnovaExtras { means_plots: vec![MeansError::Se], ..Default::default() },
        ..Default::default()
    };
    analyze(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    let at = p.workbook(book).unwrap().sheets.len() - 1;
    assert!(read_pairs(&p.workbook(book).unwrap().sheets[at]).is_ok());
    p.comparison_plot(book, at, &ComparisonPlotOptions::default()).unwrap();
}

/// Equal lists, with NaN equal to NaN (the report has blank numbers as NaN).
fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y || (x.is_nan() && y.is_nan()))
}

#[test]
fn one_undo_removes_the_report_sheet_and_all_its_graphs() {
    let (p, _, ids) = raw();
    let mut doc = Document::new(p);
    let book = doc.project().workbooks().next().unwrap().id;
    let sheets = doc.project().workbook(book).unwrap().sheets.len();
    let graphs_before = doc.project().graphs().count();
    let spec = AnovaSpec {
        extras: AnovaExtras { means_plots: vec![MeansError::Sd, MeansError::Se], ..Default::default() },
        ..Default::default()
    };
    let request = Request { columns: ids.clone(), rows: RowRange::All, tool: Tool::Anova(spec) };
    let r = doc.apply("One-way ANOVA", |p| p.analyze_to(&request, &OutputTarget::NewSheet)).unwrap();
    assert_eq!(graphs(&r).len(), 2);
    assert_eq!(doc.project().workbook(book).unwrap().sheets.len(), sheets + 1);
    assert_eq!(doc.project().graphs().count(), graphs_before + 2);
    doc.undo();
    assert_eq!(doc.project().workbook(book).unwrap().sheets.len(), sheets, "the report sheet is gone");
    assert_eq!(doc.project().graphs().count(), graphs_before, "both means plots are gone");
    doc.redo();
    assert_eq!(doc.project().graphs().count(), graphs_before + 2, "redo brings both back");
}

#[test]
fn the_report_with_a_means_plot_keeps_the_first_columns_of_the_report_without_it() {
    let (mut p, book, ids) = raw();
    let (_, plain) = analyze(&mut p, book, &ids, Tool::Anova(AnovaSpec::default())).unwrap();
    let (mut p2, book2, ids2) = raw();
    let spec = AnovaSpec {
        extras: AnovaExtras { means_plots: vec![MeansError::Sd, MeansError::Se], ..Default::default() },
        ..Default::default()
    };
    let (_, with) = analyze(&mut p2, book2, &ids2, Tool::Anova(spec)).unwrap();
    assert!(with.len() > plain.len(), "the means plot adds columns");
    for (a, b) in plain.iter().zip(&with) {
        assert_eq!(a.0, b.0, "names");
        assert_eq!(a.1, b.1, "comments");
        assert_eq!(a.2, b.2, "texts");
        assert!(same(&a.3, &b.3), "numbers of {}", a.0);
    }
}

#[test]
fn means_plot_axes_tick_labels_titles_and_legend() {
    let (mut p, book, ids) = raw();
    for id in &ids {
        p.column_mut(*id).unwrap().units = "mm".into();
    }
    let spec = AnovaSpec {
        extras: AnovaExtras { means_plots: vec![MeansError::Se], ..Default::default() },
        ..Default::default()
    };
    let (r, _) = analyze(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    let g = graphs(&r);
    assert_eq!(g.len(), 1);
    let layer = &p.graph(g[0]).unwrap().layers[0];
    // X runs from 0.5 to k + 0.5 for the k = 4 groups; the level names are the tick labels at 1 to 4.
    assert_eq!((layer.x_axis.min, layer.x_axis.max), (Some(0.5), Some(4.5)));
    let ticks: Vec<(f64, &str)> = layer.x_axis.special_ticks.iter().map(|t| (t.value, t.label.as_str())).collect();
    let want: Vec<(f64, &str)> = (1..=4).map(|i| (i as f64, NAMES[i - 1])).collect();
    assert_eq!(ticks, want);
    assert_eq!(layer.x_axis.title.as_deref(), Some("Factor"));
    assert_eq!(layer.y_axis.title.as_deref(), Some("Mean (mm)"), "the unit of the data goes in the Y title");
    assert!(!layer.legend.visible, "one line: no legend");
}

#[test]
fn several_lines_of_a_means_plot_show_their_legend() {
    let (mut p, book, ids) = two_way_indexed(false);
    let spec = TwoWayAnovaSpec {
        comparison: None,
        extras: AnovaExtras { means_plots: vec![MeansError::Se], ..Default::default() },
        ..Default::default()
    };
    let (r, _) = analyze(&mut p, book, &ids, Tool::TwoWayAnova(spec)).unwrap();
    let all = graphs(&r);
    let interaction = all.iter().find(|g| p.graph(**g).unwrap().long_name.ends_with("A*B")).expect("the A*B graph");
    let layer = &p.graph(*interaction).unwrap().layers[0];
    assert_eq!(layer.plots.len(), 3, "one line per level of B");
    assert!(layer.legend.visible, "several lines: the legend shows their names");
    let main = all.iter().find(|g| p.graph(**g).unwrap().long_name.ends_with(": A")).expect("the A graph");
    assert!(!p.graph(*main).unwrap().layers[0].legend.visible, "one line: no legend");
}

// ----- T840: the means comparison plot ----------------------------------------------------------------------------

/// Three groups P, Q, R of four numbers (the reference example of the means comparison plot, scipy's Tukey HSD).
fn pqr() -> (Project, WindowId, Vec<ColumnId>) {
    let mut p = Project::new();
    let book = p.add_workbook("pqr");
    let ids =
        [("P", vec![10.0, 11.0, 12.0, 13.0]), ("Q", vec![12.0, 13.0, 14.0, 15.0]), ("R", vec![14.0, 15.0, 16.0, 17.5])]
            .into_iter()
            .map(|(n, v)| add(&mut p, book, n, ColumnData::numeric(v)))
            .collect();
    (p, book, ids)
}

fn comparison_plot(tukey: MeansComparison) -> AnovaSpec {
    AnovaSpec {
        comparison: Some(tukey),
        extras: AnovaExtras { means_comparison_plot: true, ..Default::default() },
        ..Default::default()
    }
}

/// The pairs of a comparison plot's sheet: (label, difference, half width) per row, the difference and half width of the
/// significant or of the other pairs, whichever the row has.
fn pairs_of_plot(cols: &[Col], title: &str) -> Vec<(String, f64, f64)> {
    let at = cols.iter().position(|c| c.0 == title).unwrap();
    let rest = &cols[at + 1..];
    let labels = &cols[at].2;
    let column = |name: &str| rest.iter().position(|c| c.0 == name).map(|i| (rest[i].3.clone(), rest[i + 1].3.clone()));
    let (ns, ns_half) =
        column("Not significant").unwrap_or_else(|| (vec![f64::NAN; labels.len()], vec![f64::NAN; labels.len()]));
    let (s, s_half) =
        column("Significant").unwrap_or_else(|| (vec![f64::NAN; labels.len()], vec![f64::NAN; labels.len()]));
    labels
        .iter()
        .enumerate()
        .map(|(k, l)| if ns[k].is_nan() { (l.clone(), s[k], s_half[k]) } else { (l.clone(), ns[k], ns_half[k]) })
        .collect()
}

#[test]
fn the_tukey_plot_has_the_differences_and_limits_of_the_table_of_the_same_analysis() {
    let (mut p, book, ids) = pqr();
    let (r, cols) = analyze(&mut p, book, &ids, Tool::Anova(comparison_plot(MeansComparison::Tukey))).unwrap();
    let g = graphs(&r);
    assert_eq!(g.len(), 1, "one graph for the comparison");
    let title = "Means Comparison Plot (Tukey): Factor";
    assert_eq!(p.graph(g[0]).unwrap().long_name, title);
    // scipy.stats.tukey_hsd(P, Q, R), confidence_interval(0.95): the half widths are the same for every pair.
    let want = [
        ("Q - P", 2.0, -0.6882872592934461, 4.688287259293446),
        ("R - P", 4.125, 1.4367127407065539, 6.813287259293446),
        ("R - Q", 2.125, -0.5632872592934461, 4.813287259293446),
    ];
    let rows = pairs_of_plot(&cols, title);
    assert_eq!(rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), want.map(|w| w.0));
    // The report's own table of the same analysis gives the same differences and limits.
    let table_diff = after(&cols, "Tukey comparison", "MeanDiff").3.clone();
    let table_lcl = after(&cols, "Tukey comparison", "LCL").3.clone();
    let table_ucl = after(&cols, "Tukey comparison", "UCL").3.clone();
    for (k, (_, diff, lcl, ucl)) in want.into_iter().enumerate() {
        let (_, got_diff, half) = rows[k];
        close(got_diff, diff);
        close(got_diff - half, lcl);
        close(got_diff + half, ucl);
        close(table_diff[k], got_diff);
        close(table_lcl[k], got_diff - half);
        close(table_ucl[k], got_diff + half);
    }
    close(rows[0].2, 2.688287259293446);
    let layer = &p.graph(g[0]).unwrap().layers[0];
    assert_eq!((layer.x_axis.min, layer.x_axis.max), (Some(0.5), Some(3.5)));
    let ticks: Vec<&str> = layer.x_axis.special_ticks.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(ticks, ["Q - P", "R - P", "R - Q"]);
    // Plots: not significant (black), significant (red), the zero line.
    let colors: Vec<_> = layer.plots.iter().map(|pl| pl.symbol.color).collect();
    assert_eq!(colors[0], argos_core::Color::rgb(0, 0, 0));
    assert_eq!(colors[1], argos_core::Color::rgb(255, 0, 0));
    assert_eq!(layer.plots.len(), 3);
}

#[test]
fn the_comparison_plot_is_off_by_default_and_adds_its_columns_after_the_others() {
    let (mut p, book, ids) = pqr();
    let plain = AnovaSpec { comparison: Some(MeansComparison::Tukey), ..Default::default() };
    let (_, before) = analyze(&mut p, book, &ids, Tool::Anova(plain.clone())).unwrap();
    let (r, with) = analyze(&mut p, book, &ids, Tool::Anova(comparison_plot(MeansComparison::Tukey))).unwrap();
    assert_eq!(graphs(&r).len(), 1);
    assert_eq!(format!("{:?}", &with[..before.len()]), format!("{before:?}"), "the old columns stay as they are");
}

#[test]
fn holm_gives_no_intervals_so_a_note_and_no_graph() {
    let (mut p, book, ids) = pqr();
    let spec = comparison_plot(MeansComparison::HolmBonferroni);
    let (r, _) = analyze(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    assert!(graphs(&r).is_empty(), "no graph without intervals");
    assert!(
        r.notes
            .iter()
            .any(|n| n == "The means comparison plot needs confidence intervals; Bonferroni-Holm gives none."),
        "{:?}",
        r.notes
    );
}

#[test]
fn a_comparison_plot_without_a_comparison_is_refused() {
    let (mut p, book, ids) = pqr();
    let spec = AnovaSpec {
        comparison: None,
        extras: AnovaExtras { means_comparison_plot: true, ..Default::default() },
        ..Default::default()
    };
    let err = match analyze(&mut p, book, &ids, Tool::Anova(spec)) {
        Err(e) => e,
        Ok(_) => panic!("the plot without a comparison is refused"),
    };
    assert!(err.to_string().contains("the means comparison plot needs a means comparison"), "{err}");
}

#[test]
fn welch_plots_games_howell_with_the_limits_of_its_own_table() {
    let (mut p, book, ids) = pqr();
    let spec = AnovaSpec { equal_variance: false, ..comparison_plot(MeansComparison::Tukey) };
    let (r, cols) = analyze(&mut p, book, &ids, Tool::Anova(spec)).unwrap();
    assert_eq!(graphs(&r).len(), 1);
    let title = "Means Comparison Plot (Games-Howell): Factor";
    assert_eq!(p.graph(graphs(&r)[0]).unwrap().long_name, title);
    let lcl = after(&cols, "Games-Howell comparison", "LCL").3.clone();
    let ucl = after(&cols, "Games-Howell comparison", "UCL").3.clone();
    let rows = pairs_of_plot(&cols, title);
    for (k, (_, diff, half)) in rows.iter().enumerate() {
        close(diff - half, lcl[k]);
        close(diff + half, ucl[k]);
    }
}

#[test]
fn many_pairs_give_a_note_and_no_graph() {
    let mut p = Project::new();
    let book = p.add_workbook("many");
    let ids: Vec<ColumnId> = (0..15)
        .map(|g| {
            add(&mut p, book, &format!("g{g}"), ColumnData::numeric(vec![g as f64, g as f64 + 1.0, g as f64 + 0.5]))
        })
        .collect();
    let (r, _) = analyze(&mut p, book, &ids, Tool::Anova(comparison_plot(MeansComparison::Tukey))).unwrap();
    assert!(graphs(&r).is_empty(), "105 pairs: no graph");
    assert!(r.notes.iter().any(|n| n.contains("has 105 pairs")), "{:?}", r.notes);
}

/// Long pair labels ("x / p - y / q") would print over each other side by side: they turn by 90 degrees.
#[test]
fn the_two_way_plot_turns_its_long_labels_and_the_one_way_plot_keeps_them_level() {
    let (mut p, book, ids) = two_way_indexed(false);
    let spec = TwoWayAnovaSpec { comparison: Some(MeansComparison::Tukey), ..Default::default() };
    let spec = TwoWayAnovaSpec { extras: AnovaExtras { means_comparison_plot: true, ..Default::default() }, ..spec };
    let (r, _) = analyze(&mut p, book, &ids, Tool::TwoWayAnova(spec)).unwrap();
    let g = graphs(&r);
    let axis = &p.graph(g[2]).unwrap().layers[0].x_axis;
    assert_eq!(axis.special_ticks.len(), 15, "the A*B pairs: 3 x 5 pairs of the 6 cells");
    assert_eq!(axis.tick_label_angle_deg, 90.0, "labels such as 'x / p - y / q' are turned");

    let (mut p, book, ids) = pqr();
    let (r, _) = analyze(&mut p, book, &ids, Tool::Anova(comparison_plot(MeansComparison::Tukey))).unwrap();
    let axis = &p.graph(graphs(&r)[0]).unwrap().layers[0].x_axis;
    assert_eq!(axis.tick_label_angle_deg, 0.0, "three short labels stay level");
}

/// Fourteen levels give 91 pairs: 91 labels turned by 90 degrees would overlap, so every fourth label is shown
/// (ceil(91 / 25) = 4) and the others stay blank, with their tick marks.
#[test]
fn many_pairs_show_every_nth_label_and_keep_every_tick() {
    let mut p = Project::new();
    let book = p.add_workbook("fourteen");
    let ids: Vec<ColumnId> = (0..14)
        .map(|g| {
            add(&mut p, book, &format!("g{g}"), ColumnData::numeric(vec![g as f64, g as f64 + 1.0, g as f64 + 0.5]))
        })
        .collect();
    let (r, _) = analyze(&mut p, book, &ids, Tool::Anova(comparison_plot(MeansComparison::Tukey))).unwrap();
    let g = graphs(&r);
    assert_eq!(g.len(), 1, "91 pairs: one graph");
    let axis = &p.graph(g[0]).unwrap().layers[0].x_axis;
    assert_eq!(axis.special_ticks.len(), 91, "every pair keeps its tick");
    assert_eq!(axis.special_ticks[0].value, 1.0);
    assert_eq!(axis.special_ticks[90].value, 91.0);
    let labelled: Vec<usize> =
        axis.special_ticks.iter().enumerate().filter(|(_, t)| !t.label.trim().is_empty()).map(|(i, _)| i).collect();
    assert!(axis.special_ticks.iter().all(|t| !t.label.is_empty()), "an empty label would be drawn as the number");
    assert_eq!(labelled.len(), 23, "the labels at 0, 4, 8, ... are shown");
    assert!(labelled.iter().all(|i| i % 4 == 0), "{labelled:?}");
    assert_eq!(axis.special_ticks[0].label, "g1 - g0");
    assert_eq!(axis.tick_label_angle_deg, 90.0);
}

#[test]
fn the_two_way_plot_has_one_graph_per_factor_and_interaction_and_one_undo_removes_them() {
    let (mut p, book, ids) = two_way_indexed(false);
    let spec = TwoWayAnovaSpec { comparison: Some(MeansComparison::Tukey), ..Default::default() };
    let spec = TwoWayAnovaSpec { extras: AnovaExtras { means_comparison_plot: true, ..Default::default() }, ..spec };
    let (r, _) = analyze(&mut p, book, &ids, Tool::TwoWayAnova(spec)).unwrap();
    let titles: Vec<String> = graphs(&r).iter().map(|g| p.graph(*g).unwrap().long_name.clone()).collect();
    assert_eq!(
        titles,
        ["Means Comparison Plot (Tukey): A", "Means Comparison Plot (Tukey): B", "Means Comparison Plot (Tukey): A*B"]
    );
    let mut doc = Document::new(p);
    let book = doc.project().workbooks().next().unwrap().id;
    let before = doc.project().graphs().count();
    let sheets = doc.project().workbook(book).unwrap().sheets.len();
    let request = Request {
        columns: ids.clone(),
        rows: RowRange::All,
        tool: Tool::TwoWayAnova(TwoWayAnovaSpec {
            comparison: Some(MeansComparison::Tukey),
            extras: AnovaExtras { means_comparison_plot: true, ..Default::default() },
            ..Default::default()
        }),
    };
    doc.apply("Two-way ANOVA", |p| p.analyze_to(&request, &OutputTarget::NewSheet)).unwrap();
    assert_eq!(doc.project().graphs().count(), before + 3);
    doc.undo();
    assert_eq!(doc.project().workbook(book).unwrap().sheets.len(), sheets);
    assert_eq!(doc.project().graphs().count(), before, "the three plots are gone");
}
