//! What the nonparametric tests share (T791): indexed input turned into the groups the tests take, and the blocks of
//! pairwise comparisons (Dunn, Nemenyi) of Kruskal-Wallis, the median test and Friedman.

use std::collections::HashMap;

use argos_calc::{PAdjust, RankPair};

use super::anova_extras::MAX_COMPARED_LEVELS;
use super::statistics::{Output, cell_left_out, label_column, num, number_column, shown_level};
use super::*;

/// The treatments of indexed Friedman data (factor, data, subject) as inputs like a column per treatment, one number per
/// subject, both in the order their levels first appear; and the refusal of a design that is not balanced.
pub(super) fn indexed_blocks<'a>(
    sheet: &'a Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Vec<Input<'a>>, AnalysisError> {
    let bad = |m: String| AnalysisError::BadOption(m);
    let &[factor, data, subject] = columns else {
        return Err(bad(format!(
            "the Friedman ANOVA with indexed data needs three columns (factor, data, subject), {} were chosen",
            columns.len()
        )));
    };
    if factor == data || factor == subject || data == subject {
        return Err(bad("choose three different columns for the factor, the data and the subject".into()));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let (cf, cy, cs) = (column(factor)?, column(data)?, column(subject)?);
    let ys = sheet.values_of(cy).ok_or_else(|| AnalysisError::NotNumeric(cy.short_name.clone()))?;
    let len = cf.data.len().max(cs.data.len()).max(ys.len());
    if len == 0 {
        return Err(AnalysisError::Empty(cy.short_name.clone()));
    }
    let (first, last) = match rows {
        RowRange::All => (0, len - 1),
        RowRange::Rows(..) => resolve_rows(rows, &cy.short_name, &[], len)?,
        RowRange::XBetween(..) => {
            return Err(bad("indexed data has no X column to limit; choose rows with a row range".into()));
        }
    };
    // Levels in the order they appear (names differing only in case are one level), and the number of each
    // (treatment, subject). Subjects are read as the repeated measures test reads them: trimmed, a blank cell is none.
    let mut treatments = crate::indexed::FactorLevels::default();
    let mut subjects: (Vec<String>, HashMap<String, usize>) = Default::default();
    let index = |set: &mut (Vec<String>, HashMap<String, usize>), name: String| {
        *set.1.entry(name.clone()).or_insert_with(|| {
            set.0.push(name);
            set.0.len() - 1
        })
    };
    let mut cells: HashMap<(usize, usize), f64> = HashMap::new();
    for row in first..=last.min(len - 1) {
        if !sheet.analysis_includes_row(row) {
            continue;
        }
        let value = ys.get(row).copied().unwrap_or(f64::NAN);
        let level = shown_level(sheet, cf, row);
        let who = crate::indexed::level_text(cs, row).filter(|s| !s.is_empty() && !cell_left_out(sheet, cs, row));
        if level.is_none() && who.is_none() && value.is_nan() {
            continue;
        }
        let (Some(level), Some(who), false) = (level, who, value.is_nan()) else {
            return Err(bad(format!(
                "the Friedman ANOVA needs a balanced design: row {} lacks a factor level, a subject or a number",
                row + 1
            )));
        };
        let (t, s) = (treatments.index(&level), index(&mut subjects, who));
        if cells.insert((t, s), value).is_some() {
            return Err(bad(format!(
                "the Friedman ANOVA needs a balanced design: subject {} has more than one number for {}",
                subjects.0[s], treatments.names[t]
            )));
        }
    }
    let (k, n) = (treatments.names.len(), subjects.0.len());
    if k < 2 {
        return Err(bad("the Friedman ANOVA needs at least two levels of the factor".into()));
    }
    if n < 2 {
        return Err(bad("the Friedman ANOVA needs at least two subjects".into()));
    }
    if cells.len() != k.saturating_mul(n) {
        // The search stops at the first gap, so it takes at most one step more than there are numbers.
        let (t, s) = (0..k)
            .flat_map(|t| (0..n).map(move |s| (t, s)))
            .find(|key| !cells.contains_key(key))
            .expect("fewer numbers than cells");
        return Err(bad(format!(
            "the Friedman ANOVA needs a balanced design: subject {} has no number for {}",
            subjects.0[s], treatments.names[t]
        )));
    }
    Ok(treatments
        .names
        .into_iter()
        .enumerate()
        .map(|(t, level)| super::anova_extras::level_input(cy, level, (0..n).map(|s| cells[&(t, s)]).collect()))
        .collect())
}

/// Refuses the comparisons of too many groups, or a level that is not one.
pub(super) fn check(comparisons: &RankComparisons, wanted: bool, groups: usize) -> Result<(), AnalysisError> {
    if !wanted {
        return Ok(());
    }
    super::statistics::check_alpha(comparisons.alpha)?;
    if groups > MAX_COMPARED_LEVELS {
        return Err(AnalysisError::BadOption(format!(
            "at most {MAX_COMPARED_LEVELS} groups are compared pair by pair, there are {groups} (is a column of IDs or \
             continuous numbers used as a factor?)"
        )));
    }
    Ok(())
}

/// One block of comparisons on the result sheet and in the notes: Dunn's test with `adjust`, or (`adjust` none of the
/// Dunn kind: `None`) the Nemenyi test. The rows are "later earlier" and the differences later minus earlier, as in the
/// ANOVA's comparisons; the pairs go to [`Output::comparison_pairs`] for the Multiple Comparisons Plot.
pub(super) fn add_block(
    out: &mut Output,
    inputs: &[Input<'_>],
    pairs: &[RankPair],
    adjust: Option<PAdjust>,
    alpha: f64,
) {
    let title = if adjust.is_some() { "Dunn" } else { "Nemenyi" };
    let labels: Vec<String> = pairs.iter().map(|c| format!("{} {}", inputs[c.j].name, inputs[c.i].name)).collect();
    let values = |f: fn(&RankPair) -> f64| pairs.iter().map(f).collect::<Vec<f64>>();
    out.on_sheet.push(label_column(&format!("{title} comparison"), labels.clone()));
    out.on_sheet.push(number_column("MeanRankDiff", "", values(|c| c.diff)));
    out.on_sheet.push(number_column("SE", "", values(|c| c.se)));
    out.on_sheet.push(number_column(if adjust.is_some() { "Z Value" } else { "q Value" }, "", values(|c| c.stat)));
    out.on_sheet.push(number_column("Prob", "", values(|c| c.p_adjusted)));
    if adjust.is_some() {
        out.on_sheet.push(number_column("Unadjusted Prob", "", values(|c| c.p)));
    }
    out.on_sheet.push(number_column(
        "Sig",
        "",
        pairs.iter().map(|c| f64::from(u8::from(c.p_adjusted < alpha))).collect(),
    ));
    let many = pairs.len();
    let how = match adjust {
        Some(PAdjust::None) => format!("Dunn's test of the {many} pairs (p-values not adjusted for their number)"),
        Some(a) => format!("Dunn's test of the {many} pairs (p-values adjusted by {})", a.label()),
        None => format!("Nemenyi test of the {many} pairs (studentized range, p-values for all pairs together)"),
    };
    out.notes.push(format!("{how} at the {} level:", num(alpha)));
    for (label, c) in labels.iter().zip(pairs) {
        out.notes.push(format!(
            "  {label}: mean rank difference {}, p = {}, {}",
            num(c.diff),
            num(c.p_adjusted),
            if c.p_adjusted < alpha { "significant" } else { "not significant" }
        ));
    }
    out.comparison_pairs = pairs.iter().map(|c| (c.i, c.j)).collect();
}
