//! The report of a cross tabulation: the tables of counts, the cells, the tests and the measures of association, for the
//! whole data and, with a layer variable, for every level of it. `categorical` reads the columns and counts.

use super::categorical::MISSING_LEVEL;
use super::statistics::{label_column, num, number_column};
use super::*;
use argos_calc::{ChiSquareTest, Crosstab, Directional, Measure};

/// The measures of association a cross tabulation reports, one switch for each box of Origin's branch "Measures of
/// Association". None is on by default, as in Origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CrosstabMeasures {
    pub phi: bool,
    pub cramer_v: bool,
    pub contingency: bool,
    pub gamma: bool,
    /// Tau-b and tau-c.
    pub kendall: bool,
    pub somers_d: bool,
    pub lambda: bool,
    pub uncertainty: bool,
}

impl CrosstabMeasures {
    pub const ALL: CrosstabMeasures = CrosstabMeasures {
        phi: true,
        cramer_v: true,
        contingency: true,
        gamma: true,
        kendall: true,
        somers_d: true,
        lambda: true,
        uncertainty: true,
    };

    pub fn any(&self) -> bool {
        *self != CrosstabMeasures::default()
    }

    /// Measures that depend on the order of the levels.
    fn ordinal(&self) -> bool {
        self.gamma || self.kendall || self.somers_d
    }

    /// The chosen measures of `t` with their names, in the order of Origin's report.
    fn rows(&self, t: &Crosstab) -> Vec<(String, Measure)> {
        let a = argos_calc::association(t);
        let mut out: Vec<(String, Measure)> = Vec::new();
        let mut add = |on: bool, name: &str, m: Measure| {
            if on {
                out.push((name.to_string(), m));
            }
        };
        add(self.phi, "Phi", a.phi);
        add(self.cramer_v, "Cramer's V", a.cramer_v);
        add(self.contingency, "Contingency Coefficient", a.contingency);
        add(self.gamma, "Gamma", a.gamma);
        add(self.kendall, "Kendall's tau-b", a.tau_b);
        add(self.kendall, "Kendall's tau-c", a.tau_c);
        let mut three = |on: bool, name: &str, d: Directional| {
            add(on, &format!("{name} C|R"), d.c_given_r);
            add(on, &format!("{name} R|C"), d.r_given_c);
            add(on, &format!("{name} Symmetric"), d.symmetric);
        };
        three(self.somers_d, "Somers' D", a.somers_d);
        three(self.lambda, "Lambda", a.lambda);
        three(self.uncertainty, "Uncertainty Coefficient", a.uncertainty);
        out
    }
}

/// The names of the two variables and of their levels.
pub(super) struct Frame<'a> {
    pub name_r: &'a str,
    pub name_c: &'a str,
    /// The key of each level (text levels match ignoring case) and the spelling shown.
    pub keys_r: &'a [String],
    pub keys_c: &'a [String],
    pub shown_r: &'a [String],
    pub shown_c: &'a [String],
    /// Both variables are columns of numbers: the test of linear association applies.
    pub numeric: bool,
}

/// One table of the report: all the data, or one level of the layer variable.
pub(super) struct Part {
    /// `Sex = Female`; `Sex = Total` for all the data of a report with layers, empty without layers.
    pub title: String,
    /// Counts of every level of the whole data, 0 where this part has no such case.
    pub counts: Vec<Vec<i64>>,
    /// The levels the table is made of: in a layer only those with a case.
    rows: Vec<usize>,
    cols: Vec<usize>,
    pub table: Result<Crosstab, String>,
}

impl Part {
    /// The table of all the data: every level counts.
    pub fn whole(title: String, counts: Vec<Vec<i64>>) -> Part {
        let (rows, cols) = ((0..counts.len()).collect(), (0..counts.first().map_or(0, Vec::len)).collect());
        let table = Crosstab::weighted(counts.clone()).map_err(|e| e.to_string());
        Part { title, counts, rows, cols, table }
    }

