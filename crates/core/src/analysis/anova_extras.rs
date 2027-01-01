//! What the one-way and the two-way ANOVA add to their tables when asked for (T773): tests for equal variances, effect
//! sizes and power; and of the one-way ANOVA the indexed input and Welch's ANOVA with the Games-Howell comparison; and
//! the grouping letters of a means comparison (T833). See `docs/spec/statistics.md`, sections 2.1 to 2.5.

use super::statistics::{Output, check_alpha, label_column, num, number_column, shown_level};
use super::*;
use calc::{EqualVarianceTest, Levene};

/// The error bars of a means plot: the standard deviation or the standard error of each group (T840).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeansError {
    Sd,
    Se,
}

/// The blocks an ANOVA report can add. Nothing is on by default.
#[derive(Debug, Clone, PartialEq)]
pub struct AnovaExtras {
    /// Means plots, one per error bar kind listed (Origin's "Mean Plot" of the two-way and three-way, and the
    /// "Means Plot (SD as Error)" and "(SE as Error)" of the one-way ANOVA). Empty: no plot.
    pub means_plots: Vec<MeansError>,
    /// Tests for equal variances of the groups (of the cells of a two-way design).
    pub variance_tests: Vec<EqualVarianceTest>,
    pub variance_alpha: f64,
    pub effect_size: bool,
    /// Power of the F tests for the numbers there are.
    pub power_actual: bool,
    /// Power for these hypothetical sample sizes, each the number of all observations together.
    pub power_sizes: Vec<f64>,
    pub power_alpha: f64,
    /// The grouping letters table of the means comparison (needs all pairs: not Dunnett, not none).
    pub letters: bool,
    /// The means comparison plot (T840): the difference of the means of every pair with its confidence interval, and
    /// a line at zero. Needs a means comparison with intervals (not Holm).
    pub means_comparison_plot: bool,
}

impl Default for AnovaExtras {
    fn default() -> Self {
        AnovaExtras {
            means_plots: Vec::new(),
            variance_tests: Vec::new(),
            variance_alpha: 0.05,
            effect_size: false,
            power_actual: false,
            power_sizes: Vec::new(),
            power_alpha: 0.05,
            letters: false,
            means_comparison_plot: false,
        }
    }
}

impl AnovaExtras {
    pub(super) fn check(&self) -> Result<(), AnalysisError> {
        check_alpha(self.variance_alpha)?;
        check_alpha(self.power_alpha)?;
        if let Some(bad) = self.power_sizes.iter().find(|s| !(s.is_finite() && **s > 0.0)) {
            return Err(AnalysisError::BadOption(format!("a hypothetical sample size must be positive, not {bad}")));
        }
        Ok(())
    }

    fn power(&self) -> bool {
        self.power_actual || !self.power_sizes.is_empty()
    }
}

/// One term of the table as the added blocks need it.
pub(super) struct Term {
    pub name: String,
    pub effect: calc::EffectSize,
    /// The power for the actual number of observations, then for the hypothetical ones.
    pub powers: Vec<f64>,
}

/// The sizes a term's powers belong to: the actual one, then the hypothetical ones.
pub(super) fn power_sizes(extras: &AnovaExtras, n: f64) -> Vec<f64> {
    std::iter::once(n).chain(extras.power_sizes.iter().copied()).collect()
}

