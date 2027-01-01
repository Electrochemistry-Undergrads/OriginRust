//! Statistics > Random Forest as a tool of `Project::analyze` (T377; Origin 2026b's Random Forest app, not in Origin
//! 2016, so the layout is Argos's own). The numerics are in `argos_calc::forest`; `docs/spec/statistics.md` section
//! 44 says what is computed and written.
//!
//! The chosen columns are the predictors (numbers) and, last, the response: classes (a text column, or numbers when
//! classification is asked for) or values.

use super::dist::{GraphPlot, Output, XyGraph};
use super::statistics::num;
use super::survival::group_cell;
use super::*;
use crate::graph::{PlotKind, ScaleKind};
use calc::forest::{ForestOptions, Target, forest};

/// Classification or regression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ForestTask {
    /// Classification for a text response, regression for a numeric one.
    #[default]
    Auto,
    Classification,
    Regression,
}

/// What [`Tool::RandomForest`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RandomForestSpec {
    pub task: ForestTask,
    pub trees: usize,
    /// Predictors tried at each node (0: `floor(sqrt p)` for classes, `floor(p / 3)` for values).
    pub mtry: usize,
    /// Smallest leaf (0: 1 for classes, 5 for values).
    pub min_leaf: usize,
    /// Depth limit (0: none).
    pub max_depth: usize,
    pub seed: u64,
    pub graph: bool,
}

impl Default for RandomForestSpec {
    fn default() -> Self {
        RandomForestSpec {
            task: ForestTask::Auto,
            trees: 100,
            mtry: 0,
            min_leaf: 0,
            max_depth: 0,
            seed: 1,
            graph: true,
        }
    }
}

