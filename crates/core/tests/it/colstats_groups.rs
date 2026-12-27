//! T839: Statistics on Columns with group columns, Combined as Single Dataset and the Extreme Values sheet; the
//! interpolation rule of the quantiles; Statistics on Rows with confidence limits and percentiles. Expected numbers are
//! the brief's, or from scipy (`/opt/ref/bin/python`: numpy.percentile with the averaged_inverted_cdf method, and
//! scipy.stats.t for the limits); Origin's own output was not available here.
use argos_core::{
    Project,
    analysis::{
        QuantileMethod, Report, Request, ResultTable, RowRange, RowStatsSpec, StatQuantities, StatQuantity,
        StatWeights, StatisticsSpec, Tool,
    },
    column::{ColumnData, Designation},
    ids::{ColumnId, WindowId},
};

fn sheet(columns: &[(Designation, ColumnData)]) -> (Project, WindowId, Vec<ColumnId>) {
    let mut p = Project::new();
    let book = p.add_workbook("Data");
    let ids = columns.iter().map(|(d, c)| p.add_column(book, 0, *d, c.clone()).unwrap()).collect();
    (p, book, ids)
}

fn run(p: &mut Project, columns: &[ColumnId], spec: StatisticsSpec) -> Result<Report, String> {
    let request = Request { columns: columns.to_vec(), rows: RowRange::All, tool: Tool::Statistics(spec) };
    p.analyze(&request).map_err(|e| e.to_string())
}

fn at(t: &ResultTable, name: &str) -> usize {
    t.headers.iter().position(|h| h == name).unwrap_or_else(|| panic!("no {name} in {:?}", t.headers))
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-9, "{got} != {want}");
}

const A: [f64; 10] = [7.0, 1.0, 12.0, 4.0, 9.0, 15.0, 2.0, 20.0, 5.0, 10.0];
const B: [f64; 7] = [3.0, 8.0, 1.0, 9.0, 4.0, 6.0, 2.0];
const X: [f64; 10] = [5.0, 7.5, 6.0, 9.0, 4.0, 11.0, 8.0, f64::NAN, 10.0, 3.0];
const Y: [f64; 10] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];

/// The brief's groups: `a` and `b`, with an empty group cell at row 9 and a missing value at row 8.
fn groups() -> ColumnData {
    let g = ["a", "b", "a", "b", "a", "b", "a", "b", "", "b"];
    ColumnData::text(g.iter().map(|s| s.to_string()).collect())
}

fn result_sheet(p: &Project, book: WindowId, index: usize) -> &argos_core::worksheet::Worksheet {
    &p.workbook(book).unwrap().sheets[index]
}

#[test]
fn groups_give_one_row_per_group_with_the_brief_numbers() {
    let (mut p, book, ids) =
        sheet(&[(Designation::Y, ColumnData::numeric(X.to_vec())), (Designation::Label, groups())]);
    p.column_mut(ids[1]).unwrap().long_name = "Group".into();
    let mut spec = StatisticsSpec { groups: vec![ids[1]], ..StatisticsSpec::default() };
    spec.add("indexmin").unwrap();
    spec.add("indexmax").unwrap();
    let r = run(&mut p, &ids[..1], spec).unwrap();
    let t = r.table.unwrap();
    assert_eq!(t.rows.len(), 2, "one row for a, one for b");
    let (a, b) = (0, 1);
    let v = |row: usize, name: &str| t.rows[row].1[at(&t, name)];
    // Group a: 5, 6, 4, 8. Group b: 7.5, 9, 11, 3 and one missing value; the row with the empty group cell is left out.
    for (row, n, missing, mean, sd, sem, min, max, q1, median, q3, imin, imax) in [
        (a, 4.0, 0.0, 5.75, 1.707825128, 0.8539125638, 4.0, 8.0, 4.5, 5.5, 7.0, 5.0, 7.0),
        (b, 4.0, 1.0, 7.625, 3.400367627, 1.700183814, 3.0, 11.0, 5.25, 8.25, 10.0, 10.0, 6.0),
    ] {
        assert_eq!(v(row, "N"), n);
        assert_eq!(v(row, "Missing"), missing);
        close(v(row, "Mean"), mean);
        close(v(row, "SD"), sd);
        close(v(row, "SEM"), sem);
        close(v(row, "Minimum"), min);
        close(v(row, "Maximum"), max);
        close(v(row, "Q1"), q1);
        close(v(row, "Median"), median);
        close(v(row, "Q3"), q3);
        // The index is the row in the input column, not in the group.
        close(v(row, "Index of Minimum"), imin);
        close(v(row, "Index of Maximum"), imax);
    }
    // The table names the group in each row; the Data column keeps the plain label of the data set.
    assert_eq!((t.rows[a].0.as_str(), t.rows[b].0.as_str()), ("A [Group=a]", "A [Group=b]"));
    // The result sheet: Data, then the group column with the group values, then the numbers.
    let ws = result_sheet(&p, book, r.new_sheet.unwrap());
    assert_eq!(ws.columns[0].long_name, "Data");
    assert_eq!(ws.columns[0].data.text_cell(0), ws.columns[0].data.text_cell(1), "the plain label is the same");
    assert_ne!(ws.columns[0].data.text_cell(0), Some("X [Group=a]"));
    assert_eq!(ws.columns[1].long_name, "Group");
    assert_eq!(ws.columns[1].data.text_cell(0), Some("a"));
    assert_eq!(ws.columns[1].data.text_cell(1), Some("b"));
    assert!(r.notes.iter().any(|n| n.starts_with("Groups: Group.")), "{:?}", r.notes);
}