/// Appends the blocks that are switched on. `over` names what the variances belong to ("groups", "cells").
pub(super) fn add_blocks(
    extras: &AnovaExtras,
    over: &str,
    levene: impl Fn(EqualVarianceTest) -> Option<Levene>,
    terms: &[Term],
    n: f64,
    on_sheet: &mut Vec<SheetColumn>,
    notes: &mut Vec<String>,
) {
    for test in EqualVarianceTest::ALL.into_iter().filter(|t| extras.variance_tests.contains(t)) {
        let title = test.label();
        let Some(l) = levene(test) else {
            notes.push(format!(
                "{title}: needs at least two {over}, one of them with two numbers, and no infinite ones."
            ));
            continue;
        };
        let two = |f: fn(&calc::TwoWayRow) -> f64| vec![f(&l.model), f(&l.error)];
        on_sheet.push(label_column(title, vec!["Model".into(), "Error".into()]));
        on_sheet.push(number_column("DF", "", two(|r| r.df)));
        on_sheet.push(number_column("Sum of Squares", "", two(|r| r.sum_sq)));
        on_sheet.push(number_column("Mean Square", "", two(|r| r.mean_sq)));
        on_sheet.push(number_column("F Value", "", two(|r| r.f)));
        on_sheet.push(number_column("Prob>F", "", two(|r| r.p)));
        notes.push(if l.model.f.is_nan() {
            format!("{title}: the deviations do not vary within any of the {over} (for example two numbers each), so F is not defined.")
        } else {
            format!(
                "{title}: F({}, {}) = {}, p = {}; at the {} level the variances {}.",
                num(l.model.df),
                num(l.error.df),
                num(l.model.f),
                num(l.model.p),
                num(extras.variance_alpha),
                if l.model.p < extras.variance_alpha { "are significantly different" } else { "are not significantly different" }
            )
        });
    }

    if extras.effect_size {
        let column = |f: fn(&calc::EffectSize) -> f64| terms.iter().map(|t| f(&t.effect)).collect::<Vec<f64>>();
        on_sheet.push(label_column("Effect Size", terms.iter().map(|t| t.name.clone()).collect()));
        on_sheet.push(number_column("Eta-squared", "", column(|e| e.eta_squared)));
        // The table of the one-way ANOVA has Cohen's f, that of two factors the partial measures.
        let several = terms.len() > 1;
        if several {
            on_sheet.push(number_column("Partial Eta-squared", "", column(|e| e.partial_eta_squared)));
        } else {
            on_sheet.push(number_column("Cohen's f", "", column(|e| e.cohen_f)));
        }
        on_sheet.push(number_column("Omega-squared", "", column(|e| e.omega_squared)));
        if several {
            on_sheet.push(number_column("Partial Omega-squared", "", column(|e| e.partial_omega_squared)));
        }
        for t in terms {
            let e = &t.effect;
            notes.push(if several {
                format!(
                    "Effect size of {}: eta-squared {} (partial {}), omega-squared {} (partial {}).",
                    t.name,
                    num(e.eta_squared),
                    num(e.partial_eta_squared),
                    num(e.omega_squared),
                    num(e.partial_omega_squared)
                )
            } else {
                format!(
                    "Effect size: eta-squared {}, Cohen's f {}, omega-squared {}.",
                    num(e.eta_squared),
                    num(e.cohen_f),
                    num(e.omega_squared)
                )
            });
        }
    }

    if extras.power() {
        let sizes = power_sizes(extras, n);
        let (mut label, mut size, mut power) = (Vec::new(), Vec::new(), Vec::new());
        for t in terms {
            for (i, (s, p)) in sizes.iter().zip(&t.powers).enumerate().skip(usize::from(!extras.power_actual)) {
                let kind = if i == 0 { "Actual Power" } else { "Hypothetical Power" };
                label.push(if terms.len() > 1 { format!("{}: {kind}", t.name) } else { kind.to_string() });
                size.push(*s);
                power.push(*p);
            }
        }
        for ((l, s), p) in label.iter().zip(&size).zip(&power) {
            notes.push(format!(
                "{l} at the {} level for {} numbers in all: {}.",
                num(extras.power_alpha),
                num(*s),
                num(*p)
            ));
        }
        if power.iter().any(|p| p.is_nan()) {
            notes.push(
                "There is no power without variation within the groups, or for a size that leaves the error no degrees of freedom."
                    .to_string(),
            );
        }
        on_sheet.push(label_column("Power Analysis", label));
        on_sheet.push(number_column("Alpha", "", vec![extras.power_alpha; size.len()]));
        on_sheet.push(number_column("Sample Size", "", size));
        on_sheet.push(number_column("Power", "", power));
    }
}

// ----- grouping letters ------------------------------------------------------------------------------

