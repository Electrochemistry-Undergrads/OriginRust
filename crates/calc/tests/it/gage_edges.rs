//! Edge cases of the gage studies: layouts that are refused (with the reason), missing values, one operator, one trial,
//! equal measurements, huge and tiny values, two parts and 200 parts, row order, negative components, the historical SD,
//! the tolerance left out, the resolution rule and the sample range method.

use argos_calc::gage::{
    GageError, GageOptions, GageRow, LinearityOptions, RepeatabilityMethod, Resolution, Type1Options, crossed_anova,
    crossed_components_from_ms, crossed_xbar_r, d2_star, linearity, nested_anova, type1, type1_from_stats,
};

/// A balanced crossed study of `r` parts, `s` operators and `t` trials with a deterministic spread.
fn crossed(r: usize, s: usize, t: usize) -> (Vec<usize>, Vec<usize>, Vec<f64>) {
    let (mut part, mut op, mut y) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..r {
        for j in 0..s {
            for k in 0..t {
                let v =
                    10.0 + 2.0 * (i as f64 * 0.7).sin() + 0.4 * j as f64 + 0.1 * ((i * 7 + j * 3 + k * 5) % 11) as f64;
                part.push(i);
                op.push(j);
                y.push(v);
            }
        }
    }
    (part, op, y)
}

fn row<'a>(rows: &'a [GageRow], name: &str) -> &'a GageRow {
    rows.iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no row {name}"))
}

fn no_nan(rows: &[GageRow]) {
    for r in rows {
        assert!(r.varcomp.is_finite() && r.stddev.is_finite() && r.study_var.is_finite(), "{}", r.name);
    }
}

#[test]
fn refuses_an_unbalanced_design_with_the_counts() {
    let (mut p, mut o, mut y) = crossed(4, 2, 3);
    p.pop();
    o.pop();
    y.pop();
    match crossed_anova(&p, &o, &y, &GageOptions::default()) {
        Err(GageError::Unbalanced { least: 2, most: 3 }) => {}
        other => panic!("expected Unbalanced, got {other:?}"),
    }
}

#[test]
fn refuses_an_empty_cell_and_says_which() {
    let (p, o, y) = crossed(4, 2, 3);
    let keep: Vec<usize> = (0..y.len()).filter(|k| !(p[*k] == 1 && o[*k] == 1)).collect();
    let pick = |v: &Vec<usize>| keep.iter().map(|k| v[*k]).collect::<Vec<usize>>();
    let yk: Vec<f64> = keep.iter().map(|k| y[*k]).collect();
    match crossed_anova(&pick(&p), &pick(&o), &yk, &GageOptions::default()) {
        Err(GageError::EmptyCell { part: 1, operator: 1 }) => {}
        other => panic!("expected EmptyCell, got {other:?}"),
    }
    let msg = GageError::EmptyCell { part: 1, operator: 1 }.to_string();
    assert!(msg.contains("part 2") && msg.contains("operator 2"), "{msg}");
}

#[test]
fn refuses_one_operator_and_one_trial() {
    let (p, o, y) = crossed(6, 1, 3);
    assert_eq!(crossed_anova(&p, &o, &y, &GageOptions::default()).unwrap_err(), GageError::TooFewOperators);
    let (p, o, y) = crossed(6, 2, 1);
    assert_eq!(crossed_anova(&p, &o, &y, &GageOptions::default()).unwrap_err(), GageError::NoRepeats);
    assert_eq!(crossed_xbar_r(&p, &o, &y, &GageOptions::default()).unwrap_err(), GageError::NoRepeats);
}

#[test]
fn refuses_equal_measurements_and_missing_values() {
    let (p, o, mut y) = crossed(4, 2, 3);
    for v in y.iter_mut() {
        *v = 1.0;
    }
    assert_eq!(crossed_anova(&p, &o, &y, &GageOptions::default()).unwrap_err(), GageError::Flat);
    // Equal up to rounding (one ulp apart at 1e6) is still no variation.
    let big: Vec<f64> = (0..y.len()).map(|k| if k % 2 == 0 { 1e6 } else { 1e6 + 1.2e-10 }).collect();
    assert_eq!(crossed_anova(&p, &o, &big, &GageOptions::default()).unwrap_err(), GageError::Flat);
    let (p, o, mut y) = crossed(4, 2, 3);
    y[5] = f64::NAN;
    assert_eq!(crossed_anova(&p, &o, &y, &GageOptions::default()).unwrap_err(), GageError::Missing);
    assert!(type1(&[1.0, 1.0, 1.0], 1.0, &Type1Options::default()).is_err());
}

