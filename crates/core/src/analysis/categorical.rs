//! Cross tabulation: a statistics tool that works on a pair of columns. The numerics are in `argos_calc`
//! (`Crosstab`); this module reads the columns and writes the result sheet. What the tool reports is
//! described in `docs/spec/statistics.md`, section 15.

use super::statistics::{Output, check_alpha, label_column, num, number_column};
use super::*;
use crate::indexed::{factor_text, level_text};
use argos_calc::{ChiSquareTest, Crosstab};
use std::collections::{BTreeMap, HashMap};

/// The label of a blank or masked cell: Origin makes these a level of their own, listed first.
const MISSING_LEVEL: &str = "--";

/// The levels of one variable: keys in the order a table lists them and the spelling shown for each.
struct Levels {
    /// Text levels match ignoring case, so the key is the lower-cased text (`--` for a blank or masked cell).
    keys: Vec<String>,
    /// Shown spelling of each key: the first one met (the level order follows it, measured; the label Origin
    /// prints is not a cell and was not read).
    shown: Vec<String>,
    /// Position of each key (so a lookup is not a scan over the levels).
    position: HashMap<String, usize>,
}

impl Levels {
    fn collect(cells: &[(String, String)]) -> Levels {
        let mut spelling: BTreeMap<&str, &str> = BTreeMap::new();
        for (key, shown) in cells {
            spelling.entry(key.as_str()).or_insert(shown.as_str());
        }
        let mut keys: Vec<String> = spelling.keys().map(|k| k.to_string()).collect();
        // `--` first, then numbers from small to large when every other level is a number (text "10" and the
        // number 10 are the same level), otherwise plain character order. Both measured in Origin.
        let missing = keys.iter().position(|k| k == MISSING_LEVEL).map(|i| keys.remove(i)).is_some();
        let numbers: Option<Vec<f64>> = keys.iter().map(|k| k.parse::<f64>().ok().filter(|x| x.is_finite())).collect();
        if numbers.is_some() {
            keys.sort_by(|a, b| a.parse::<f64>().unwrap_or(0.0).total_cmp(&b.parse::<f64>().unwrap_or(0.0)));
        } else {
            // Plain character order of the spelling first met, upper case before lower case and `_` between
            // (measured: C, D, Z, `_u`, a, b, e; "B" then "b" sorts before "a", "a" then "A" after "B").
            keys.sort_by(|a, b| spelling[a.as_str()].cmp(spelling[b.as_str()]));
        }
        if missing {
            keys.insert(0, MISSING_LEVEL.to_string());
        }
        let shown = keys.iter().map(|k| spelling[k.as_str()].to_string()).collect();
        let position = keys.iter().enumerate().map(|(i, k)| (k.clone(), i)).collect();
        Levels { keys, shown, position }
    }

    fn index(&self, key: &str) -> usize {
        self.position[key]
    }

    /// The numeric value of every level, when there is no `--` level and every level is a number.
    fn scores(&self) -> Option<Vec<f64>> {
        if self.keys.iter().any(|k| k == MISSING_LEVEL) {
            return None;
        }
        self.keys.iter().map(|k| k.parse::<f64>().ok().filter(|x| x.is_finite())).collect()
    }
}

/// Most distinct levels one variable of a cross tabulation may have. Origin refused none up to 1001 (against two
/// levels; 1500 made the session fail, which is not a limit message); a column of identifiers would otherwise make a
/// table with millions of cells, and the cell limit below stops that.
const MAX_LEVELS: usize = 10_000;
/// Most cells (row levels times column levels) of the table.
const MAX_CELLS: usize = 250_000;

/// The three Statistic/Value rows of a chi-square test: statistic, DF and Prob>ChiSq.
fn chi_rows(names: &mut Vec<String>, values: &mut Vec<f64>, label: &str, c: &ChiSquareTest) {
    names.extend([format!("{label} Chi-Square"), format!("{label} DF"), format!("{label} Prob>ChiSq")]);
    values.extend([c.statistic, c.df, c.p]);
}

/// What the Cochran-Mantel-Haenszel note says about Breslow-Day's test.
fn breslow_day_note(m: &argos_calc::Cmh) -> String {
    let b = &m.breslow_day;
    let test = match (b.statistic.is_nan(), b.p.is_nan()) {
        (_, true) => "; no Breslow-Day test (an empty margin, or a common odds ratio of 1 or none)".to_string(),
        (true, false) => format!("; Breslow-Day test has no statistic and shows p = {}", num(b.p)),
        (false, false) => format!("; Breslow-Day test of equal odds ratios p = {}", num(b.p)),
    };
    if m.breslow_day_unreliable && !b.p.is_nan() {
        format!(
            "{test} (do not rely on it: a fitted count is 0, or the common odds ratio is 1, within rounding, so \
             rounding error decides the number, as in Origin)"
        )
    } else {
        test
    }
}