    /// The table of one layer: a level without a case in this layer is left out of the tests, as a table of this layer
    /// alone would have it.
    pub fn layer(title: String, counts: Vec<Vec<i64>>) -> Part {
        let rows: Vec<usize> = (0..counts.len()).filter(|&i| counts[i].iter().any(|c| *c != 0)).collect();
        let cols: Vec<usize> =
            (0..counts.first().map_or(0, Vec::len)).filter(|&j| counts.iter().any(|row| row[j] != 0)).collect();
        let used = rows.iter().map(|&i| cols.iter().map(|&j| counts[i][j]).collect()).collect();
        let table = Crosstab::weighted(used).map_err(|e| e.to_string());
        Part { title, counts, rows, cols, table }
    }

    /// A number of every cell of the whole grid, NaN in a level this part has no case of.
    fn cells(&self, value: impl Fn(&Crosstab, usize, usize) -> f64) -> Vec<f64> {
        let (nr, nc) = (self.counts.len(), self.counts.first().map_or(0, Vec::len));
        let mut out = vec![f64::NAN; nr * nc];
        if let Ok(t) = &self.table {
            for (a, &i) in self.rows.iter().enumerate() {
                for (b, &j) in self.cols.iter().enumerate() {
                    out[i * nc + j] = value(t, a, b);
                }
            }
        }
        out
    }

    /// The statistic rows of this part, in Origin's order and with its names.
    fn tests(&self, frame: &Frame<'_>, alpha: f64) -> Vec<(String, f64)> {
        let Ok(t) = &self.table else { return Vec::new() };
        let mut out: Vec<(String, f64)> = Vec::new();
        push_chi(&mut out, "Pearson", &t.pearson());
        push_chi(&mut out, "Likelihood Ratio", &t.likelihood_ratio());
        let (keys_r, keys_c) = (pick(frame.keys_r, &self.rows), pick(frame.keys_c, &self.cols));
        // Linear association needs numbers as levels (Origin: numeric data without a `--` level).
        if frame.numeric
            && let (Some(x), Some(y)) = (scores(&keys_r), scores(&keys_c))
            && let Some(l) = t.linear_association(&x, &y)
        {
            push_chi(&mut out, "Linear Association", &l);
        }
        if let Some(y) = t.yates() {
            push_chi(&mut out, "Continuity Correction", &y);
        }
        if let Some(f) = t.fisher() {
            out.push(("Fisher Left-sided Prob".into(), f.p_less));
            out.push(("Fisher Right-sided Prob".into(), f.p_greater));
            out.push(("Fisher Two-sided Prob".into(), f.p_two_sided));
        }
        if let (Some(o), Some(rr)) = (t.odds_ratio(alpha), t.relative_risks(alpha)) {
            let shown = pick(frame.shown_r, &self.rows);
            let mut ratio = |label: String, r: argos_calc::crosstab::RatioCi| {
                out.push((label.clone(), r.value));
                out.push((format!("{label} LCL"), r.lcl));
                out.push((format!("{label} UCL"), r.ucl));
            };
            ratio(format!("Odds Ratio {}|{}", shown[0], shown[1]), o);
            let labels = ["P(c1|r1)/P(c1|r2)", "P(c1|r2)/P(c1|r1)", "P(c2|r1)/P(c2|r2)", "P(c2|r2)/P(c2|r1)"];
            for (label, r) in labels.iter().zip(rr) {
                ratio(format!("Relative Risk {label}"), r);
            }
        }
        // Kappa and Bowker's test exist when the row and column levels are the same set.
        if let Some(square) = same_levels(t, &keys_r, &keys_c) {
            if let Some(k) = square.kappa(alpha) {
                let names =
                    ["Kappa", "Kappa SE", "Kappa LCL", "Kappa UCL", "Kappa Z", "Kappa Prob>z", "Kappa Prob>|z|"];
                let values = [k.value, k.se, k.lcl, k.ucl, k.z, k.p_one_sided, k.p_two_sided];
                out.extend(names.iter().map(|n| n.to_string()).zip(values));
            }
            if let Some(b) = square.bowker() {
                out.push(("Bowker ChiSquare".into(), b.statistic));
                out.push(("Bowker DF".into(), b.df));
                out.push(("Bowker Prob>ChiSq".into(), b.p));
            }
        }
        out
    }
}

fn pick<'a>(all: &'a [String], which: &[usize]) -> Vec<&'a str> {
    which.iter().map(|&i| all[i].as_str()).collect()
}

/// The numeric value of every level, when there is no `--` level and every level is a number.
fn scores(keys: &[&str]) -> Option<Vec<f64>> {
    keys.iter().map(|k| k.parse::<f64>().ok().filter(|x| *k != MISSING_LEVEL && x.is_finite())).collect()
}

