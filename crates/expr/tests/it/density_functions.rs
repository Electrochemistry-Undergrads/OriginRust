//! The densities and fits of T834: `kernelwidth`, `ksdensity`, `ks2density`, and `gamfit` and `wblfit` as statements of
//! Before Formula Scripts. The numbers were computed with scipy (`gaussian_kde`-style sums of `scipy.stats.norm.pdf`,
//! `multivariate_normal`, a root of `ln k - digamma(k)` by `brentq`, and a root of the Weibull likelihood equation by
//! `brentq`), not with this code. The Weibull and gamma estimates of `A_all` and `B_all` are the ones Origin's
//! Distribution Fit gives (`crates/calc/tests/data/origin/distfit.json`).

use argos_expr::{ColumnRef, Expr, SimpleHost, WorksheetRef};

const NA: f64 = f64::NAN;

/// Our own data: `A` of 6 rows, `X` and `Y` of 5 rows.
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
        let ok = if w.is_nan() { g.is_nan() } else { (g - w).abs() <= tol * w.abs() };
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
    let msg = refused("ks2density(3, 3, col(X), col(Y), 0, 0.7)", &[("X", &X), ("Y", &Y)]);
    assert!(msg.contains("ks2density"), "{msg}");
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

// Added by the tester (T834) after the check: the scale of the data must not change the width. Here the SD is the
// spread (IQR/1.349 = 2/1.349 = 1.4826 is larger), so the width is 0.9 * SD * 3^(-1/5) with SD = scale, from the scale-free
// formula 0.9 * 3^(-1/5) = 0.72246740558 (scipy's and numpy's values of the same formula on 1, 2, 3).

#[test]
fn kernelwidth_keeps_its_scale_for_huge_and_tiny_data() {
    let big = |s: f64| -> Vec<f64> { [1.0, 2.0, 3.0].iter().map(|v| v * s).collect() };
    same(&run("kernelwidth(col(A))", &[("A", &big(1e160))], 1), &[7.224674055842077e159], TOL);
    same(&run("kernelwidth(col(A))", &[("A", &big(1e300))], 1), &[7.224674055842077e299], TOL);
    same(&run("kernelwidth(col(A))", &[("A", &big(1e-200))], 1), &[7.224674055842076e-201], TOL);
    same(&run("kernelwidth(col(A))", &[("A", &big(1e-160))], 1), &[7.224674055842077e-161], TOL);
}

#[test]
fn a_density_at_a_tiny_scale_is_not_missing() {
    // With the width of 1e-200 data, the density at the data value 1e-200 is the kernel peak over n w.
    let a = [1e-200, 2e-200, 3e-200];
    let w = run("kernelwidth(col(A))", &[("A", &a)], 1)[0];
    let got = run("ksdensity(1e-200, col(A), kernelwidth(col(A)))", &[("A", &a)], 1);
    assert!(w > 0.0 && got[0].is_finite() && got[0] > 0.0, "w {w}, density {got:?}");
}

#[test]
fn a_fit_on_an_unknown_column_points_into_the_script() {
    // The column Z starts at byte 7 of "gamfit(col(Z), a, b);", not at byte 10 of the generated text.
    let mut host = SimpleHost::new();
    host = host.short("A", &A);
    let e = Expr::parse_with_script("gamfit(col(Z), a, b);", "a").unwrap();
    let msg = e.eval_rows(&host, 1).unwrap_err().to_string();
    assert!(msg.contains("unknown column col(Z) at position 7"), "{msg}");
}

#[test]
fn a_name_equals_expression_points_into_the_script_too() {
    // The column in "x = col(Z)" starts at byte 4 of the script.
    let mut host = SimpleHost::new();
    host = host.short("A", &A);
    let e = Expr::parse_with_script("x = col(Z);", "x").unwrap();
    let msg = e.eval_rows(&host, 1).unwrap_err().to_string();
    assert!(msg.contains("unknown column col(Z) at position 4"), "{msg}");
}