fn number_column(name: &str, designation: Designation, values: Vec<f64>) -> SheetColumn {
    SheetColumn {
        designation,
        long_name: name.to_string(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::numeric(values),
    }
}

fn text_column(name: &str, values: Vec<String>) -> SheetColumn {
    SheetColumn {
        designation: Designation::Y,
        long_name: name.to_string(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(values),
    }
}

pub(super) fn run(
    spec: &RandomForestSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    if spec.trees == 0 {
        return Err(AnalysisError::BadOption("grow at least one tree".into()));
    }
    if columns.len() < 2 {
        return Err(AnalysisError::BadOption(
            "the random forest needs the predictor column(s) first and the response column last".into(),
        ));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let (y_id, x_ids) = columns.split_last().expect("two columns");
    let yc = column(*y_id)?;
    let xcs: Vec<&Column> = x_ids.iter().map(|id| column(*id)).collect::<Result<_, _>>()?;
    let x_all: Vec<Vec<f64>> = xcs
        .iter()
        .map(|c| {
            sheet.values_of(c).map(|v| v.into_owned()).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))
        })
        .collect::<Result<_, _>>()?;
    let y_numbers = sheet.values_of(yc).map(|v| v.into_owned());
    let classify = match spec.task {
        ForestTask::Classification => true,
        ForestTask::Regression => false,
        ForestTask::Auto => y_numbers.is_none(),
    };
    if !classify && y_numbers.is_none() {
        return Err(AnalysisError::NotNumeric(yc.short_name.clone()));
    }
    let n = x_all.iter().map(Vec::len).chain([yc.data.len()]).max().unwrap_or(0);
    if n == 0 {
        return Err(AnalysisError::Empty(yc.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &yc.short_name, &[], n)?;
    // The rows that grow the forest are those with complete predictors and a response. A row with complete predictors
    // and no response is predicted after the training rows, and never used (T377); a masked number is no response.
    let mut used = Vec::new();
    let mut x = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    let mut classes: Vec<usize> = Vec::new();
    let mut values: Vec<f64> = Vec::new();
    let mut new_rows: Vec<usize> = Vec::new();
    let mut new_x: Vec<Vec<f64>> = Vec::new();
    let mut left_out = 0usize;
    for r in first..=last {
        // A row the worksheet filter hides is not in the analysis: it is neither counted nor predicted.
        if !sheet.analysis_includes_row(r) {
            continue;
        }
        let row: Vec<f64> = x_all.iter().map(|c| c.get(r).copied().unwrap_or(f64::NAN)).collect();
        // A masked cell is no response, whatever its text or number; a text class is read as text (Mixed too).
        let label = classify.then(|| group_cell(yc, r)).flatten().filter(|_| !statistics::cell_left_out(sheet, yc, r));
        let value = y_numbers.as_ref().and_then(|y| y.get(r)).copied().filter(|v| v.is_finite());
        let response = if classify { label.is_some() } else { value.is_some() };
        if row.iter().any(|v| !v.is_finite()) {
            // A blank row is not counted; any other row with an empty predictor is.
            if response || row.iter().any(|v| v.is_finite()) {
                left_out += 1;
            }
            continue;
        }
        if !response {
            new_rows.push(r);
            new_x.push(row);
            continue;
        }
        if classify {
            if let Some(label) = label {
                let k = labels.iter().position(|l| *l == label).unwrap_or_else(|| {
                    labels.push(label);
                    labels.len() - 1
                });
                classes.push(k);
            }
        } else if let Some(v) = value {
            values.push(v);
        }
        used.push(r);
        x.push(row);
    }
    if x.len() < 2 {
        return Err(AnalysisError::BadOption("fewer than 2 complete rows".into()));
    }
    let target = if classify {
        Target::Class { y: classes.clone(), classes: labels.len() }
    } else {
        Target::Value(values.clone())
    };
    let opts = ForestOptions {
        trees: spec.trees,
        mtry: (spec.mtry > 0).then_some(spec.mtry),
        min_leaf: if spec.min_leaf > 0 {
            spec.min_leaf
        } else if classify {
            1
        } else {
            5
        },
        max_depth: (spec.max_depth > 0).then_some(spec.max_depth),
        seed: spec.seed,
        bootstrap: true,
    };
    let f = forest(&x, &target, opts).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let predicted: Vec<f64> = new_x.iter().map(|r| f.predict(r)).collect();
    let total = used.len() + new_rows.len();
    let names: Vec<String> = xcs.iter().map(|c| column_label(c)).collect();
    // T502: the permutation importance next to the impurity importance.
    let mut table = ResultTable::new(&["Importance", "Permutation importance"]);
    for ((name, v), pv) in names.iter().zip(&f.importance).zip(&f.permutation_importance) {
        table.push_row(name.clone(), vec![*v, *pv], vec![String::new(); 2]);
    }
    let what = if classify { "out-of-bag error rate" } else { "out-of-bag mean squared error" };
    let top = names
        .iter()
        .zip(&f.importance)
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(n, v)| format!("{n} ({})", num(*v)))
        .unwrap_or_default();
    let mut notes = vec![format!(
        "{} forest of {} trees on {} complete rows ({}): {what} {}; most important predictor {top}.",
        if classify { "Classification" } else { "Regression" },
        spec.trees,
        x.len(),
        if classify { format!("{} classes", labels.len()) } else { "numeric response".to_string() },
        num(f.oob_error)
    )];
    notes.push(format!(
        "Importance is each predictor's share of the impurity decrease of all splits; permutation importance is the \
         mean increase of each tree's {} when the predictor's values are shuffled among its out-of-bag rows.",
        if classify { "out-of-bag error rate" } else { "out-of-bag mean squared error" }
    ));
    let mut sheet_cols = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Predictor".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(names.clone()),
    }];
    sheet_cols.push(number_column("Importance", Designation::Y, f.importance.clone()));
    sheet_cols.push(number_column("Permutation importance", Designation::Y, f.permutation_importance.clone()));
    let shift = sheet_cols.len();
    let mut on_sheet = vec![number_column("Index", Designation::X, (1..=names.len()).map(|i| i as f64).collect())];
    on_sheet.push(number_column("Importance (plot)", Designation::Y, f.importance.clone()));
    // The rows of the forest, then the rows without a response: their response, out-of-bag prediction are blank.
    let row_numbers: Vec<f64> = used.iter().chain(&new_rows).map(|r| (r + 1) as f64).collect();
    on_sheet.push(number_column("Row", Designation::X, row_numbers));
    if classify {
        let name = |k: f64| if k.is_finite() { labels[k as usize].clone() } else { String::new() };
        let mut response: Vec<String> = classes.iter().map(|k| labels[*k].clone()).collect();
        response.resize(total, String::new());
        let mut oob: Vec<String> = f.oob.iter().map(|v| name(*v)).collect();
        oob.resize(total, String::new());
        let mut fitted: Vec<String> = f.fitted.iter().map(|v| name(*v)).collect();
        fitted.extend(predicted.iter().map(|v| name(*v)));
        on_sheet.push(text_column(&column_label(yc), response));
        on_sheet.push(text_column("Out-of-bag prediction", oob));
        on_sheet.push(text_column("Forest prediction", fitted));
        // Confusion matrix of the out-of-bag predictions: one row per actual class.
        on_sheet.push(text_column("Actual \\ out-of-bag predicted", labels.clone()));
        for (j, lab) in labels.iter().enumerate() {
            let counts = (0..labels.len())
                .map(|i| {
                    classes.iter().zip(&f.oob).filter(|(a, p)| **a == i && p.is_finite() && **p as usize == j).count()
                        as f64
                })
                .collect();
            on_sheet.push(number_column(lab, Designation::Y, counts));
        }
        notes.push(
            "The confusion matrix counts rows by actual class (rows) and out-of-bag prediction (columns).".into(),
        );
    } else {
        let mut oob = f.oob.clone();
        oob.resize(total, f64::NAN);
        let mut fitted = f.fitted.clone();
        fitted.extend(&predicted);
        values.resize(total, f64::NAN);
        on_sheet.push(number_column(&column_label(yc), Designation::Y, values));
        on_sheet.push(number_column("Out-of-bag prediction", Designation::Y, oob));
        on_sheet.push(number_column("Forest prediction", Designation::Y, fitted));
    }
    if !new_rows.is_empty() {
        notes.push(format!(
            "{} row(s) without a response are predicted at the end of the row list; they were not used to grow the forest.",
            new_rows.len()
        ));
    }
    if left_out > 0 {
        notes.push(format!("{left_out} row(s) with a missing predictor were left out."));
    }
    let graph = spec.graph.then(|| XyGraph {
        plots: vec![GraphPlot { x: 0, y: 1, kind: PlotKind::Column, label: "Importance".into(), line_of: None }],
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: "Predictor (index)".into(),
        y_title: "Importance".into(),
        look: Default::default(),
    });
    sheet_cols.extend(on_sheet);
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs: Vec::new() }.shift_graphs(shift))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn request(columns: Vec<ColumnId>, spec: RandomForestSpec) -> Request {
        Request { columns, rows: RowRange::All, tool: Tool::RandomForest(spec) }
    }

    #[test]
    fn a_text_response_is_classified_and_a_number_regressed() {
        let mut p = Project::new();
        let book = p.add_workbook("rf");
        let a: Vec<f64> = (0..40).map(|i| f64::from(i % 10)).collect();
        let b: Vec<f64> = (0..40).map(|i| f64::from((i * 7) % 5)).collect();
        let label: Vec<String> = (0..40).map(|i| if i % 10 >= 5 { "high".into() } else { "low".into() }).collect();
        let value: Vec<f64> = (0..40).map(|i| 2.0 * f64::from(i % 10)).collect();
        let ac = p.add_column(book, 0, Designation::Y, ColumnData::numeric(a)).unwrap();
        let bc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(b)).unwrap();
        let lc = p.add_column(book, 0, Designation::Y, ColumnData::text(label)).unwrap();
        let vc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(value)).unwrap();
        let spec = RandomForestSpec { trees: 20, ..Default::default() };
        let out = p.analyze(&request(vec![ac, bc, lc], spec)).unwrap();
        let t = out.table.as_ref().unwrap();
        assert!(t.rows[0].1[0] > 0.8, "the first predictor decides: {:?}", t.rows);
        // T502: by permutation too.
        assert_eq!(t.headers, ["Importance", "Permutation importance"]);
        assert!(t.rows[0].1[1] > 0.2 && t.rows[1].1[1] < 0.1, "{:?}", t.rows);
        assert!(out.notes[1].contains("shuffled among its out-of-bag rows"), "{:?}", out.notes);
        assert!(
            out.notes[0].contains("Classification forest of 20 trees") && out.notes[0].contains("2 classes"),
            "{:?}",
            out.notes
        );
        let cols = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(cols[0], ("Index".to_string(), "Importance (plot)".to_string()));
        let out = p.analyze(&request(vec![ac, bc, vc], RandomForestSpec { graph: false, ..spec })).unwrap();
        assert!(out.notes[0].contains("Regression forest"), "{:?}", out.notes);
        assert!(p.analyze(&request(vec![ac, lc], RandomForestSpec { task: ForestTask::Regression, ..spec })).is_err());
    }

    /// The 40 rows of the test above, then `extra` rows (predictors, a blank class or value, and the number), then a
    /// row with a missing predictor, which is left out. Classes (`regress` false) or values.
    fn run(extra: &[(f64, f64, f64)], regress: bool) -> (Project, Report) {
        let mut p = Project::new();
        let book = p.add_workbook("rf2");
        let mut a: Vec<f64> = (0..40).map(|i| f64::from(i % 10)).collect();
        let mut b: Vec<f64> = (0..40).map(|i| f64::from((i * 7) % 5)).collect();
        let mut label: Vec<String> = (0..40).map(|i| if i % 10 >= 5 { "high".into() } else { "low".into() }).collect();
        let mut value: Vec<f64> = (0..40).map(|i| 2.0 * f64::from(i % 10)).collect();
        for &(x, y, v) in extra {
            a.push(x);
            b.push(y);
            label.push(String::new());
            value.push(v);
        }
        a.push(f64::NAN);
        b.push(2.0);
        label.push("low".into());
        value.push(4.0);
        let ac = p.add_column(book, 0, Designation::Y, ColumnData::numeric(a)).unwrap();
        let bc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(b)).unwrap();
        let rc = if regress {
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(value)).unwrap()
        } else {
            p.add_column(book, 0, Designation::Y, ColumnData::text(label)).unwrap()
        };
        let spec = RandomForestSpec {
            trees: 20,
            graph: false,
            task: if regress { ForestTask::Regression } else { ForestTask::Auto },
            ..Default::default()
        };
        let r = p.analyze(&request(vec![ac, bc, rc], spec)).unwrap();
        (p, r)
    }

    /// The column of the result sheet with that name, and its position.
    fn column<'a>(p: &'a Project, r: &Report, name: &str) -> (usize, &'a Column) {
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let i = ws.columns.iter().position(|c| c.long_name == name).unwrap_or_else(|| panic!("no column {name}"));
        (i, &ws.columns[i])
    }

    #[test]
    fn rows_without_a_response_are_predicted_and_never_used() {
        // a = 9 and a = 1 with no class and no value: predicted as the forest of the 40 rows predicts them.
        let extra = [(9.0, 3.0, f64::NAN), (1.0, 0.0, f64::NAN)];
        for regress in [false, true] {
            let (pw, with) = run(&extra, regress);
            let (po, without) = run(&[], regress);
            // The training rows are the same: importance, the forest's note (its out-of-bag error), and their columns.
            assert_eq!(with.table.as_ref().unwrap().rows, without.table.as_ref().unwrap().rows);
            assert_eq!(with.notes[0], without.notes[0]);
            assert!(
                with.notes.iter().any(|n| n.contains("2 row(s) without a response are predicted")),
                "{:?}",
                with.notes
            );
            assert!(with.notes.iter().any(|n| n.contains("1 row(s) with a missing predictor were left out")));
            let row = column(&pw, &with, "Row").1.numeric().unwrap();
            assert_eq!(row.len(), 42, "the row with the missing predictor is left out");
            assert_eq!(&row[40..], [41.0, 42.0]);
            let oob_at = column(&pw, &with, "Out-of-bag prediction").0;
            let ws = &pw.workbook(with.book).unwrap().sheets[with.new_sheet.unwrap()];
            let (response, oob) = (&ws.columns[oob_at - 1], &ws.columns[oob_at]);
            let fitted = column(&pw, &with, "Forest prediction").1;
            let fitted_without = column(&po, &without, "Forest prediction").1;
            if regress {
                let v = response.numeric().unwrap();
                assert!(v[40].is_nan() && v[41].is_nan() && v[39] == 18.0);
                let o = oob.numeric().unwrap();
                assert!(o[40].is_nan() && o[41].is_nan() && o[0].is_finite());
                let f = fitted.numeric().unwrap();
                assert!((f[40] - 18.0).abs() < 2.5 && (f[41] - 2.0).abs() < 2.5, "{:?}", &f[40..]);
                assert_eq!(&f[..40], &fitted_without.numeric().unwrap()[..40]);
            } else {
                let v = response.text().unwrap();
                assert!(v[40].is_empty() && v[41].is_empty() && v[0] == "low");
                let o = oob.text().unwrap();
                assert!(o[40].is_empty() && o[41].is_empty());
                let f = fitted.text().unwrap();
                assert_eq!((f[40].as_str(), f[41].as_str()), ("high", "low"));
                assert_eq!(&f[..40], &fitted_without.text().unwrap()[..40]);
            }
        }
    }

    /// Forty rows with predictors a and b, and the class column `class`, as the tests below need it.
    fn with_class(class: ColumnData) -> (Project, [ColumnId; 3]) {
        let mut p = Project::new();
        let book = p.add_workbook("rf3");
        let a: Vec<f64> = (0..40).map(|i| f64::from(i % 10)).collect();
        let b: Vec<f64> = (0..40).map(|i| f64::from((i * 7) % 5)).collect();
        let ac = p.add_column(book, 0, Designation::Y, ColumnData::numeric(a)).unwrap();
        let bc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(b)).unwrap();
        let yc = p.add_column(book, 0, Designation::Y, class).unwrap();
        (p, [ac, bc, yc])
    }

    fn classifying() -> Request {
        let spec = RandomForestSpec { trees: 20, graph: false, task: ForestTask::Classification, ..Default::default() };
        Request { columns: Vec::new(), rows: RowRange::All, tool: Tool::RandomForest(spec) }
    }

    fn high_low(i: usize) -> String {
        if i % 10 >= 5 { "high".into() } else { "low".into() }
    }

    #[test]
    fn a_text_cell_of_a_mixed_class_column_is_a_class() {
        // A column typed as text and numbers (the default storage of a new column): its text cells are classes.
        let texts: BTreeMap<usize, String> = (0..40).map(|i| (i, high_low(i))).collect();
        let (mut p, ids) = with_class(ColumnData::mixed(vec![f64::NAN; 40], texts));
        let r = p.analyze(&Request { columns: ids.to_vec(), ..classifying() }).unwrap();
        assert!(r.notes[0].contains("2 classes"), "{:?}", r.notes);
        // Text and numbers in one column: 1, 2 and the text 'other' are three classes, and none is left out.
        let numbers: Vec<f64> =
            (0..40).map(|i: usize| if i % 3 == 2 { f64::NAN } else { (i % 3 + 1) as f64 }).collect();
        let texts: BTreeMap<usize, String> =
            (0..40).filter(|i: &usize| i % 3 == 2).map(|i| (i, "other".to_string())).collect();
        let (mut p, ids) = with_class(ColumnData::mixed(numbers, texts));
        let r = p.analyze(&Request { columns: ids.to_vec(), ..classifying() }).unwrap();
        assert!(r.notes[0].contains("3 classes"), "{:?}", r.notes);
        assert!(!r.notes.iter().any(|n| n.contains("without a response")), "{:?}", r.notes);
    }

    #[test]
    fn a_masked_text_class_is_empty_and_predicted() {
        // Spec 44: a masked response counts as empty. Row 5 (class 'high') is masked, so it is predicted, not used.
        let (mut p, ids) = with_class(ColumnData::text((0..40).map(high_low).collect()));
        p.column_mut(ids[2]).unwrap().mask.insert(5);
        let r = p.analyze(&Request { columns: ids.to_vec(), ..classifying() }).unwrap();
        assert!(r.notes.iter().any(|n| n.contains("1 row(s) without a response are predicted")), "{:?}", r.notes);
        let row = column(&p, &r, "Row").1.numeric().unwrap();
        assert_eq!((row.len(), row.last().copied()), (40, Some(6.0)));
        let fitted = column(&p, &r, "Forest prediction").1.text().unwrap();
        assert!(!fitted[39].is_empty(), "the masked row is predicted");
    }

    #[test]
    fn rows_the_filter_hides_are_not_counted_as_missing_predictors() {
        // The hidden rows read as missing predictors; they are not rows of the analysis, for text classes too.
        let (mut p, ids) = with_class(ColumnData::text((0..40).map(high_low).collect()));
        let book = p.workbooks().next().unwrap().id;
        p.set_row_filter(book, 0, "i > 10").unwrap();
        let r = p.analyze(&Request { columns: ids.to_vec(), ..classifying() }).unwrap();
        assert!(!r.notes.iter().any(|n| n.contains("left out")), "{:?}", r.notes);
        assert!(column(&p, &r, "Row").1.numeric().unwrap().len() < 40, "the filter hides rows");
    }
}
