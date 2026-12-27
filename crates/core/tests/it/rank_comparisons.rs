//! T791 through `Project::analyze`: indexed input of the nonparametric tests, and the Dunn and Nemenyi comparisons on
//! the report sheet. The numbers of the comparisons are checked in `crates/calc/tests/it/reference_rank_comparisons.rs`;
//! the mileage table and its chi-square 12.59645, p 0.0056 are those of OriginLab's tutorial "Non-parametric
//! Statistics Overview".

use argos_core::analysis::{
    AnalysisError, FriedmanSpec, KruskalWallisSpec, KsTwoSampleSpec, MannWhitneySpec, MedianTestSpec, OutputTarget,
    PAdjust, RankComparisons, Request, RowRange, Tool,
};
use argos_core::compplot::{ComparisonPlotOptions, read_pairs};
use argos_core::{ColumnData, ColumnId, Designation, Project, WindowId};

const GROUPS: [&[f64]; 4] = [
    &[26.1, 28.4, 24.3, 26.2, 27.8, 30.6, 28.1],
    &[32.2, 34.3, 29.5, 35.6, 32.5, 30.2],
    &[24.5, 23.5, 26.4, 27.1, 29.9],
    &[28.4, 34.2, 29.5, 32.2],
];
const NAMES: [&str; 4] = ["GMC", "Infinity", "Saab", "Kia"];

fn add(p: &mut Project, book: WindowId, name: &str, data: ColumnData) -> ColumnId {
    let id = p.add_column(book, 0, Designation::Y, data).unwrap();
    p.column_mut(id).unwrap().long_name = name.into();
    id
}

fn project(columns: Vec<(&str, ColumnData)>) -> (Project, WindowId, Vec<ColumnId>) {
    let mut p = Project::new();
    let book = p.add_workbook("data");
    let ids = columns.into_iter().map(|(n, d)| add(&mut p, book, n, d)).collect();
    (p, book, ids)
}

fn raw(groups: &[&[f64]], names: &[&str]) -> (Project, WindowId, Vec<ColumnId>) {
    project(names.iter().zip(groups).map(|(n, g)| (*n, ColumnData::numeric(g.to_vec()))).collect())
}

fn text(v: Vec<String>) -> ColumnData {
    ColumnData::text(v)
}

/// The groups row by row in turn, so that the levels first appear in the order of `names`.
fn indexed(groups: &[&[f64]], names: &[&str]) -> (Project, WindowId, Vec<ColumnId>) {
    let (mut level, mut y) = (Vec::new(), Vec::new());
    for row in 0..16 {
        for (g, name) in groups.iter().zip(names) {
            if let Some(v) = g.get(row) {
                level.push(name.to_string());
                y.push(*v);
            }
        }
    }
    project(vec![("maker", text(level)), ("mpg", ColumnData::numeric(y))])
}

type Sheet = Vec<(String, Vec<String>, Vec<f64>)>;

fn run(p: &mut Project, book: WindowId, ids: &[ColumnId], tool: Tool) -> Result<Sheet, AnalysisError> {
    p.analyze_to(&Request { columns: ids.to_vec(), rows: RowRange::All, tool }, &OutputTarget::NewSheet)?;
    let sheet = p.workbook(book).unwrap().sheets.last().unwrap();
    Ok(sheet
        .columns
        .iter()
        .map(|c| {
            (
                c.long_name.clone(),
                c.text().map(<[String]>::to_vec).unwrap_or_default(),
                c.numeric().map(<[f64]>::to_vec).unwrap_or_default(),
            )
        })
        .collect())
}

fn numbers<'a>(sheet: &'a Sheet, name: &str) -> &'a [f64] {
    &sheet.iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("no column {name}")).2
}

fn texts<'a>(sheet: &'a Sheet, name: &str) -> &'a [String] {
    &sheet.iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("no column {name}")).1
}

const DUNN: RankComparisons = RankComparisons { dunn: true, adjust: PAdjust::Bonferroni, alpha: 0.05 };

fn tools(is_indexed: bool) -> [Tool; 2] {
    [
        Tool::KruskalWallis(KruskalWallisSpec { alpha: 0.05, indexed: is_indexed, comparisons: DUNN }),
        Tool::MedianTest(MedianTestSpec { alpha: 0.05, indexed: is_indexed, comparisons: DUNN }),
    ]
}