#[test]
fn numeric_group_columns_stay_numbers_and_sort_as_numbers() {
    let g = ColumnData::numeric(vec![10.0, 2.0, 10.0, 2.0, 2.0, 10.0, 2.0, 10.0, 2.0, 10.0]);
    let (mut p, book, ids) = sheet(&[(Designation::Y, ColumnData::numeric(X.to_vec())), (Designation::Label, g)]);
    let spec = StatisticsSpec { groups: vec![ids[1]], ..StatisticsSpec::default() };
    let r = run(&mut p, &ids[..1], spec).unwrap();
    let t = r.table.unwrap();
    // Numbers ascend: group 2 first.
    assert_eq!(t.rows.len(), 2);
    // Group 2 holds rows 2, 4, 5, 7 and 9 (X: 7.5, 9, 4, 8, 10); no value is missing.
    assert_eq!((t.rows[0].1[at(&t, "N")], t.rows[0].1[at(&t, "Missing")]), (5.0, 0.0));
    let ws = result_sheet(&p, book, r.new_sheet.unwrap());
    assert_eq!(ws.columns[1].numeric().unwrap(), &[2.0, 10.0]);
}

#[test]
fn group_columns_refuse_data_columns_duplicates_and_too_many_groups() {
    let (mut p, _, ids) = sheet(&[(Designation::Y, ColumnData::numeric(X.to_vec())), (Designation::Label, groups())]);
    let spec = |groups: Vec<ColumnId>| StatisticsSpec { groups, ..StatisticsSpec::default() };
    // A numeric data column chosen as a group column too.
    let e = run(&mut p, &ids[..1], spec(vec![ids[0]])).unwrap_err();
    assert!(e.contains("is a data column and a group column"), "{e}");
    let e = run(&mut p, &ids[..1], spec(vec![ids[1], ids[1]])).unwrap_err();
    assert!(e.contains("chosen twice"), "{e}");
    // 1001 different groups are refused; 1000 are allowed.
    let n = 1001;
    let big: Vec<f64> = (0..n).map(|i| i as f64).collect();
    let (mut q, _, qids) = sheet(&[
        (Designation::Y, ColumnData::numeric(vec![1.0; n])),
        (Designation::Label, ColumnData::numeric(big.clone())),
    ]);
    let e = run(&mut q, &qids[..1], spec(vec![qids[1]])).unwrap_err();
    assert!(e.contains("more than 1000 different groups"), "{e}");
    let (mut q, _, qids) = sheet(&[
        (Designation::Y, ColumnData::numeric(vec![1.0; n - 1])),
        (Designation::Label, ColumnData::numeric(big[..n - 1].to_vec())),
    ]);
    let t = run(&mut q, &qids[..1], spec(vec![qids[1]])).unwrap().table.unwrap();
    assert_eq!(t.rows.len(), 1000);
}

#[test]
fn a_masked_group_cell_leaves_its_row_out() {
    let (mut p, _, ids) = sheet(&[(Designation::Y, ColumnData::numeric(X.to_vec())), (Designation::Label, groups())]);
    // Mask row 2 (a 7.5 of group b): group b then has 3 numbers and no missing value.
    p.column_mut(ids[1]).unwrap().mask.insert(1);
    let spec = StatisticsSpec { groups: vec![ids[1]], ..StatisticsSpec::default() };
    let t = run(&mut p, &ids[..1], spec).unwrap().table.unwrap();
    let n = at(&t, "N");
    assert_eq!((t.rows[0].1[n], t.rows[1].1[n]), (4.0, 3.0));
    assert_eq!(t.rows[1].1[at(&t, "Missing")], 1.0);
}

#[test]
fn extreme_values_list_the_lowest_and_highest_of_each_data_set() {
    let (mut p, book, ids) =
        sheet(&[(Designation::Y, ColumnData::numeric(A.to_vec())), (Designation::Y, ColumnData::numeric(B.to_vec()))]);
    let spec = StatisticsSpec { extremes: true, ..StatisticsSpec::default() };
    let r = run(&mut p, &ids, spec).unwrap();
    let t = r.table.unwrap();
    assert_eq!(t.rows.len(), 2, "the table of statistics is still written");
    assert_eq!(r.more_sheets.len(), 1);
    let ws = result_sheet(&p, book, r.more_sheets[0]);
    assert!(ws.name.starts_with("ExtremeValues"), "{}", ws.name);
    let column = |name: &str| ws.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
    // A has ten numbers (l = 5), B seven (l = 3).
    assert_eq!(column("Rank"), [1.0, 2.0, 3.0, 4.0, 5.0, 1.0, 2.0, 3.0]);
    assert_eq!(column("Lowest"), [1.0, 2.0, 4.0, 5.0, 7.0, 1.0, 2.0, 3.0]);
    assert_eq!(column("Highest"), [9.0, 10.0, 12.0, 15.0, 20.0, 6.0, 8.0, 9.0]);
    let data = &ws.columns[0];
    assert_eq!(data.long_name, "Data");
    assert_eq!(
        (data.data.text_cell(0), data.data.text_cell(5)),
        (Some(t.rows[0].0.as_str()), Some(t.rows[1].0.as_str()))
    );
    assert_eq!(ws.columns.last().unwrap().long_name, "Highest");
}