#[test]
fn row_order_does_not_change_the_table() {
    let (p, o, y) = crossed(5, 3, 3);
    let a = crossed_anova(&p, &o, &y, &GageOptions::default()).unwrap();
    let rev = |v: &Vec<usize>| v.iter().rev().copied().collect::<Vec<usize>>();
    let yr: Vec<f64> = y.iter().rev().copied().collect();
    let b = crossed_anova(&rev(&p), &rev(&o), &yr, &GageOptions::default()).unwrap();
    assert_eq!(a.table.rows.len(), b.table.rows.len());
    for (x, z) in a.table.rows.iter().zip(&b.table.rows) {
        assert!((x.varcomp - z.varcomp).abs() <= 1e-10 * x.varcomp.abs().max(1.0), "{}", x.name);
    }
    assert_eq!(a.interaction_kept, b.interaction_kept);
}

#[test]
fn two_parts_and_two_hundred_parts_run() {
    let (p, o, y) = crossed(2, 3, 3);
    let c = crossed_anova(&p, &o, &y, &GageOptions::default()).unwrap();
    no_nan(&c.table.rows);
    let (p, o, y) = crossed(200, 2, 2);
    let c = crossed_xbar_r(&p, &o, &y, &GageOptions::default()).unwrap();
    no_nan(&c.table.rows);
    assert!(c.table.distinct_categories.is_some());
    let c = crossed_anova(&p, &o, &y, &GageOptions::default()).unwrap();
    no_nan(&c.table.rows);
}

/// The values near 1e6 with small scatter, and near 1e-6, give the same percentages as the same scatter near 1.
#[test]
fn huge_offsets_and_tiny_scales_change_no_percentage() {
    let (p, o, y) = crossed(6, 3, 3);
    let base = crossed_anova(&p, &o, &y, &GageOptions::default()).unwrap();
    let big: Vec<f64> = y.iter().map(|v| 1e6 + 1e-3 * v).collect();
    let tiny: Vec<f64> = y.iter().map(|v| 1e-6 * v).collect();
    for shifted in [&big, &tiny] {
        let c = crossed_anova(&p, &o, shifted, &GageOptions::default()).unwrap();
        assert_eq!(c.interaction_kept, base.interaction_kept);
        for (a, b) in base.table.rows.iter().zip(&c.table.rows) {
            let (x, z) = (a.contribution.unwrap(), b.contribution.unwrap());
            assert!((x - z).abs() <= 1e-6 * x.abs().max(1.0), "{}: {x} vs {z}", a.name);
        }
        assert_eq!(c.table.distinct_categories, base.table.distinct_categories);
    }
}

#[test]
fn negative_components_are_zero_and_said() {
    // MS(Operator) below MS(Part*Operator): the operator component is negative.
    let c = crossed_components_from_ms((10, 3, 3), (96.91091, 0.50, 0.55298, 0.81813), &GageOptions::default());
    let op = row(&c.table.rows, "Operator");
    assert_eq!(op.varcomp, 0.0);
    assert!(c.table.notes.iter().any(|n| n.contains("operator component was negative")), "{:?}", c.table.notes);
    no_nan(&c.table.rows);
}

#[test]
fn historical_sd_replaces_the_total_only_when_larger() {
    let (p, o, y) = crossed(10, 3, 3);
    let base = crossed_anova(&p, &o, &y, &GageOptions::default()).unwrap();
    let total = row(&base.table.rows, "Total Variation").stddev;
    let gage = row(&base.table.rows, "Total Gage R&R").stddev;
    let big = GageOptions { historical_sd: Some(total * 1.5), tolerance: Some(20.0), ..GageOptions::default() };
    let c = crossed_anova(&p, &o, &y, &big).unwrap();
    assert!((row(&c.table.rows, "Total Variation").stddev - total * 1.5).abs() < 1e-12);
    let part = row(&c.table.rows, "Part-To-Part").stddev;
    let expect = ((total * 1.5).powi(2) - gage * gage).sqrt();
    assert!((part - expect).abs() < 1e-9, "{part} vs {expect}");
    assert!(row(&c.table.rows, "Total Gage R&R").pct_process.is_some());
    let small = GageOptions { historical_sd: Some(gage * 0.5), ..GageOptions::default() };
    let d = crossed_anova(&p, &o, &y, &small).unwrap();
    assert!((row(&d.table.rows, "Total Variation").stddev - total).abs() < 1e-12);
    assert!(d.table.notes.iter().any(|n| n.contains("is not used")));
}

