//! One-way and two-way repeated measures ANOVA (Origin's Statistics > ANOVA > One-Way and Two-Way Repeated
//! Measures ANOVA): reads the level, data and subject columns itself (levels and subjects may be text), lays the
//! report out and leaves the numbers to `argos_calc::rm_anova`. See `docs/spec/statistics.md`, section 26.

use super::anova_extras::{MeansError, add_letters};
use super::means_plot::{self, MeansPlot};
use super::rmmixed;
use super::statistics::{
    GROUPING_LETTERS_DUNNETT, Output, cell_left_out, check_alpha, label_column, num, number_column, shown_level,
};
use super::*;
use crate::indexed::{factor_index, level_text};
use calc::RmTerm;

/// The number of `name` in `names`, which grows by the names in the order they first appear.
/// The most levels of one factor, cells of the design and numbers (subjects times cells) the repeated measures
/// ANOVA accepts, so that an ID-like column used as a factor is refused instead of exhausting memory.
const MAX_RM_LEVELS: usize = 30;
const MAX_RM_CELLS: usize = 400;
const MAX_RM_GRID: usize = 2_000_000;

fn index_of(names: &mut Vec<String>, name: &str) -> usize {
    names.iter().position(|l| l == name).unwrap_or_else(|| {
        names.push(name.to_string());
        names.len() - 1
    })
}

/// The factor's levels as the one-way repeated measures ANOVA numbers them, for the control level of Dunnett's
/// test: in the order they first appear in the rows the data column has, whether or not the row has a number or a
/// subject (measured in Origin). `rows` are the rows the analysis is limited to; a range it refuses has no levels.
/// At most [`MAX_RM_LEVELS`] + 1 names.
pub fn level_names(sheet: &Worksheet, factor: ColumnId, data: ColumnId, rows: RowRange) -> Vec<String> {
    let (Some(cf), Some(cy)) = (sheet.column(factor), sheet.column(data)) else {
        return Vec::new();
    };
    let Some(ys) = sheet.values_of(cy) else { return Vec::new() };
    // The same rows as `rm_anova` numbers: the range, as far as the data column goes.
    let (first, end) = match rows {
        RowRange::All => (0, ys.len()),
        RowRange::Rows(..) => match resolve_rows(rows, &cy.short_name, &[], ys.len()) {
            Ok((first, last)) => (first, last + 1),
            Err(_) => return Vec::new(),
        },
        RowRange::XBetween(..) => return Vec::new(),
    };
    let mut names: Vec<String> = Vec::new();
    for row in first..end {
        if let Some(level) = shown_level(sheet, cf, row) {
            factor_index(&mut names, &level);
            if names.len() > MAX_RM_LEVELS {
                break;
            }
        }
    }
    names
}