#[test]
fn extreme_values_of_small_sets_and_units() {
    let two = [4.0, 1.0];
    let one = [7.0];
    let (mut p, book, ids) = sheet(&[
        (Designation::Y, ColumnData::numeric(two.to_vec())),
        (Designation::Y, ColumnData::numeric(one.to_vec())),
    ]);
    p.column_mut(ids[0]).unwrap().units = "V".into();
    p.column_mut(ids[1]).unwrap().units = "V".into();
    let spec = StatisticsSpec { extremes: true, ..StatisticsSpec::default() };
    let r = run(&mut p, &ids, spec).unwrap();
    // Two numbers give one row (l = 1); one number gives none, with a note.
    let ws = result_sheet(&p, book, r.more_sheets[0]);
    let lowest = ws.columns.iter().find(|c| c.long_name == "Lowest").unwrap();
    assert_eq!(lowest.numeric().unwrap(), &[1.0]);
    assert_eq!(lowest.units, "V", "the unit of the data when all inputs share it");
    assert!(r.notes.iter().any(|n| n.contains("fewer than two numbers")), "{:?}", r.notes);
}

#[test]
fn combined_columns_form_one_data_set_in_the_order_chosen() {
    let (mut p, book, ids) =
        sheet(&[(Designation::Y, ColumnData::numeric(A.to_vec())), (Designation::Y, ColumnData::numeric(B.to_vec()))]);
    let mut spec = StatisticsSpec { combined: true, ..StatisticsSpec::default() };
    spec.add("indexmin").unwrap();
    spec.add("indexmax").unwrap();
    let r = run(&mut p, &ids, spec).unwrap();
    let t = r.table.unwrap();
    assert_eq!(t.rows.len(), 1);
    assert_eq!(t.rows[0].0, "A, B");
    let v = |name: &str| t.rows[0].1[at(&t, name)];
    // The 17 numbers of A then B (scipy: mean 6.941176470588235, SD 5.22578448937686, sum 118, quartiles 3, 6, 9).
    assert_eq!(v("N"), 17.0);
    close(v("Mean"), 118.0 / 17.0);
    close(v("SD"), 5.22578448937686);
    close(v("Sum"), 118.0);
    close(v("Q1"), 3.0);
    close(v("Median"), 6.0);
    close(v("Q3"), 9.0);
    // The first 1 is row 2 of A; the 20 is row 8 of A. Positions count the appended list.
    assert_eq!((v("Index of Minimum"), v("Index of Maximum")), (2.0, 8.0));
    assert!(r.notes.iter().any(|n| n.starts_with("Combined:")), "{:?}", r.notes);
    let ws = result_sheet(&p, book, r.new_sheet.unwrap());
    assert_eq!(ws.columns[0].data.text_cell(0), Some("A, B"));
}

#[test]
fn combined_with_groups_pools_the_rows_of_each_group() {
    let (mut p, book, ids) = sheet(&[
        (Designation::Y, ColumnData::numeric(X.to_vec())),
        (Designation::Y, ColumnData::numeric(Y.to_vec())),
        (Designation::Label, groups()),
    ]);
    let mut spec = StatisticsSpec { combined: true, groups: vec![ids[2]], ..StatisticsSpec::default() };
    spec.add("indexmin").unwrap();
    spec.add("indexmax").unwrap();
    let t = run(&mut p, &ids[..2], spec).unwrap().table.unwrap();
    assert_eq!(t.rows.len(), 2);
    let v = |row: usize, name: &str| t.rows[row].1[at(&t, name)];
    // Group a: X rows 1, 3, 5, 7 and Y rows 1, 3, 5, 7 (scipy: N 8, mean 4.875, SD 2.2320714274285347).
    assert_eq!(v(0, "N"), 8.0);
    close(v(0, "Mean"), 4.875);
    close(v(0, "SD"), 2.2320714274285347);
    close(v(0, "Median"), 5.0);
    // Index: the position in the appended list of the two columns (Y row 1 is position 11, X row 7 is 7).
    assert_eq!((v(0, "Index of Minimum"), v(0, "Index of Maximum")), (11.0, 7.0));
    // Group b: X rows 2, 4, 6, 8 (missing), 10 and Y rows 2, 4, 6, 8, 10.
    assert_eq!((v(1, "N"), v(1, "Missing")), (9.0, 1.0));
    close(v(1, "Mean"), 6.722222222222222);
    close(v(1, "SD"), 3.1732387941099613);
    close(v(1, "Q1"), 4.0);
    close(v(1, "Q3"), 9.0);
    assert_eq!((v(1, "Index of Minimum"), v(1, "Index of Maximum")), (12.0, 6.0));
    let _ = book;
}

