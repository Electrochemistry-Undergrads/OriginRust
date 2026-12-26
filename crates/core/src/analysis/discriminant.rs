//! Statistics > Multivariate Analysis > Discriminant Analysis as a tool of `Project::analyze` (T778; Origin's
//! `discrim`). The numerics are in `argos_calc::discriminant`; `docs/spec/statistics.md` section 56 says what is
//! computed and written.
//!
//! The chosen columns are the training variables, then the group column. The report sheet "Discrim" holds the tables
//! of Origin's report (the title of each in the comment row of its columns); the classification of every row goes to
//! "Training Result" and "Test Result" and the canonical scores to "Canonical Scores".

use super::dist::{GraphPlot, Look, XyGraph};
use super::statistics::num;
use super::survival::group_cell;
use super::*;
use crate::color::Color;
use crate::graph::{PlotKind, ScaleKind, SymbolShape};
use calc::discriminant as dis;
pub use calc::discriminant::{Discriminant as DiscrimFunction, Priors as DiscrimPriors};

/// What [`Tool::Discriminant`] does. The defaults are those of Origin's `discrim`.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscriminantSpec {
    pub priors: DiscrimPriors,
    pub function: DiscrimFunction,
    pub canonical: bool,
    pub cross_validation: bool,
    /// Columns of further rows to classify, one per training variable in the same order (empty: no test data).
    pub test: Vec<ColumnId>,
    /// The worksheet rows of the test data, counted from 1 (`None`: all rows).
    pub test_rows: Option<(usize, usize)>,
    /// Descriptive Statistics.
    pub statistics: bool,
    /// Total covariance and correlation and the group distance matrix.
    pub matrices: bool,
    pub anova: bool,
    pub equality: bool,
    /// Pooled within-group covariance and correlation matrices.
    pub pooled: bool,
    /// Within-group covariance matrices.
    pub within: bool,
    /// Coefficients of the linear discriminant functions.
    pub functions: bool,
    pub structure: bool,
    pub coefficients: bool,
    /// Canonical scores and group means.
    pub scores: bool,
    pub posterior: bool,
    pub distance: bool,
    pub atypicality: bool,
    /// Classification count and error rate.
    pub summary: bool,
    pub summary_plot: bool,
    pub score_plot: bool,
}

impl Default for DiscriminantSpec {
    fn default() -> Self {
        DiscriminantSpec {
            priors: DiscrimPriors::Equal,
            function: DiscrimFunction::Linear,
            canonical: true,
            cross_validation: false,
            test: Vec::new(),
            test_rows: None,
            statistics: true,
            matrices: false,
            anova: false,
            equality: false,
            pooled: false,
            within: false,
            functions: false,
            structure: false,
            coefficients: false,
            scores: true,
            posterior: true,
            distance: false,
            atypicality: false,
            summary: true,
            summary_plot: false,
            score_plot: true,
        }
    }
}

