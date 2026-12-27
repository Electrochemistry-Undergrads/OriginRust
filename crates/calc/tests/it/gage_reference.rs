//! The gage studies on our own synthetic balanced data (tools/gage-ref.py, seeded) against the reference values that the
//! script computes with statsmodels (anova_lm, OLS), scipy and the component formulas of OriginLab's published algorithm.
//! The numbers in `tests/data/gage/reference.txt` never come from Argos.

use argos_calc::gage::{
    GageOptions, GageRow, LinearityOptions, RepeatabilityMethod, Type1Options, crossed_anova, crossed_xbar_r,
    linearity, nested_anova, type1,
};
use std::collections::HashMap;

const REFERENCE: &str = include_str!("../data/gage/reference.txt");
const CROSSED_NOINT: &str = include_str!("../data/gage/crossed_noint.csv");
const CROSSED_INT: &str = include_str!("../data/gage/crossed_int.csv");
const NESTED: &str = include_str!("../data/gage/nested.csv");
const TYPE1: &str = include_str!("../data/gage/type1.csv");
const LINEARITY: &str = include_str!("../data/gage/linearity.csv");

fn reference() -> HashMap<String, f64> {
    REFERENCE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let mut it = l.split_whitespace();
            (it.next().unwrap().to_string(), it.next().unwrap().parse::<f64>().unwrap())
        })
        .collect()
}

/// The columns of a CSV with a header line, as numbers.
fn columns(text: &str) -> Vec<Vec<f64>> {
    let rows: Vec<Vec<f64>> = text
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split(',').map(|v| v.trim().parse::<f64>().unwrap()).collect())
        .collect();
    (0..rows[0].len()).map(|c| rows.iter().map(|r| r[c]).collect()).collect()
}

/// Part and operator numbers from 1-based columns, as indices.
fn indices(col: &[f64]) -> Vec<usize> {
    col.iter().map(|v| *v as usize - 1).collect()
}

fn rel(got: f64, want: f64, what: &str) {
    let tol = 1e-8 * want.abs().max(1e-12);
    assert!((got - want).abs() <= tol, "{what}: got {got}, reference {want}");
}

/// A p-value: compared on the absolute scale (the tiny ones are not known to relative digits).
fn pval(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() <= 1e-9, "{what}: got {got}, reference {want}");
}

fn row<'a>(rows: &'a [GageRow], name: &str) -> &'a GageRow {
    rows.iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no row {name}"))
}

fn tolerance20() -> GageOptions {
    GageOptions { tolerance: Some(20.0), ..GageOptions::default() }
}

fn check_crossed_anova(data: &str, prefix: &str, kept: bool) {
    let refs = reference();
    let r = |k: &str| refs[&format!("{prefix}.{k}")];
    let cols = columns(data);
    let (part, op, y) = (indices(&cols[0]), indices(&cols[1]), &cols[2]);
    let c = crossed_anova(&part, &op, y, &tolerance20()).unwrap();
    assert_eq!(c.interaction_kept, kept, "{prefix}: interaction decision");
    assert_eq!(c.interaction_kept, r("interaction_kept") == 1.0);
    let all = c.all_terms.as_ref().unwrap();
    rel(all.part.ss, r("ss_part"), "SS Part");
    rel(all.operator.ss, r("ss_operator"), "SS Operator");
    rel(all.interaction.unwrap().ss, r("ss_part_operator"), "SS Part*Operator");
    rel(all.repeatability.ss, r("ss_repeatability"), "SS Repeatability");
    pval(all.interaction.unwrap().p, r("p_part_operator"), "p Part*Operator");
    pval(all.part.p, r("p_part"), "p Part");
    pval(all.operator.p, r("p_operator"), "p Operator");
    if !kept {
        let used = c.for_gage.as_ref().unwrap();
        rel(used.part.f, r("f_part_reduced"), "F Part, reduced");
        rel(used.operator.f, r("f_operator_reduced"), "F Operator, reduced");
    } else {
        rel(all.interaction.unwrap().f, r("f_part_operator"), "F Part*Operator");
    }
    let t = &c.table.rows;
    rel(row(t, "Total Gage R&R").varcomp, r("varcomp.total_gage"), "VarComp Total Gage R&R");
    rel(row(t, "Repeatability").varcomp, r("varcomp.repeatability"), "VarComp Repeatability");
    rel(row(t, "Reproducibility").varcomp, r("varcomp.reproducibility"), "VarComp Reproducibility");
    rel(row(t, "Part-To-Part").varcomp, r("varcomp.part"), "VarComp Part-To-Part");
    rel(row(t, "Total Variation").varcomp, r("varcomp.total"), "VarComp Total Variation");
    let g = row(t, "Total Gage R&R");
    rel(g.stddev, r("stddev.total_gage"), "StdDev Total Gage R&R");
    rel(g.study_var, r("study_var.total_gage"), "Study Var Total Gage R&R");
    rel(g.study_pct.unwrap(), r("study_pct.total_gage"), "%Study Var Total Gage R&R");
    rel(g.pct_tolerance.unwrap(), r("pct_tolerance.total_gage"), "%Tolerance Total Gage R&R");
    rel(g.contribution.unwrap(), r("contribution.total_gage"), "%Contribution Total Gage R&R");
    assert_eq!(c.table.distinct_categories.map(f64::from), Some(r("ndc")));
}