#[test]
fn tolerance_left_out_leaves_its_columns_out() {
    let (p, o, y) = crossed(6, 2, 3);
    let c = crossed_anova(&p, &o, &y, &GageOptions::default()).unwrap();
    assert!(c.table.rows.iter().all(|r| r.pct_tolerance.is_none()));
    assert!(c.table.rows.iter().all(|r| r.study_pct.is_some()));
}

#[test]
fn nested_refuses_a_part_in_two_operators_and_unequal_operators() {
    let part = vec![0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2];
    let op = vec![0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 1, 1];
    let y: Vec<f64> = (0..24).map(|k| 5.0 + 0.1 * (k as f64 * 1.3).sin()).collect();
    assert_eq!(nested_anova(&part, &op, &y, &GageOptions::default()).unwrap_err(), GageError::PartInTwoOperators(2));
    let part2 = vec![0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2];
    let op2 = vec![0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0];
    let r = nested_anova(&part2, &op2, &y, &GageOptions::default());
    assert!(matches!(r, Err(GageError::Unbalanced { .. }) | Err(GageError::PartInTwoOperators(_))), "{r:?}");
}

#[test]
fn type1_resolution_rule_and_missing_tolerance() {
    let o = |res: f64| Type1Options { tolerance: Some(0.1), resolution: Some(res), ..Type1Options::default() };
    assert_eq!(type1_from_stats(30, 5.0, 0.003, 5.0, &o(0.004)).unwrap().resolution, Some(Resolution::Good));
    assert_eq!(type1_from_stats(30, 5.0, 0.003, 5.0, &o(0.005)).unwrap().resolution, Some(Resolution::Equal));
    assert_eq!(type1_from_stats(30, 5.0, 0.003, 5.0, &o(0.006)).unwrap().resolution, Some(Resolution::Bad));
    let none = type1_from_stats(30, 5.0, 0.003, 5.0, &Type1Options::default()).unwrap();
    assert!(none.cg.is_none() && none.cgk.is_none() && none.pct_var_repeatability.is_none());
    assert!(none.t.is_finite() && none.p.is_finite());
    // A bias that uses up all of K: Cgk is not positive and %Var (Repeatability and Bias) is not defined.
    let big = type1_from_stats(30, 5.05, 0.003, 5.0, &Type1Options { tolerance: Some(0.1), ..Type1Options::default() })
        .unwrap();
    assert!(big.pct_var_bias.is_none() && big.cgk.unwrap() < 0.0);
    assert!(!big.notes.is_empty());
}

#[test]
fn linearity_refusals_and_range_method() {
    let part = vec![0, 0, 0, 1, 1, 1];
    let refs = vec![2.0, 2.0, 2.0, 2.0, 2.0, 2.0];
    let y = vec![2.1, 2.0, 2.2, 2.0, 2.1, 1.9];
    let o = LinearityOptions { process_variation: Some(1.0), method: RepeatabilityMethod::SampleSd };
    assert_eq!(linearity(&part, &refs, &y, &o).unwrap_err(), GageError::ReferenceNotSpread);
    let refs2 = vec![2.0, 3.0, 2.0, 5.0, 5.0, 5.0];
    assert_eq!(linearity(&part, &refs2, &y, &o).unwrap_err(), GageError::ReferenceNotConstant(0));
    // The sample range method by hand: three parts of three values, with references 2, 5 and 9.
    let part = vec![0, 0, 0, 1, 1, 1, 2, 2, 2];
    let refs = vec![2.0, 2.0, 2.0, 5.0, 5.0, 5.0, 9.0, 9.0, 9.0];
    let y = vec![2.1, 2.3, 2.2, 5.0, 5.4, 5.2, 9.1, 9.0, 9.3];
    let range = |a: &[f64]| a.iter().cloned().fold(f64::MIN, f64::max) - a.iter().cloned().fold(f64::MAX, f64::min);
    let d2 = d2_star(3, 1).unwrap();
    let sd_each: Vec<f64> = [&y[0..3], &y[3..6], &y[6..9]].iter().map(|a| range(a) / d2).collect();
    let pooled = (sd_each.iter().map(|s| 2.0 * s * s).sum::<f64>() / 6.0).sqrt();
    let o = LinearityOptions { process_variation: Some(1.0), method: RepeatabilityMethod::SampleRange };
    let l = linearity(&part, &refs, &y, &o).unwrap();
    assert!((l.repeatability_sd - pooled).abs() < 1e-12, "{} vs {pooled}", l.repeatability_sd);
    assert_eq!(l.rows.len(), 3);
    assert!(l.slope.is_finite() && l.pct_linearity.is_some());
}