#[test]
fn a_fit_line_without_its_closing_bracket_says_so() {
    let e = Expr::parse_with_script("gamfit(col(A), a, b;", "a").unwrap_err().to_string();
    assert!(e.contains("gamfit") && e.contains("closing ')'"), "{e}");
    let e = Expr::parse_with_script("wblfit(col(A), a, b", "a").unwrap_err().to_string();
    assert!(e.contains("wblfit") && e.contains("closing ')'"), "{e}");
}

#[test]
fn kernelwidth_takes_the_iqr_when_it_is_smaller() {
    // Quartiles 2.5 and 6.5 (violin rule, n = 8), IQR 4 / 1.349 = 2.965 is below the SD 16.386: 0.9 * 2.965 * 8^(-1/5).
    // scipy and numpy give the same value (percentile by the inverted CDF, ddof 1).
    let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 50.0];
    same(&run("kernelwidth(col(A))", &[("A", &a)], 1), &[1.7606480647822], TOL);
}

#[test]
fn ksdensity_with_a_missing_value_leaves_it_out() {
    // The values 1, 2, missing, 4, 8, 9, 12 are the values of A without the gap: the same density at 4 with width 1.5.
    let a = [1.0, 2.0, NA, 4.0, 8.0, 9.0, 12.0];
    same(&run("ksdensity(4, col(A), 1.5)", &[("A", &a)], 1), &[0.06998687247], TOL);
}

#[test]
fn a_fit_reads_the_name_before_the_statement() {
    // `a` is 2 when the data are read, so the data are 2 A values; the shape a is that of A, the scale b doubles.
    same(&script("a = 2; gamfit(col(A)*a, a, b);", "a", &[("A", &A_ALL)], 1), &[106.5083875609], TOL);
    same(&script("a = 2; gamfit(col(A)*a, a, b);", "b", &[("A", &A_ALL)], 1), &[0.1941944086], TOL);
    // wblfit: a is the scale (doubles with the data, 2 x 10.8062220786), b the shape (unchanged, 10.84075315031).
    same(&script("a = 2; wblfit(col(A)*a, a, b);", "b", &[("A", &A_ALL)], 1), &[10.84075315031], TOL);
    same(&script("a = 2; wblfit(col(A)*a, a, b);", "a", &[("A", &A_ALL)], 1), &[21.6124441572], TOL);
}

#[test]
fn a_fit_with_two_data_arguments_or_none_gives_the_script_message() {
    let e = Expr::parse_with_script("gamfit(col(A), col(B), a, b);", "a").unwrap_err().to_string();
    assert!(e.contains("takes data and two names"), "{e}");
    let e = Expr::parse_with_script("gamfit(, a, b);", "a").unwrap_err().to_string();
    assert!(e.contains("takes data and two names"), "{e}");
    assert!(!e.contains("_gamfit"), "{e}");
}