/// The table with its columns in the order of the rows, when both variables have the same levels. (The columns of the
/// contingency table layout keep the order of the worksheet.)
fn same_levels(t: &Crosstab, keys_r: &[&str], keys_c: &[&str]) -> Option<Crosstab> {
    if keys_r.len() != keys_c.len() {
        return None;
    }
    let order: Vec<usize> = keys_r.iter().map(|k| keys_c.iter().position(|c| c == k)).collect::<Option<_>>()?;
    Crosstab::weighted(t.counts.iter().map(|row| order.iter().map(|&j| row[j]).collect()).collect()).ok()
}

/// The three rows of a chi-square test: statistic, DF and Prob>ChiSq.
pub(super) fn push_chi(out: &mut Vec<(String, f64)>, label: &str, c: &ChiSquareTest) {
    out.push((format!("{label} Chi-Square"), c.statistic));
    out.push((format!("{label} DF"), c.df));
    out.push((format!("{label} Prob>ChiSq"), c.p));
}

/// The result sheet. `extra` are further statistic rows under their own title (the analysis over all layers). With
/// layers every block starts with a column that names the layer; Origin's order, the layers first and the total last.
pub(super) fn sheet(
    spec: &CrosstabSpec,
    frame: &Frame<'_>,
    parts: &[Part],
    extra: (&str, Vec<(String, f64)>),
) -> Vec<SheetColumn> {
    let (nr, nc) = (frame.keys_r.len(), frame.keys_c.len());
    let layered = parts.len() > 1;
    let mut out: Vec<SheetColumn> = Vec::new();
    // The layer of every row of a block with `count` rows for each part.
    let layer = |count: &dyn Fn(usize) -> usize| -> Vec<String> {
        parts.iter().enumerate().flat_map(|(k, p)| std::iter::repeat_n(p.title.clone(), count(k))).collect()
    };
    let total = |v: &mut dyn Iterator<Item = i64>| v.fold(0i64, i64::saturating_add) as f64;

    // Block 1: the tables of counts with their totals.
    if layered {
        out.push(label_column("Layer", layer(&|_| nr + 1)));
    }
    let rows: Vec<String> = frame.shown_r.iter().cloned().chain(std::iter::once("Total".to_string())).collect();
    out.push(label_column(&format!("{} \\ {}", frame.name_r, frame.name_c), vec![rows; parts.len()].concat()));
    for (j, level) in frame.shown_c.iter().enumerate() {
        let mut v: Vec<f64> = Vec::with_capacity(parts.len() * (nr + 1));
        for p in parts {
            v.extend(p.counts.iter().map(|row| row[j] as f64));
            v.push(total(&mut p.counts.iter().map(|row| row[j])));
        }
        let mut col = number_column(level, "", v);
        col.comments = frame.name_c.to_string();
        out.push(col);
    }
    let mut totals: Vec<f64> = Vec::with_capacity(parts.len() * (nr + 1));
    for p in parts {
        let rows: Vec<i64> = p.counts.iter().map(|row| row.iter().copied().fold(0, i64::saturating_add)).collect();
        totals.extend(rows.iter().map(|&x| x as f64));
        totals.push(total(&mut rows.iter().copied()));
    }
    out.push(number_column("Total", "", totals));

    // Block 2: one row per cell.
    if layered {
        out.push(label_column("Layer", layer(&|_| nr * nc)));
    }
    let level = |of: &dyn Fn(usize, usize) -> String| -> Vec<String> {
        let one: Vec<String> = (0..nr).flat_map(|i| (0..nc).map(move |j| (i, j))).map(|(i, j)| of(i, j)).collect();
        vec![one; parts.len()].concat()
    };
    out.push(label_column("Row level", level(&|i, _| frame.shown_r[i].clone())));
    out.push(label_column("Column level", level(&|_, j| frame.shown_c[j].clone())));
    let counts = parts.iter().flat_map(|p| p.counts.iter().flatten().map(|&c| c as f64)).collect();
    out.push(number_column("Count", "", counts));
    let mut cells = |on: bool, name: &str, units: &str, value: fn(&Crosstab, usize, usize) -> f64| {
        if on {
            out.push(number_column(name, units, parts.iter().flat_map(|p| p.cells(value)).collect()));
        }
    };
    cells(spec.expected, "Expected", "", |t, i, j| t.expected[i][j]);
    cells(spec.row_percent, "Row %", "%", Crosstab::row_percent);
    cells(spec.column_percent, "Column %", "%", Crosstab::col_percent);
    cells(spec.total_percent, "Total %", "%", Crosstab::total_percent);
    // The residuals are always written, as in Origin (undefined values are NaN: Origin shows `--`).
    cells(true, "Residual", "", Crosstab::residual);
    cells(true, "Std. Residual", "", Crosstab::std_residual);
    cells(true, "Adj. Residual", "", Crosstab::adj_residual);
    cells(spec.contribution, "Contribution to Chi-Square", "", Crosstab::contribution);

    // Block 3: the tests.
    let mut tests: Vec<Vec<(String, f64)>> = parts.iter().map(|p| p.tests(frame, spec.alpha)).collect();
    let (extra_title, extra_rows) = extra;
    if layered {
        let mut titles = layer(&|k| tests[k].len());
        titles.extend(std::iter::repeat_n(extra_title.to_string(), extra_rows.len()));
        out.push(label_column("Layer", titles));
    }
    tests.push(extra_rows);
    let (names, values): (Vec<String>, Vec<f64>) = tests.into_iter().flatten().unzip();
    out.push(label_column("Statistic", names));
    out.push(number_column("Value", "", values));

    // Block 4: the measures of association.
    if spec.measures.any() {
        let rows: Vec<Vec<(String, Measure)>> =
            parts.iter().map(|p| p.table.as_ref().map_or(Vec::new(), |t| spec.measures.rows(t))).collect();
        if layered {
            out.push(label_column("Layer", layer(&|k| rows[k].len())));
        }
        let (names, m): (Vec<String>, Vec<Measure>) = rows.into_iter().flatten().unzip();
        out.push(label_column("Measure of Association", names));
        out.push(number_column("Estimate", "", m.iter().map(|m| m.value).collect()));
        // Phi, V and the contingency coefficient have no standard error.
        let chi_only = CrosstabMeasures { phi: false, cramer_v: false, contingency: false, ..spec.measures };
        if chi_only.any() {
            out.push(number_column("SE", "", m.iter().map(|m| m.se).collect()));
            out.push(number_column("Asymptotic SE", "", m.iter().map(|m| m.ase).collect()));
        }
    }
    out
}