/// Indexed and raw runs of the same numbers give the same sheet, and the comparisons feed the plot.
#[test]
fn indexed_and_raw_groups_give_the_same_report_with_dunns_test() {
    for (a, b) in tools(false).into_iter().zip(tools(true)) {
        let (mut p, book, ids) = raw(&GROUPS, &NAMES);
        let wide = run(&mut p, book, &ids, a).unwrap();
        let (mut q, book2, ids2) = indexed(&GROUPS, &NAMES);
        let long = run(&mut q, book2, &ids2, b).unwrap();
        assert_eq!(wide.len(), long.len());
        for (x, y) in wide.iter().zip(&long) {
            assert_eq!(x.0, y.0);
            // The first column names the groups: a raw group by its column, an indexed one by its level.
            if x.0 != "Group" {
                assert_eq!(x.1, y.1);
            }
            assert!(x.2.iter().zip(&y.2).all(|(a, b)| a == b || (a.is_nan() && b.is_nan())), "{}", x.0);
        }
        assert_eq!(texts(&wide, "Dunn comparison")[0], "Infinity GMC");
        let pairs = read_pairs(q.workbook(book2).unwrap().sheets.last().unwrap()).unwrap();
        assert_eq!(pairs.len(), 6);
        assert_eq!((pairs[0].a, pairs[0].b), (0, 1));
        assert_eq!(pairs[0].p, numbers(&long, "Prob")[numbers(&long, "Prob").len() - 6]);
        q.comparison_plot(book2, q.workbook(book2).unwrap().sheets.len() - 1, &ComparisonPlotOptions::default())
            .unwrap();
    }
}

#[test]
fn kruskal_wallis_reports_the_tutorials_numbers_and_dunns_adjusted_p() {
    let (mut p, book, ids) = indexed(&GROUPS, &NAMES);
    let sheet = run(&mut p, book, &ids, tools(true)[0].clone()).unwrap();
    let value = numbers(&sheet, "Value");
    assert_eq!(format!("{:.5} {} {:.4}", value[0], value[1], value[2]), "12.59645 3 0.0056");
    assert!((numbers(&sheet, "Unadjusted Prob")[0] - 0.00537669182853443).abs() < 1e-9);
    // "Prob" of the comparisons is the adjusted one.
    let prob = numbers(&sheet, "Prob");
    assert!((prob[0] - 6.0 * 0.00537669182853443).abs() < 1e-9);
    assert_eq!(&numbers(&sheet, "Sig")[..3], &[1.0, 0.0, 1.0]);
    // Without comparisons the sheet has none, and there is nothing to plot.
    let (mut q, book, ids) = raw(&GROUPS, &NAMES);
    let tool = Tool::KruskalWallis(KruskalWallisSpec::default());
    let plain = run(&mut q, book, &ids, tool).unwrap();
    assert!(plain.iter().all(|c| c.0 != "Dunn comparison"));
    assert!(!q.can_comparison_plot(book, q.workbook(book).unwrap().sheets.len() - 1));
}

const BLOCKS: [&[f64]; 3] = [
    &[31.0, 31.0, 45.0, 21.0, 42.0, 32.0, 29.0, 50.0],
    &[27.0, 28.0, 29.0, 18.0, 36.0, 17.0, 29.0, 41.0],
    &[24.0, 18.0, 46.0, 48.0, 24.0, 40.0, 29.0, 33.0],
];

/// Factor, data, subject; `skip` leaves one row out.
fn blocks_indexed(skip: Option<usize>) -> (Project, WindowId, Vec<ColumnId>) {
    let (mut f, mut y, mut s) = (Vec::new(), Vec::new(), Vec::new());
    for (subject, t) in (0..8).flat_map(|s| (0..3).map(move |t| (s, t))) {
        f.push(["a", "b", "c"][t].to_string());
        y.push(BLOCKS[t][subject]);
        s.push((subject + 1) as f64);
    }
    if let Some(row) = skip {
        f.remove(row);
        y.remove(row);
        s.remove(row);
    }
    project(vec![("drug", text(f)), ("score", ColumnData::numeric(y)), ("who", ColumnData::numeric(s))])
}

fn friedman(indexed: bool) -> Tool {
    Tool::Friedman(FriedmanSpec { alpha: 0.05, indexed, comparisons: DUNN, nemenyi: true })
}

