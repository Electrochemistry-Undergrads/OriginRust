//! The densities and fits of T834: `kernelwidth`, `ksdensity`, `ks2density`, and `gamfit` and `wblfit` as statements of
//! Before Formula Scripts. The numbers were computed with scipy (`gaussian_kde`-style sums of `scipy.stats.norm.pdf`,
//! `multivariate_normal`, a root of `ln k - digamma(k)` by `brentq`, and a root of the Weibull likelihood equation by
//! `brentq`), not with this code. The Weibull and gamma estimates of `A_all` and `B_all` are the ones Origin's
//! Distribution Fit gives (`crates/calc/tests/data/origin/distfit.json`).

use argos_expr::{Expr, SimpleHost};

const NA: f64 = f64::NAN;

/// Our own data: `A` of 6 rows (Origin help example), `X` and `Y` of 5 rows.
const A: [f64; 6] = [1.0, 2.0, 4.0, 8.0, 9.0, 12.0];
const X: [f64; 5] = [1.2, 2.5, 3.1, 4.8, 2.2];
const Y: [f64; 5] = [2.1, 3.4, 2.8, 5.2, 1.9];
/// The 12 values of `A_all` in the Distribution Fit book.
const A_ALL: [f64; 12] = [9.1, 10.4, 11.2, 9.8, 10.1, 12.3, 8.7, 10.9, 11.6, 9.4, 10.0, 10.6];
/// The 30 values of `B_all` in the Distribution Fit book.
const B_ALL: [f64; 30] = [
    2.477, 5.371, 2.763, 1.562, 4.656, 1.649, 3.232, 3.832, 2.79, 1.915, 1.282, 1.967, 2.845, 2.717, 2.584, 7.38,
    2.213, 2.238, 3.979, 4.413, 5.28, 5.386, 1.012, 3.77, 1.599, 1.76, 3.706, 2.98, 1.01, 1.118,
];

/// Evaluates `formula` over `rows` rows with the columns given by name.
fn run(formula: &str, cols: &[(&str, &[f64])], rows: usize) -> Vec<f64> {
    let mut host = SimpleHost::new();
    for (name, data) in cols {
        host = host.short(name, data);
    }
    Expr::parse(formula)
        .unwrap_or_else(|e| panic!("{formula}: {e}"))
        .eval_rows(&host, rows)
        .unwrap_or_else(|e| panic!("{formula}: {e}"))
}

/// The same with a Before Formula Scripts box in front of the formula.
fn script(script: &str, formula: &str, cols: &[(&str, &[f64])], rows: usize) -> Vec<f64> {
    let mut host = SimpleHost::new();
    for (name, data) in cols {
        host = host.short(name, data);
    }
    Expr::parse_with_script(script, formula)
        .unwrap_or_else(|e| panic!("{script} | {formula}: {e}"))
        .eval_rows(&host, rows)
        .unwrap_or_else(|e| panic!("{script} | {formula}: {e}"))
}

/// The error text of a formula that must be refused, at parse or at evaluation.
fn refused(formula: &str, cols: &[(&str, &[f64])]) -> String {
    let mut host = SimpleHost::new();
    for (name, data) in cols {
        host = host.short(name, data);
    }
    match Expr::parse(formula) {
        Err(e) => e.to_string(),
        Ok(e) => match e.eval_rows(&host, 1) {
            Err(e) => e.to_string(),
            Ok(v) => panic!("{formula} should be refused, gave {v:?}"),
        },
    }
}

#[track_caller]
fn same(got: &[f64], want: &[f64], tol: f64) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(want) {
        let ok = if w.is_nan() { g.is_nan() } else { (g - w).abs() <= tol * w.abs().max(1.0) };
        assert!(ok, "{got:?}\nwant {want:?}");
    }
}

const TOL: f64 = 1e-9;