#[test]
fn the_interpolation_rule_changes_the_quartiles_and_leaves_a_note() {
    let (mut p, _, ids) = sheet(&[(Designation::Y, ColumnData::numeric(A.to_vec()))]);
    let spec = StatisticsSpec { quantile: QuantileMethod::WeightedRight, ..StatisticsSpec::default() };
    let r = run(&mut p, &ids, spec).unwrap();
    let t = r.table.unwrap();
    let v = |name: &str| t.rows[0].1[at(&t, name)];
    // Weighted Average Right for A (brief): 3.5, 8, 12.75.
    assert_eq!((v("Q1"), v("Median"), v("Q3")), (3.5, 8.0, 12.75));
    assert!(r.notes.iter().any(|n| n == "Interpolation of quantiles: Weighted Average Right."), "{:?}", r.notes);
    // The default rule has no note and the Origin quartiles.
    let r = run(&mut p, &ids, StatisticsSpec::default()).unwrap();
    let t = r.table.unwrap();
    assert_eq!((t.rows[0].1[at(&t, "Q1")], t.rows[0].1[at(&t, "Q3")]), (4.0, 12.0));
    assert!(r.notes.iter().all(|n| !n.starts_with("Interpolation")), "{:?}", r.notes);
}

#[test]
fn tukey_hinges_and_custom_percentiles_say_that_they_use_averaging() {
    let (mut p, _, ids) = sheet(&[(Designation::Y, ColumnData::numeric(B.to_vec()))]);
    let spec =
        StatisticsSpec { quantile: QuantileMethod::Tukey, percentiles: vec![10.0, 90.0], ..StatisticsSpec::default() };
    let r = run(&mut p, &ids, spec).unwrap();
    let t = r.table.unwrap();
    let v = |name: &str| t.rows[0].1[at(&t, name)];
    assert_eq!((v("Q1"), v("Median"), v("Q3")), (2.5, 4.0, 7.0));
    // Averaging for P10 and P90 of B: 1 and 9.
    assert_eq!((v("P10"), v("P90")), (1.0, 9.0));
    assert!(r.notes.iter().any(|n| n.starts_with("Tukey Hinges define only the quartiles")), "{:?}", r.notes);
}

#[test]
fn quantile_rule_with_weights_is_ignored_and_says_so() {
    let (mut p, _, ids) = sheet(&[
        (Designation::Y, ColumnData::numeric(A.to_vec())),
        (Designation::Y, ColumnData::numeric(vec![1.0; 10])),
    ]);
    let spec = StatisticsSpec {
        quantile: QuantileMethod::WeightedRight,
        weights: argos_core::analysis::StatWeights::Direct(vec![ids[1]]),
        ..StatisticsSpec::default()
    };
    let r = run(&mut p, &ids[..1], spec).unwrap();
    let t = r.table.unwrap();
    // Unit weights give the averaging quartiles of A, not the right rule.
    assert_eq!(t.rows[0].1[at(&t, "Q1")], 4.0);
    assert!(r.notes.iter().any(|n| n.contains("the interpolation rule is not used")), "{:?}", r.notes);
}

#[test]
fn rows_left_out_by_their_group_do_not_refuse_the_weights() {
    // Row 2 has an empty group cell, so it is left out: its weight (1/0, or a weight of -1 or an error of 0) is not used.
    let g = ColumnData::text(vec!["a".into(), "".into(), "a".into()]);
    let check = |weights: fn(ColumnId) -> StatWeights, y: Vec<f64>, w: Vec<f64>| {
        let (mut p, _, ids) = sheet(&[
            (Designation::Y, ColumnData::numeric(y)),
            (Designation::Y, ColumnData::numeric(w)),
            (Designation::Label, g.clone()),
        ]);
        let spec = StatisticsSpec { groups: vec![ids[2]], weights: weights(ids[1]), ..StatisticsSpec::default() };
        let r = run(&mut p, &ids[..1], spec).unwrap();
        let t = r.table.unwrap();
        assert_eq!(t.rows.len(), 1);
        t.rows[0].1[at(&t, "Mean")]
    };
    // Statistical: 1/5 and 1/6 for the rows in group a: (5 * 0.2 + 6 / 6) / (0.2 + 1/6) = 2 / 0.3666... = 5.4545...
    let mean = check(|_| StatWeights::Statistical, vec![5.0, 0.0, 6.0], vec![0.0; 3]);
    close(mean, 2.0 / (0.2 + 1.0 / 6.0));
    // Direct: a weight of -1 in row 2 is left out.
    close(check(|w| StatWeights::Direct(vec![w]), vec![1.0, 2.0, 3.0], vec![1.0, -1.0, 1.0]), 2.0);
    // Instrumental: an error of 0 in row 2 is left out; the errors 0.5 of rows 1 and 3 give weights 4 and 4.
    close(check(|w| StatWeights::Instrumental(vec![w]), vec![1.0, 2.0, 3.0], vec![0.5, 0.0, 0.5]), 2.0);
}