pub(super) struct Out {
    pub table: ResultTable,
    pub on_sheet: Vec<SheetColumn>,
    pub more_sheets: Vec<(&'static str, Vec<SheetColumn>)>,
    pub notes: Vec<String>,
    pub graph: Option<XyGraph>,
    pub more_graphs: Vec<XyGraph>,
}

fn column(name: &str, table: &str, designation: Designation, data: ColumnData) -> SheetColumn {
    SheetColumn { designation, long_name: name.to_string(), units: String::new(), comments: table.to_string(), data }
}

fn labels(name: &str, table: &str, values: Vec<String>) -> SheetColumn {
    column(name, table, Designation::Label, ColumnData::text(values))
}

fn numbers(name: &str, table: &str, values: Vec<f64>) -> SheetColumn {
    column(name, table, Designation::Y, ColumnData::numeric(values))
}

/// A square matrix of the variables (or groups) with its row names.
fn matrix(sheet: &mut Vec<SheetColumn>, table: &str, names: &[String], m: &[Vec<f64>]) {
    sheet.push(labels("Row", table, names.to_vec()));
    for (j, name) in names.iter().enumerate() {
        sheet.push(numbers(name, table, m.iter().map(|row| row[j]).collect()));
    }
}

/// The percentage, written as Origin's report writes it.
fn percent(part: f64, whole: f64) -> f64 {
    if whole > 0.0 { 100.0 * part / whole } else { f64::NAN }
}

/// The classification count and error rate of a classification; returns the weighted error rate and the number of
/// wrong rows.
fn summary(
    sheet: &mut Vec<SheetColumn>,
    title: &str,
    groups: &[String],
    priors: &[f64],
    actual: &[usize],
    allocated: &[usize],
) -> (f64, usize) {
    let ng = groups.len();
    let mut count = vec![vec![0usize; ng]; ng];
    for (&a, &b) in actual.iter().zip(allocated) {
        count[a][b] += 1;
    }
    let count_title = format!("{title}: Classification Count");
    let mut rows: Vec<String> = groups.to_vec();
    rows.push("Total".into());
    let col_total = |k: usize| count.iter().map(|r| r[k]).sum::<usize>();
    let all = actual.len();
    sheet.push(labels("From Group", &count_title, rows));
    for (k, name) in groups.iter().enumerate() {
        let mut v: Vec<f64> = count.iter().map(|r| r[k] as f64).collect();
        v.push(col_total(k) as f64);
        sheet.push(numbers(name, &count_title, v));
    }
    let mut v: Vec<f64> = count.iter().map(|r| r.iter().sum::<usize>() as f64).collect();
    v.push(all as f64);
    sheet.push(numbers("Total", &count_title, v));
    for (k, name) in groups.iter().enumerate() {
        let mut v: Vec<f64> = count.iter().map(|r| percent(r[k] as f64, r.iter().sum::<usize>() as f64)).collect();
        v.push(percent(col_total(k) as f64, all as f64));
        sheet.push(numbers(&format!("Percent {name}"), &count_title, v));
    }
    let rate: Vec<f64> = (0..ng)
        .map(|g| {
            let n: usize = count[g].iter().sum();
            percent((n - count[g][g]) as f64, n as f64)
        })
        .collect();
    let total: f64 = rate.iter().zip(priors).map(|(e, p)| e * p).sum();
    let error_title = format!("{title}: Error Rate");
    sheet.push(labels("Quantity", &error_title, vec!["Prior".into(), "Rate (%)".into()]));
    for (g, name) in groups.iter().enumerate() {
        sheet.push(numbers(name, &error_title, vec![priors[g], rate[g]]));
    }
    sheet.push(numbers("Total", &error_title, vec![f64::NAN, total]));
    let wrong = actual.iter().zip(allocated).filter(|(a, b)| a != b).count();
    (total, wrong)
}

/// The columns of a classification result, aligned with the rows: `rows[i]` is empty for a row that was not used.
fn result_columns(
    spec: &DiscriminantSpec,
    prefix: &str,
    groups: &[String],
    rows: &[Option<&dis::Classified>],
    actual: Option<&[Option<usize>]>,
) -> Vec<SheetColumn> {
    let allocated: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(i, c)| match c {
            // Origin marks a misclassified training row with a star.
            Some(c) => {
                let wrong = actual.is_some_and(|a| a[i].is_some_and(|g| g != c.allocated));
                format!("{}{}", groups[c.allocated], if wrong { "*" } else { "" })
            }
            None => String::new(),
        })
        .collect();
    let mut out = vec![labels("Allocated to Group", &format!("{prefix}Classification"), allocated)];
    let mut block = |wanted: bool, title: &str, value: &dyn Fn(&dis::Classified, usize) -> f64| {
        if wanted {
            for (g, name) in groups.iter().enumerate() {
                let v = rows.iter().map(|c| c.map_or(f64::NAN, |c| value(c, g))).collect();
                out.push(numbers(name, &format!("{prefix}{title}"), v));
            }
        }
    };
    block(spec.posterior, "Post Probabilities", &|c, g| c.posterior[g]);
    block(spec.distance, "Squared Mahalanobis Distance", &|c, g| c.distance[g]);
    block(spec.atypicality, "Atypicality Index", &|c, g| c.atypicality[g]);
    out
}