#[test]
fn kernelwidth_follows_origin_help() {
    // SD 4.335896677736, quartiles 2 and 9: s = SD, 0.9 s 6^(-1/5).
    same(&run("kernelwidth(col(A))", &[("A", &A)], 1), &[2.72703796433], TOL);
    // IQR 0 (quartiles 5 and 5): s is the SD, which is 1.5118578920369.
    same(&run("kernelwidth(col(A))", &[("A", &[5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 9.0])], 1), &[0.9220062664], TOL);
    // Missing values are left out: the same as without them.
    let with_gap = [1.0, 2.0, NA, 4.0, 8.0, 9.0, 12.0];
    same(&run("kernelwidth(col(A))", &[("A", &with_gap)], 1), &[2.72703796433], TOL);
}

#[test]
fn kernelwidth_is_missing_for_too_few_or_no_spread() {
    same(&run("kernelwidth(col(A))", &[("A", &[3.0])], 1), &[NA], 0.0);
    same(&run("kernelwidth(col(A))", &[("A", &[3.0, 3.0, 3.0])], 1), &[NA], 0.0);
}

#[test]
fn ksdensity_matches_scipy() {
    same(&run("ksdensity(0, col(A), kernelwidth(col(A)))", &[("A", &A)], 1), &[0.05018086217], TOL);
    same(&run("ksdensity(4, col(A), kernelwidth(col(A)))", &[("A", &A)], 1), &[0.06951281915], TOL);
    same(&run("ksdensity(9, col(A), kernelwidth(col(A)))", &[("A", &A)], 1), &[0.0662658072], TOL);
    same(&run("ksdensity(20, col(A), kernelwidth(col(A)))", &[("A", &A)], 1), &[0.0003385154538], TOL);
    same(&run("ksdensity(0, col(A), 1.5)", &[("A", &A)], 1), &[0.05498381533], TOL);
    same(&run("ksdensity(4, col(A), 1.5)", &[("A", &A)], 1), &[0.06998687247], TOL);
    same(&run("ksdensity(9, col(A), 1.5)", &[("A", &A)], 1), &[0.08599236035], TOL);
}

#[test]
fn ksdensity_with_a_column_as_x_gives_a_value_per_row() {
    // scipy: the density at each of X with the values A and width 1.5.
    let want = [0.0901496773257802, 0.09575981322479346, 0.08777012711998454, 0.05343838847653115, 0.09772547859737482];
    same(&run("ksdensity(col(X), col(A), 1.5)", &[("X", &X), ("A", &A)], 5), &want, TOL);
}

#[test]
fn ks2density_matches_scipy() {
    let cols = [("X", &X[..]), ("Y", &Y[..])];
    same(&run("ks2density(3, 3, col(X), col(Y), 0.5, 0.7)", &cols, 1), &[0.1398501095], TOL);
    same(&run("ks2density(1.2, 2.1, col(X), col(Y), 0.5, 0.7)", &cols, 1), &[0.103353938], TOL);
    same(&run("ks2density(4, 5, col(X), col(Y), 1, 1)", &cols, 1), &[0.02747845276], TOL);
    // One value for each row of the two columns, the first being the density at (1.2, 2.1).
    let want =
        [0.10335393804487096, 0.12980365949369346, 0.12952080993154252, 0.09094655350899547, 0.11828412048906478];
    same(&run("ks2density(col(X), col(Y), col(X), col(Y), 0.5, 0.7)", &cols, 5), &want, TOL);
}

#[test]
fn ks2density_leaves_out_a_row_with_a_missing_value() {
    // Row 2 of Y is missing, so the pairs are the other four rows.
    let y = [2.1, NA, 2.8, 5.2, 1.9];
    same(&run("ks2density(3, 3, col(X), col(Y), 0.5, 0.7)", &[("X", &X), ("Y", &y)], 1), &[0.11624743645], TOL);
}

#[test]
fn a_typed_width_not_above_zero_is_refused() {
    let msg = refused("ksdensity(0, col(A), 0)", &[("A", &A)]);
    assert!(msg.contains("ksdensity"), "{msg}");
    let msg = refused("ks2density(3, 3, col(X), col(Y), 0.5, -1)", &[("X", &X), ("Y", &Y)]);
    assert!(msg.contains("ks2density"), "{msg}");
    // A width from data is not refused; it is missing.
    same(&run("ksdensity(0, col(A), col(B))", &[("A", &A), ("B", &[0.0])], 1), &[NA], 0.0);
}