#[test]
fn a_refused_weight_in_a_group_still_refuses_the_run() {
    let (mut p, _, ids) = sheet(&[
        (Designation::Y, ColumnData::numeric(vec![5.0, 0.0, 6.0])),
        (Designation::Label, ColumnData::text(vec!["a".into(), "a".into(), "a".into()])),
    ]);
    let spec = StatisticsSpec { groups: vec![ids[1]], weights: StatWeights::Statistical, ..StatisticsSpec::default() };
    let e = run(&mut p, &ids[..1], spec).unwrap_err();
    assert!(e.contains("column A, row 2: statistical weighting"), "{e}");
    // Without groups the same row is in the data set, so it refuses the run as well.
    let spec = StatisticsSpec { weights: StatWeights::Statistical, ..StatisticsSpec::default() };
    assert!(run(&mut p, &ids[..1], spec).unwrap_err().contains("row 2"));
}

#[test]
fn notes_are_written_once_and_name_their_group() {
    let (mut p, _, ids) = sheet(&[
        (Designation::Y, ColumnData::numeric(vec![5.0, 0.0, 6.0, 2.0])),
        (Designation::Y, ColumnData::numeric(vec![1.0; 4])),
        (Designation::Label, ColumnData::text(vec!["a".into(), "b".into(), "a".into(), "b".into()])),
    ]);
    p.column_mut(ids[2]).unwrap().long_name = "Group".into();
    let mut spec = StatisticsSpec {
        groups: vec![ids[2]],
        weights: StatWeights::Direct(vec![ids[1]]),
        ..StatisticsSpec::default()
    };
    spec.more = StatQuantities::of(&[StatQuantity::GeometricMean]);
    let r = run(&mut p, &ids[..1], spec).unwrap();
    let weights: Vec<&String> = r.notes.iter().filter(|n| n.starts_with("Weights:")).collect();
    assert_eq!(weights.len(), 1, "{:?}", r.notes);
    assert!(weights[0].starts_with("Weights: A by B."), "the pair is named once: {}", weights[0]);
    let low: Vec<&String> = r.notes.iter().filter(|n| n.contains("at or below 0")).collect();
    assert_eq!(low.len(), 1, "{:?}", r.notes);
    assert!(low[0].starts_with("A [Group=b]: 1 value(s) at or below 0"), "{}", low[0]);
    assert_eq!(r.notes.iter().collect::<std::collections::HashSet<_>>().len(), r.notes.len(), "no note twice");
}

#[test]
fn confidence_level_and_percentiles_are_checked() {
    let (mut p, _, ids) = sheet(&[(Designation::Y, ColumnData::numeric(A.to_vec()))]);
    let bad = |level: f64, percentiles: Vec<f64>| StatisticsSpec {
        confidence_limits: true,
        level,
        percentiles,
        ..StatisticsSpec::default()
    };
    let e = run(&mut p, &ids, bad(1.5, vec![])).unwrap_err();
    assert!(e.contains("between 0 and 1"), "{e}");
    let e = run(&mut p, &ids, bad(0.95, vec![120.0])).unwrap_err();
    assert!(e.contains("between 0 and 100"), "{e}");
}

fn row_sheet() -> (Project, WindowId, Vec<ColumnId>) {
    let nan = f64::NAN;
    sheet(&[
        (Designation::Y, ColumnData::numeric(vec![2.0, 10.0, 7.0])),
        (Designation::Y, ColumnData::numeric(vec![4.0, 11.0, nan])),
        (Designation::Y, ColumnData::numeric(vec![9.0, nan, nan])),
        (Designation::Y, ColumnData::numeric(vec![5.0, 15.0, nan])),
    ])
}

#[test]
fn rows_get_confidence_limits_and_percentiles() {
    let (mut p, book, ids) = row_sheet();
    let spec = RowStatsSpec {
        mean: false,
        sd: false,
        confidence_limits: true,
        percentiles: vec![10.0, 90.0, 40.0],
        ..Default::default()
    };
    p.analyze(&Request { columns: ids, rows: RowRange::All, tool: Tool::RowStatistics(spec) }).unwrap();
    let columns = &p.workbook(book).unwrap().sheets[0].columns;
    let named = |name: &str| {
        columns
            .iter()
            .find(|c| c.long_name == name)
            .unwrap_or_else(|| panic!("no {name} in {:?}", columns.iter().map(|c| &c.long_name).collect::<Vec<_>>()))
            .numeric()
            .unwrap()
            .to_vec()
    };
    let check = |name: &str, want: [f64; 3]| {
        for (g, w) in named(name).iter().zip(want) {
            assert!(g.is_nan() && w.is_nan() || (g - w).abs() < 1e-9, "{name}: {g} != {w}");
        }
    };
    // scipy.stats.t.interval for the rows with two or more numbers; NaN for the row with one.
    check("Lower 95% CL of Mean", [0.315565876967611, 5.427589392271572, f64::NAN]);
    check("Upper 95% CL of Mean", [9.684434123032382, 18.57241060772843, f64::NAN]);
    check("P10", [2.0, 10.0, 7.0]);
    check("P90", [9.0, 15.0, 7.0]);
    check("P40", [4.0, 11.0, 7.0]);
}