/// The grouping letters table of a means comparison (T833): the groups sorted by mean, each with its letters, on three
/// columns (`title`, "Mean", "Letters") and a heading note. `pairs` index `names` and `means`; `label` names the method
/// in the heading. Dunnett and no comparison never get here. Without a table (more than 200 letter sets) only a note.
pub(super) fn add_letters(
    title: &str,
    names: &[String],
    means: &[f64],
    units: &str,
    pairs: &[calc::Comparison],
    label: &str,
    alpha: f64,
    on_sheet: &mut Vec<SheetColumn>,
    notes: &mut Vec<String>,
) {
    // No comparison (for example an error mean square that is not finite): nothing to letter, so no table.
    if pairs.is_empty() {
        return;
    }
    let Some(rows) = calc::grouping_letters(means, pairs) else {
        notes.push(format!("{title}: more than 200 letter sets would be needed, so no table is made."));
        return;
    };
    on_sheet.push(label_column(title, rows.iter().map(|(g, _)| names[*g].clone()).collect()));
    on_sheet.push(number_column("Mean", units, rows.iter().map(|(g, _)| means[*g]).collect()));
    // A text column of the sheet, not a label: a label would start a new block of the report.
    on_sheet.push(SheetColumn {
        designation: Designation::Y,
        long_name: "Letters".to_string(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(rows.iter().map(|(_, l)| l.clone()).collect()),
    });
    notes.push(format!("{title} ({label}, {} level):", num(alpha)));
    for (g, letters) in &rows {
        notes.push(format!("  {}: mean {}, {letters}", names[*g], num(means[*g])));
    }
}

// ----- indexed input of the one-way ANOVA ------------------------------------------------------------

/// The most levels whose means are compared pair by pair when they come from a factor column (a column of IDs has
/// thousands, and the pairs grow with their square).
pub const MAX_COMPARED_LEVELS: usize = 64;

/// The groups of an indexed one-way ANOVA: `columns` are the factor (text or numbers) and the data. The levels are
/// numbered in the order they first appear, as in the two-way ANOVA; the second number counts the rows left out for a
/// missing level or number.
pub(super) fn indexed_groups<'a>(
    sheet: &'a Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
    what: &str,
) -> Result<(Vec<Input<'a>>, usize), AnalysisError> {
    let &[factor, data] = columns else {
        return Err(AnalysisError::BadOption(format!(
            "{what} with indexed data needs two columns (factor, data), {} were chosen",
            columns.len()
        )));
    };
    if factor == data {
        return Err(AnalysisError::BadOption("choose two different columns for the factor and the data".into()));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let (cf, cy) = (column(factor)?, column(data)?);
    let ys = sheet.values_of(cy).ok_or_else(|| AnalysisError::NotNumeric(cy.short_name.clone()))?;
    let len = cf.data.len().max(ys.len());
    if len == 0 {
        return Err(AnalysisError::Empty(cy.short_name.clone()));
    }
    let (first, last) = match rows {
        RowRange::All => (0, len - 1),
        RowRange::Rows(..) => resolve_rows(rows, &cy.short_name, &[], len)?,
        RowRange::XBetween(..) => {
            return Err(AnalysisError::BadOption(format!(
                "{what} with indexed data has no X column to limit; choose rows with a row range"
            )));
        }
    };
    // Levels that differ only in case are one level (`FactorLevels`), named as they first appear.
    let mut levels = crate::indexed::FactorLevels::default();
    let mut groups: Vec<Vec<f64>> = Vec::new();
    let mut left_out = 0usize;
    for row in first..=last.min(len - 1) {
        let value = ys.get(row).copied().unwrap_or(f64::NAN);
        match shown_level(sheet, cf, row) {
            Some(level) if !value.is_nan() => {
                let i = levels.index(&level);
                if i == groups.len() {
                    groups.push(Vec::new());
                }
                groups[i].push(value);
            }
            // Rows that are empty in both columns are just the end of a shorter column.
            level => left_out += usize::from(level.is_some() || !value.is_nan()),
        }
    }
    if groups.is_empty() {
        return Err(AnalysisError::Empty(cy.short_name.clone()));
    }
    let inputs = levels.names.into_iter().zip(groups).map(|(level, y)| level_input(cy, level, y)).collect();
    Ok((inputs, left_out))
}

/// The numbers of one level of indexed data as an input, named by the level.
pub(super) fn level_input<'a>(data: &Column, level: String, y: Vec<f64>) -> Input<'a> {
    Input {
        id: data.id,
        short: level.clone(),
        label: level.clone(),
        name: level,
        units: data.units.clone(),
        x_name: "Row".into(),
        x_short: "Row".into(),
        x_units: String::new(),
        x: Vec::new(),
        first: 0,
        last: y.len().saturating_sub(1),
        y: Cow::Owned(y),
    }
}

impl Project {
    /// The distinct values of the outcome column `column` in the rows `rows` (T26): the list of success values of the
    /// proportion window, as they first appear, at most 100. Masked and ignored rows and empty cells are left out.
    pub fn outcome_values(&self, column: ColumnId, rows: RowRange) -> Vec<String> {
        let Some((_, sheet, c)) = self.locate(column) else { return Vec::new() };
        let len = c.data.len();
        let Ok((first, last)) = super::statistics::row_bounds(rows, &c.short_name, len) else { return Vec::new() };
        let mut values: Vec<String> = Vec::new();
        for row in first..=last {
            if let Some(v) = super::statistics::shown_level(sheet, c, row)
                && !values.contains(&v)
            {
                values.push(v);
                if values.len() == 100 {
                    break;
                }
            }
        }
        values
    }

    /// The levels an indexed one-way ANOVA of `factor` and `data` finds, in their order (for a list of control groups).
    pub fn one_way_levels(
        &self,
        factor: ColumnId,
        data: ColumnId,
        rows: RowRange,
    ) -> Result<Vec<String>, AnalysisError> {
        let (_, sheet, _) = self.locate(factor).ok_or(AnalysisError::NoSuchColumn(factor))?;
        Ok(indexed_groups(sheet, &[factor, data], rows, "the one-way ANOVA")?.0.into_iter().map(|i| i.name).collect())
    }
}

// ----- Welch's ANOVA ---------------------------------------------------------------------------------

/// The one-way report without the assumption of equal variances: Welch's test in the place of the ANOVA table, and the
/// Games-Howell comparison in the place of the others.
pub(super) fn welch(
    spec: &AnovaSpec,
    inputs: &[Input<'_>],
    units: &str,
) -> Result<(Output, Vec<calc::Comparison>), AnalysisError> {
    if spec.extras.power() {
        return Err(AnalysisError::BadOption(
            "the power is that of the F test with equal variances; switch it off for Welch's ANOVA".into(),
        ));
    }
    let bad = |e: calc::WelchError| match e {
        calc::WelchError::TooFewData { group, n } => AnalysisError::BadOption(format!(
            "Welch's ANOVA needs the variance of every group, so at least two numbers in each; {} has {n}",
            inputs[group].name
        )),
        e => AnalysisError::BadOption(e.to_string()),
    };
    let groups: Vec<&[f64]> = inputs.iter().map(Input::ys).collect();
    let r = calc::welch_anova(&groups).map_err(bad)?;
    let mut on_sheet = super::statistics::group_columns(inputs, &r.groups, units);
    let mut table = ResultTable::new(&["Numerator DF", "Denominator DF", "F", "Prob>F"]);
    let row = vec![r.df1, r.df2, r.f, r.p];
    on_sheet.push(label_column("Test", vec!["Welch's Test".into()]));
    for (h, v) in table.headers.iter().zip(&row) {
        on_sheet.push(number_column(h, "", vec![*v]));
    }
    table.push_row("Welch's Test".to_string(), row, vec![String::new(); 4]);

    let mut notes = vec![match r.constant {
        Some(i) => format!(
            "Welch's ANOVA of {} groups: {} has no variance, so its weight is infinite and the test does not exist.",
            inputs.len(),
            inputs[i].name
        ),
        None => format!(
            "Welch's ANOVA of {} groups (equal variances not assumed): F({}, {}) = {}, p = {}; the group means {} at the {} level.",
            inputs.len(),
            num(r.df1),
            num(r.df2),
            num(r.f),
            num(r.p),
            if r.p < spec.alpha { "differ significantly" } else { "do not differ significantly" },
            num(spec.alpha)
        ),
    }];
    let mut comparison_pairs = Vec::new();
    let mut plot_pairs = Vec::new();
    if spec.comparison.is_some() {
        let pairs = r.games_howell(spec.alpha);
        comparison_pairs = pairs.iter().map(|g| (g.pair.i, g.pair.j)).collect();
        plot_pairs = pairs.iter().map(|g| g.pair).collect();
        let c = |f: fn(&calc::GamesHowell) -> f64| pairs.iter().map(f).collect::<Vec<f64>>();
        on_sheet.push(label_column(
            "Games-Howell comparison",
            pairs.iter().map(|g| format!("{} {}", inputs[g.pair.j].name, inputs[g.pair.i].name)).collect(),
        ));
        on_sheet.push(number_column("MeanDiff", units, c(|g| g.pair.diff)));
        on_sheet.push(number_column("SE", units, c(|g| g.pair.se)));
        on_sheet.push(number_column("DF", "", c(|g| g.df)));
        on_sheet.push(number_column("q Value", "", c(|g| g.pair.stat)));
        on_sheet.push(number_column("Prob", "", c(|g| g.pair.p)));
        on_sheet.push(number_column("Alpha", "", c(|g| g.pair.alpha)));
        on_sheet.push(number_column("Sig", "", c(|g| f64::from(u8::from(g.pair.significant)))));
        on_sheet.push(number_column("LCL", units, c(|g| g.pair.lcl)));
        on_sheet.push(number_column("UCL", units, c(|g| g.pair.ucl)));
        notes.push(format!("Games-Howell means comparison at the {} level:", num(spec.alpha)));
        for g in &pairs {
            notes.push(super::statistics::pair_note(inputs, &g.pair));
        }
        if spec.extras.letters {
            let names: Vec<String> = inputs.iter().map(|i| i.name.clone()).collect();
            let means: Vec<f64> = r.groups.iter().map(|g| g.mean).collect();
            let letter_pairs: Vec<calc::Comparison> = pairs.iter().map(|g| g.pair).collect();
            add_letters(
                "Grouping Letters",
                &names,
                &means,
                units,
                &letter_pairs,
                "Games-Howell",
                spec.alpha,
                &mut on_sheet,
                &mut notes,
            );
        }
    }
    let out = Output { table: Some(table), on_sheet, notes, plots: Vec::new(), comparison_pairs, graphs: Vec::new() };
    Ok((out, plot_pairs))
}