/// The first value of `formula` after `text`, where `column` holds the 12 values of `A_ALL`.
#[track_caller]
fn quoted(text: &str, formula: &str, column: ColumnRef) -> f64 {
    let host = SimpleHost::new().column(column, &A_ALL);
    let e = Expr::parse_with_script(text, formula).unwrap_or_else(|e| panic!("{text}: {e}"));
    e.eval_rows(&host, 1).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

fn long(name: &str) -> ColumnRef {
    ColumnRef::Long(name.into())
}

#[test]
fn a_fit_takes_quoted_names_with_commas_and_brackets() {
    // The data are always A_all, so a and b are those of Origin's Distribution Fit.
    let scoped = ColumnRef::Scoped {
        book: Some("Run 1, 2".into()),
        sheet: WorksheetRef::Name("Raw".into()),
        column: Box::new(ColumnRef::Short("A".into())),
    };
    for (text, column) in [
        (r#"gamfit(["Run 1, 2"]"Raw"!col(A), a, b);"#, scoped),
        (r#"gamfit(col("I) raw, mA"), a, b);"#, long("I) raw, mA")),
        (r#"gamfit(col("x(y"), a, b);"#, long("x(y")),
        ("gamfit(max(col(A), 1), a, b);", ColumnRef::Short("A".into())),
        ("gamfit(col(A)[1:max(12, 3)], a, b);", ColumnRef::Short("A".into())),
    ] {
        same(&[quoted(text, "a", column.clone())], &[106.5083875609], TOL);
        same(&[quoted(text, "b", column)], &[0.0970972043], TOL);
    }
}

#[test]
fn a_fit_with_two_data_arguments_is_refused_whatever_the_quoted_names_hold() {
    for text in [
        r#"gamfit(col("x(y"), col(B), a, b);"#,
        r#"gamfit(col(A), col("x(y"), a, b);"#,
        r#"gamfit(col("x)y"), col("x(y"), a, b);"#,
        r#"gamfit(col(A), "a, b");"#,
        "gamfit(col(A)), a, b);",
        "gamfit(col(A, a, b);",
    ] {
        let e = Expr::parse_with_script(text, "a").unwrap_err().to_string();
        assert!(e.contains("gamfit") && e.contains("takes data and two names"), "{text}: {e}");
        assert!(!e.contains("_gamfit"), "{text}: {e}");
    }
}

#[test]
fn a_fit_with_a_fault_in_its_data_does_not_show_the_internal_name() {
    let host = SimpleHost::new().short("A", &A_ALL);
    for text in [
        r#"gamfit(col("x), a, b);"#,
        "gamfit(5, a, b);",
        r#"gamfit("text", a, b);"#,
        "gamfit(col(A) +, a, b);",
        "gamfit(col(A)$, a, b);",
        "gamfit(col(Z), a, b);",
        "gamfit(k, a, b);",
    ] {
        let result = Expr::parse_with_script(text, "a").and_then(|e| e.eval_rows(&host, 1));
        match result {
            Ok(v) => panic!("{text} should be refused, gave {v:?}"),
            Err(e) => assert!(!e.to_string().contains("_gamfit"), "{text}: {e}"),
        }
    }
}

#[test]
fn a_semicolon_or_equals_sign_in_a_quoted_name_does_not_end_or_split_a_script_statement() {
    let name = "I; raw=1";
    let text = r#"gamfit(col("I; raw=1"), a, b); m = 2"#;
    same(&[quoted(text, "a*m", long(name))], &[2.0 * 106.5083875609], TOL);
    let text = r#"d = col("I; raw=1"); gamfit(d, a, b)"#;
    same(&[quoted(text, "b", long(name))], &[0.0970972043], TOL);
    // A quote that is never closed (an inch sign in a comment) ends with its line and hides no statement.
    let text = "// 5\" tube\nk = 3; // 2\" tube; m = 2\ngamfit(col(A), a, b)";
    same(&[quoted(text, "a*k*m", ColumnRef::Short("A".into()))], &[6.0 * 106.5083875609], TOL);
    // Two quotes in a comment do not hide the statements between them: a comment ends at the next `;`.
    let text = "m = 1\n// 5\" tube; m = mean(col(\"Long\"));";
    let e = Expr::parse_with_script(text, "m").unwrap();
    let old = Expr::parse_with_script("m = mean(col(\"Long\"))", "m").unwrap();
    assert_eq!(e.columns(), old.columns(), "the second m counts");
    let text = "k = 1\n// 5\" tube; k = 3; // 2\" tube; m = 2\ngamfit(col(A), a, b)";
    same(&[quoted(text, "a*k*m", ColumnRef::Short("A".into()))], &[6.0 * 106.5083875609], TOL);
    // A line without an assignment is named as such, although its quoted name holds a '='.
    let e = Expr::parse_with_script(r#"mean(col("a=b"))"#, "x").unwrap_err().to_string();
    assert!(e.contains("not of the form name = expression"), "{e}");
}

#[test]
fn gamfit_of_values_near_the_largest_number() {
    // The plain sum of the two values overflows. mpmath (40 digits): the root of ln k - digamma(k) = ln(mean) -
    // mean(ln x) is 24.66211914055429, and mean / k is 5.068501992371389e306.
    let g = "gamfit(col(A), a, b);";
    same(&script(g, "a", &[("A", &[1e308, 1.5e308])], 1), &[24.66211914055429], TOL);
    same(&script(g, "b", &[("A", &[1e308, 1.5e308])], 1), &[5.068501992371389e306], TOL);
}