/// The Type 1 study takes the mean, the standard deviation and the reference of the measurements.
#[test]
fn type1_from_values_and_flat_refusal() {
    let v: Vec<f64> = (0..20).map(|k| 5.0 + 0.001 * ((k * 37 % 13) as f64 - 6.0)).collect();
    let r = type1(&v, 5.0, &Type1Options { tolerance: Some(0.1), ..Type1Options::default() }).unwrap();
    assert_eq!(r.n, 20);
    assert!(r.cg.unwrap() > 0.0);
    let flat = vec![5.0; 10];
    assert_eq!(type1(&flat, 5.0, &Type1Options::default()).unwrap_err(), GageError::Flat);
}

/// Five parts with three equal readings each: `reading` of every reference 1.3 ... 5.3.
fn coarse_gage(reading: impl Fn(f64) -> f64) -> (Vec<usize>, Vec<f64>, Vec<f64>) {
    let refs = [1.3, 2.3, 3.3, 4.3, 5.3];
    let part: Vec<usize> = (0..15).map(|k| k / 3).collect();
    let reference: Vec<f64> = part.iter().map(|p| refs[*p]).collect();
    // The readings as a gage shows them, with three decimals.
    let y = reference.iter().map(|r| (reading(*r) * 1000.0).round() / 1000.0).collect();
    (part, reference, y)
}

/// A bias of 0.1 at every measurement: 1.4 - 1.3 and 5.4 - 5.3 differ in their last binary digits, and that rounding is no
/// slope, no S and no R-square (it was slope 1.8e-16 with p 1.5e-7).
#[test]
fn the_same_bias_at_every_reference_has_no_slope() {
    let (part, reference, y) = coarse_gage(|r| r + 0.1);
    let bias: Vec<f64> = y.iter().zip(&reference).map(|(v, r)| v - r).collect();
    assert!(bias.iter().any(|b| *b != bias[0]), "the data hold rounding: {bias:?}");
    for method in [RepeatabilityMethod::SampleSd, RepeatabilityMethod::SampleRange] {
        let l = linearity(&part, &reference, &y, &LinearityOptions { process_variation: Some(1.0), method }).unwrap();
        assert_eq!((l.slope, l.s, l.slope_se, l.intercept_se), (0.0, 0.0, 0.0, 0.0));
        assert_eq!((l.linearity, l.pct_linearity), (Some(0.0), Some(0.0)));
        assert!((l.intercept - 0.1).abs() < 1e-12, "{}", l.intercept);
        assert!(l.slope_t.is_nan() && l.slope_p.is_nan() && l.intercept_t.is_nan() && l.intercept_p.is_nan());
        assert!(l.r_squared.is_nan(), "{}", l.r_squared);
        assert!(l.rows.iter().chain([&l.average]).all(|r| r.t.is_nan() && r.p.is_nan()));
        assert!(l.notes[0].contains("the slope is 0"), "{:?}", l.notes);
    }
}