pub(super) fn crosstab(
    spec: &CrosstabSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    check_alpha(spec.alpha)?;
    // With a layer variable (Origin's `lay`, for the Cochran-Mantel-Haenszel analysis) it is the last column.
    let (columns, layer_id) = match (spec.layer, columns.split_last()) {
        (true, Some((last, rest))) => (rest, Some(*last)),
        _ => (columns, None),
    };
    if !(2..=3).contains(&columns.len()) {
        return Err(AnalysisError::BadOption(format!(
            "a cross tabulation needs two columns (the row variable and the column variable), optionally a third              with the frequencies{}; {} were chosen",
            if spec.layer { " and then the layer variable" } else { "" },
            columns.len() + usize::from(layer_id.is_some())
        )));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let (cr, cc) = (column(columns[0])?, column(columns[1])?);
    let cl = layer_id.map(column).transpose()?;
    // Origin's frequency column (`freq`): each row counts with its weight rounded to an integer (2.5 counts 3),
    // a negative weight is kept and a missing one counts 0 (Origin 2016, c14-c16). A masked weight counts 0 too
    // (Argos's choice; not measured).
    let freq = columns.get(2).map(|&id| column(id)).transpose()?;
    if let Some(f) = freq
        && !f.data.is_numeric()
        && !f.data.is_mixed()
    {
        return Err(AnalysisError::BadOption(format!(
            "the frequency column {} holds text; it needs the number of cases of each row",
            f.display_name()
        )));
    }
    let weight = |row: usize| -> i64 {
        let Some(f) = freq else { return 1 };
        if f.active_mask().is_some_and(|m| m.contains(&row)) {
            return 0;
        }
        let w = f.numeric().and_then(|v| v.get(row).copied()).unwrap_or(f64::NAN);
        if w.is_finite() { w.round().clamp(-1e15, 1e15) as i64 } else { 0 }
    };
    // The rows are the extent of the first (row) variable; a shorter second column counts as blank below its
    // end, and data below the end of the first column is ignored (Origin).
    // It ends at the last filled cell (padding of blanks below, as an import adds, is not data); a masked cell
    // with a value is still filled.
    // Filled is what `level_text` or `factor_text` reads: the text `--` is a level here, and so are blanks.
    let filled = |r: usize| level_text(cr, r).is_some() || factor_text(cr, r).is_some();
    let len = (0..cr.data.len()).rev().find(|&r| filled(r)).map_or(0, |r| r + 1);
    if len == 0 {
        return Err(AnalysisError::Empty(cr.short_name.clone()));
    }
    let mut rows_ignored = false;
    match rows {
        RowRange::All => {}
        // Origin ignored a row range passed as `row:=col(1)[3:10]` (the only notation measured); the others are
        // unmeasured, Argos ignores them all.
        RowRange::Rows(..) => rows_ignored = true,
        RowRange::XBetween(..) => {
            return Err(AnalysisError::BadOption(
                "the cross tabulation has no X column to limit; choose rows with a row range".into(),
            ));
        }
    }
    // A blank or masked cell is the level `--`, as in Origin; rows the analysis filter hides are left out.
    let mut blank_seen = false;
    let mut level = |c: &Column, row: usize| -> (String, String) {
        let text = if c.active_mask().is_some_and(|m| m.contains(&row)) { None } else { factor_text(c, row) };
        match text {
            Some(t) => (t.to_lowercase(), t),
            None => {
                blank_seen = true;
                (MISSING_LEVEL.to_string(), MISSING_LEVEL.to_string())
            }
        }
    };
    let (mut cells_r, mut cells_c, mut weights, mut cells_l) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for row in 0..len {
        if sheet.analysis_includes_row(row) {
            cells_r.push(level(cr, row));
            cells_c.push(level(cc, row));
            weights.push(weight(row));
            if let Some(l) = cl {
                cells_l.push(level(l, row));
            }
        }
    }
    if cells_r.is_empty() {
        return Err(AnalysisError::BadOption("no row is left to tabulate".to_string()));
    }
    let (levels_r, levels_c) = (Levels::collect(&cells_r), Levels::collect(&cells_c));
    for (levels, c) in [(&levels_r, cr), (&levels_c, cc)] {
        if levels.keys.len() > MAX_LEVELS {
            return Err(AnalysisError::BadOption(format!(
                "column {} has {} distinct levels, too many for a categorical variable (at most {MAX_LEVELS}); \
                 choose a column of categories",
                c.display_name(),
                levels.keys.len()
            )));
        }
    }
    if levels_r.keys.len() * levels_c.keys.len() > MAX_CELLS {
        return Err(AnalysisError::BadOption(format!(
            "the table would have {} x {} cells, too many (at most {MAX_CELLS})",
            levels_r.keys.len(),
            levels_c.keys.len()
        )));
    }
    let mut counts = vec![vec![0i64; levels_c.keys.len()]; levels_r.keys.len()];
    for (((a, _), (b, _)), w) in cells_r.iter().zip(&cells_c).zip(&weights) {
        let cell = &mut counts[levels_r.index(a)][levels_c.index(b)];
        *cell = cell.saturating_add(*w);
    }
    let t = Crosstab::weighted(counts).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let (name_r, name_c) = (cr.display_name().to_string(), cc.display_name().to_string());
    let (nr, nc) = (t.rows(), t.cols());

    // Block 1: the table of counts with its totals.
    let mut on_sheet = vec![label_column(
        &format!("{name_r} \\ {name_c}"),
        levels_r.shown.iter().cloned().chain(std::iter::once("Total".to_string())).collect(),
    )];
    for (j, level) in levels_c.shown.iter().enumerate().take(nc) {
        let mut v: Vec<f64> = (0..nr).map(|i| t.counts[i][j] as f64).collect();
        v.push(t.col_totals[j] as f64);
        let mut col = number_column(level, "", v);
        col.comments = name_c.clone();
        on_sheet.push(col);
    }
    let mut totals: Vec<f64> = t.row_totals.iter().map(|&x| x as f64).collect();
    totals.push(t.total as f64);
    on_sheet.push(number_column("Total", "", totals));

    // Block 2: one row per cell.
    let cells: Vec<(usize, usize)> = (0..nr).flat_map(|i| (0..nc).map(move |j| (i, j))).collect();
    on_sheet.push(label_column("Row level", cells.iter().map(|&(i, _)| levels_r.shown[i].clone()).collect()));
    on_sheet.push(label_column("Column level", cells.iter().map(|&(_, j)| levels_c.shown[j].clone()).collect()));
    on_sheet.push(number_column("Count", "", cells.iter().map(|&(i, j)| t.counts[i][j] as f64).collect()));
    if spec.expected {
        on_sheet.push(number_column("Expected", "", cells.iter().map(|&(i, j)| t.expected[i][j]).collect()));
    }
    if spec.row_percent {
        on_sheet.push(number_column("Row %", "%", cells.iter().map(|&(i, j)| t.row_percent(i, j)).collect()));
    }
    if spec.column_percent {
        on_sheet.push(number_column("Column %", "%", cells.iter().map(|&(i, j)| t.col_percent(i, j)).collect()));
    }
    if spec.total_percent {
        on_sheet.push(number_column("Total %", "%", cells.iter().map(|&(i, j)| t.total_percent(i, j)).collect()));
    }
    // The residuals are always written, as in Origin (undefined values are NaN: Origin shows `--`).
    on_sheet.push(number_column("Residual", "", cells.iter().map(|&(i, j)| t.residual(i, j)).collect()));
    on_sheet.push(number_column("Std. Residual", "", cells.iter().map(|&(i, j)| t.std_residual(i, j)).collect()));
    on_sheet.push(number_column("Adj. Residual", "", cells.iter().map(|&(i, j)| t.adj_residual(i, j)).collect()));

    // Block 3: the tests, in Origin's order and with its names.
    let (pearson, lr) = (t.pearson(), t.likelihood_ratio());
    let mut names: Vec<String> = Vec::new();
    let mut values: Vec<f64> = Vec::new();
    let mut push_chi = |label: &str, c: &ChiSquareTest| {
        names.extend([format!("{label} Chi-Square"), format!("{label} DF"), format!("{label} Prob>ChiSq")]);
        values.extend([c.statistic, c.df, c.p]);
    };
    push_chi("Pearson", &pearson);
    push_chi("Likelihood Ratio", &lr);
    // Linear association needs numbers as levels (Origin: numeric data without a `--` level).
    // (A Text & Numeric column holding numbers, the default of a new or imported column, counts.)
    let numeric = |c: &Column| matches!(c.data, ColumnData::Numeric(_) | ColumnData::Mixed { .. });
    let linear =
        match (numeric(cr).then(|| levels_r.scores()).flatten(), numeric(cc).then(|| levels_c.scores()).flatten()) {
            (Some(x), Some(y)) => t.linear_association(&x, &y),
            _ => None,
        };
    if let Some(l) = &linear {
        push_chi("Linear Association", l);
    }
    let yates = t.yates();
    if let Some(y) = &yates {
        push_chi("Continuity Correction", y);
    }
    let fisher = t.fisher();
    if let Some(f) = fisher {
        names
            .extend(["Fisher Left-sided Prob", "Fisher Right-sided Prob", "Fisher Two-sided Prob"].map(str::to_string));
        values.extend([f.p_less, f.p_greater, f.p_two_sided]);
    }
    let odds = t.odds_ratio(spec.alpha);
    if let (Some(o), Some(rr)) = (odds, t.relative_risks(spec.alpha)) {
        let label = format!("Odds Ratio {}|{}", levels_r.shown[0], levels_r.shown[1]);
        names.extend([label.clone(), format!("{label} LCL"), format!("{label} UCL")]);
        values.extend([o.value, o.lcl, o.ucl]);
        let rr_labels = ["P(c1|r1)/P(c1|r2)", "P(c1|r2)/P(c1|r1)", "P(c2|r1)/P(c2|r2)", "P(c2|r2)/P(c2|r1)"];
        for (label, r) in rr_labels.iter().zip(rr) {
            let label = format!("Relative Risk {label}");
            names.extend([label.clone(), format!("{label} LCL"), format!("{label} UCL")]);
            values.extend([r.value, r.lcl, r.ucl]);
        }
    }
    // Kappa and Bowker's test exist when the row and column levels are the same set.
    let same_levels = levels_r.keys == levels_c.keys;
    let kappa = if same_levels { t.kappa(spec.alpha) } else { None };
    if let Some(k) = kappa {
        names.extend(
            ["Kappa", "Kappa SE", "Kappa LCL", "Kappa UCL", "Kappa Z", "Kappa Prob>z", "Kappa Prob>|z|"]
                .map(str::to_string),
        );
        values.extend([k.value, k.se, k.lcl, k.ucl, k.z, k.p_one_sided, k.p_two_sided]);
    }
    if let Some(b) = t.bowker().filter(|_| same_levels) {
        names.extend(["Bowker ChiSquare", "Bowker DF", "Bowker Prob>ChiSq"].map(str::to_string));
        values.extend([b.statistic, b.df, b.p]);
    }
    // Cochran-Mantel-Haenszel over the layers (2 x 2 tables only; textbook, not measured in Origin).
    let mut cmh_note = None;
    if let Some(l) = cl {
        let layers = Levels::collect(&cells_l);
        if t.rows() == 2 && t.cols() == 2 {
            let mut strata = vec![[[0.0f64; 2]; 2]; layers.keys.len()];
            for (((a, _), (b, _)), ((k, _), w)) in cells_r.iter().zip(&cells_c).zip(cells_l.iter().zip(&weights)) {
                strata[layers.index(k)][levels_r.index(a)][levels_c.index(b)] += *w as f64;
            }
            if let Some(m) = argos_calc::cmh(&strata, spec.alpha) {
                chi_rows(&mut names, &mut values, "CMH", &m.corrected);
                chi_rows(&mut names, &mut values, "CMH (no continuity correction)", &m.uncorrected);
                names.extend(
                    ["MH Common Odds Ratio", "MH Common Odds Ratio LCL", "MH Common Odds Ratio UCL"]
                        .map(str::to_string),
                );
                values.extend([m.odds_ratio, m.odds_ratio_limits.0, m.odds_ratio_limits.1]);
                values.push(m.log_odds_ratio_se);
                names.push("MH Common Odds Ratio Ln SE".to_string());
                chi_rows(&mut names, &mut values, "Breslow-Day", &m.breslow_day);
                chi_rows(&mut names, &mut values, "Breslow-Day (Tarone)", &m.tarone);
                cmh_note = Some(format!(
                    "Cochran-Mantel-Haenszel over the {} levels of {}: chi-square(1) = {}, p = {} (with continuity correction); common odds ratio {}{}.",
                    layers.keys.len(),
                    l.display_name(),
                    num(m.corrected.statistic),
                    num(m.corrected.p),
                    num(m.odds_ratio),
                    breslow_day_note(&m)
                ));
            } else {
                cmh_note = Some(format!(
                    "No Cochran-Mantel-Haenszel test: no level of {} has a table with information about the association (or a count is negative).",
                    l.display_name()
                ));
            }
        } else {
            cmh_note = Some(format!(
                "The Cochran-Mantel-Haenszel analysis over {} is made for a 2 x 2 table only; this one is {nr} x {nc}.",
                l.display_name()
            ));
        }
    }
    on_sheet.push(label_column("Statistic", names));
    on_sheet.push(number_column("Value", "", values));

    let mut table = ResultTable::new(&[
        "N",
        "Rows",
        "Columns",
        "Pearson chi-square",
        "DF",
        "Prob>Pearson",
        "Likelihood ratio chi-square",
        "Prob>Likelihood ratio",
        "Fisher Prob (two-sided)",
    ]);
    table.push_row(
        format!("{name_r} by {name_c}"),
        vec![
            t.total as f64,
            nr as f64,
            nc as f64,
            pearson.statistic,
            pearson.df,
            pearson.p,
            lr.statistic,
            lr.p,
            fisher.map_or(f64::NAN, |f| f.p_two_sided),
        ],
        vec![String::new(); 9],
    );

    let verdict = |p: f64| if p < spec.alpha { "associated" } else { "not shown to be associated" };
    let mut notes = vec![format!(
        "Cross tabulation of {name_r} ({nr} levels) by {name_c} ({nc} levels), {} rows: Pearson chi-square({}) = {}, p = {}; likelihood ratio chi-square({}) = {}, p = {}; the variables are {} at the {} level.",
        t.total,
        num(pearson.df),
        num(pearson.statistic),
        num(pearson.p),
        num(lr.df),
        num(lr.statistic),
        num(lr.p),
        verdict(pearson.p),
        num(spec.alpha)
    )];
    if let Some(f) = fisher {
        let or = odds.map_or(f64::NAN, |o| o.value);
        notes.push(format!(
            "Fisher's exact test: two-sided p = {}, odds ratio {}.",
            num(f.p_two_sided),
            if or.is_nan() { "not defined (the cell b or c is empty, as in Origin)".to_string() } else { num(or) }
        ));
    }
    // Origin's footnote, with its own count; where that is not the number of such cells, both are said.
    let small = t.cells_expected_below_5();
    let footnote = t.small_expected_footnote_count();
    if footnote > 0 || small > 0 {
        let warning = format!("Warning: {footnote} cell(s) with expected count(s) less than 5.");
        let actual = format!("{small} of {} cells have an expected count below 5", nr * nc);
        let rough = if small > 0 && fisher.is_some() { "; the exact test is the safer one" } else { "" };
        notes.push(match (footnote, footnote == small) {
            (0, _) => format!("{actual}: the chi-square approximation is rough{rough}."),
            (_, true) => warning,
            (_, false) => format!("{warning} That is Origin's count; {actual}{rough}."),
        });
    }
    // (A text cell that is literally "--" merges with the blanks; Origin's handling of that is unmeasured.)
    if blank_seen {
        notes.push(
            "Blank and masked cells form the level \"--\", which is counted like any other level (as Origin does)."
                .to_string(),
        );
    }
    if let Some(f) = freq {
        notes.push(format!(
            "Each row counts with its weight in {} (rounded to a whole number; a missing weight counts 0), as Origin's frequency column does.",
            f.display_name()
        ));
        if t.counts.iter().flatten().any(|c| *c < 0) {
            notes.push("A cell has a negative count (negative weights are kept, as in Origin); Fisher's exact test is not made.".to_string());
        }
    }
    if let Some(n) = cmh_note {
        notes.push(n);
    }
    if rows_ignored {
        notes.push(
            "The row range was ignored: the table counts every row of the first column (as a row range given to Origin in one notation was).".to_string(),
        );
    }
    Ok(Output { table: Some(table), on_sheet, notes, plots: Vec::new(), comparison_pairs: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(v: &[&str]) -> ColumnData {
        ColumnData::text(v.iter().map(|s| s.to_string()).collect())
    }

    fn project(columns: Vec<ColumnData>) -> (Project, Vec<ColumnId>) {
        let mut p = Project::new();
        let book = p.add_workbook("tab");
        let ids = columns.into_iter().map(|d| p.add_column(book, 0, Designation::Y, d).unwrap()).collect();
        (p, ids)
    }

    fn request(columns: &[ColumnId], tool: Tool) -> Request {
        Request { columns: columns.to_vec(), rows: RowRange::All, tool }
    }

    fn column(p: &Project, r: &Report, name: &str) -> Column {
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        ws.columns.iter().find(|c| c.long_name == name).unwrap_or_else(|| panic!("no column {name}")).clone()
    }

    fn value_of(p: &Project, r: &Report, statistic: &str) -> f64 {
        let names = column(p, r, "Statistic");
        let at = names.text().unwrap().iter().position(|s| s == statistic).unwrap_or_else(|| panic!("no {statistic}"));
        column(p, r, "Value").numeric().unwrap()[at]
    }

    fn has_statistic(p: &Project, r: &Report, prefix: &str) -> bool {
        column(p, r, "Statistic").text().unwrap().iter().any(|n| n.starts_with(prefix))
    }

    #[test]
    fn trailing_dash_and_blank_rows_count() {
        // Origin's report covers all 11 rows, N = 11, with a `--` row level.
        let a = ["x", "y", "X", "y", "x", "Y", "x", "y", "x", "--", "--"];
        let b = ["p", "q", "p ", "Q", "p", "q", "", " ", "p", "p", "--"];
        let (mut p, ids) = project(vec![text(&a), text(&b)]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        let rows = p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()].columns[0].text().unwrap().to_vec();
        assert_eq!(rows, ["--", "x", "y", "Total"]);
        assert_eq!(column(&p, &r, "Total").numeric().unwrap(), [2.0, 5.0, 4.0, 11.0]);
    }

    #[test]
    fn crosstab_of_two_text_columns() {
        // 2 x 2: treated/control against better/same; the last row has no second level.
        let a = ["treated", "treated", "treated", "control", "control", "control", "control", "treated", "control"];
        let b = ["better", "better", "same", "same", "same", "better", "same", "better", ""];
        let (mut p, ids) = project(vec![text(&a), text(&b)]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert!(r.message.contains("Cross tabulation") && r.message.contains("Crosstab1"), "{}", r.message);
        // The blank cell is the level "--" (Origin): columns "--", better, same; rows control, treated.
        assert_eq!(column(&p, &r, "--").numeric().unwrap(), [1.0, 0.0, 1.0]);
        assert_eq!(column(&p, &r, "better").numeric().unwrap(), [1.0, 3.0, 4.0]);
        assert_eq!(column(&p, &r, "same").numeric().unwrap(), [3.0, 1.0, 4.0]);
        assert_eq!(column(&p, &r, "Total").numeric().unwrap(), [5.0, 4.0, 9.0]);
        assert_eq!(column(&p, &r, "Total %").numeric().unwrap().len(), 6);
        assert!(r.notes.iter().any(|n| n.contains("form the level")), "{:?}", r.notes);
        assert!(r.notes.iter().any(|n| n.contains("expected count below 5")), "{:?}", r.notes);
        // Residuals are always written: (O - E) / sqrt(E) for control and "--": E = 5 * 1 / 9.
        let e: f64 = 5.0 / 9.0;
        let std = column(&p, &r, "Std. Residual").numeric().unwrap().to_vec();
        assert!((std[0] - (1.0 - e) / e.sqrt()).abs() < 1e-12);
        assert_eq!(column(&p, &r, "Residual").numeric().unwrap().len(), 6);
        assert_eq!(column(&p, &r, "Adj. Residual").numeric().unwrap().len(), 6);
    }

    #[test]
    fn crosstab_two_by_two_numbers_and_labels() {
        // The tea tasting table: control better 1, same 3; treated better 3, same 1.
        let a = ["treated", "treated", "treated", "control", "control", "control", "control", "treated"];
        let b = ["better", "better", "same", "same", "same", "better", "same", "better"];
        let (mut p, ids) = project(vec![text(&a), text(&b)]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert_eq!(column(&p, &r, "Row %").numeric().unwrap(), [25.0, 75.0, 75.0, 25.0]);
        assert_eq!(column(&p, &r, "Total %").numeric().unwrap(), [12.5, 37.5, 37.5, 12.5]);
        assert!((value_of(&p, &r, "Pearson Chi-Square") - 2.0).abs() < 1e-12);
        assert_eq!(value_of(&p, &r, "Pearson DF"), 1.0);
        assert!((value_of(&p, &r, "Fisher Two-sided Prob") - 34.0 / 70.0).abs() < 1e-12);
        assert!((value_of(&p, &r, "Fisher Left-sided Prob") - 17.0 / 70.0).abs() < 1e-12);
        // Odds ratio (1 * 1) / (3 * 3) of control against treated, better against same.
        assert!((value_of(&p, &r, "Odds Ratio control|treated") - 1.0 / 9.0).abs() < 1e-12);
        assert!(value_of(&p, &r, "Relative Risk P(c1|r1)/P(c1|r2) LCL") < 1.0 / 3.0);
        // Text levels: no linear association; row and column levels differ: no kappa, no Bowker.
        assert!(has_statistic(&p, &r, "Continuity Correction Chi-Square"));
        assert!(
            !has_statistic(&p, &r, "Linear") && !has_statistic(&p, &r, "Kappa") && !has_statistic(&p, &r, "Bowker")
        );
    }

    #[test]
    fn crosstab_levels_are_ordered_merged_and_numbers_may_be_levels() {
        let a = ColumnData::numeric(vec![10.0, 2.0, 2.0, 10.0, 2.0, 10.0]);
        let (mut p, ids) = project(vec![a, text(&["b", "a", "B", "a", "b", "A"])]);
        let r =
            p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec { expected: false, ..Default::default() }))).unwrap();
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        // Numbers from small to large (2 before 10); text matches ignoring case, shown as first met (b, a).
        assert_eq!(ws.columns[0].text().unwrap(), ["2", "10", "Total"]);
        let heads: Vec<&str> = ws.columns[1..3].iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(heads, ["a", "b"]);
        assert_eq!(ws.columns[1].numeric().unwrap(), [1.0, 2.0, 3.0]);
        assert!(ws.columns.iter().all(|c| c.long_name != "Expected"));
        // The second variable is text: no linear association.
        assert!(!has_statistic(&p, &r, "Linear"));
    }

    #[test]
    fn crosstab_text_levels_follow_the_character_order_of_the_first_spelling() {
        // Measured in Origin: C, D, Z, _u, a, b, e (not case-folded), and a level merged from "B" then "b" sorts as
        // "B", before "a".
        let a = text(&["b", "C", "a", "D", "Z", "e", "_u", "B", "b", "a"]);
        let b = text(&["u"; 10]);
        let (mut p, ids) = project(vec![a, b]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns[0].text().unwrap(), ["C", "D", "Z", "_u", "a", "b", "e", "Total"]);
        let a = text(&["B", "b", "a", "a"]);
        let (mut p, ids) = project(vec![a, text(&["u"; 4])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns[0].text().unwrap(), ["B", "a", "Total"]);
    }

    #[test]
    fn crosstab_digit_text_mixed_levels_and_missing_first() {
        // Digit-like text sorts as numbers (1, 2, 10); a text level among them gives plain character order;
        // the level "--" for a blank cell is always first. Measured in Origin (docs/spec/statistics.md 15.2).
        let a = text(&["10", "10", "2", "1", "", "2"]);
        let b = text(&["u", "u", "v", "u", "v", "u"]);
        let (mut p, ids) = project(vec![a, b]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns[0].text().unwrap(), ["--", "1", "2", "10", "Total"]);
        let a = text(&["10", "2", "5", "apple", "zeta", "2"]);
        let b = text(&["u", "u", "u", "u", "u", "u"]);
        let (mut p, ids) = project(vec![a, b]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns[0].text().unwrap(), ["10", "2", "5", "apple", "zeta", "Total"]);
        // A number and the same text are one level.
        let a = ColumnData::mixed(
            vec![10.0, f64::NAN, 10.0, f64::NAN],
            [(1, "10".to_string()), (3, "x".to_string())].into_iter().collect(),
        );
        let (mut p, ids) = project(vec![a, text(&["u", "u", "v", "v"])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns[0].text().unwrap(), ["10", "x", "Total"]);
        assert_eq!(column(&p, &r, "Total").numeric().unwrap(), [3.0, 1.0, 4.0]);
    }

    #[test]
    fn crosstab_rows_come_from_the_first_column_and_a_blank_pair_is_a_level() {
        // Both blank in a row: a "--" x "--" cell. Origin: rows "--", a, b; columns "--", x, y; counts
        // [[1,1,0],[0,1,2],[1,1,1]].
        let a = text(&["a", "a", "a", "", "b", "b", "", "b"]);
        let b = text(&["x", "y", "y", "x", "", "x", "", "y"]);
        let (mut p, ids) = project(vec![a, b]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert_eq!(column(&p, &r, "--").numeric().unwrap(), [1.0, 0.0, 1.0, 2.0]);
        assert_eq!(column(&p, &r, "x").numeric().unwrap(), [1.0, 1.0, 1.0, 3.0]);
        assert_eq!(column(&p, &r, "y").numeric().unwrap(), [0.0, 2.0, 1.0, 3.0]);
        // A second column shorter than the first (a, a, b, b, c against x, -, x): N = 5, columns "--", x.
        let (mut p, ids) = project(vec![text(&["a", "a", "b", "b", "c"]), text(&["x", "", "x"])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert_eq!(column(&p, &r, "--").numeric().unwrap(), [1.0, 1.0, 1.0, 3.0]);
        assert_eq!(column(&p, &r, "x").numeric().unwrap(), [1.0, 1.0, 0.0, 2.0]);
        // Data below the end of the first column is ignored.
        let (mut p, ids) = project(vec![text(&["a", "b"]), text(&["x", "y", "y", "y"])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert_eq!(column(&p, &r, "Total").numeric().unwrap(), [1.0, 1.0, 2.0]);
    }

    #[test]
    fn crosstab_first_column_ends_at_its_last_filled_cell() {
        // Trailing blanks of the first column (import padding) are not rows: N = 2, no "--" level.
        let (mut p, ids) = project(vec![text(&["a", "b", ""]), text(&["x", "y", "z"])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns[0].text().unwrap(), ["a", "b", "Total"]);
        assert_eq!(column(&p, &r, "Total").numeric().unwrap(), [1.0, 1.0, 2.0]);
        // A first column of blanks only is empty.
        let (mut p, ids) = project(vec![text(&["", ""]), text(&["x", "y"])]);
        assert!(p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).is_err());
    }

    #[test]
    fn crosstab_linear_association_for_text_and_numeric_columns_holding_numbers() {
        let mixed = |v: &[f64]| ColumnData::mixed_numbers(v.to_vec());
        let (mut p, ids) = project(vec![mixed(&[1.0, 1.0, 2.0, 2.0, 2.0]), mixed(&[1.0, 2.0, 2.0, 1.0, 2.0])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert!(has_statistic(&p, &r, "Linear Association Chi-Square"));
    }

    #[test]
    fn crosstab_negative_kappa_has_a_two_sided_p_of_at_most_one() {
        // Counts [[1,5],[5,1]] on the same levels: kappa -0.667, Z -2.309.
        let a = text(&["a", "b", "b", "b", "b", "b", "a", "a", "a", "a", "a", "b"]);
        let b = text(&["a", "a", "a", "a", "a", "b", "b", "b", "b", "b", "b", "a"]);
        let (mut p, ids) = project(vec![a, b]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert!(value_of(&p, &r, "Kappa Z") < 0.0);
        let two = value_of(&p, &r, "Kappa Prob>|z|");
        assert!(two > 0.0 && two < 0.05, "{two}");
    }

    #[test]
    fn crosstab_accepts_one_level_and_a_row_range_is_ignored() {
        // One level in the row variable: chi-square 0, df 0, p 1 (Origin), adjusted residual undefined.
        let (mut p, ids) = project(vec![text(&["a", "a", "a"]), text(&["x", "y", "y"])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert_eq!(value_of(&p, &r, "Pearson Chi-Square"), 0.0);
        assert_eq!(value_of(&p, &r, "Pearson DF"), 0.0);
        assert_eq!(value_of(&p, &r, "Pearson Prob>ChiSq"), 1.0);
        assert!(column(&p, &r, "Adj. Residual").numeric().unwrap().iter().all(|v| v.is_nan()));
        // A row range does not limit the table (Origin ignores it), and a note says so.
        let (mut p, ids) = project(vec![text(&["a", "a", "b", "b"]), text(&["x", "y", "x", "y"])]);
        let mut req = request(&ids, Tool::Crosstab(CrosstabSpec::default()));
        req.rows = RowRange::Rows(1, 2);
        let r = p.analyze(&req).unwrap();
        assert_eq!(column(&p, &r, "Total").numeric().unwrap(), [2.0, 2.0, 4.0]);
        assert!(r.notes.iter().any(|n| n.contains("row range was ignored")), "{:?}", r.notes);
    }

    #[test]
    fn crosstab_numeric_levels_give_linear_association_and_kappa() {
        // The numeric 2 x 2 coded 1/2 of the Origin run (counts 5 2 / 3 5): linear association 1.6116071428571.
        let a: Vec<f64> = [vec![1.0; 7], vec![2.0; 8]].concat();
        let b: Vec<f64> = vec![1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0, 2.0];
        let (mut p, ids) = project(vec![ColumnData::numeric(a), ColumnData::numeric(b)]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert!((value_of(&p, &r, "Linear Association Chi-Square") - 1.611_607_142_857_14).abs() < 1e-11);
        assert!((value_of(&p, &r, "Continuity Correction Chi-Square") - 0.6325733418367347).abs() < 1e-12);
        assert!((value_of(&p, &r, "Kappa") - 0.33628318584070793).abs() < 1e-12);
        assert!((value_of(&p, &r, "Bowker ChiSquare") - 0.2).abs() < 1e-12);
        assert!((value_of(&p, &r, "Odds Ratio 1|2") - 4.166666666666667).abs() < 1e-12);
        // A blank cell (the level "--") takes the linear association away, even for numbers (Origin).
        let a = ColumnData::numeric(vec![1.0, 2.0, 1.0, f64::NAN, 2.0, 1.0]);
        let b = ColumnData::numeric(vec![1.0, 2.0, 2.0, 1.0, 2.0, 1.0]);
        let (mut p, ids) = project(vec![a, b]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert!(!has_statistic(&p, &r, "Linear"));
    }

    #[test]
    fn crosstab_needs_two_columns() {
        let (mut p, ids) = project(vec![text(&["a", "b"]), text(&["x", "y"])]);
        assert!(p.analyze(&request(&ids[..1], Tool::Crosstab(CrosstabSpec::default()))).is_err());
        // A third column is the frequency column: it must hold numbers.
        let (mut p, ids) = project(vec![text(&["a", "b"]), text(&["x", "y"]), text(&["u", "v"])]);
        let e = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap_err();
        assert!(e.to_string().contains("frequency column"), "{e}");
    }

    /// `a` within `tol` of `b`, relative to `|b|` (at least 1). Origin's report shows 6 significant digits, so its
    /// printed values are compared at 5e-6.
    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol * b.abs().max(1.0)
    }

    #[test]
    fn crosstab_frequency_column_weights_each_row_as_origin() {
        // Origin 2016 c14: rows a,a,b,b by x,y,x,y with frequencies 12, 5, 3, 9 (re-workspace/scratch/stats-origin,
        // shots/c14_freq): counts 12 5 / 3 9, N = 29, Pearson 5.85483, likelihood ratio 6.07489, Yates 4.17146.
        let ab = text(&["a", "a", "b", "b"]);
        let xy = text(&["x", "y", "x", "y"]);
        let (mut p, ids) = project(vec![ab, xy, ColumnData::numeric(vec![12.0, 5.0, 3.0, 9.0])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert_eq!(column(&p, &r, "x").numeric().unwrap(), [12.0, 3.0, 15.0]);
        assert_eq!(column(&p, &r, "Total").numeric().unwrap(), [17.0, 12.0, 29.0]);
        assert!(close(value_of(&p, &r, "Pearson Chi-Square"), 5.85483, 5e-6));
        assert!(close(value_of(&p, &r, "Likelihood Ratio Chi-Square"), 6.07489, 5e-6));
        assert!(close(value_of(&p, &r, "Continuity Correction Chi-Square"), 4.17146, 5e-6));
        assert!(has_statistic(&p, &r, "Fisher"));
        assert!(r.notes.iter().any(|n| n.contains("weight")), "{:?}", r.notes);
    }

    #[test]
    fn crosstab_frequencies_are_rounded_and_a_negative_one_is_kept() {
        // Origin 2016 c15: a,a,b,b,c by x,y,x,y,x with frequencies 0, 5, 2.5, 9, -1: 2.5 counts 3, the -1 is kept
        // (row c: Count -1, Row % 100, Column % -50, Total % -6.25, Std./Adj. residual "--"); Pearson -4.57143
        // with p 1, likelihood ratio 2.71948 (df 2, p 0.25673).
        let rows = text(&["a", "a", "b", "b", "c"]);
        let cols = text(&["x", "y", "x", "y", "x"]);
        let (mut p, ids) = project(vec![rows, cols, ColumnData::numeric(vec![0.0, 5.0, 2.5, 9.0, -1.0])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert_eq!(column(&p, &r, "x").numeric().unwrap(), [0.0, 3.0, -1.0, 2.0]);
        assert_eq!(column(&p, &r, "Count").numeric().unwrap(), [0.0, 5.0, 3.0, 9.0, -1.0, 0.0]);
        let at = |name: &str, i: usize| column(&p, &r, name).numeric().unwrap()[i];
        assert!(close(at("Row %", 4), 100.0, 1e-12) && close(at("Column %", 4), -50.0, 1e-12));
        assert!(close(at("Total %", 4), -6.25, 1e-12));
        assert!(at("Std. Residual", 4).is_nan() && at("Adj. Residual", 4).is_nan());
        assert!(close(value_of(&p, &r, "Pearson Chi-Square"), -4.57143, 5e-6));
        assert_eq!(value_of(&p, &r, "Pearson Prob>ChiSq"), 1.0);
        assert!(close(value_of(&p, &r, "Likelihood Ratio Chi-Square"), 2.71948, 5e-6));
        assert!((value_of(&p, &r, "Likelihood Ratio Prob>ChiSq") / 0.25673 - 1.0).abs() < 2e-5);
        assert!(r.notes.iter().any(|n| n.contains("negative count")), "{:?}", r.notes);
    }

    #[test]
    fn crosstab_layer_variable_adds_the_cochran_mantel_haenszel_analysis() {
        // R's Rabbits data (mantelhaen.test help): Delay x Response in 5 penicillin levels, as weighted rows.
        let strata = [
            [[0.0, 6.0], [0.0, 5.0]],
            [[3.0, 3.0], [0.0, 6.0]],
            [[6.0, 0.0], [2.0, 4.0]],
            [[5.0, 1.0], [6.0, 0.0]],
            [[2.0, 0.0], [5.0, 0.0]],
        ];
        let (mut delay, mut response, mut freq, mut level) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (k, t) in strata.iter().enumerate() {
            for (i, d) in ["1 none", "2 later"].iter().enumerate() {
                for (j, r) in ["cured", "died"].iter().enumerate() {
                    delay.push(*d);
                    response.push(*r);
                    freq.push(t[i][j]);
                    level.push(["p1", "p2", "p3", "p4", "p5"][k]);
                }
            }
        }
        let (mut p, ids) = project(vec![text(&delay), text(&response), ColumnData::numeric(freq), text(&level)]);
        let spec = CrosstabSpec { layer: true, ..CrosstabSpec::default() };
        let r = p.analyze(&request(&ids, Tool::Crosstab(spec))).unwrap();
        assert!(close(value_of(&p, &r, "CMH Chi-Square"), 3.928571428571429, 1e-12));
        assert!(close(value_of(&p, &r, "CMH Prob>ChiSq"), 0.047472255142918154, 1e-12));
        assert!(close(value_of(&p, &r, "CMH (no continuity correction) Chi-Square"), 5.6571428571428575, 1e-12));
        assert!(close(value_of(&p, &r, "MH Common Odds Ratio"), 7.0, 1e-12));
        assert!(close(value_of(&p, &r, "MH Common Odds Ratio LCL"), 1.026713, 1e-6));
        assert!(close(value_of(&p, &r, "MH Common Odds Ratio UCL"), 47.725133, 1e-7));
        // Two layers have an empty margin: Origin leaves Breslow-Day empty and shows 4 degrees of freedom.
        assert!(value_of(&p, &r, "Breslow-Day Chi-Square").is_nan());
        assert_eq!(value_of(&p, &r, "Breslow-Day DF"), 4.0);
        assert!(r.notes.iter().any(|n| n.contains("Cochran-Mantel-Haenszel over the 5 levels")), "{:?}", r.notes);
        // The pooled table is still the plain cross tabulation of all layers: 26 without delay, 28 with, 54 rabbits.
        assert_eq!(column(&p, &r, "Total").numeric().unwrap(), [26.0, 28.0, 54.0]);
        // Without the switch, the fourth column is too many.
        assert!(p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).is_err());
        // A common odds ratio of 1 within rounding: Origin's number is shown, with a warning beside it.
        let counts = [6.0, 2.0, 3.0, 4.0, 9.0, 8.0, 6.0, 2.0];
        let (mut p, ids) = project(vec![
            text(&["r", "r", "s", "s", "r", "r", "s", "s"]),
            text(&["x", "y", "x", "y", "x", "y", "x", "y"]),
            ColumnData::numeric(counts.to_vec()),
            text(&["k", "k", "k", "k", "l", "l", "l", "l"]),
        ]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(spec))).unwrap();
        assert!(close(value_of(&p, &r, "Breslow-Day Chi-Square"), 6.178968253968254, 1e-12));
        assert!(r.notes.iter().any(|n| n.contains("do not rely on it")), "{:?}", r.notes);
        // A larger table gets a note instead of the analysis.
        let (mut p, ids) =
            project(vec![text(&["a", "b", "c", "a"]), text(&["x", "y", "x", "y"]), text(&["k", "k", "l", "l"])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(spec))).unwrap();
        assert!(
            !has_statistic(&p, &r, "CMH") && r.notes.iter().any(|n| n.contains("2 x 2 table only")),
            "{:?}",
            r.notes
        );
    }

    #[test]
    fn crosstab_missing_frequency_counts_zero_and_a_negative_two_by_two_has_no_fisher() {
        // Origin 2016 c16: frequencies 12, missing, 3, 9: the cell a,y is 0, N = 24; Pearson 14.4 (p 1.47802e-4),
        // likelihood ratio 18.25899, continuity correction 11.37778.
        let ab = text(&["a", "a", "b", "b"]);
        let xy = text(&["x", "y", "x", "y"]);
        let (mut p, ids) = project(vec![ab.clone(), xy.clone(), ColumnData::numeric(vec![12.0, f64::NAN, 3.0, 9.0])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert_eq!(column(&p, &r, "Total").numeric().unwrap(), [12.0, 12.0, 24.0]);
        assert!(close(value_of(&p, &r, "Pearson Chi-Square"), 14.4, 1e-9));
        assert!((value_of(&p, &r, "Pearson Prob>ChiSq") / 1.47802e-4 - 1.0).abs() < 5e-6);
        assert!(close(value_of(&p, &r, "Likelihood Ratio Chi-Square"), 18.25899, 5e-6));
        assert!(close(value_of(&p, &r, "Continuity Correction Chi-Square"), 11.37778, 5e-6));
        // A negative cell in a 2 x 2 table: no hypergeometric distribution, so no Fisher rows (not measured).
        let (mut p, ids) = project(vec![ab, xy, ColumnData::numeric(vec![12.0, -2.0, 3.0, 9.0])]);
        let r = p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert!(!has_statistic(&p, &r, "Fisher"));
        // Weights adding up to 0 in a row are refused like an empty margin.
        let (mut p, ids) = project(vec![
            text(&["a", "a", "b", "b"]),
            text(&["x", "y", "x", "y"]),
            ColumnData::numeric(vec![2.0, -2.0, 3.0, 9.0]),
        ]);
        assert!(p.analyze(&request(&ids, Tool::Crosstab(CrosstabSpec::default()))).is_err());
    }

    #[test]
    fn crosstab_leaves_out_filtered_rows_and_counts_masked_cells_as_missing() {
        let mut p = Project::new();
        let book = p.add_workbook("tab");
        let a = ["x", "x", "y", "y", "x", "y"];
        let b = ["u", "v", "u", "v", "u", "u"];
        let ca = p.add_column(book, 0, Designation::Y, text(&a)).unwrap();
        let cb = p.add_column(book, 0, Designation::Y, text(&b)).unwrap();
        let keep =
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 1.0, 1.0, 1.0, 0.0, 0.0])).unwrap();
        let n = |p: &mut Project| {
            let r = p.analyze(&request(&[ca, cb], Tool::Crosstab(CrosstabSpec::default()))).unwrap();
            let t = r.table.unwrap();
            let at = t.headers.iter().position(|h| h == "N").unwrap();
            t.rows[0].1[at]
        };
        assert_eq!(n(&mut p), 6.0);
        // Rows 4 and 5 are hidden by the filter and dropped (Origin drops hidden rows).
        let short = p.column(keep).unwrap().short_name.clone();
        assert_eq!(p.set_row_filter(book, 0, &format!("col({short}) > 0.5")).unwrap(), 4);
        assert_eq!(n(&mut p), 4.0);
        // A masked cell is counted as the level "--" (Origin does not exclude it): N stays 4.
        p.column_mut(cb).unwrap().mask.insert(0);
        let r = p.analyze(&request(&[ca, cb], Tool::Crosstab(CrosstabSpec::default()))).unwrap();
        assert_eq!(r.table.as_ref().unwrap().rows[0].1[0], 4.0);
        assert_eq!(column(&p, &r, "--").numeric().unwrap(), [1.0, 0.0, 1.0]);
    }

    #[test]
    fn crosstab_refuses_a_column_with_too_many_levels() {
        let ids: Vec<f64> = (0..(MAX_LEVELS + 1) as u32).map(f64::from).collect();
        let few: Vec<&str> = (0..=MAX_LEVELS).map(|i| if i % 2 == 0 { "a" } else { "b" }).collect();
        let (mut p, cols) = project(vec![ColumnData::numeric(ids), text(&few)]);
        let err = p.analyze(&request(&cols, Tool::Crosstab(CrosstabSpec::default()))).unwrap_err();
        assert!(err.to_string().contains("too many for a categorical variable"), "{err}");
        // Exactly the limit is accepted (Origin accepted 1001 levels against two, the most it was asked).
        let ids: Vec<f64> = (0..MAX_LEVELS as u32).map(f64::from).collect();
        let few: Vec<&str> = (0..MAX_LEVELS).map(|i| if i % 2 == 0 { "a" } else { "b" }).collect();
        let (mut p, cols) = project(vec![ColumnData::numeric(ids), text(&few)]);
        assert!(p.analyze(&request(&cols, Tool::Crosstab(CrosstabSpec::default()))).is_ok());
    }
}