#[test]
fn a_density_is_missing_without_data() {
    same(&run("ksdensity(0, col(A), 1)", &[("A", &[NA, NA])], 1), &[NA], 0.0);
}

#[test]
fn gamfit_and_wblfit_match_origin_distribution_fit() {
    // gamfit: a = shape, b = scale; wblfit: a = scale, b = shape. scipy (brentq) and Origin agree.
    let cases: [(&[f64], f64, f64, bool); 4] = [
        (&A_ALL, 106.5083875609, 0.0970972043, true),
        (&A_ALL, 10.8062220786, 10.84075315031, false),
        (&B_ALL, 4.027913915516, 0.7405487627668, true),
        (&B_ALL, 3.383256974194, 2.102285025423, false),
    ];
    for (data, a, b, gamma) in cases {
        let (fit, want_a, want_b) = if gamma { ("gamfit", a, b) } else { ("wblfit", a, b) };
        let s = format!("double a, b; {fit}(col(A), a, b);");
        same(&script(&s, "a", &[("A", data)], 1), &[want_a], TOL);
        same(&script(&s, "b", &[("A", data)], 1), &[want_b], TOL);
    }
}

#[test]
fn fit_outputs_are_used_in_each_row() {
    // The fit of the whole column, in every row of the formula.
    let got = script("gamfit(col(A), a, b);", "a*b", &[("A", &A_ALL)], 3);
    let mean = A_ALL.iter().sum::<f64>() / 12.0;
    same(&got, &[mean, mean, mean], 1e-9);
}

#[test]
fn a_script_name_can_be_the_data() {
    // The shape does not change when the data are doubled; the scale doubles.
    same(&script("s = 2; gamfit(col(A)*s, a, b);", "a", &[("A", &A_ALL)], 1), &[106.5083875609], TOL);
    same(&script("s = 2; gamfit(col(A)*s, a, b);", "b", &[("A", &A_ALL)], 1), &[0.1941944086], TOL);
}

#[test]
fn a_fit_is_missing_for_too_few_zero_or_equal_values() {
    let s = "gamfit(col(A), a, b);";
    same(&script(s, "a", &[("A", &[5.0])], 1), &[NA], 0.0);
    same(&script(s, "b", &[("A", &[5.0])], 1), &[NA], 0.0);
    same(&script(s, "a", &[("A", &[1.0, 0.0, 2.0])], 1), &[NA], 0.0);
    same(&script(s, "a", &[("A", &[1.0, -2.0, 2.0])], 1), &[NA], 0.0);
    same(&script(s, "a", &[("A", &[4.0, 4.0, 4.0])], 1), &[NA], 0.0);
    let w = "wblfit(col(A), a, b);";
    same(&script(w, "a", &[("A", &[1.0, 0.0, 2.0])], 1), &[NA], 0.0);
    same(&script(w, "b", &[("A", &[4.0, 4.0, 4.0])], 1), &[NA], 0.0);
}

#[test]
fn missing_values_of_a_fit_are_skipped() {
    let mut with_gap = A_ALL.to_vec();
    with_gap.insert(3, NA);
    same(&script("gamfit(col(A), a, b);", "a", &[("A", &with_gap)], 1), &[106.5083875609], TOL);
}

#[test]
fn a_fit_in_a_formula_is_refused_with_a_pointer_to_the_script() {
    let msg = refused("gamfit(col(A), a, b)", &[("A", &A_ALL)]);
    assert!(msg.contains("Before Formula Scripts"), "{msg}");
    let msg = refused("wblfit(col(A), a, b) * 2", &[("A", &A_ALL)]);
    assert!(msg.contains("Before Formula Scripts"), "{msg}");
}