pub(super) fn rm_anova(
    spec: &RmAnovaSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    check_alpha(spec.alpha)?;
    check_alpha(spec.comparison_alpha)?;
    let factors = if spec.two_way { 2 } else { 1 };
    if columns.len() != factors + 2 {
        return Err(AnalysisError::BadOption(if spec.two_way {
            format!(
                "the two-way repeated measures ANOVA needs four columns (factor A, factor B, data, subject), {} were chosen",
                columns.len()
            )
        } else {
            format!(
                "the one-way repeated measures ANOVA needs three columns (factor, data, subject), {} were chosen",
                columns.len()
            )
        }));
    }
    if spec.between.is_some() && spec.comparisons.contains(&MeansComparison::Dunnett) {
        return Err(AnalysisError::BadOption("Dunnett's test is not offered for the mixed design".into()));
    }
    if spec.between.is_some() && (!spec.two_way || spec.between == Some(RmTerm::Ab)) {
        return Err(AnalysisError::BadOption(
            "the between-subjects factor is factor A or factor B of the two-way design".into(),
        ));
    }
    if spec.interaction && !spec.two_way {
        return Err(AnalysisError::BadOption("the interaction belongs to the two-way design".into()));
    }
    if spec.two_way && !spec.means_plots.is_empty() {
        return Err(AnalysisError::BadOption(
            "Origin offers the means plot for the one-way design only; the two-way repeated measures ANOVA has none"
                .into(),
        ));
    }
    if spec.means_plots.contains(&MeansError::Sd) {
        return Err(AnalysisError::BadOption(
            "the means plot of repeated measures has the standard error as error bar only (SE); SD is not offered"
                .into(),
        ));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let level_cols: Vec<&Column> = columns[..factors].iter().map(|&id| column(id)).collect::<Result<_, _>>()?;
    let (cy, cs) = (column(columns[factors])?, column(columns[factors + 1])?);
    // Masked cells and rows the worksheet filter hides are missing values (T253).
    let ys = sheet.values_of(cy).ok_or_else(|| AnalysisError::NotNumeric(cy.short_name.clone()))?;
    let len = level_cols.iter().map(|c| c.data.len()).chain([ys.len(), cs.data.len()]).max().unwrap_or(0);
    if len == 0 {
        return Err(AnalysisError::Empty(cy.short_name.clone()));
    }
    let (first, last) = match rows {
        RowRange::All => (0, len - 1),
        RowRange::Rows(..) => resolve_rows(rows, &cy.short_name, &[], len)?,
        RowRange::XBetween(..) => {
            return Err(AnalysisError::BadOption(
                "the repeated measures ANOVA has no X column to limit; choose rows with a row range".into(),
            ));
        }
    };
    let mut levels: Vec<Vec<String>> = vec![Vec::new(); factors];
    let mut subjects: Vec<String> = Vec::new();
    // (subject, level of A, level of B, value) of every row that names a cell; the value may be missing.
    let mut entries: Vec<(usize, usize, usize, f64)> = Vec::new();
    let mut left_out = 0usize;
    for row in first..=last.min(len - 1) {
        let value = ys.get(row).copied().unwrap_or(f64::NAN);
        let texts: Vec<Option<String>> = level_cols
            .iter()
            .map(|c| shown_level(sheet, c, row))
            // Subjects are not factor levels: trimmed, a blank cell is none and `--` is a name.
            .chain([level_text(cs, row).filter(|s| !s.is_empty() && !cell_left_out(sheet, cs, row))])
            .collect();
        // Origin numbers a factor's levels from every row the data column has, with or without a number or a subject,
        // and counts a row without a number as one of its cell's rows (measured).
        if row < ys.len() {
            for (names, text) in levels.iter_mut().zip(&texts) {
                if let Some(text) = text {
                    factor_index(names, text);
                }
            }
        }
        if levels.iter().any(|l| l.len() > MAX_RM_LEVELS) {
            return Err(AnalysisError::BadOption(format!(
                "a factor has more than {MAX_RM_LEVELS} levels; is a column of IDs or continuous numbers used as a factor?"
            )));
        }
        let complete = texts.iter().all(Option::is_some);
        if value.is_nan() || !complete {
            left_out += usize::from(!(value.is_nan() && texts.iter().all(Option::is_none)));
        }
        if !complete || row >= ys.len() {
            continue;
        }
        let idx: Vec<usize> =
            (0..factors).map(|k| factor_index(&mut levels[k], texts[k].as_deref().unwrap_or_default())).collect();
        let subject = index_of(&mut subjects, texts[factors].as_deref().unwrap_or_default());
        entries.push((subject, idx[0], idx.get(1).copied().unwrap_or(0), value));
    }
    let level_counts: Vec<usize> = levels.iter().map(Vec::len).collect();
    if level_counts.iter().any(|&l| l < 2) {
        return Err(AnalysisError::BadOption("every factor needs at least two levels".into()));
    }
    let cells: usize = level_counts.iter().product();
    if cells > MAX_RM_CELLS || subjects.len().saturating_mul(cells) > MAX_RM_GRID {
        return Err(AnalysisError::BadOption(format!(
            "the design is too large ({} subjects by {cells} cells); at most {MAX_RM_CELLS} cells and {MAX_RM_GRID} numbers are accepted",
            subjects.len()
        )));
    }
    if spec.comparisons.contains(&MeansComparison::Dunnett) {
        if spec.control >= level_counts[0] {
            return Err(AnalysisError::BadOption(format!(
                "Dunnett's control level is number {}, but the factor has {} levels",
                spec.control + 1,
                level_counts[0]
            )));
        }
        if spec.two_way && spec.control_b >= level_counts[1] {
            return Err(AnalysisError::BadOption(format!(
                "Dunnett's control level of factor B is number {}, but factor B has {} levels",
                spec.control_b + 1,
                level_counts[1]
            )));
        }
    }
    if let Some(between) = spec.between {
        let names = level_cols.iter().map(|c| c.display_name().to_string()).collect();
        let design = rmmixed::Design { between, names, levels, subjects, entries, left_out };
        let mut out = rmmixed::mixed(spec, design)?;
        if spec.letters {
            out.notes.push("Grouping letters are not made for the mixed design.".to_string());
        }
        return Ok(out);
    }
    let cell_of = |a: usize, b: usize| if spec.two_way { a * level_counts[1] + b } else { a };
    let mut grid: Vec<Vec<Option<f64>>> = vec![vec![None; cells]; subjects.len()];
    for &(s, a, b, v) in &entries {
        let slot = &mut grid[s][cell_of(a, b)];
        if slot.is_some() {
            return Err(AnalysisError::BadOption(format!(
                "subject {} has more than one row in the same cell; a repeated measures ANOVA needs exactly one",
                subjects[s]
            )));
        }
        *slot = Some(v);
    }
    // Subjects without a number in every cell are left out, as Origin does (measured).
    let (mut data, mut kept) = (Vec::new(), Vec::new());
    for (s, row) in grid.iter().enumerate() {
        if row.iter().all(|v| v.is_some_and(|v| !v.is_nan())) {
            data.push(row.iter().map(|v| v.unwrap_or(f64::NAN)).collect::<Vec<f64>>());
            kept.push(s);
        }
    }
    let dropped_subjects = subjects.len() - kept.len();
    if kept.len() < 2 && subjects.len() >= 2 {
        let names: Vec<&str> = level_cols.iter().map(|c| c.display_name()).collect();
        return Err(AnalysisError::BadOption(too_few_complete(&names, &entries, subjects.len(), kept.len())));
    }
    let r =
        calc::rm_anova(&data, &level_counts, spec.interaction).map_err(|e| AnalysisError::BadOption(e.to_string()))?;

    let names: Vec<String> = level_cols.iter().map(|c| c.display_name().to_string()).collect();
    let term_name = |t: RmTerm| match t {
        RmTerm::A => names[0].clone(),
        RmTerm::B => names[1].clone(),
        RmTerm::Ab => format!("{}*{}", names[0], names[1]),
    };
    let level_name = |t: RmTerm, i: usize| match t {
        RmTerm::A => levels[0][i].clone(),
        RmTerm::B => levels[1][i].clone(),
        RmTerm::Ab => format!("{} / {}", levels[0][i / level_counts[1]], levels[1][i % level_counts[1]]),
    };

    let mut on_sheet = Vec::new();
    let mut notes = Vec::new();

    let effects: Vec<(String, &calc::RmEffect)> = r.effects.iter().map(|e| (term_name(e.term), e)).collect();
    on_sheet.extend(multivariate_block(&effects));
    on_sheet.extend(mauchly_block(&effects));

    // The within-subjects table: each effect and its error term under every way of treating sphericity.
    let mut table = ResultTable::new(&["DF", "Sum of Squares", "Mean Square", "F Value", "Prob>F"]);
    let (mut source, mut df, mut ss, mut ms, mut f, mut p) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut push = |name: String, d: f64, s: f64, m: f64, fv: f64, pv: f64| {
        source.push(name);
        df.push(d);
        ss.push(s);
        ms.push(m);
        f.push(fv);
        p.push(pv);
    };
    let between = |b: &calc::RmBetween| vec![b.df, b.ss, b.mean_sq, b.f, b.p];
    table.push_row("Intercept".into(), between(&r.intercept), vec![String::new(); 5]);
    table.push_row("Subjects".into(), between(&r.subjects), vec![String::new(); 5]);
    for e in &r.effects {
        let name = term_name(e.term);
        for row in &e.rows {
            let way = row.correction.label();
            push(format!("{name} ({way})"), row.df, e.ss, row.mean_sq, row.f, row.p);
            push(format!("Error({name}) ({way})"), row.df_error, e.ss_error, row.mean_sq_error, f64::NAN, f64::NAN);
        }
        let a = &e.rows[0];
        table.push_row(name.clone(), vec![a.df, e.ss, a.mean_sq, a.f, a.p], vec![String::new(); 5]);
        table.push_row(
            format!("Error({name})"),
            vec![a.df_error, e.ss_error, a.mean_sq_error, f64::NAN, f64::NAN],
            vec![String::new(); 5],
        );
    }
    on_sheet.push(label_column("Within Subjects", source));
    for (name, c) in ["DF", "Sum of Squares", "Mean Square", "F Value", "Prob>F"].into_iter().zip([df, ss, ms, f, p]) {
        on_sheet.push(number_column(name, "", c));
    }
    on_sheet.push(label_column("Between Subjects", vec!["Intercept".into(), "Subjects".into()]));
    for (i, name) in ["DF", "Sum of Squares", "Mean Square", "F Value", "Prob>F"].into_iter().enumerate() {
        on_sheet.push(number_column(name, "", table.rows[..2].iter().map(|(_, v)| v[i]).collect()));
    }

    // Descriptive statistics.
    let mut listed = Vec::new();
    for t in [RmTerm::A, RmTerm::B, RmTerm::Ab] {
        if !spec.descriptive.contains(&t) || r.level_count(t) == 0 || (t == RmTerm::Ab && !spec.interaction) {
            continue;
        }
        for (i, l) in r.level_stats(t, spec.alpha).into_iter().enumerate() {
            let name = if spec.two_way { format!("{}: {}", term_name(t), level_name(t, i)) } else { level_name(t, i) };
            listed.push((name, r.n, l));
        }
    }
    on_sheet.extend(descriptive_block(&listed, spec.alpha));

    // Verdict lines.
    for e in &r.effects {
        notes.push(verdict(&term_name(e.term), e, spec.alpha));
    }
    if r.subjects.ss == 0.0 {
        notes.push(
            "The subjects' means are all equal: there is no variation between subjects to test the intercept against, so it has no F."
                .to_string(),
        );
    }
    notes.insert(
        0,
        format!(
            "{} repeated measures ANOVA of {} subjects ({}), at the {} level:",
            if spec.two_way { "Two-way" } else { "One-way" },
            r.n,
            level_counts
                .iter()
                .zip(&names)
                .map(|(n, name)| format!("{n} levels of {name}"))
                .collect::<Vec<_>>()
                .join(", "),
            num(spec.alpha)
        ),
    );
    if spec.two_way && !spec.interaction {
        notes.push(
            "The interaction is not in the model (Origin's default). With the interaction off the error terms of A and B are those of the full design (Argos's own rule, not measured in Origin).".to_string(),
        );
    }
    if left_out > 0 {
        notes.push(format!("{left_out} rows with a missing level, subject or number were left out."));
    }
    if dropped_subjects > 0 {
        notes.push(format!(
            "{dropped_subjects} subjects without a number in every cell were left out (Argos's own rule: Origin's treatment of missing values was not measured)."
        ));
    }

    if spec.two_way && !spec.comparisons.is_empty() {
        let factors: Vec<rmmixed::Block> = [RmTerm::A, RmTerm::B]
            .into_iter()
            .flat_map(|t| spec.comparisons.iter().map(move |&m| (t, m)))
            .map(|(t, method)| {
                if method == MeansComparison::Dunnett {
                    // Dunnett's rows are "level control", as in the one-way table.
                    let control = if t == RmTerm::A { spec.control } else { spec.control_b };
                    let (df, list) = r.compare_factor_with_control(t, control, spec.comparison_alpha);
                    let labels = |c: &calc::Comparison| format!("{} {}", level_name(t, c.j), level_name(t, c.i));
                    return rmmixed::Block::new(method, term_name(t), df, list, labels);
                }
                let (df, list) = r.compare_factor(t, method, spec.comparison_alpha);
                let labels = |c: &calc::Comparison| format!("{} - {}", level_name(t, c.i), level_name(t, c.j));
                rmmixed::Block::new(method, term_name(t), df, list, labels)
            })
            .collect();
        let mut blocks = factors;
        if spec.interaction {
            blocks.extend(rmmixed::cell_blocks(spec, &names, &levels, |varies, at, method| {
                r.compare_cells(varies, at, method, spec.comparison_alpha)
            }));
        }
        rmmixed::write_comparisons(spec, blocks, &mut on_sheet, &mut notes);
        // Grouping letters of factor A and of factor B, for each method (T840); the cells get none.
        if spec.letters {
            for &method in &spec.comparisons {
                if method == MeansComparison::Dunnett {
                    notes.push(GROUPING_LETTERS_DUNNETT.to_string());
                    continue;
                }
                for t in [RmTerm::A, RmTerm::B] {
                    let (_, list) = r.compare_factor(t, method, spec.comparison_alpha);
                    let stats = r.level_stats(t, spec.alpha);
                    let means: Vec<f64> = stats.iter().map(|l| l.mean).collect();
                    let names: Vec<String> = (0..means.len()).map(|i| level_name(t, i)).collect();
                    add_letters(
                        &format!("Grouping Letters ({}): {}", method.label(), term_name(t)),
                        &names,
                        &means,
                        &cy.units,
                        &list,
                        method.label(),
                        spec.comparison_alpha,
                        &mut on_sheet,
                        &mut notes,
                    );
                }
            }
            if spec.interaction {
                notes.push("Grouping letters are not made for the cells.".to_string());
            }
        }
        if spec.comparisons.contains(&MeansComparison::Dunnett) {
            for (t, control) in [(RmTerm::A, spec.control), (RmTerm::B, spec.control_b)] {
                notes.push(format!(
                    "Dunnett: every other level of {} against the control {}; the p-values are adjusted for all {} comparisons of {} and the limits are simultaneous.",
                    term_name(t),
                    level_name(t, control),
                    level_counts[if t == RmTerm::A { 0 } else { 1 }] - 1,
                    term_name(t)
                ));
            }
            if spec.interaction {
                notes.push(
                    "Dunnett compares the levels of each factor only; the cells are not compared with it.".to_string(),
                );
            }
        }
        notes.push(format!(
            "The two-way comparisons take one error mean square, that of all the within-subjects error terms \
                 together{}, with the degrees of freedom of the compared factor's own error{}.",
            if spec.interaction { "" } else { " and of the interaction, which is not in the model" },
            if spec.interaction { " (of the interaction's error for the cells)" } else { "" }
        ));
    }

    // Means comparisons of the one-way design: one block per method, pairs in Origin's order.
    if !spec.two_way {
        for &method in &spec.comparisons {
            let list = r.compare_with_control(method, spec.control, spec.comparison_alpha);
            if list.is_empty() {
                continue;
            }
            let holm = method.is_holm();
            // Dunnett's rows are "level control", as Origin labels them.
            let dunnett = method == MeansComparison::Dunnett;
            let label: Vec<String> = list
                .iter()
                .map(|c| {
                    let (a, b) = (level_name(RmTerm::A, c.i), level_name(RmTerm::A, c.j));
                    if dunnett { format!("{b} {a}") } else { format!("{a} - {b}") }
                })
                .collect();
            let col = |f: &dyn Fn(&calc::Comparison) -> f64| list.iter().map(f).collect::<Vec<f64>>();
            let stat_name = if method == MeansComparison::Tukey { "q" } else { "t" };
            let (flags, alphas) = flags_and_alphas(&list, holm);
            on_sheet.push(label_column(&format!("{} comparison", method.label()), label));
            on_sheet.push(number_column("Difference", "", col(&|c| c.diff)));
            on_sheet.push(number_column("SE", "", col(&|c| c.se)));
            on_sheet.push(number_column("DF", "", vec![r.effects[0].rows[0].df_error; list.len()]));
            on_sheet.push(number_column(&format!("Statistic ({stat_name})"), "", col(&|c| c.stat)));
            on_sheet.push(number_column("Prob", "", col(&|c| c.p)));
            on_sheet.push(number_column("Alpha", "", alphas));
            on_sheet.push(number_column("Significant", "", flags));
            if !holm {
                on_sheet.push(number_column("LCL", "", col(&|c| c.lcl)));
                on_sheet.push(number_column("UCL", "", col(&|c| c.ucl)));
            }
            if dunnett {
                notes.push(format!(
                    "Dunnett: every other level against the control {}; the p-values are adjusted for all {} comparisons and the limits are simultaneous.",
                    level_name(RmTerm::A, spec.control),
                    list.len()
                ));
            }
            notes.push(format!(
                "{} means comparison at the {} level: {} of {} pairs significant.",
                method.label(),
                num(spec.comparison_alpha),
                list.iter().filter(|c| c.significant).count(),
                list.len()
            ));
            if spec.letters {
                if dunnett {
                    notes.push(GROUPING_LETTERS_DUNNETT.to_string());
                } else {
                    let stats = r.level_stats(RmTerm::A, spec.alpha);
                    let means: Vec<f64> = stats.iter().map(|l| l.mean).collect();
                    let names: Vec<String> = (0..means.len()).map(|i| level_name(RmTerm::A, i)).collect();
                    add_letters(
                        &format!("Grouping Letters ({})", method.label()),
                        &names,
                        &means,
                        &cy.units,
                        &list,
                        method.label(),
                        spec.comparison_alpha,
                        &mut on_sheet,
                        &mut notes,
                    );
                }
            }
        }
    }
    // The means plot of the one-way design, after everything else (T840): the level means with their standard errors.
    let mut graphs = Vec::new();
    if !spec.two_way && !spec.means_plots.is_empty() {
        let stats: Vec<calc::SampleStats> = r
            .level_stats(RmTerm::A, spec.alpha)
            .iter()
            .map(|l| calc::SampleStats { n: r.n, mean: l.mean, sd: f64::NAN, sem: l.se })
            .collect();
        let names: Vec<String> = (0..stats.len()).map(|i| level_name(RmTerm::A, i)).collect();
        let effect = term_name(RmTerm::A);
        let lines = [(effect.clone(), stats)];
        let plot = MeansPlot {
            effect: &effect,
            x_name: &effect,
            x_levels: &names,
            lines: &lines,
            errors: &spec.means_plots,
            units: &cy.units,
        };
        means_plot::add(&plot, &mut on_sheet, &mut graphs, &mut notes);
    }
    Ok(Output { table: Some(table), on_sheet, notes, plots: Vec::new(), comparison_pairs: Vec::new(), graphs })
}

/// Why `kept` complete subjects of `count` are not enough. A factor of which every subject has one level only is
/// named: it is a between-subjects factor, or the data are not of repeated measures.
fn too_few_complete(names: &[&str], entries: &[(usize, usize, usize, f64)], count: usize, kept: usize) -> String {
    let mut levels = vec![[None::<usize>; 2]; count];
    let mut several = [false; 2];
    for &(s, a, b, _) in entries {
        for (k, at) in [a, b].into_iter().enumerate() {
            several[k] |= *levels[s][k].get_or_insert(at) != at;
        }
    }
    let single: Vec<usize> = (0..names.len()).filter(|&k| !several[k]).collect();
    match single[..] {
        [] => format!(
            "only {kept} of {count} subjects have a number in every cell of the design; a repeated measures ANOVA needs at least two"
        ),
        [k] if names.len() == 2 => format!(
            "every subject has rows in only one level of {}, so no subject has a number in every cell; if it is a between-subjects factor, untick its Repeat box (--between {})",
            names[k],
            ["a", "b"][k]
        ),
        _ => format!(
            "every subject has rows in only one level of {}; a repeated measures ANOVA needs each subject in every level",
            single.iter().map(|&k| names[k]).collect::<Vec<_>>().join(" and of ")
        ),
    }
}

/// Origin marks 1 where significant and 0 where not; for the Holm methods 0 marks the first failure of the
/// step-down list and -1 the pairs after it, whose alpha is 0.
pub(super) fn flags_and_alphas(list: &[calc::Comparison], holm: bool) -> (Vec<f64>, Vec<f64>) {
    let mut failed = false;
    let flags: Vec<f64> = list
        .iter()
        .map(|c| {
            if c.significant {
                1.0
            } else if holm && failed {
                -1.0
            } else {
                failed = true;
                0.0
            }
        })
        .collect();
    let mut after_fail = false;
    let alphas = list
        .iter()
        .zip(&flags)
        .map(|(c, fl)| {
            if holm && after_fail {
                0.0
            } else {
                after_fail = *fl == 0.0;
                c.alpha
            }
        })
        .collect();
    (flags, alphas)
}

/// The multivariate tests of the named effects that have them.
pub(super) fn multivariate_block(effects: &[(String, &calc::RmEffect)]) -> Vec<SheetColumn> {
    let mut source = Vec::new();
    let mut cols: [Vec<f64>; 5] = Default::default();
    for (effect, e) in effects {
        let Some(m) = e.multivariate else { continue };
        for (name, value, test) in m.tests() {
            source.push(format!("{effect} ({name})"));
            for (c, x) in cols.iter_mut().zip([value, test.f, test.df, test.df_error, test.p]) {
                c.push(x);
            }
        }
    }
    if source.is_empty() {
        return Vec::new();
    }
    let mut out = vec![label_column("Multivariate Tests", source)];
    for (name, c) in ["Value", "F Value", "DF", "Error DF", "Prob>F"].into_iter().zip(cols) {
        out.push(number_column(name, "", c));
    }
    out
}

/// Mauchly's test and the epsilons of the effects with at least two contrasts.
pub(super) fn mauchly_block(effects: &[(String, &calc::RmEffect)]) -> Vec<SheetColumn> {
    let sph: Vec<_> = effects.iter().filter_map(|(n, e)| e.sphericity.map(|s| (n.clone(), s))).collect();
    if sph.is_empty() {
        return Vec::new();
    }
    let col = |f: &dyn Fn(&calc::RmSphericity) -> f64| sph.iter().map(|(_, s)| f(s)).collect::<Vec<f64>>();
    vec![
        label_column("Mauchly's Test of Sphericity", sph.iter().map(|(n, _)| n.clone()).collect()),
        number_column("Mauchly's W", "", col(&|s| s.w)),
        number_column("Chi-Square", "", col(&|s| s.chi_sq)),
        number_column("DF", "", col(&|s| s.df)),
        number_column("Prob>ChiSq", "", col(&|s| s.p)),
        number_column("Epsilon (Greenhouse-Geisser)", "", col(&|s| s.greenhouse_geisser)),
        number_column("Epsilon (Huynh-Feldt)", "", col(&|s| s.huynh_feldt)),
        number_column("Epsilon (Lower-bound)", "", col(&|s| s.lower_bound)),
    ]
}

/// The descriptive statistics of `listed` (name, number of subjects, statistics).
pub(super) fn descriptive_block(listed: &[(String, usize, calc::RmLevel)], alpha: f64) -> Vec<SheetColumn> {
    if listed.is_empty() {
        return Vec::new();
    }
    let col = |f: &dyn Fn(&calc::RmLevel) -> f64| listed.iter().map(|l| f(&l.2)).collect::<Vec<f64>>();
    let pct = num(100.0 * (1.0 - alpha));
    vec![
        label_column("Descriptive Statistics", listed.iter().map(|l| l.0.clone()).collect()),
        number_column("N", "", listed.iter().map(|l| l.1 as f64).collect()),
        number_column("Mean", "", col(&|l| l.mean)),
        number_column("SE", "", col(&|l| l.se)),
        number_column(&format!("Lower {pct}% CL"), "", col(&|l| l.lcl)),
        number_column(&format!("Upper {pct}% CL"), "", col(&|l| l.ucl)),
    ]
}

/// The line of the report about one within effect.
pub(super) fn verdict(name: &str, e: &calc::RmEffect, alpha: f64) -> String {
    let a = &e.rows[0];
    if a.f.is_nan() {
        return format!("{name}: no F, the effect and its error are both zero.");
    }
    let mut line = format!(
        "{name}: F({}, {}) = {}, p = {} ({}",
        num(a.df),
        num(a.df_error),
        num(a.f),
        num(a.p),
        if a.p < alpha { "significant" } else { "not significant" }
    );
    match e.sphericity {
        Some(s) if s.p < alpha => line.push_str(&format!(
            "; sphericity is rejected by Mauchly's test (p = {}), see the Greenhouse-Geisser row: p = {}",
            num(s.p),
            num(e.rows[1].p)
        )),
        Some(s) if s.p.is_nan() => line.push_str(&format!(
            "; Mauchly's test of sphericity cannot be made (too few subjects, or dependent levels), see the \
             Greenhouse-Geisser row: p = {}",
            num(e.rows[1].p)
        )),
        Some(s) => line.push_str(&format!("; Mauchly's test of sphericity p = {}", num(s.p))),
        None => {}
    }
    line.push(')');
    if a.f.is_infinite() {
        line.push_str(". F is infinite because its error is zero: every subject shows the same differences");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one-way run of Origin: 8 subjects by 4 levels, laid out as indexed rows (level, data, subject).
    const ROWS: [[f64; 4]; 8] = [
        [22.5244, 23.5244, 24.5244, 25.5244],
        [18.138, 19.677, 22.5219, 24.6265],
        [17.0564, 21.0059, 19.8137, 22.3672],
        [23.5919, 22.9043, 26.4075, 24.4996],
        [19.4001, 19.1614, 18.8032, 21.3784],
        [20.3396, 22.2064, 23.9391, 25.4933],
        [21.2722, 21.8676, 23.4055, 25.5475],
        [15.6833, 19.3813, 19.8708, 19.163],
    ];

    fn project(two_way: bool) -> (Project, Vec<ColumnId>) {
        let mut p = Project::new();
        let book = p.add_workbook("rm");
        let (mut a, mut b, mut y, mut s) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (subject, row) in ROWS.iter().enumerate() {
            for (level, v) in row.iter().enumerate() {
                if two_way {
                    // 2 x 2: levels (0,1) x (0,1) from the four numbers; shuffled order within a subject.
                    a.push(format!("a{}", level / 2));
                    b.push(format!("b{}", level % 2));
                } else {
                    a.push(format!("L{level}"));
                }
                y.push(*v);
                s.push(format!("S{subject}"));
            }
        }
        let text = |v: Vec<String>| ColumnData::text(v);
        let mut ids = vec![p.add_column(book, 0, Designation::Y, text(a)).unwrap()];
        if two_way {
            ids.push(p.add_column(book, 0, Designation::Y, text(b)).unwrap());
        }
        ids.push(p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap());
        ids.push(p.add_column(book, 0, Designation::Y, text(s)).unwrap());
        (p, ids)
    }

    fn run(p: &mut Project, ids: &[ColumnId], spec: RmAnovaSpec) -> Result<Report, AnalysisError> {
        p.analyze(&Request { columns: ids.to_vec(), rows: RowRange::All, tool: Tool::RmAnova(spec) })
    }

    #[test]
    fn one_way_gives_origin_s_within_and_between_tables() {
        let (mut p, ids) = project(false);
        let r = run(&mut p, &ids, RmAnovaSpec::new(false)).unwrap();
        assert!(
            r.message.contains("One-way repeated measures ANOVA") && r.message.contains("ANOVAOneWayRM1"),
            "{}",
            r.message
        );
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let col = |name: &str| ws.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
        // The columns of the within-subjects block follow its label column.
        let start = ws.columns.iter().position(|c| c.long_name == "Within Subjects").unwrap();
        let within =
            |name: &str| ws.columns[start..].iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
        let ss = within("Sum of Squares");
        // The within block comes first: factor and error under the four ways, then the between block.
        assert!((ss[0] - 64.39032).abs() < 1e-5 && (ss[1] - 28.76007).abs() < 1e-5, "{ss:?}");
        let df = within("DF");
        let want = [3.0, 21.0, 2.89097, 20.23682, 3.0, 21.0, 1.0, 7.0];
        assert!(df[..8].iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-5), "{df:?}");
        let f = within("F Value");
        assert!((f[0] - 15.67215).abs() < 1e-4);
        let names: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert!(names.contains(&"Multivariate Tests") && names.contains(&"Mauchly's Test of Sphericity"));
        assert!(names.contains(&"Descriptive Statistics") && names.contains(&"Tukey comparison"));
        let tukey = col("Statistic (q)");
        assert!((tukey[0] - 3.54149).abs() < 1e-4 && tukey.len() == 6);
        let t = r.table.unwrap();
        assert_eq!(t.rows[0].0, "Intercept");
        assert!((t.rows[0].1[3] - 804.75036).abs() < 1e-3);
    }

    #[test]
    fn two_way_has_one_error_term_per_effect_and_dunnett_is_refused() {
        let (mut p, ids) = project(true);
        let mut spec = RmAnovaSpec::new(true);
        spec.interaction = true;
        let r = run(&mut p, &ids, spec.clone()).unwrap();
        assert!(r.message.contains("ANOVATwoWayRM1"));
        let t = r.table.unwrap();
        let names: Vec<&str> = t.rows.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names.len(), 2 + 2 * 3, "{names:?}");
        assert!(names.iter().any(|n| n.starts_with("Error(") && n.contains('*')));
        // Dunnett's test compares the levels of A and of B with their controls: one 'Dunnett comparison' block per
        // factor, no block of the cells, and the note in place of the letters. Its p-values are those of the
        // unadjusted test of the two-level factor (the same error mean square and degrees of freedom).
        spec.comparisons = vec![MeansComparison::Dunnett, MeansComparison::FisherLsd];
        spec.letters = true;
        let r = run(&mut p, &ids, spec.clone()).unwrap();
        let notes = r.notes.join("\n");
        assert!(notes.contains("Dunnett: every other level of") && notes.contains("Grouping letters need"), "{notes}");
        assert!(notes.contains("Dunnett compares the levels of each factor only"), "{notes}");
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let heads: Vec<String> = ws.columns.iter().map(|c| c.long_name.clone()).collect();
        let dunnett: Vec<usize> = (0..heads.len()).filter(|&i| heads[i].starts_with("Dunnett comparison: ")).collect();
        assert_eq!(dunnett.len(), 2, "{heads:?}");
        assert!(!heads.iter().any(|h| h.starts_with("Dunnett") && h.contains("within")), "{heads:?}");
        for &i in &dunnett {
            let factor = &heads[i]["Dunnett comparison: ".len()..];
            let lsd = (0..heads.len())
                .find(|&j| !heads[j].starts_with("Dunnett") && heads[j].ends_with(&format!("comparison: {factor}")))
                .unwrap();
            assert_eq!(heads[i + 6], "Prob");
            assert_eq!(heads[lsd + 6], "Prob");
            let (d, l) = (ws.columns[i + 6].numeric().unwrap(), ws.columns[lsd + 6].numeric().unwrap());
            assert_eq!(d.len(), 1);
            assert!((d[0] - l[0]).abs() < 1e-6, "{factor}: {d:?} vs {l:?}");
        }
        // The control of B is counted in its own levels: a level past them is refused, and so is any Dunnett
        // with the mixed design.
        spec.control_b = 2;
        let e = run(&mut p, &ids, spec.clone()).unwrap_err();
        assert!(e.to_string().contains("factor B"), "{e}");
        spec.control_b = 0;
        spec.between = Some(RmTerm::A);
        let e = run(&mut p, &ids, spec.clone()).unwrap_err();
        assert!(e.to_string().contains("mixed design"), "{e}");
        spec.between = None;
        spec.comparisons = vec![MeansComparison::FisherLsd];
        // Interactions off: no A*B rows.
        let r = run(&mut p, &ids, RmAnovaSpec::new(true)).unwrap();
        assert_eq!(r.table.unwrap().rows.len(), 2 + 2 * 2);
    }

    #[test]
    fn bad_input_is_reported() {
        let (mut p, ids) = project(false);
        assert!(run(&mut p, &ids[..2], RmAnovaSpec::new(false)).is_err());
        let mut dun = RmAnovaSpec::new(false);
        dun.comparisons = vec![MeansComparison::Dunnett];
        dun.control = 4;
        assert!(run(&mut p, &ids, dun).is_err());
        let mut inter = RmAnovaSpec::new(false);
        inter.interaction = true;
        assert!(run(&mut p, &ids, inter).is_err());
        // Data must be numeric.
        let swapped = [ids[0], ids[2], ids[1]];
        assert!(run(&mut p, &swapped, RmAnovaSpec::new(false)).is_err());
        // A repeated number in one cell.
        let book = p.add_workbook("dup");
        let a = p
            .add_column(book, 0, Designation::Y, ColumnData::text(vec!["x".into(), "x".into(), "y".into(), "y".into()]))
            .unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let s = p.add_column(book, 0, Designation::Y, ColumnData::text(vec!["s".into(); 4])).unwrap();
        assert!(run(&mut p, &[a, y, s], RmAnovaSpec::new(false)).is_err());
        let rows = Request {
            columns: ids.clone(),
            rows: RowRange::XBetween(0.0, 1.0),
            tool: Tool::RmAnova(RmAnovaSpec::new(false)),
        };
        assert!(p.analyze(&rows).is_err());
        // A unique-per-row "level" column is refused, not allocated.
        let n = 500;
        let book = p.add_workbook("ids");
        let lv =
            p.add_column(book, 0, Designation::Y, ColumnData::text((0..n).map(|i| format!("l{i}")).collect())).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric((0..n).map(|i| i as f64).collect())).unwrap();
        let s =
            p.add_column(book, 0, Designation::Y, ColumnData::text((0..n).map(|i| format!("s{i}")).collect())).unwrap();
        let e = run(&mut p, &[lv, y, s], RmAnovaSpec::new(false)).unwrap_err();
        assert!(e.to_string().contains("more than"), "{e}");
    }

    #[test]
    fn the_control_levels_follow_the_row_range() {
        let mut p = Project::new();
        let book = p.add_workbook("rows");
        let level = ["ctrl", "drugA", "placebo", "drugB", "ctrl"].map(String::from).to_vec();
        let lv = p.add_column(book, 0, Designation::Y, ColumnData::text(level)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let sheet = &p.workbook(book).unwrap().sheets[0];
        let names = |rows| level_names(sheet, lv, y, rows);
        assert_eq!(names(RowRange::All), ["ctrl", "drugA", "placebo", "drugB"]);
        assert_eq!(names(RowRange::Rows(3, 5)), ["placebo", "drugB"]);
        // Ranges the analysis refuses have no levels.
        assert!(names(RowRange::Rows(3, 2)).is_empty());
        assert!(names(RowRange::Rows(9, 12)).is_empty());
        assert!(names(RowRange::XBetween(0.0, 1.0)).is_empty());
    }

    #[test]
    fn subjects_missing_a_cell_are_left_out_with_a_note() {
        let (mut p, ids) = project(false);
        // Row range that cuts the last subject short: 3 numbers of 4.
        let req =
            Request { columns: ids.clone(), rows: RowRange::Rows(1, 31), tool: Tool::RmAnova(RmAnovaSpec::new(false)) };
        let r = p.analyze(&req).unwrap();
        assert!(r.notes.iter().any(|n| n.contains("1 subjects without a number")), "{:?}", r.notes);
    }

    #[test]
    fn a_subject_of_blanks_is_no_subject() {
        let (mut p, ids) = project(false);
        let subjects = ids[ids.len() - 1];
        let mut table = |name: &str| {
            let ColumnData::Text(v) = &mut p.column_mut(subjects).unwrap().data else { unreachable!() };
            std::sync::Arc::make_mut(v)[0] = name.to_string();
            run(&mut p, &ids, RmAnovaSpec::new(false)).map(|r| format!("{:?}", r.table.map(|t| t.rows))).unwrap()
        };
        assert_eq!(table("  "), table(""));
    }

    #[test]
    fn masked_data_cells_are_left_out() {
        // T253: as the other tools, a masked cell is a missing value.
        let (mut p, ids) = project(false);
        let data = ids[ids.len() - 2];
        let table =
            |p: &mut Project| format!("{:?}", run(p, &ids, RmAnovaSpec::new(false)).map(|r| r.table.map(|t| t.rows)));
        let all = table(&mut p);
        let mut gone = p.clone();
        gone.column_mut(data).unwrap().numeric_mut().unwrap()[0] = f64::NAN;
        let want = table(&mut gone);
        assert_ne!(all, want);
        p.column_mut(data).unwrap().mask.insert(0);
        assert_eq!(table(&mut p), want);
        // T254: a masked factor (subject) cell leaves its row out too.
        let mut level = p.clone();
        level.column_mut(ids[ids.len() - 1]).unwrap().mask.insert(0);
        level.column_mut(data).unwrap().mask.clear();
        assert_eq!(table(&mut level), want, "a masked level cell is left out");
    }
}