#[test]
fn rows_take_the_interpolation_rule_for_quartiles_and_percentiles() {
    let (mut p, book, ids) = row_sheet();
    let spec = RowStatsSpec {
        mean: false,
        sd: false,
        q1: true,
        percentiles: vec![25.0],
        quantile: QuantileMethod::WeightedRight,
        ..Default::default()
    };
    p.analyze(&Request { columns: ids, rows: RowRange::All, tool: Tool::RowStatistics(spec) }).unwrap();
    let columns = &p.workbook(book).unwrap().sheets[0].columns;
    let col = |name: &str| columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
    // Row 1 (2, 4, 5, 9): right rule, (n + 1) p = 1.25: 0.75 * 2 + 0.25 * 4 = 2.5.
    assert_eq!(col("Q1")[0], 2.5);
    assert_eq!(col("P25")[0], 2.5);
    // Row 2 (10, 11, 15): (n + 1) p = 1 is whole, so the first value, 10.
    assert_eq!(col("P25")[1], 10.0);
}

#[test]
fn rows_take_the_interpolation_rule_for_the_iqr() {
    let (mut p, book, ids) = row_sheet();
    let spec = RowStatsSpec {
        mean: false,
        sd: false,
        q1: true,
        q3: true,
        more: StatQuantities::of(&[StatQuantity::Iqr]),
        quantile: QuantileMethod::WeightedRight,
        ..Default::default()
    };
    p.analyze(&Request { columns: ids, rows: RowRange::All, tool: Tool::RowStatistics(spec) }).unwrap();
    let columns = &p.workbook(book).unwrap().sheets[0].columns;
    let col = |name: &str| {
        columns
            .iter()
            .find(|c| c.long_name == name)
            .unwrap_or_else(|| panic!("no {name} in {:?}", columns.iter().map(|c| &c.long_name).collect::<Vec<_>>()))
            .numeric()
            .unwrap()
            .to_vec()
    };
    // Row 1 holds 2, 4, 9, 5 (sorted 2, 4, 5, 9): right rule gives Q1 2.5, Q3 8 and IQR 5.5, not the averaged 3, 7 and 4.
    assert_eq!((col("Q1")[0], col("Q3")[0]), (2.5, 8.0));
    assert_eq!(col("IQR")[0], 5.5);
}

#[test]
fn rows_with_tukey_and_custom_percentiles_say_so() {
    let (mut p, _book, ids) = row_sheet();
    let spec = RowStatsSpec {
        mean: false,
        sd: false,
        q1: true,
        percentiles: vec![40.0],
        quantile: QuantileMethod::Tukey,
        ..Default::default()
    };
    let report = p.analyze(&Request { columns: ids, rows: RowRange::All, tool: Tool::RowStatistics(spec) }).unwrap();
    assert!(report.notes.iter().any(|n| n.contains("Tukey Hinges define only the quartiles")), "{:?}", report.notes);
}

#[test]
fn rows_refuse_a_bad_level_or_percentile_and_need_one_quantity() {
    let (mut p, _, ids) = row_sheet();
    let run_rows = |p: &mut Project, spec: RowStatsSpec| {
        p.analyze(&Request { columns: ids.clone(), rows: RowRange::All, tool: Tool::RowStatistics(spec) })
            .map_err(|e| e.to_string())
    };
    let e = run_rows(&mut p, RowStatsSpec { confidence_limits: true, level: 0.0, ..Default::default() }).unwrap_err();
    assert!(e.contains("between 0 and 1"), "{e}");
    let e = run_rows(&mut p, RowStatsSpec { percentiles: vec![-5.0], ..Default::default() }).unwrap_err();
    assert!(e.contains("between 0 and 100"), "{e}");
    let none = RowStatsSpec { mean: false, sd: false, ..Default::default() };
    assert!(run_rows(&mut p, none.clone()).unwrap_err().contains("choose at least one quantity"));
    // A percentile alone is a quantity.
    assert!(run_rows(&mut p, RowStatsSpec { percentiles: vec![50.0], ..none }).is_ok());
}

fn run_rows(p: &mut Project, columns: &[ColumnId], spec: StatisticsSpec, rows: RowRange) -> Result<Report, String> {
    let request = Request { columns: columns.to_vec(), rows, tool: Tool::Statistics(spec) };
    p.analyze(&request).map_err(|e| e.to_string())
}

#[test]
fn unequal_weights_with_a_group_column_weight_each_row_in_its_group() {
    let (mut p, _, ids) = sheet(&[
        (Designation::Y, ColumnData::numeric(X.to_vec())),
        (Designation::Y, ColumnData::numeric((1..=10).map(f64::from).collect())),
        (Designation::Label, groups()),
    ]);
    let spec = StatisticsSpec {
        groups: vec![ids[2]],
        weights: StatWeights::Direct(vec![ids[1]]),
        ..StatisticsSpec::default()
    };
    let t = run(&mut p, &ids[..1], spec).unwrap().table.unwrap();
    let v = |row: usize, name: &str| t.rows[row].1[at(&t, name)];
    // Group a: values 5, 6, 4, 8 with weights 1, 3, 5, 7 (numpy: 99 / 16 = 6.1875). Group b: values 7.5, 9, 11, 3
    // with weights 2, 4, 6, 10 (numpy: 6.681818...), the row 8 of group b missing.
    close(v(0, "Mean"), 6.1875);
    close(v(1, "Mean"), 6.681818181818182);
    assert_eq!((v(0, "N"), v(1, "N")), (4.0, 4.0));
}