/// Biases exactly on the line 0.1 + 0.01 * reference: slope and R-square are right, and the rounding that is left is no S and
/// gives no test (it was T = 2e14 with p = 6e-181). A line through the origin has the intercept 0, not its rounding.
#[test]
fn biases_on_a_line_have_no_error_and_no_test() {
    let o = LinearityOptions { process_variation: Some(2.0), method: RepeatabilityMethod::SampleSd };
    for (start, times) in [(0.1, 1.01), (0.0, 1.01)] {
        let (part, reference, y) = coarse_gage(|r| times * r + start);
        let l = linearity(&part, &reference, &y, &o).unwrap();
        assert!((l.slope - 0.01).abs() < 1e-12 && (l.intercept - start).abs() < 1e-12, "{} {}", l.slope, l.intercept);
        assert!(start != 0.0 || l.intercept == 0.0, "{}", l.intercept);
        assert_eq!((l.s, l.slope_se, l.intercept_se), (0.0, 0.0, 0.0));
        assert!((l.r_squared - 1.0).abs() < 1e-12, "{}", l.r_squared);
        assert!(l.slope_t.is_nan() && l.slope_p.is_nan() && l.intercept_t.is_nan() && l.intercept_p.is_nan());
        assert!(l.notes[0].contains("exactly on the line"), "{:?}", l.notes);
    }
}

/// Readings that scatter alike about every reference: slope, intercept and biases are 0 and not their rounding, and the
/// scatter itself stays. The same for the bias of a Type 1 study.
#[test]
fn a_bias_that_is_only_rounding_is_zero() {
    let refs = [1.3, 2.3, 3.3, 4.3, 5.3];
    let part: Vec<usize> = (0..15).map(|k| k / 3).collect();
    let reference: Vec<f64> = part.iter().map(|p| refs[*p]).collect();
    let y: Vec<f64> = (0..15).map(|k| ((reference[k] + 0.1 * (k % 3) as f64 - 0.1) * 10.0).round() / 10.0).collect();
    let o = LinearityOptions { process_variation: Some(1.0), method: RepeatabilityMethod::SampleSd };
    let l = linearity(&part, &reference, &y, &o).unwrap();
    assert_eq!((l.slope, l.intercept, l.slope_t, l.r_squared), (0.0, 0.0, 0.0, 0.0));
    assert!((l.s - (0.1f64 / 13.0).sqrt()).abs() < 1e-12, "{}", l.s);
    assert!(l.rows.iter().chain([&l.average]).all(|r| r.bias == 0.0 && r.t == 0.0 && r.p == 1.0), "{:?}", l.rows);
    let t = type1(&[4.9, 5.3, 5.1, 5.0, 5.2, 5.1], 5.1, &Type1Options::default()).unwrap();
    assert_eq!((t.bias, t.t, t.p), (0.0, 0.0, 1.0));
}

/// The sample range method refuses parts with unequal numbers of measurements, also when they are at different references, and
/// says so; a reference whose parts have one measurement each has no repeatability.
#[test]
fn the_range_method_needs_the_same_number_for_every_part() {
    let part = vec![0, 0, 0, 1, 1, 1, 2, 2];
    let refs = vec![2.0, 2.0, 2.0, 4.0, 4.0, 4.0, 6.0, 6.0];
    let y = vec![2.1, 2.0, 2.2, 4.0, 4.1, 3.9, 6.2, 6.1];
    let o = LinearityOptions { process_variation: None, method: RepeatabilityMethod::SampleRange };
    let e = linearity(&part, &refs, &y, &o).unwrap_err();
    assert_eq!(e, GageError::RangeNeedsEqualCounts { part: 0, count: 3, other: 2, other_count: 2 });
    let text = e.to_string();
    assert!(text.contains("for every part, but part 1 has 3 and part 3 has 2"), "{text}");
    let sd = LinearityOptions { method: RepeatabilityMethod::SampleSd, ..o };
    assert!(linearity(&part, &refs, &y, &sd).is_ok());
    assert_eq!(linearity(&part[..7], &refs[..7], &y[..7], &sd).unwrap_err(), GageError::NoRepeatability(6.0));
}

/// The bias of a Type 1 study of large readings that differ in their last digits keeps the digits that the rounded mean
/// loses. The offsets are multiples of 2^-20, which 1e9 holds exactly, so the expected mean is exact.
#[test]
fn a_type1_bias_of_large_readings_keeps_its_digits() {
    let step = (-20f64).exp2();
    let values: Vec<f64> = [1.0, 3.0, 4.0, 2.0, 5.0, 1.0, 4.0].iter().map(|k| 1e9 + k * step).collect();
    let t = type1(&values, 1e9, &Type1Options::default()).unwrap();
    assert!((t.bias / (20.0 / 7.0 * step) - 1.0).abs() < 1e-12, "{} {}", t.bias, 20.0 / 7.0 * step);
}
