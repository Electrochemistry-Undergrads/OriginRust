//! Statistics > Hypothesis Testing: Two-Sample t-test on Rows and Pair-Sample t-test on Rows (T790,
//! `docs/spec/statistics.md` section 21.6). Every worksheet row is one test: the numbers of the row in the
//! first group of columns against those in the second. The results go to new columns at the end of the sheet,
//! one value per row.

use super::*;
use calc::{TTest, ttest_paired, ttest_two};

/// The level of the Significant flag; Origin's dialogs have no box for it.
const LEVEL: f64 = 0.05;

/// Which of the four numbers of a row test get a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowTTestOutputs {
    pub t: bool,
    pub df: bool,
    pub p: bool,
    pub significant: bool,
}

impl RowTTestOutputs {
    pub const NONE: Self = Self { t: false, df: false, p: false, significant: false };

    pub fn any(self) -> bool {
        self.t || self.df || self.p || self.significant
    }
}

impl Default for RowTTestOutputs {
    /// The t-statistic and the p-value, as the dialog picture of OriginLab's help shows them ticked.
    fn default() -> Self {
        Self { t: true, df: false, p: true, significant: false }
    }
}

/// What [`Tool::RowTTest`] does. The request's columns are the first group followed by the second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowTTestSpec {
    /// How many of the chosen columns are the first group.
    pub first: usize,
    /// Pair-Sample test: the k-th column of the first group with the k-th column of the second.
    pub paired: bool,
    /// The hypothetical difference of the means, first minus second.
    pub difference: f64,
    pub tail: Tail,
    /// The equal-variance test; the only one of the paired test.
    pub pooled: RowTTestOutputs,
    /// Welch's test (two-sample only; ignored for pairs).
    pub welch: RowTTestOutputs,
}

impl Default for RowTTestSpec {
    fn default() -> Self {
        RowTTestSpec {
            first: 0,
            paired: false,
            difference: 0.0,
            tail: Tail::Two,
            pooled: RowTTestOutputs::default(),
            welch: RowTTestOutputs::default(),
        }
    }
}

/// The test of one row: `None` where there are too few numbers or no spread.
fn test_row(spec: &RowTTestSpec, a: &mut [f64], b: &mut [f64], equal_var: bool) -> Option<TTest> {
    // t, DF and p do not depend on the scale; very large or small numbers are scaled so that their squares
    // neither overflow nor vanish.
    let largest = a.iter().chain(b.iter()).filter(|v| v.is_finite()).fold(0.0f64, |m, v| m.max(v.abs()));
    let mut difference = spec.difference;
    if largest > 0.0 && !(1e-50..=1e50).contains(&largest) {
        // The bound keeps the factor finite for subnormal numbers.
        let factor = (-largest.log2().floor()).min(1000.0).exp2();
        a.iter_mut().chain(b.iter_mut()).for_each(|v| *v *= factor);
        difference *= factor;
    }
    let r = if spec.paired {
        ttest_paired(a, b, difference, spec.tail, LEVEL)
    } else {
        ttest_two(a, b, difference, spec.tail, LEVEL, equal_var)
    }?;
    // Without spread t is infinite: an empty cell, not a number.
    (r.se > 0.0 && r.t.is_finite() && r.p.is_finite()).then_some(r)
}