pub(super) fn run(
    spec: &DiscriminantSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Out, AnalysisError> {
    let bad = |m: String| AnalysisError::BadOption(m);
    let [variables @ .., group_id] = columns else {
        return Err(bad("discriminant analysis takes the training variables and then the group column".into()));
    };
    if variables.is_empty() {
        return Err(bad("discriminant analysis takes the training variables and then the group column".into()));
    }
    let find = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::DifferentSheets);
    let read = |c: &Column| -> Result<Vec<f64>, AnalysisError> {
        sheet.values_of(c).map(|v| v.into_owned()).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))
    };
    let name_of = |c: &Column| if c.long_name.is_empty() { c.short_name.clone() } else { c.long_name.clone() };
    let group_column = find(*group_id)?;
    let mut names = Vec::new();
    let mut values = Vec::new();
    for &id in variables {
        let c = find(id)?;
        names.push(name_of(c));
        values.push(read(c).map_err(|e| match e {
            // Most likely the group column, chosen too early.
            AnalysisError::NotNumeric(column) => bad(format!(
                "column {column} holds text, so it cannot be a training variable; the group column has to be the last \
                 one chosen (in the window, Group for Training Data)"
            )),
            e => e,
        })?);
    }
    let p = names.len();
    let longest = values.iter().map(Vec::len).chain([group_column.data.len()]).max().unwrap_or(0);
    if longest == 0 {
        return Err(AnalysisError::Empty(group_column.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &group_column.short_name, &[], longest)?;

    // Listwise: a row with a missing group or value is left out. Groups in the order they appear, as Origin.
    let at = |v: &[f64], r: usize| v.get(r).copied().unwrap_or(f64::NAN);
    let mut groups: Vec<String> = Vec::new();
    let mut used: Vec<usize> = Vec::new();
    let mut data: Vec<Vec<f64>> = Vec::new();
    let mut group: Vec<usize> = Vec::new();
    let mut missing = 0usize;
    for row in first..=last {
        let label = group_cell(group_column, row);
        let x: Vec<f64> = values.iter().map(|v| at(v, row)).collect();
        match label {
            Some(label) if x.iter().all(|v| v.is_finite()) => {
                let g = groups.iter().position(|g| *g == label).unwrap_or_else(|| {
                    groups.push(label);
                    groups.len() - 1
                });
                used.push(row);
                data.push(x);
                group.push(g);
            }
            // A wholly empty row (the end of the sheet) is not a missing observation.
            None if x.iter().all(|v| !v.is_finite()) => {}
            _ => missing += 1,
        }
    }
    let ng = groups.len();
    if ng > 50 {
        return Err(bad(format!(
            "the group column has {ng} different values; is it the group column (the last chosen column)?"
        )));
    }

    // Test data.
    let mut test: Vec<Option<Vec<f64>>> = Vec::new();
    if !spec.test.is_empty() {
        if spec.test.len() != p {
            return Err(bad(format!(
                "the test data needs one column for each of the {p} training variables (got {})",
                spec.test.len()
            )));
        }
        let mut columns = Vec::new();
        for &id in &spec.test {
            columns.push(read(find(id)?)?);
        }
        let longest = columns.iter().map(Vec::len).max().unwrap_or(0);
        let (a, b) = match spec.test_rows {
            Some((a, b)) if a >= 1 && a <= b && a <= longest => (a - 1, (b - 1).min(longest - 1)),
            Some((a, b)) => return Err(bad(format!("the test data has no rows {a} to {b}"))),
            None if longest > 0 => (0, longest - 1),
            None => return Err(bad("the test data columns are empty".into())),
        };
        test = (a..=b)
            .map(|r| {
                let x: Vec<f64> = columns.iter().map(|c| at(c, r)).collect();
                x.iter().all(|v| v.is_finite()).then_some(x)
            })
            .collect();
    }

    let options = dis::DiscrimOptions {
        priors: spec.priors,
        function: spec.function,
        canonical: spec.canonical,
        cross_validation: spec.cross_validation,
    };
    let r = dis::discriminant(&data, &group, ng, &test, &options).map_err(|e| {
        use dis::DiscrimError as E;
        bad(match e {
            E::Constant(j) => format!(
                "variable {} has the same value in every row of every group, so it cannot tell the groups apart",
                names[j]
            ),
            E::GroupSingular(g) => format!(
                "the covariance matrix of group {} is singular (a group needs more rows than there are variables, and \
                 no variable that is constant or a combination of the others); use the linear function",
                groups[g - 1]
            ),
            e => e.to_string(),
        })
    })?;

    let mut notes = vec![format!(
        "Discriminant analysis of {p} variables in {ng} groups of {}: {} rows used{}.",
        name_of(group_column),
        used.len(),
        if missing > 0 { format!(", {missing} left out for missing values") } else { String::new() }
    )];
    let quadratic = spec.function == DiscrimFunction::Quadratic;
    notes.push(format!(
        "{} discriminant function, {} prior probabilities.",
        if quadratic { "Quadratic" } else { "Linear" },
        if spec.priors == DiscrimPriors::Equal { "equal" } else { "proportional" }
    ));

    let mut on = Vec::new();
    let group_names = groups.clone();
    let mut with_total = group_names.clone();
    with_total.push("Total".into());

    if spec.statistics {
        let title = "Descriptive Statistics";
        let (mut g_col, mut v_col, mut n, mut mean, mut sd) = (vec![], vec![], vec![], vec![], vec![]);
        for (g, name) in with_total.iter().enumerate() {
            for (j, variable) in names.iter().enumerate() {
                g_col.push(name.clone());
                v_col.push(variable.clone());
                if g < ng {
                    n.push(r.counts[g] as f64);
                    mean.push(r.means[g][j]);
                    sd.push(r.sds[g][j]);
                } else {
                    n.push(used.len() as f64);
                    mean.push(r.total_mean[j]);
                    sd.push(r.total_sd[j]);
                }
            }
        }
        on.extend([
            labels("Group", title, g_col),
            labels("Variable", title, v_col),
            numbers("N", title, n),
            numbers("Mean", title, mean),
            numbers("Standard Deviation", title, sd),
        ]);
    }
    if spec.matrices {
        matrix(&mut on, "Covariance Matrix (Total)", &names, &r.total_covariance);
        matrix(&mut on, "Correlation Matrix (Total)", &names, &r.total_correlation);
        matrix(&mut on, "Group Distance Matrix", &group_names, &r.distances);
    }
    if spec.anova {
        let title = "Univariate ANOVA";
        on.push(labels("Variable", title, names.clone()));
        on.push(numbers("Sum of Squares Between", title, r.anova.iter().map(|a| a.between).collect()));
        on.push(numbers("Sum of Squares Within", title, r.anova.iter().map(|a| a.within).collect()));
        on.push(numbers("DF Between", title, r.anova.iter().map(|a| a.df_between).collect()));
        on.push(numbers("DF Within", title, r.anova.iter().map(|a| a.df_within).collect()));
        on.push(numbers("F Value", title, r.anova.iter().map(|a| a.f).collect()));
        on.push(numbers("Prob>F", title, r.anova.iter().map(|a| a.p).collect()));
    }
    if spec.equality {
        match &r.equality {
            Ok(e) => {
                let title = "LOG of Determinants";
                let mut rows = group_names.clone();
                rows.push("Pooled Within-group".into());
                let mut v = e.logdet.clone();
                v.push(e.logdet_pooled);
                on.push(labels("Group", title, rows));
                on.push(numbers("Log of Determinant", title, v));
                let title = "Likelihood-ratio Test";
                on.push(numbers("Chi-square", title, vec![e.chi_square]));
                on.push(numbers("df", title, vec![e.df]));
                on.push(numbers("Prob>Chi-square", title, vec![e.p]));
                notes.push(format!(
                    "Test of equal covariance matrices: chi-square {} with {} degrees of freedom, p {}.",
                    num(e.chi_square),
                    num(e.df),
                    num(e.p)
                ));
            }
            Err(g) => notes.push(format!(
                "The test of equal covariance matrices was not made: the covariance matrix of group {} is singular.",
                groups[*g]
            )),
        }
    }
    if spec.pooled {
        matrix(&mut on, "Pooled Within-group Covariance Matrix", &names, &r.pooled_covariance);
        matrix(&mut on, "Pooled Within-group Correlation Matrix", &names, &r.pooled_correlation);
    }
    if spec.within {
        for (g, s) in r.group_covariances.iter().enumerate() {
            match s {
                Some(s) => matrix(&mut on, &format!("Within-group Covariance Matrix: {}", groups[g]), &names, s),
                None => notes.push(format!("Group {} has one row, so it has no covariance matrix.", groups[g])),
            }
        }
    }

    // Canonical discriminant analysis.
    let functions = |k: usize| format!("Canonical Variable {}", k + 1);
    if let Some(c) = &r.canonical {
        let l = c.eigenvalues.len();
        let title = "Eigenvalues";
        on.push(labels("Function", title, (1..=l).map(|k| k.to_string()).collect()));
        on.push(numbers("Eigenvalue", title, c.eigenvalues.clone()));
        on.push(numbers("Percentage of Variance", title, c.percent.clone()));
        on.push(numbers("Cumulative", title, c.cumulative.clone()));
        on.push(numbers("Canonical Correlation", title, c.correlation.clone()));
        let title = "Wilks' Lambda Test";
        on.push(labels("Test of Functions", title, (1..=l).map(|i| format!("{i} to {l}")).collect()));
        on.push(numbers("Wilks' Lambda", title, c.wilks.iter().map(|w| w.lambda).collect()));
        on.push(numbers("Chi-square", title, c.wilks.iter().map(|w| w.chi_square).collect()));
        on.push(numbers("df", title, c.wilks.iter().map(|w| w.df).collect()));
        on.push(numbers("Sig.", title, c.wilks.iter().map(|w| w.p).collect()));
        for (i, w) in c.wilks.iter().enumerate() {
            notes.push(format!(
                "Functions {} to {l}: eigenvalue {}, Wilks' Lambda {}, chi-square {}, df {}, p {}.",
                i + 1,
                num(c.eigenvalues[i]),
                num(w.lambda),
                num(w.chi_square),
                num(w.df),
                num(w.p)
            ));
        }
        let significant = c.wilks.iter().take_while(|w| w.p < 0.05).count();
        notes.push(format!("At the 0.05 level, the dimensionality is significantly {significant}."));
        if l < p.min(ng - 1) {
            notes.push("The group means span fewer dimensions than usual, so there are fewer functions.".into());
        }
        let per_variable = |sheet: &mut Vec<SheetColumn>, title: &str, constant: Option<&[f64]>, m: &[Vec<f64>]| {
            let mut rows = names.clone();
            if constant.is_some() {
                rows.insert(0, "Constant".into());
            }
            sheet.push(labels("Variable", title, rows));
            for k in 0..l {
                let mut v: Vec<f64> = m.iter().map(|row| row[k]).collect();
                if let Some(c) = constant {
                    v.insert(0, c[k]);
                }
                sheet.push(numbers(&functions(k), title, v));
            }
        };
        if spec.coefficients {
            per_variable(&mut on, "Standardized Canonical Coefficients", None, &c.standardized);
            per_variable(&mut on, "Unstandardized Canonical Coefficients", Some(&c.constant), &c.coefficients);
        }
        if spec.structure {
            per_variable(&mut on, "Canonical Structure Matrix", None, &c.structure);
        }
        if spec.scores {
            let title = "Canonical Group Means";
            on.push(labels("Group", title, group_names.clone()));
            for k in 0..l {
                on.push(numbers(&functions(k), title, c.group_means.iter().map(|m| m[k]).collect()));
            }
        }
    } else if spec.canonical {
        notes.push("No canonical analysis: the group means are the same.".into());
    }

    if spec.functions {
        match &r.functions {
            Some((coef, constant)) => {
                let title = "Coefficients of Linear Discriminant Function";
                let mut rows = names.clone();
                rows.insert(0, "Constant".into());
                on.push(labels("Variable", title, rows));
                for (g, name) in group_names.iter().enumerate() {
                    let mut v: Vec<f64> = coef.iter().map(|row| row[g]).collect();
                    v.insert(0, constant[g]);
                    on.push(numbers(name, title, v));
                }
                if spec.priors == DiscrimPriors::Proportional {
                    notes.push(
                        "The constants of the linear discriminant functions leave out the prior probabilities; add \
                         their natural logarithms before comparing the scores."
                            .into(),
                    );
                }
            }
            None => notes.push("The linear discriminant functions exist only for the linear function.".into()),
        }
    }

    // Classification.
    let allocated: Vec<usize> = r.training.iter().map(|c| c.allocated).collect();
    // The error rates are given in the notes even when the summary tables are not wanted.
    let mut unwanted = Vec::new();
    let sheet_of_summaries = if spec.summary { &mut on } else { &mut unwanted };
    let title = "Classification Summary for Training Data";
    let (error, wrong) = summary(sheet_of_summaries, title, &group_names, &r.priors, &group, &allocated);
    notes.push(format!(
        "Error rate for classification of training data is {:.2}% ({wrong} of {} rows misclassified).",
        error,
        used.len()
    ));
    let cross = match &r.cross {
        Some(Ok(c)) => {
            let allocated: Vec<usize> = c.iter().map(|c| c.allocated).collect();
            let title = "Cross-validation Summary for Training Data";
            let sheet_of_summaries = if spec.summary { &mut on } else { &mut unwanted };
            let (error, wrong) = summary(sheet_of_summaries, title, &group_names, &r.priors, &group, &allocated);
            notes.push(format!(
                "Error rate for Cross-validation of training data is {error:.2}% ({wrong} of {} rows misclassified).",
                used.len()
            ));
            Some(c)
        }
        Some(Err(why)) => {
            // The rows of the worksheet and the names of the groups.
            let why = match *why {
                dis::CrossError::OneRow { group } => {
                    format!("group {} has one row, which cannot be left out", groups[group])
                }
                dis::CrossError::GroupSingular { row, group } => format!(
                    "without row {} the covariance matrix of group {} is singular",
                    used[row] + 1,
                    groups[group]
                ),
                dis::CrossError::PooledSingular { row } => {
                    format!("without row {} the pooled covariance matrix is singular", used[row] + 1)
                }
            };
            notes.push(format!("Cross-validation was not done: {why}."));
            None
        }
        None => None,
    };
    let test_done: Vec<usize> = r.test.iter().flatten().map(|c| c.allocated).collect();
    if !test.is_empty() {
        let title = "Classification Summary for Test Data";
        let mut count: Vec<f64> = (0..ng).map(|g| test_done.iter().filter(|&&a| a == g).count() as f64).collect();
        count.push(test_done.len() as f64);
        let share = count.iter().map(|&c| percent(c, test_done.len() as f64)).collect::<Vec<_>>();
        let mut rows = group_names.clone();
        rows.push("Total".into());
        if spec.summary {
            on.push(labels("Allocated to Group", title, rows));
            on.push(numbers("Count", title, count));
            on.push(numbers("Percent", title, share));
        }
        notes.push(format!("{} test rows classified.", test_done.len()));
    }

    // The per-row sheets, aligned with the selected rows.
    let span = last - first + 1;
    let mut actual: Vec<Option<usize>> = vec![None; span];
    let mut rows_of: Vec<Option<&dis::Classified>> = vec![None; span];
    let mut cross_of: Vec<Option<&dis::Classified>> = vec![None; span];
    for (i, &row) in used.iter().enumerate() {
        actual[row - first] = Some(group[i]);
        rows_of[row - first] = Some(&r.training[i]);
        cross_of[row - first] = cross.map(|c| &c[i]);
    }
    let mut training = result_columns(spec, "", &group_names, &rows_of, Some(&actual));
    training.push(labels(
        "From Group",
        "Classification",
        actual.iter().map(|g| g.map_or_else(String::new, |g| groups[g].clone())).collect(),
    ));
    if cross.is_some() {
        training.extend(result_columns(spec, "Cross-validation: ", &group_names, &cross_of, Some(&actual)));
    }
    let mut more = vec![("Training Result", training)];
    if !test.is_empty() {
        let rows_of: Vec<Option<&dis::Classified>> = r.test.iter().map(Option::as_ref).collect();
        more.push(("Test Result", result_columns(spec, "", &group_names, &rows_of, None)));
    }

    // The canonical scores sheet and the data of the plots.
    let mut graph = None;
    let mut more_graphs = Vec::new();
    if let Some(c) = &r.canonical {
        let l = c.eigenvalues.len();
        if spec.scores || spec.score_plot {
            let mut sheet = Vec::new();
            for k in 0..l {
                let mut v = vec![f64::NAN; span];
                for (&row, scores) in used.iter().zip(&c.train_scores) {
                    v[row - first] = scores[k];
                }
                sheet.push(numbers(&functions(k), "Training Data", v));
            }
            if !test.is_empty() {
                for k in 0..l {
                    let v = c.test_scores.iter().map(|s| s.get(k).copied().unwrap_or(f64::NAN)).collect();
                    sheet.push(numbers(&functions(k), "Test Data", v));
                }
            }
            more.push(("Canonical Scores", sheet));
        }
        if spec.score_plot {
            if l >= 2 {
                graph = Some(score_plot(&mut on, &group_names, &group, c));
            } else {
                notes.push("Only one canonical variable exists, so there is no canonical score plot.".into());
            }
        }
    }
    if spec.summary_plot {
        let plot = summary_plot(&mut on, &group_names, &group, &allocated);
        if graph.is_none() {
            graph = Some(plot);
        } else {
            more_graphs.push(plot);
        }
    }

    let mut table = ResultTable::new(&["N", "Prior", "Misclassified", "Error rate (%)"]);
    for (g, name) in group_names.iter().enumerate() {
        let n = r.counts[g];
        let off = group.iter().zip(&allocated).filter(|(a, b)| **a == g && *a != *b).count();
        table.push_row(
            name.clone(),
            vec![n as f64, r.priors[g], off as f64, percent(off as f64, n as f64)],
            vec![String::new(); 4],
        );
    }
    table.push_row("Total".into(), vec![used.len() as f64, f64::NAN, wrong as f64, error], vec![String::new(); 4]);
    Ok(Out { table, on_sheet: on, more_sheets: more, notes, graph, more_graphs })
}

/// The colours of the groups, as Origin's canonical score plot (black, red, green, ...).
const GROUP_COLORS: [Color; 8] = [
    Color::BLACK,
    Color::RED,
    Color::rgb(0, 200, 0),
    Color::BLUE,
    Color::rgb(0, 200, 200),
    Color::rgb(200, 0, 200),
    Color::rgb(150, 100, 0),
    Color::rgb(120, 120, 120),
];

/// Canonical variable 2 against 1, one set of points per group and a cross at every group mean.
fn score_plot(on: &mut Vec<SheetColumn>, groups: &[String], group: &[usize], c: &dis::Canonical) -> XyGraph {
    let mut plots = Vec::new();
    let mut colors = Vec::new();
    let mut symbols = Vec::new();
    let title = "Canonical Score Plot Data";
    for (g, name) in groups.iter().enumerate() {
        let pick = |k: usize| -> Vec<f64> {
            group.iter().zip(&c.train_scores).filter(|(a, _)| **a == g).map(|(_, s)| s[k]).collect()
        };
        let x = on.len();
        on.push(column(&format!("From {name}"), title, Designation::X, ColumnData::numeric(pick(0))));
        on.push(numbers(&format!("From {name}"), title, pick(1)));
        colors.push((plots.len(), GROUP_COLORS[g % GROUP_COLORS.len()]));
        symbols.push((plots.len(), SymbolShape::Circle, 4.0, None));
        plots.push(GraphPlot { x, y: x + 1, kind: PlotKind::Scatter, label: format!("From {name}"), line_of: None });
    }
    let x = on.len();
    on.push(column("Mean 1", title, Designation::X, ColumnData::numeric(c.group_means.iter().map(|m| m[0]).collect())));
    on.push(numbers("Group Means", title, c.group_means.iter().map(|m| m[1]).collect()));
    let label = on.len();
    on.push(labels("Mean Label", title, groups.to_vec()));
    let at = plots.len();
    colors.push((at, Color::rgb(90, 90, 90)));
    symbols.push((at, SymbolShape::Cross, 12.0, None));
    plots.push(GraphPlot { x, y: x + 1, kind: PlotKind::Scatter, label: "Group Means".into(), line_of: None });
    // Room above the points for the legend.
    let ys = c.train_scores.iter().map(|s| s[1]);
    let (lo, hi) = (ys.clone().fold(f64::INFINITY, f64::min), ys.fold(f64::NEG_INFINITY, f64::max));
    let y_range = (hi > lo).then(|| (lo.floor(), (hi + 0.4 * (hi - lo)).ceil()));
    XyGraph {
        plots,
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: "Canonical Variable 1".into(),
        y_title: "Canonical Variable 2".into(),
        look: Look {
            colors,
            symbols,
            labels: vec![(at, label, Color::BLACK)],
            box_frame: true,
            y_range,
            legend_columns: Some(2),
            title: Some("Canonical Score Plot".into()),
            ..Default::default()
        },
    }
}

/// For every observed group, the number of rows allocated to each group, as columns side by side.
fn summary_plot(on: &mut Vec<SheetColumn>, groups: &[String], group: &[usize], allocated: &[usize]) -> XyGraph {
    let ng = groups.len();
    let title = "Classification Summary Plot Data";
    let x = on.len();
    on.push(column("Observed Group", title, Designation::X, ColumnData::numeric((1..=ng).map(|g| g as f64).collect())));
    let mut plots = Vec::new();
    let mut colors = Vec::new();
    for (k, name) in groups.iter().enumerate() {
        let v =
            (0..ng).map(|g| group.iter().zip(allocated).filter(|(a, b)| **a == g && **b == k).count() as f64).collect();
        let y = on.len();
        on.push(numbers(&format!("Predicted {name}"), title, v));
        colors.push((plots.len(), GROUP_COLORS[k % GROUP_COLORS.len()]));
        plots.push(GraphPlot { x, y, kind: PlotKind::Column, label: format!("Predicted {name}"), line_of: None });
    }
    XyGraph {
        plots,
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: "Observed Group".into(),
        y_title: "Count".into(),
        look: Look {
            colors,
            y_min: Some(0.0),
            x_range: Some((0.4, ng as f64 + 0.6)),
            x_step: Some(1.0),
            x_ticks: groups
                .iter()
                .enumerate()
                .map(|(g, n)| crate::graph::SpecialTick { value: (g + 1) as f64, label: n.clone() })
                .collect(),
            title: Some("Classification Summary Plot".into()),
            ..Default::default()
        },
    }
}