/// The most layers whose tests get a sentence and a row of the summary of their own; the sheet has them all.
pub(super) const MAX_LAYER_NOTES: usize = 20;

/// One sentence for each layer.
pub(super) fn layer_notes(layers: &[Part], alpha: f64) -> Vec<String> {
    let mut out: Vec<String> = layers
        .iter()
        .take(MAX_LAYER_NOTES)
        .map(|p| match &p.table {
            Ok(t) => {
                let x = t.pearson();
                let small = t.cells_expected_below_5();
                format!(
                    "{}: {} rows, {} x {} table, Pearson chi-square({}) = {}, p = {}; the variables are {}{}.",
                    p.title,
                    t.total,
                    t.rows(),
                    t.cols(),
                    num(x.df),
                    num(x.statistic),
                    num(x.p),
                    verdict(x.p, alpha),
                    if small > 0 { format!(" ({small} expected counts below 5)") } else { String::new() }
                )
            }
            Err(e) => format!("{}: no tests, {e}.", p.title),
        })
        .collect();
    if layers.len() > MAX_LAYER_NOTES {
        out.push(format!("The other {} layers are in the result sheet.", layers.len() - MAX_LAYER_NOTES));
    }
    if layers.iter().any(|p| {
        p.table.is_ok() && (p.rows.len() < p.counts.len() || p.cols.len() < p.counts.first().map_or(0, Vec::len))
    }) {
        out.push(
            "A level without a case in a layer is left out of that layer's tests (its cells show no percentages)."
                .to_string(),
        );
    }
    out
}

pub(super) fn verdict(p: f64, alpha: f64) -> &'static str {
    if p < alpha { "associated" } else { "not shown to be associated" }
}