pub(super) fn run(
    spec: &RowTTestSpec,
    inputs: &[Input<'_>],
    sheet: &Worksheet,
    beside: &mut Vec<NewColumn>,
    notes: &mut Vec<String>,
) -> Result<(), AnalysisError> {
    let bad = |m: &str| Err(AnalysisError::BadOption(m.to_string()));
    if spec.first == 0 || spec.first >= inputs.len() {
        return bad("choose the columns of both groups");
    }
    let (one, two) = inputs.split_at(spec.first);
    for (i, a) in inputs.iter().enumerate() {
        if inputs[..i].iter().any(|b| b.id == a.id) {
            return bad("a column can be in one group only, and only once");
        }
    }
    if spec.paired && one.len() != two.len() {
        return Err(AnalysisError::BadOption(format!(
            "the paired test needs two groups of equal width: the first has {} columns and the second {}",
            one.len(),
            two.len()
        )));
    }
    if spec.paired && one.len() < 2 {
        return bad("the paired test needs at least two columns in each group");
    }
    if !spec.paired && (one.len() < 2 || two.len() < 2) {
        return bad("the two-sample test needs at least two columns in each group");
    }
    if !spec.difference.is_finite() {
        return bad("the test mean must be a number");
    }
    let welch = if spec.paired { RowTTestOutputs::NONE } else { spec.welch };
    if !spec.pooled.any() && !welch.any() {
        return bad("choose at least one output");
    }

    let rows = inputs.iter().map(|i| i.y.len()).max().unwrap_or(0);
    let ranges: Vec<_> = inputs.iter().map(|i| sheet.column(i.id).and_then(|c| c.data_range)).collect();
    let cell = |k: usize, r: usize| {
        let inp = &inputs[k];
        let inside = r >= inp.first && r <= inp.last && ranges[k].is_none_or(|range| range.contains(r));
        let v = if inside { inp.y.get(r).copied().unwrap_or(f64::NAN) } else { f64::NAN };
        if v.is_finite() { v } else { f64::NAN }
    };

    // One vector of results per wanted column, filled row by row.
    let sets = [(spec.pooled, true), (welch, false)];
    let mut values: [[Vec<f64>; 4]; 2] = Default::default();
    let (mut a, mut b) = (vec![0.0; one.len()], vec![0.0; two.len()]);
    let mut empty = 0usize;
    for r in 0..rows {
        let mut with_numbers = false;
        let mut failed = false;
        for (s, (wanted, equal_var)) in sets.iter().enumerate() {
            if !wanted.any() {
                continue;
            }
            a.iter_mut().enumerate().for_each(|(k, v)| *v = cell(k, r));
            b.iter_mut().enumerate().for_each(|(k, v)| *v = cell(spec.first + k, r));
            with_numbers |= a.iter().chain(b.iter()).any(|v| v.is_finite());
            let result = test_row(spec, &mut a, &mut b, *equal_var);
            failed |= result.is_none();
            let row = result.map_or([f64::NAN; 4], |t| [t.t, t.df, t.p, f64::from(u8::from(t.p < LEVEL))]);
            for (column, v) in values[s].iter_mut().zip(row) {
                column.push(v);
            }
        }
        empty += usize::from(with_numbers && failed);
    }

    if empty > 0 {
        notes.push(format!(
            "{empty} row(s) have no result (too few numbers in a group, or no spread) and are left empty."
        ));
    }
    let kind = if spec.paired {
        format!("{} pairs of columns", one.len())
    } else {
        format!("{} against {} columns", one.len(), two.len())
    };
    // The long names of OriginLab's published dialog page.
    let names: [[&str; 4]; 2] =
        [["t-statistic", "DF", "P-Value", "Significant"], ["Welch t", "Welch DF", "Welch P", "Welch Sig"]];
    let last = inputs.last().expect("two groups").id;
    for (s, (wanted, _)) in sets.iter().enumerate() {
        let on = [wanted.t, wanted.df, wanted.p, wanted.significant];
        for (i, data) in std::mem::take(&mut values[s]).into_iter().enumerate() {
            if on[i] {
                beside.push(NewColumn {
                    after: last,
                    long_name: names[s][i].to_string(),
                    units: String::new(),
                    comments: kind.clone(),
                    data,
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};

    const N: f64 = f64::NAN;

    /// A sheet with one column of numbers per entry of `columns`.
    fn sheet_of(columns: &[Vec<f64>]) -> (Project, Vec<ColumnId>) {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let ids = columns
            .iter()
            .map(|c| p.add_column(book, 0, Designation::Y, ColumnData::numeric(c.clone())).unwrap())
            .collect();
        (p, ids)
    }

    /// Five rows with gaps: a row of 7s against 6s and a row with one number.
    fn data() -> Vec<Vec<f64>> {
        vec![
            vec![5.1, 3.2, 10.2, 7.0, 1.0],
            vec![4.8, N, 11.1, 7.0, N],
            vec![6.0, 4.1, N, 7.0, N],
            vec![5.5, 3.9, N, 7.0, N],
            vec![4.0, 5.0, 9.0, 6.0, 2.0],
            vec![4.4, 5.3, 12.5, 6.0, 3.0],
            vec![3.9, N, 8.1, 6.0, 4.0],
            vec![4.6, 5.9, 9.4, 6.0, 5.0],
        ]
    }

    const ALL: RowTTestOutputs = RowTTestOutputs { t: true, df: true, p: true, significant: true };

    fn spec(paired: bool, tail: Tail) -> RowTTestSpec {
        RowTTestSpec { first: 4, paired, difference: 0.5, tail, pooled: ALL, welch: ALL }
    }

    fn run_on(p: &mut Project, ids: &[ColumnId], spec: RowTTestSpec) -> Report {
        p.analyze(&Request { columns: ids.to_vec(), rows: RowRange::All, tool: Tool::RowTTest(spec) }).unwrap()
    }

    fn column(p: &Project, id: ColumnId) -> Vec<f64> {
        p.column(id).unwrap().numeric().unwrap().to_vec()
    }

    fn close(got: f64, want: f64) {
        assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{got} is not {want}");
    }

    /// The t, DF and p of scipy 1.x `ttest_ind` (equal_var True and False) of row 1 - 0.5 against row 2,
    /// per row (first three rows) and tail.
    #[test]
    fn two_sample_rows_agree_with_scipy() {
        #[rustfmt::skip]
        let want: [(Tail, [[f64; 6]; 3]); 3] = [
            (Tail::Two, [
                [2.029994857352875, 6.0, 0.08866441991398234, 2.0299948573528748, 5.085068406789096, 0.09716455484572158],
                [-5.700877125495695, 4.0, 0.004679123553628581, -5.700877125495695, 3.996216599668953, 0.0046925654743199515],
                [0.2738947152069833, 4.0, 0.7977274746025119, 0.3785281787259057, 3.9019061885211475, 0.7247297312450474],
            ]),
            (Tail::Upper, [
                [2.029994857352875, 6.0, 0.04433220995699117, 2.0299948573528748, 5.085068406789096, 0.04858227742286079],
                [-5.700877125495695, 4.0, 0.9976604382231857, -5.700877125495695, 3.996216599668953, 0.99765371726284],
                [0.2738947152069833, 4.0, 0.39886373730125596, 0.3785281787259057, 3.9019061885211475, 0.3623648656225237],
            ]),
            (Tail::Lower, [
                [2.029994857352875, 6.0, 0.9556677900430088, 2.0299948573528748, 5.085068406789096, 0.9514177225771392],
                [-5.700877125495695, 4.0, 0.0023395617768142904, -5.700877125495695, 3.996216599668953, 0.0023462827371599757],
                [0.2738947152069833, 4.0, 0.601136262698744, 0.3785281787259057, 3.9019061885211475, 0.6376351343774763],
            ]),
        ];
        for (tail, rows) in want {
            let (mut p, ids) = sheet_of(&data());
            let report = run_on(&mut p, &ids, spec(false, tail));
            let out = &report.new_columns;
            let names: Vec<String> = out.iter().map(|c| p.column(*c).unwrap().long_name.clone()).collect();
            assert_eq!(
                names,
                ["t-statistic", "DF", "P-Value", "Significant", "Welch t", "Welch DF", "Welch P", "Welch Sig"]
            );
            for (r, row) in rows.iter().enumerate() {
                for (k, v) in row.iter().enumerate() {
                    // Columns t, DF, P of each test; the flags follow.
                    close(column(&p, out[k + k / 3])[r], *v);
                }
                assert_eq!(column(&p, out[3])[r], f64::from(u8::from(row[2] < 0.05)));
                assert_eq!(column(&p, out[7])[r], f64::from(u8::from(row[5] < 0.05)));
            }
            // Constant rows (no spread) and a row with one number are empty.
            for id in out {
                assert!(column(&p, *id)[3].is_nan() && column(&p, *id)[4].is_nan());
            }
            assert!(report.notes.iter().any(|n| n.starts_with("2 row(s) have no result")), "{:?}", report.notes);
        }
    }

    /// scipy `ttest_rel(row 1 - 0.5, row 2)` over the pairs with both numbers.
    #[test]
    fn paired_rows_leave_out_incomplete_pairs_and_agree_with_scipy() {
        let want = [
            (1.7517818845014435, 3.0, 0.1781050048115617),
            (-23.99999999999993, 1.0, 0.026510489226542443),
            (-0.461538461538462, 1.0, 0.7247206603463119),
        ];
        let (mut p, ids) = sheet_of(&data());
        let out = run_on(&mut p, &ids, spec(true, Tail::Two)).new_columns;
        assert_eq!(out.len(), 4, "the paired test has one set of outputs");
        for (r, (t, df, prob)) in want.iter().enumerate() {
            close(column(&p, out[0])[r], *t);
            close(column(&p, out[1])[r], *df);
            close(column(&p, out[2])[r], *prob);
            assert_eq!(column(&p, out[3])[r], f64::from(u8::from(*prob < 0.05)));
        }
        assert!(column(&p, out[0])[3].is_nan() && column(&p, out[0])[4].is_nan());
    }

    /// Three rows of the picture on OriginLab's Row t-tests page, two decimals of input: t and P to the
    /// precision the rounding of the inputs allows.
    #[test]
    fn the_published_rows_come_out_as_printed() {
        let (mut p, ids) =
            sheet_of(&[vec![1.86, 2.57, 3.98], vec![1.97, 2.82, 3.56], vec![2.46, 4.63, 2.29], vec![2.86, 2.03, 2.49]]);
        let spec = RowTTestSpec { first: 2, ..Default::default() };
        let out = run_on(&mut p, &ids, spec).new_columns;
        for (r, (t, prob)) in [(-3.58, 0.07), (-0.49, 0.67), (5.9, 0.03)].iter().enumerate() {
            assert!((column(&p, out[0])[r] - t).abs() < 0.05);
            assert!((column(&p, out[1])[r] - prob).abs() < 0.006);
        }
    }

    /// Every row is the column t-test of the transposed data.
    #[test]
    fn a_row_is_the_column_test_of_its_numbers() {
        let columns = data();
        let (mut p, ids) = sheet_of(&columns);
        let out = run_on(&mut p, &ids, spec(false, Tail::Two)).new_columns;
        let row: Vec<Vec<f64>> =
            vec![columns[..4].iter().map(|c| c[0]).collect(), columns[4..].iter().map(|c| c[0]).collect()];
        let (mut q, other) = sheet_of(&row);
        let tool = Tool::TTest(TTestSpec {
            kind: TTestKind::TwoSample { equal_variance: false, difference: 0.5 },
            tail: Tail::Two,
            alpha: 0.05,
        });
        let report = q.analyze(&Request { columns: other, rows: RowRange::All, tool }).unwrap();
        // The column test's table holds the same t, DF and p.
        let cells: Vec<f64> = report.table.expect("a table of tests").rows.into_iter().flat_map(|r| r.1).collect();
        for k in [4, 5, 6] {
            let v = column(&p, out[k])[0];
            assert!(cells.iter().any(|c| (c - v).abs() < 1e-9), "{v} not in {cells:?}");
        }
    }

    #[test]
    fn huge_and_tiny_numbers_give_the_same_test() {
        for factor in [1e-170, 1.0, 1e170] {
            let scaled: Vec<Vec<f64>> = data().iter().map(|c| c.iter().map(|v| v * factor).collect()).collect();
            let (mut p, ids) = sheet_of(&scaled);
            let spec = RowTTestSpec { difference: 0.5 * factor, ..spec(false, Tail::Two) };
            let out = run_on(&mut p, &ids, spec).new_columns;
            close(column(&p, out[4])[0], 2.0299948573528748);
            close(column(&p, out[5])[0], 5.085068406789096);
        }
    }

    /// Numbers whose means or differences are not exact in binary still have no spread.
    #[test]
    fn rounding_noise_is_not_a_spread() {
        let constant = [vec![0.1], vec![0.1], vec![0.1], vec![0.2], vec![0.2], vec![0.2]];
        let (mut p, ids) = sheet_of(&constant);
        let two = RowTTestSpec { first: 3, pooled: ALL, welch: ALL, ..Default::default() };
        for id in run_on(&mut p, &ids, two).new_columns {
            assert!(column(&p, id)[0].is_nan(), "{}", column(&p, id)[0]);
        }
        // Differences of 0.1 that are not all the same bits.
        let pairs = [vec![1.1], vec![2.1], vec![3.1], vec![1.0], vec![2.0], vec![3.0]];
        let (mut p, ids) = sheet_of(&pairs);
        for id in run_on(&mut p, &ids, RowTTestSpec { paired: true, ..two }).new_columns {
            assert!(column(&p, id)[0].is_nan(), "{}", column(&p, id)[0]);
        }
    }

    /// Masked cells and rows hidden by the filter are missing numbers.
    #[test]
    fn masked_cells_are_left_out() {
        let columns = data();
        let (mut p, ids) = sheet_of(&columns);
        p.column_mut(ids[2]).unwrap().mask.insert(0);
        let out = run_on(&mut p, &ids, spec(false, Tail::Two)).new_columns;
        let mut without = columns.clone();
        without[2][0] = N;
        let (mut q, other) = sheet_of(&without);
        let want = run_on(&mut q, &other, spec(false, Tail::Two)).new_columns;
        close(column(&p, out[0])[0], column(&q, want[0])[0]);
        assert_eq!(column(&p, out[1])[0], 5.0, "one degree of freedom less");
    }

    #[test]
    fn row_ranges_are_left_out() {
        let (mut p, ids) = sheet_of(&data());
        let request =
            Request { columns: ids.clone(), rows: RowRange::Rows(2, 3), tool: Tool::RowTTest(spec(false, Tail::Two)) };
        let out = p.analyze(&request).unwrap().new_columns;
        let t = column(&p, out[0]);
        assert!(t[0].is_nan() && !t[1].is_nan() && !t[2].is_nan(), "{t:?}");
    }

    #[test]
    fn groups_that_cannot_be_tested_are_refused_with_a_sentence() {
        let (mut p, ids) = sheet_of(&data());
        let mut refuse = |columns: Vec<ColumnId>, spec: RowTTestSpec, text: &str| {
            let request = Request { columns, rows: RowRange::All, tool: Tool::RowTTest(spec) };
            let e = p.analyze(&request).unwrap_err().to_string();
            assert!(e.contains(text), "{e}");
        };
        refuse(ids[..5].to_vec(), spec(true, Tail::Two), "equal width");
        refuse(ids[..5].to_vec(), spec(false, Tail::Two), "at least two columns");
        refuse(ids[..4].to_vec(), spec(false, Tail::Two), "both groups");
        refuse(vec![ids[0], ids[1], ids[2], ids[3], ids[0], ids[5]], spec(false, Tail::Two), "only once");
        let none =
            RowTTestSpec { pooled: RowTTestOutputs::NONE, welch: RowTTestOutputs::NONE, ..spec(false, Tail::Two) };
        refuse(ids.clone(), none, "at least one output");
    }

    /// Gene expression sheets have thousands of rows.
    #[test]
    fn twenty_thousand_rows_are_quick() {
        let columns: Vec<Vec<f64>> = (0..8)
            .map(|k| (0..20_000).map(|r| f64::from((r * 7 + k * 13) % 101) + f64::from(k) * 0.25).collect())
            .collect();
        let (mut p, ids) = sheet_of(&columns);
        let start = std::time::Instant::now();
        let out = run_on(&mut p, &ids, spec(false, Tail::Two)).new_columns;
        assert!(start.elapsed().as_secs_f64() < 5.0, "{:?}", start.elapsed());
        assert_eq!((out.len(), column(&p, out[0]).len()), (8, 20_000));
    }
}