#[test]
fn the_script_forms_are_checked() {
    // Two names that are the same, a name that is not one, and a fit without two names.
    let e = Expr::parse_with_script("gamfit(col(A), a, a);", "a").unwrap_err().to_string();
    assert!(e.contains("two names"), "{e}");
    let e = Expr::parse_with_script("gamfit(col(A), a, 2b);", "a").unwrap_err().to_string();
    assert!(e.contains("not a variable name"), "{e}");
    let e = Expr::parse_with_script("gamfit(col(A), a);", "a").unwrap_err().to_string();
    assert!(e.contains("two names"), "{e}");
}

#[test]
fn a_declaration_without_a_value_is_ignored() {
    same(&script("double a, b; gamfit(col(A), a, b);", "a", &[("A", &A_ALL)], 1), &[106.5083875609], TOL);
    // A declaration with a value is still a statement of name = expression.
    same(&script("double c = 3; gamfit(col(A), a, b);", "c*a", &[("A", &A_ALL)], 1), &[3.0 * 106.5083875609], TOL);
}

// Added by the tester (T834): smaller cases with expected values from scipy or mpmath, not from this code.

#[test]
fn kernelwidth_with_two_values_and_with_ties() {
    // scipy's formula: SD 0.70710678 and IQR 1 (quartiles 1 and 2) for 1, 2; the same 0.9 s n^(-1/5) for the ties.
    same(&run("kernelwidth(col(A))", &[("A", &[1.0, 2.0])], 1), &[0.5540149860052124], TOL);
    same(&run("kernelwidth(col(A))", &[("A", &[1.0, 1.0, 2.0, 2.0, 3.0, 3.0])], 1), &[0.5625449791536854], TOL);
}

#[test]
fn kernelwidth_does_not_change_with_a_huge_offset() {
    // The SD and the quartiles of A + 1e9 are those of A; the width is the same as for A.
    let shifted: Vec<f64> = A.iter().map(|v| v + 1e9).collect();
    same(&run("kernelwidth(col(A))", &[("A", &shifted)], 1), &[2.72703796433], TOL);
}

#[test]
fn a_density_at_a_data_value_with_a_tiny_width_is_the_kernel_peak() {
    // Only the value at x = 1 counts: K(0) / (n w) = 0.3989422804 / (6 * 1e-200).
    same(&run("ksdensity(1, col(A), 1e-200)", &[("A", &A)], 1), &[6.649038006690545e198], TOL);
}

#[test]
fn fits_of_two_values_and_of_ties() {
    // scipy: gamma and Weibull maximum likelihood of 1, 2; the ties 1, 1, 2, 2, 3, 3 have the same distribution as 1, 2, 3.
    let g = "gamfit(col(A), a, b);";
    same(&script(g, "a", &[("A", &[1.0, 2.0])], 1), &[8.653491431527872], TOL);
    same(&script(g, "b", &[("A", &[1.0, 2.0])], 1), &[0.17334043858123496], TOL);
    let w = "wblfit(col(A), a, b);";
    same(&script(w, "a", &[("A", &[1.0, 2.0])], 1), &[1.678677413815532], TOL);
    same(&script(w, "b", &[("A", &[1.0, 2.0])], 1), &[3.4615408499204943], TOL);
    same(&script(w, "b", &[("A", &[1.0, 1.0, 2.0, 2.0, 3.0, 3.0])], 1), &[2.7385731735959595], TOL);
}

#[test]
fn wblfit_with_a_huge_offset() {
    // mpmath (60 digits) root of the Weibull likelihood equation for A + 1e9: scale 1000000007.99375141,
    // shape 274817968.18498096. Argos's shape is 2.5e-10 relative off, within the tolerance.
    let shifted: Vec<f64> = A.iter().map(|v| v + 1e9).collect();
    let w = "wblfit(col(A), a, b);";
    same(&script(w, "a", &[("A", &shifted)], 1), &[1000000007.9937514], TOL);
    same(&script(w, "b", &[("A", &shifted)], 1), &[274817968.18498096], TOL);
}