#[test]
fn combined_with_one_weight_column_per_data_column_pools_the_weights() {
    let (mut p, _, ids) = sheet(&[
        (Designation::Y, ColumnData::numeric(X.to_vec())),
        (Designation::Y, ColumnData::numeric(Y.to_vec())),
        (Designation::Y, ColumnData::numeric((1..=10).map(f64::from).collect())),
        (Designation::Y, ColumnData::numeric(vec![2.0; 10])),
    ]);
    let spec = StatisticsSpec {
        combined: true,
        weights: StatWeights::Direct(vec![ids[2], ids[3]]),
        ..StatisticsSpec::default()
    };
    let t = run(&mut p, &ids[..2], spec).unwrap().table.unwrap();
    assert_eq!(t.rows.len(), 1);
    // The 19 numbers of X (weights 1..10 without row 8) and of Y (weight 2): numpy 6.656716417910448.
    let v = |name: &str| t.rows[0].1[at(&t, name)];
    assert_eq!(v("N"), 19.0);
    close(v("Mean"), 6.656716417910448);
}

#[test]
fn index_of_min_and_max_follow_the_row_range_and_a_filtered_row_with_groups() {
    let spec = |mut s: StatisticsSpec| {
        s.groups = vec![];
        s.add("indexmin").unwrap();
        s.add("indexmax").unwrap();
        s
    };
    // Rows 3 to 8 of X: group a has rows 3, 5, 7 (6, 4, 8); group b rows 4, 6 (9, 11) and row 8 missing.
    let (mut p, _, ids) = sheet(&[(Designation::Y, ColumnData::numeric(X.to_vec())), (Designation::Label, groups())]);
    let with_groups = StatisticsSpec { groups: vec![ids[1]], ..spec(StatisticsSpec::default()) };
    let r = run_rows(&mut p, &ids[..1], with_groups, RowRange::Rows(3, 8)).unwrap();
    let t = r.table.unwrap();
    let v = |row: usize, name: &str| t.rows[row].1[at(&t, name)];
    // The index counts from the first row used (row 3): row 5 is index 3 and row 7 index 5 for a; row 4 is index 2
    // and row 6 index 4 for b.
    assert_eq!((v(0, "Index of Minimum"), v(0, "Index of Maximum")), (3.0, 5.0), "rows of a");
    assert_eq!((v(1, "Index of Minimum"), v(1, "Index of Maximum")), (2.0, 4.0), "rows of b");
    // The first row is the same for both groups: one note, which names only the column.
    let index: Vec<&String> = r.notes.iter().filter(|n| n.contains("the index counts from row")).collect();
    assert_eq!(index.len(), 1, "{:?}", r.notes);
    assert!(index[0].starts_with("A: the index counts from row 3"), "{}", index[0]);
    // Row 5 (the 4 of group a) is left out, masked or filtered: group a's minimum is then 5 at row 1, the index 1.
    for filtered in [false, true] {
        let (mut p, book, ids) =
            sheet(&[(Designation::Y, ColumnData::numeric(X.to_vec())), (Designation::Label, groups())]);
        if filtered {
            p.set_row_filter(book, 0, "i != 5").unwrap();
        } else {
            p.column_mut(ids[0]).unwrap().mask.insert(4);
        }
        let with_groups = StatisticsSpec { groups: vec![ids[1]], ..spec(StatisticsSpec::default()) };
        let t = run(&mut p, &ids[..1], with_groups).unwrap().table.unwrap();
        let v = |row: usize, name: &str| t.rows[row].1[at(&t, name)];
        assert_eq!((v(0, "N"), v(1, "N")), (3.0, 4.0), "filtered: {filtered}");
        assert_eq!((v(0, "Index of Minimum"), v(0, "Index of Maximum")), (1.0, 7.0), "group a without row 5");
        assert_eq!((v(1, "Index of Minimum"), v(1, "Index of Maximum")), (10.0, 6.0), "group b unchanged");
    }
}