/// What the measures mean, for the ones that were chosen, and their values for `whole`.
pub(super) fn association_notes(m: &CrosstabMeasures, frame: &Frame<'_>, whole: &Crosstab) -> Vec<String> {
    if !m.any() {
        return Vec::new();
    }
    let list: Vec<String> = m.rows(whole).iter().map(|(name, m)| format!("{name} = {}", num(m.value))).collect();
    let mut out = vec![format!("Measures of association: {}.", list.join(", "))];
    if m.cramer_v || m.contingency {
        out.push(
            "Cramer's V and the contingency coefficient lie between 0 and 1; the larger, the stronger the association."
                .to_string(),
        );
    }
    if m.ordinal() {
        let mut text = "Gamma, Kendall's tau and Somers' D lie between -1 and 1; a positive value means that the two \
                        variables rise together. They take the levels in the order of the table"
            .to_string();
        // Numbers go by size, which needs no word.
        let named = |name: &str, keys: &[String], shown: &[String]| {
            let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
            scores(&keys).is_none().then(|| format!("{name}: {}", short_list(shown)))
        };
        let orders: Vec<String> =
            [named(frame.name_r, frame.keys_r, frame.shown_r), named(frame.name_c, frame.keys_c, frame.shown_c)]
                .into_iter()
                .flatten()
                .collect();
        if !orders.is_empty() {
            text.push_str(&format!(" ({})", orders.join("; ")));
        }
        out.push(text + ".");
    }
    if m.lambda || m.uncertainty {
        out.push(
            "Lambda and the uncertainty coefficient lie between 0 and 1; the larger, the better one variable predicts \
             the other (C|R: the column variable from the row variable)."
                .to_string(),
        );
    }
    if m.ordinal() || m.uncertainty {
        out.push(
            "SE follows Origin's published formulas, which hold for variables that are not associated (estimate / SE \
             tests against 0); Asymptotic SE holds for this table and is the one for confidence limits."
                .to_string(),
        );
    }
    out
}