#[test]
fn crossed_without_interaction_matches_the_reference() {
    check_crossed_anova(CROSSED_NOINT, "crossed_noint", false);
}

#[test]
fn crossed_with_interaction_matches_the_reference() {
    check_crossed_anova(CROSSED_INT, "crossed_int", true);
}

#[test]
fn crossed_xbar_r_matches_the_reference() {
    for (data, prefix) in [(CROSSED_NOINT, "crossed_noint"), (CROSSED_INT, "crossed_int")] {
        let refs = reference();
        let r = |k: &str| refs[&format!("{prefix}.xbar_r.{k}")];
        let cols = columns(data);
        let c = crossed_xbar_r(&indices(&cols[0]), &indices(&cols[1]), &cols[2], &tolerance20()).unwrap();
        let t = &c.table.rows;
        rel(row(t, "Repeatability").stddev, r("sd_repeatability"), "Xbar-R StdDev Repeatability");
        rel(row(t, "Reproducibility").stddev, r("sd_reproducibility"), "Xbar-R StdDev Reproducibility");
        rel(row(t, "Part-To-Part").stddev, r("sd_part"), "Xbar-R StdDev Part-To-Part");
        let g = row(t, "Total Gage R&R");
        rel(g.study_var, r("study_var.total_gage"), "Xbar-R Study Var");
        rel(g.study_pct.unwrap(), r("study_pct.total_gage"), "Xbar-R %Study Var");
        rel(g.pct_tolerance.unwrap(), r("pct_tolerance.total_gage"), "Xbar-R %Tolerance");
    }
}

#[test]
fn nested_matches_the_reference() {
    let refs = reference();
    let r = |k: &str| refs[&format!("nested.{k}")];
    let cols = columns(NESTED);
    let n = nested_anova(&indices(&cols[0]), &indices(&cols[1]), &cols[2], &GageOptions::default()).unwrap();
    rel(n.anova.operator.ss, r("ss_operator"), "SS Operator");
    rel(n.anova.part.ss, r("ss_part_operator"), "SS Part(Operator)");
    rel(n.anova.repeatability.ss, r("ss_repeatability"), "SS Repeatability");
    pval(n.anova.operator.p, r("p_operator"), "p Operator");
    let t = &n.table.rows;
    rel(row(t, "Total Gage R&R").varcomp, r("varcomp.total_gage"), "Nested VarComp Total Gage R&R");
    rel(row(t, "Part-To-Part").varcomp, r("varcomp.part"), "Nested VarComp Part-To-Part");
    rel(row(t, "Total Variation").varcomp, r("varcomp.total"), "Nested VarComp Total Variation");
    rel(row(t, "Total Gage R&R").contribution.unwrap(), r("contribution.total_gage"), "Nested %Contribution");
    rel(row(t, "Total Gage R&R").study_var, r("study_var.total_gage"), "Nested Study Var");
}

#[test]
fn type1_matches_the_reference() {
    let refs = reference();
    let r = |k: &str| refs[&format!("type1.{k}")];
    let values = columns(TYPE1).remove(0);
    let o = Type1Options { tolerance: Some(0.1), ..Type1Options::default() };
    let t = type1(&values, 5.0, &o).unwrap();
    rel(t.n as f64, r("n"), "n");
    rel(t.mean, r("mean"), "mean");
    rel(t.sd, r("sd"), "sd");
    rel(t.bias, r("bias"), "bias");
    rel(t.t, r("t"), "t");
    pval(t.p, r("p"), "p");
    rel(t.cg.unwrap(), r("cg"), "Cg");
    rel(t.cgk.unwrap(), r("cgk"), "Cgk");
    rel(t.pct_var_repeatability.unwrap(), r("pct_var_repeatability"), "%Var (Repeatability)");
    rel(t.pct_var_bias.unwrap(), r("pct_var_bias"), "%Var (Repeatability and Bias)");
}

#[test]
fn linearity_matches_the_reference() {
    let refs = reference();
    let r = |k: &str| refs[&format!("lin.{k}")];
    let cols = columns(LINEARITY);
    let o = LinearityOptions { process_variation: Some(0.083), method: RepeatabilityMethod::SampleSd };
    let l = linearity(&indices(&cols[0]), &cols[1], &cols[2], &o).unwrap();
    rel(l.slope, r("slope"), "slope");
    rel(l.intercept, r("intercept"), "intercept");
    rel(l.slope_se, r("slope_se"), "slope SE");
    pval(l.slope_p, r("slope_p"), "slope p");
    rel(l.s, r("s"), "S");
    rel(l.r_squared, r("r_squared"), "R-squared");
    rel(l.average.bias, r("average_bias"), "average bias");
    rel(l.linearity.unwrap(), r("linearity_pv083"), "Linearity");
    rel(l.pct_linearity.unwrap(), r("pct_linearity"), "%Linearity");
}