#[test]
fn indexed_and_raw_friedman_agree_and_list_both_comparisons() {
    let (mut p, book, ids) = raw(&BLOCKS, &["a", "b", "c"]);
    let wide = run(&mut p, book, &ids, friedman(false)).unwrap();
    let (mut q, book2, ids2) = blocks_indexed(None);
    let long = run(&mut q, book2, &ids2, friedman(true)).unwrap();
    assert_eq!(texts(&wide, "Treatment"), ["A: a", "B: b", "C: c"]);
    assert_eq!(texts(&long, "Treatment"), ["a", "b", "c"]);
    assert_eq!(wide[1..], long[1..]);
    assert_eq!(numbers(&long, "Value")[0], 3.25);
    assert_eq!(texts(&long, "Nemenyi comparison"), ["b a", "c a", "c b"]);
    assert_eq!(texts(&long, "Dunn comparison"), ["b a", "c a", "c b"]);
    assert!((numbers(&long, "q Value")[0] - 2.4748737341529163).abs() < 1e-12);
    assert!((numbers(&long, "Z Value")[0] + 1.75).abs() < 1e-12);
}

/// The same numbers as `blocks_indexed`, with the spelling of the names varied: a level is `ctrl` or `CTRL` (one
/// level, as Origin reads it), and a subject is `S1` or `S1 ` with a trailing blank (one subject).
fn blocks_spelled() -> (Project, WindowId, Vec<ColumnId>) {
    let (mut f, mut y, mut s) = (Vec::new(), Vec::new(), Vec::new());
    for (subject, t) in (0..8).flat_map(|s| (0..3).map(move |t| (s, t))) {
        let level = ["ctrl", "trt", "x"][t];
        f.push(if subject % 2 == 0 { level.to_string() } else { level.to_uppercase() });
        s.push(if t % 2 == 0 { format!("S{}", subject + 1) } else { format!("S{} ", subject + 1) });
        y.push(BLOCKS[t][subject]);
    }
    project(vec![("drug", text(f)), ("score", ColumnData::numeric(y)), ("who", text(s))])
}

#[test]
fn friedman_reads_levels_ignoring_case_and_subjects_ignoring_blanks() {
    let (mut p, book, ids) = raw(&BLOCKS, &["ctrl", "trt", "x"]);
    let wide = run(&mut p, book, &ids, friedman(false)).unwrap();
    let (mut q, book2, ids2) = blocks_spelled();
    let long = run(&mut q, book2, &ids2, friedman(true)).unwrap();
    assert_eq!(texts(&long, "Treatment"), ["ctrl", "trt", "x"]);
    assert_eq!(wide[1..], long[1..]);
}

#[test]
fn an_unbalanced_indexed_design_is_refused_with_the_missing_cell() {
    let (mut p, book, ids) = blocks_indexed(Some(4));
    let e = run(&mut p, book, &ids, friedman(true)).unwrap_err().to_string();
    assert!(e.contains("balanced") && e.contains("subject 2 has no number for b"), "{e}");
    // Two numbers for one cell.
    let (mut p, book, ids) = blocks_indexed(None);
    p.column_mut(ids[2]).unwrap().data = ColumnData::numeric([1.0; 24].to_vec());
    let e = run(&mut p, book, &ids, friedman(true)).unwrap_err().to_string();
    assert!(e.contains("more than one number"), "{e}");
    let e = run(&mut p, book, &ids[..2], friedman(true)).unwrap_err().to_string();
    assert!(e.contains("three columns"), "{e}");
}

#[test]
fn two_sample_tests_take_indexed_data_of_two_groups_only() {
    let two = [
        Tool::MannWhitney(MannWhitneySpec { indexed: true, exact: true, ..Default::default() }),
        Tool::KsTwoSample(KsTwoSampleSpec { indexed: true, ..Default::default() }),
    ];
    let wide = [
        Tool::MannWhitney(MannWhitneySpec { exact: true, ..Default::default() }),
        Tool::KsTwoSample(KsTwoSampleSpec::default()),
    ];
    for (indexed_tool, raw_tool) in two.into_iter().zip(wide) {
        let (mut q, book2, ids2) = indexed(&GROUPS[..2], &NAMES[..2]);
        let long = run(&mut q, book2, &ids2, indexed_tool.clone()).unwrap();
        let (mut p, book, ids) = raw(&GROUPS[..2], &NAMES[..2]);
        let wide = run(&mut p, book, &ids, raw_tool).unwrap();
        assert_eq!(format!("{wide:?}"), format!("{long:?}"));
        let (mut q, book, ids) = indexed(&GROUPS, &NAMES);
        let e = run(&mut q, book, &ids, indexed_tool).unwrap_err().to_string();
        assert!(e.contains("two groups") && e.contains("has 4"), "{e}");
    }
}