fn short_list(levels: &[String]) -> String {
    let mut text = levels.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
    if levels.len() > 6 {
        text.push_str(", ...");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(v: &[&str]) -> ColumnData {
        ColumnData::text(v.iter().map(|s| s.to_string()).collect())
    }

    fn run(columns: Vec<ColumnData>, spec: CrosstabSpec) -> Result<(Project, Report), AnalysisError> {
        let mut p = Project::new();
        let book = p.add_workbook("tab");
        let columns: Vec<ColumnId> =
            columns.into_iter().map(|d| p.add_column(book, 0, Designation::Y, d).unwrap()).collect();
        let r = p.analyze(&Request { columns, rows: RowRange::All, tool: Tool::Crosstab(spec) })?;
        Ok((p, r))
    }

    /// The columns of the result sheet with this name, in order.
    fn named<'a>(p: &'a Project, r: &Report, name: &str) -> Vec<&'a Column> {
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        ws.columns.iter().filter(|c| c.long_name == name).collect()
    }

    fn numbers<'a>(p: &'a Project, r: &Report, name: &str) -> &'a [f64] {
        named(p, r, name)[0].numeric().unwrap()
    }

    /// The number beside `row` (and, with layers, `layer`) in the block whose names are in column `names`.
    fn at(p: &Project, r: &Report, layer: &str, names: &str, row: &str, value: &str) -> f64 {
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let c = ws.columns.iter().position(|c| c.long_name == names).unwrap();
        let labels = ws.columns[c].text().unwrap();
        let i = (0..labels.len())
            .find(|&i| labels[i] == row && (layer.is_empty() || ws.columns[c - 1].text().unwrap()[i] == layer))
            .unwrap_or_else(|| panic!("no {layer} {row}"));
        ws.columns[c + 1..].iter().find(|c| c.long_name == value).unwrap().numeric().unwrap()[i]
    }

    /// Weighted rows of one table per layer: row level, column level, count, layer.
    fn layered(tables: &[(&str, &[&[f64]])], rows: &[&str], cols: &[&str]) -> Vec<ColumnData> {
        let (mut a, mut b, mut w, mut l) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (layer, t) in tables {
            for (i, row) in t.iter().enumerate() {
                for (j, x) in row.iter().enumerate() {
                    a.push(rows[i]);
                    b.push(cols[j]);
                    w.push(*x);
                    l.push(*layer);
                }
            }
        }
        vec![text(&a), text(&b), ColumnData::numeric(w), text(&l)]
    }

    /// The tables of counts, tests and measures printed in OriginLab's tutorial "Cross Tabulation and Chi-square"
    /// (docs.originlab.com/tutorials/crosstab): two layers and their total, to the printed digits.
    #[test]
    fn a_table_for_each_layer_and_the_total_as_in_the_tutorial() {
        let female: [&[f64]; 3] = [&[25.0, 5.0, 12.0], &[10.0, 7.0, 6.0], &[4.0, 21.0, 11.0]];
        let male: [&[f64]; 3] = [&[9.0, 11.0, 9.0], &[16.0, 16.0, 11.0], &[7.0, 16.0, 11.0]];
        let data = layered(&[("f", &female), ("m", &male)], &["1", "2", "3"], &["x", "y", "z"]);
        let measures = CrosstabMeasures { phi: true, cramer_v: true, contingency: true, ..Default::default() };
        let spec = CrosstabSpec { layer: true, measures, contribution: true, ..Default::default() };
        let (p, r) = run(data, spec).unwrap();
        let printed = [
            ("D = f", [24.88134, 27.39901, 0.49634, 0.35096, 0.44459]),
            ("D = m", [2.61078, 2.68512, 0.15694, 0.11097, 0.15504]),
            ("D = Total", [20.67931, 22.06371, 0.31607, 0.2235, 0.30137]),
        ];
        for (layer, want) in printed {
            let test = |name: &str| at(&p, &r, layer, "Statistic", name, "Value");
            let measure = |name: &str| at(&p, &r, layer, "Measure of Association", name, "Estimate");
            let got = [
                test("Pearson Chi-Square"),
                test("Likelihood Ratio Chi-Square"),
                measure("Phi"),
                measure("Cramer's V"),
                measure("Contingency Coefficient"),
            ];
            for (g, w) in got.iter().zip(want) {
                assert!((g - w).abs() < 0.500001e-5, "{layer}: {g} against {w}");
            }
        }
        // The blocks: three tables of three rows and a total, then nine cells of each table.
        assert_eq!(numbers(&p, &r, "x"), [25.0, 10.0, 4.0, 39.0, 9.0, 16.0, 7.0, 32.0, 34.0, 26.0, 11.0, 71.0]);
        let layers = named(&p, &r, "Layer");
        assert_eq!(layers.len(), 4);
        assert_eq!(layers[0].text().unwrap()[3..5], ["D = f", "D = m"]);
        assert_eq!(layers[1].text().unwrap().len(), 27);
        // Printed row, column and total percentages of the first cell of each table.
        for (name, want) in [
            ("Row %", [59.52381, 31.03448, 47.88732]),
            ("Column %", [64.10256, 28.125, 47.88732]),
            ("Total %", [24.75248, 8.49057, 16.42512]),
        ] {
            for (k, w) in want.iter().enumerate() {
                assert!((numbers(&p, &r, name)[9 * k] - w).abs() < 0.500001e-5, "{name} {k}");
            }
        }
        // The contributions of a table add up to its Pearson chi-square.
        let sum: f64 = numbers(&p, &r, "Contribution to Chi-Square")[..9].iter().sum();
        assert!((sum - 24.88134).abs() < 1e-5);
        // Chi-square measures have no standard error, so the sheet has no column for one.
        assert!(named(&p, &r, "SE").is_empty() && named(&p, &r, "Asymptotic SE").is_empty());
        assert!(r.notes.iter().any(|n| n.starts_with("D = m: 106 rows, 3 x 3 table")), "{:?}", r.notes);
    }

    #[test]
    fn the_measures_are_off_by_default_and_come_with_two_standard_errors() {
        let data = || layered(&[("k", &[&[12.0, 5.0, 2.0], &[3.0, 9.0, 8.0]])], &["low", "high"], &["1", "2", "3"]);
        let weighted = |spec| run(data().into_iter().take(3).collect(), spec).unwrap();
        let (p, r) = weighted(CrosstabSpec::default());
        assert!(named(&p, &r, "Measure of Association").is_empty() && named(&p, &r, "Layer").is_empty());
        assert!(named(&p, &r, "Contribution to Chi-Square").is_empty());
        let (p, r) = weighted(CrosstabSpec { measures: CrosstabMeasures::ALL, ..Default::default() });
        let names = named(&p, &r, "Measure of Association")[0].text().unwrap().to_vec();
        assert_eq!(names.len(), 15);
        assert_eq!(names[5..9], ["Kendall's tau-c", "Somers' D C|R", "Somers' D R|C", "Somers' D Symmetric"]);
        // The levels are sorted: "high" before "low", so the ordinal measures are negative. Numbers of mpmath
        // (tools/crosstab-assoc-ref.py, table "2 x 3").
        let get = |row: &str, value: &str| at(&p, &r, "", "Measure of Association", row, value);
        for (got, want) in [
            (get("Gamma", "Estimate"), -0.7243816254416961),
            (get("Gamma", "SE"), 0.19126185819400863),
            (get("Gamma", "Asymptotic SE"), 0.14894654495661904),
            (get("Lambda R|C", "Estimate"), 0.47368421052631579),
            (get("Uncertainty Coefficient C|R", "SE"), 0.0708564007163841),
        ] {
            assert!((got - want).abs() < 1e-13, "{got} against {want}");
        }
        assert!(get("Phi", "SE").is_nan());
        assert!(r.notes.iter().any(|n| n.contains("order of the table (A: high, low).")), "{:?}", r.notes);
    }

    #[test]
    fn a_level_missing_in_a_layer_is_left_out_of_its_tests() {
        // Layer p has no case of row c: its table is 2 x 2 and has Fisher's test; q has a row of weights that cancel.
        let t: [&[f64]; 3] = [&[4.0, 3.0], &[2.0, 6.0], &[0.0, 0.0]];
        let q: [&[f64]; 3] = [&[5.0, 1.0], &[2.0, -2.0], &[3.0, 9.0]];
        let data = layered(&[("p", &t), ("q", &q)], &["a", "b", "c"], &["x", "y"]);
        let (p, r) = run(data, CrosstabSpec { layer: true, ..Default::default() }).unwrap();
        let get = |layer: &str, row: &str| at(&p, &r, layer, "Statistic", row, "Value");
        assert_eq!(get("D = p", "Pearson DF"), 1.0);
        assert!((get("D = p", "Odds Ratio a|b") - 4.0).abs() < 1e-14);
        assert!(get("D = p", "Fisher Two-sided Prob") > 0.0);
        assert_eq!(get("D = Total", "Pearson DF"), 2.0);
        // The empty row shows its counts and no percentages; the layer without a table shows no numbers.
        assert_eq!(numbers(&p, &r, "Count")[4..6], [0.0, 0.0]);
        assert!(numbers(&p, &r, "Row %")[4..12].iter().all(|v| v.is_nan()));
        assert!(named(&p, &r, "Statistic")[0].text().unwrap().len() > 10);
        assert!(r.notes.iter().any(|n| n.starts_with("D = q: no tests")), "{:?}", r.notes);
        assert!(r.notes.iter().any(|n| n.contains("left out of that layer's tests")), "{:?}", r.notes);
    }

    #[test]
    fn the_contingency_table_layout_reads_one_column_for_each_level() {
        let rows = || text(&["low", "high", "low"]);
        let count = |v: &[f64]| ColumnData::numeric(v.to_vec());
        let spec = CrosstabSpec { contingency: true, ..Default::default() };
        // Rows with one level add up; 2.6 counts 3 and a missing number 0.
        let data = vec![rows(), count(&[4.0, 1.0, 2.6]), count(&[5.0, 9.0, f64::NAN])];
        let (p, r) = run(data, spec).unwrap();
        // The count columns keep their order and names; the row levels are sorted.
        assert_eq!(numbers(&p, &r, "B"), [1.0, 7.0, 8.0]);
        assert_eq!(numbers(&p, &r, "C"), [9.0, 5.0, 14.0]);
        assert_eq!(numbers(&p, &r, "Total"), [10.0, 12.0, 22.0]);
        assert!(
            r.notes[0].contains("Cross tabulation of A (2 levels) by Counts (2 levels), 22 rows"),
            "{}",
            r.notes[0]
        );
        // With a layer, the last column.
        let data = vec![rows(), count(&[4.0, 1.0, 2.0]), count(&[5.0, 9.0, 3.0]), text(&["u", "u", "v"])];
        let (p, r) = run(data, CrosstabSpec { layer: true, ..spec }).unwrap();
        assert_eq!(numbers(&p, &r, "B"), [1.0, 4.0, 5.0, 0.0, 2.0, 2.0, 1.0, 6.0, 7.0]);
        // One column of counts is no table, and text no counts.
        let e = run(vec![rows(), count(&[1.0, 2.0, 3.0])], spec).err().unwrap().to_string();
        assert!(e.contains("at least two columns of counts"), "{e}");
        assert!(run(vec![rows(), count(&[1.0, 2.0, 3.0]), rows()], spec).is_err());
    }

    #[test]
    fn the_contingency_layout_finds_the_same_levels_in_another_order() {
        // Columns named b, a against rows a, b: kappa needs the diagonal of equal levels.
        let mut p = Project::new();
        let book = p.add_workbook("tab");
        let mut ids = vec![p.add_column(book, 0, Designation::X, text(&["a", "b"])).unwrap()];
        for (name, v) in [("b", [5.0, 15.0]), ("a", [20.0, 10.0])] {
            let id = p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
            p.column_mut(id).unwrap().long_name = name.to_string();
            ids.push(id);
        }
        let spec = CrosstabSpec { contingency: true, ..Default::default() };
        let r = p.analyze(&Request { columns: ids, rows: RowRange::All, tool: Tool::Crosstab(spec) }).unwrap();
        // Counts 20 5 / 10 15 on a, b: observed agreement 0.7, by chance 0.5 (Origin 2016's case kappa_2x2_ab: 0.4).
        assert!((at(&p, &r, "", "Statistic", "Kappa", "Value") - 0.4).abs() < 1e-14);
    }

    #[test]
    fn layers_with_equal_odds_ratios_get_tarones_test() {
        // Three layers; statsmodels' StratifiedTable (tools/crosstab-assoc-ref.py): 10.0267, ln(odds ratio) 0.19690.
        let t: [[&[f64]; 2]; 3] =
            [[&[12.0, 5.0], &[3.0, 9.0]], [&[7.0, 8.0], &[6.0, 10.0]], [&[4.0, 11.0], &[9.0, 5.0]]];
        let data = layered(&[("1", &t[0]), ("2", &t[1]), ("3", &t[2])], &["a", "b"], &["x", "y"]);
        let (p, r) = run(data, CrosstabSpec { layer: true, ..Default::default() }).unwrap();
        let get = |row: &str| at(&p, &r, "All levels of D", "Statistic", row, "Value");
        for (row, want) in [
            ("Breslow-Day Chi-Square", 10.029470873500468),
            ("Tarone Chi-Square", 10.026661521574997),
            ("Tarone Prob>ChiSq", 0.006648721085448672),
            ("MH ln(Common Odds Ratio)", 0.19689878062847113),
            ("MH ln(Common Odds Ratio) SE", 0.40689478450779193),
        ] {
            assert!((get(row) - want).abs() < 1e-9, "{row}: {}", get(row));
        }
        assert_eq!(get("Tarone DF"), 2.0);
        assert!((get("MH ln(Common Odds Ratio) LCL").exp() - get("MH Common Odds Ratio LCL")).abs() < 1e-12);
    }

    #[test]
    fn counts_of_billions_have_no_exact_test() {
        let count = |a: f64, b: f64| ColumnData::numeric(vec![a, b]);
        let data = vec![text(&["a", "b"]), count(3e12, 1e12), count(1e12, 2e12)];
        let spec = CrosstabSpec { contingency: true, measures: CrosstabMeasures::ALL, ..Default::default() };
        let (p, r) = run(data, spec).unwrap();
        assert!(!named(&p, &r, "Statistic")[0].text().unwrap().iter().any(|n| n.starts_with("Fisher")));
        assert!(r.notes.iter().any(|n| n.contains("not made for counts this large")), "{:?}", r.notes);
        assert!((at(&p, &r, "", "Measure of Association", "Phi", "Estimate") - 5.0 / 12.0).abs() < 1e-14);
    }

    #[test]
    fn too_many_cells_over_the_layers_are_refused() {
        let v = |n: usize| ColumnData::numeric((0..600).map(|i| (i % n) as f64).collect());
        let spec = CrosstabSpec { layer: true, ..Default::default() };
        let e = run(vec![v(100), v(100), v(50)], spec).err().unwrap().to_string();
        assert!(e.contains("in each of 50 layers"), "{e}");
    }
}