#[test]
fn the_groups_of_one_column_come_before_the_next_column_and_extremes_name_the_column_only() {
    let (mut p, book, ids) = sheet(&[
        (Designation::Y, ColumnData::numeric(X.to_vec())),
        (Designation::Y, ColumnData::numeric(Y.to_vec())),
        (Designation::Label, groups()),
    ]);
    p.column_mut(ids[2]).unwrap().long_name = "Group".into();
    let spec = StatisticsSpec { groups: vec![ids[2]], extremes: true, ..StatisticsSpec::default() };
    let r = run(&mut p, &ids[..2], spec).unwrap();
    let t = r.table.unwrap();
    let rows: Vec<&str> = t.rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(rows, ["A [Group=a]", "A [Group=b]", "B [Group=a]", "B [Group=b]"]);
    // The Extreme Values sheet names the column in Data; the group has its own column, as on the statistics sheet.
    let ws = result_sheet(&p, book, r.more_sheets[0]);
    assert_eq!((ws.columns[0].long_name.as_str(), ws.columns[1].long_name.as_str()), ("Data", "Group"));
    // a: 4 numbers in A and in B, so 2 ranks each; b: 4 numbers in A (2 ranks) and 5 in B (2 ranks).
    let text = |c: usize| (0..8).map(|i| ws.columns[c].cell_text(i)).collect::<Vec<_>>();
    assert_eq!(text(0), ["A", "A", "A", "A", "B", "B", "B", "B"]);
    assert_eq!(text(1), ["a", "a", "b", "b", "a", "a", "b", "b"]);
}

#[test]
fn notes_name_a_column_with_a_long_name_by_its_short_name_only() {
    let (mut p, _, ids) = sheet(&[
        (Designation::Y, ColumnData::numeric(vec![9.0, 5.0, 0.0, 6.0])),
        (Designation::Label, ColumnData::text(vec!["a".into(), "a".into(), "a".into(), "a".into()])),
    ]);
    p.column_mut(ids[0]).unwrap().long_name = "Current".into();
    let more = StatQuantities::of(&[StatQuantity::GeometricMean, StatQuantity::IndexMin]);
    for (groups, name) in [(vec![], "A"), (vec![ids[1]], "A [B=a]")] {
        let spec = StatisticsSpec { more, groups, ..StatisticsSpec::default() };
        let r = run_rows(&mut p, &ids[..1], spec, RowRange::Rows(2, 4)).unwrap();
        let has = |start: &str| r.notes.iter().any(|n| n.starts_with(start));
        assert!(has(&format!("{name}: 1 value(s) at or below 0")), "{:?}", r.notes);
        assert!(has("A: the index counts from row 2"), "{:?}", r.notes);
    }
}

#[test]
fn two_group_columns_give_rows_in_the_order_of_the_first_then_the_second() {
    let g1 =
        ColumnData::text(["a", "a", "a", "a", "a", "b", "b", "b", "b", "b"].iter().map(|s| s.to_string()).collect());
    let g2 =
        ColumnData::text(["x", "y", "x", "y", "x", "y", "x", "y", "x", "y"].iter().map(|s| s.to_string()).collect());
    let (mut p, book, ids) =
        sheet(&[(Designation::Y, ColumnData::numeric(X.to_vec())), (Designation::Label, g1), (Designation::Label, g2)]);
    p.column_mut(ids[1]).unwrap().long_name = "G1".into();
    p.column_mut(ids[2]).unwrap().long_name = "G2".into();
    let spec = StatisticsSpec { groups: vec![ids[1], ids[2]], ..StatisticsSpec::default() };
    let r = run(&mut p, &ids[..1], spec).unwrap();
    let t = r.table.unwrap();
    let labels: Vec<&str> = t.rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(labels, ["A [G1=a, G2=x]", "A [G1=a, G2=y]", "A [G1=b, G2=x]", "A [G1=b, G2=y]"]);
    let n = |row: usize| t.rows[row].1[at(&t, "N")];
    // a x: rows 1, 3, 5 (5, 6, 4); a y: rows 2, 4 (7.5, 9); b x: rows 7, 9 (8, 10); b y: rows 6, 10 and row 8 missing.
    assert_eq!([n(0), n(1), n(2), n(3)], [3.0, 2.0, 2.0, 2.0]);
    close(t.rows[0].1[at(&t, "Mean")], 5.0);
    close(t.rows[1].1[at(&t, "Mean")], 8.25);
    close(t.rows[2].1[at(&t, "Mean")], 9.0);
    close(t.rows[3].1[at(&t, "Mean")], 7.0);
    let ws = result_sheet(&p, book, r.new_sheet.unwrap());
    assert_eq!(ws.columns[1].long_name, "G1");
    assert_eq!(ws.columns[2].long_name, "G2");
}

#[test]
fn a_combined_set_has_the_unit_of_its_columns_when_they_agree() {
    let (mut p, _, ids) =
        sheet(&[(Designation::Y, ColumnData::numeric(A.to_vec())), (Designation::Y, ColumnData::numeric(B.to_vec()))]);
    p.column_mut(ids[0]).unwrap().units = "V".into();
    p.column_mut(ids[1]).unwrap().units = "V".into();
    let t = run(&mut p, &ids, StatisticsSpec { combined: true, ..StatisticsSpec::default() }).unwrap().table.unwrap();
    assert_eq!(t.units[at(&t, "Mean")], "V");
    assert_eq!(t.row_units[0][at(&t, "Mean")], "V");
    // Different units: the combined set has none.
    p.column_mut(ids[1]).unwrap().units = "mA".into();
    let t = run(&mut p, &ids, StatisticsSpec { combined: true, ..StatisticsSpec::default() }).unwrap().table.unwrap();
    assert_eq!(t.units[at(&t, "Mean")], "");
    assert_eq!(t.row_units[0][at(&t, "Mean")], "");
}
