//! The two rows of Origin's Graphical Summary example table (OriginLab's help page "Graphical Summary", the
//! table under its picture: group "Luxury" with the levels N and Y), checked from the printed mean, SD and
//! A-squared to the printed digits. The expected digits are printed in the page; the interval formulas were
//! checked with scipy (`scipy.stats.t.ppf`, `scipy.stats.chi2.ppf`) for the same numbers.

use argos_calc::graph_summary::moment_limits;
use argos_calc::normality::anderson_darling_p;

/// One printed row: N, Mean, Mean UCI, Mean LCI, SD, SD UCI, SD LCI, A-squared, P (as printed).
struct Row {
    n: usize,
    mean: f64,
    mean_uci: &'static str,
    mean_lci: &'static str,
    sd: f64,
    sd_uci: &'static str,
    sd_lci: &'static str,
    a2: f64,
    p: f64,
    /// Half a unit of the last printed digit of P, plus what the printed A-squared (rounded) can move P by.
    p_tol: f64,
}

const N_ROW: Row = Row {
    n: 226,
    mean: 1339.6592,
    mean_uci: "1384.8280",
    mean_lci: "1294.4904",
    sd: 344.5897,
    sd_uci: "379.6638",
    sd_lci: "315.4799",
    a2: 1.3753,
    p: 0.00143,
    p_tol: 5e-6,
};

const Y_ROW: Row = Row {
    n: 114,
    mean: 1333.9912,
    mean_uci: "1396.7389",
    mean_lci: "1271.2435",
    sd: 338.1630,
    sd_uci: "388.8225",
    sd_lci: "299.2372",
    a2: 1.45853,
    p: 8.68148e-4,
    // The printed A-squared has six digits: 5e-6 in A-squared moves P by about 2.5e-8.
    p_tol: 3e-8,
};

fn check(row: &Row, name: &str) {
    let ((mlo, mhi), (slo, shi)) = moment_limits(row.n, row.mean, row.sd, 0.95);
    // The printed SD has four decimals, so the true SD may be up to 5e-5 away from it, and an SD limit moves by
    // about 1.15 times that (the SD limit factor 388.8 / 338.2). The printed limits must agree within that and the
    // rounding of the printed limit itself: 1.2e-4 in all.
    let tol = 1.2e-4;
    let printed = |s: &str| s.parse::<f64>().unwrap();
    assert!((mhi - printed(row.mean_uci)).abs() <= tol, "{name}: mean upper {mhi} against {}", row.mean_uci);
    assert!((mlo - printed(row.mean_lci)).abs() <= tol, "{name}: mean lower {mlo} against {}", row.mean_lci);
    assert!((shi - printed(row.sd_uci)).abs() <= tol, "{name}: SD upper {shi} against {}", row.sd_uci);
    assert!((slo - printed(row.sd_lci)).abs() <= tol, "{name}: SD lower {slo} against {}", row.sd_lci);
    let p = anderson_darling_p(row.a2, row.n);
    assert!((p - row.p).abs() <= row.p_tol, "{name}: P-value {p} against printed {}", row.p);
}

#[test]
fn luxury_n_row_matches_the_printed_digits() {
    check(&N_ROW, "Luxury N");
}

#[test]
fn luxury_y_row_matches_the_printed_digits() {
    check(&Y_ROW, "Luxury Y");
}

#[test]
fn the_moment_intervals_are_the_t_and_chi_square_intervals() {
    // A row with n = 2 has one degree of freedom: the t quantile 12.706 and the chi-square limits are known.
    let ((lo, hi), _) = moment_limits(2, 10.0, 1.0, 0.95);
    assert!((hi - lo - 2.0 * 12.706204736174698 / 2f64.sqrt()).abs() < 1e-9, "{lo} {hi}");
    // Too few numbers or a level outside (0, 1) give NaN, not a number that looks real.
    let ((a, b), (c, d)) = moment_limits(1, 10.0, 1.0, 0.95);
    assert!(a.is_nan() && b.is_nan() && c.is_nan() && d.is_nan());
    let ((a, _), _) = moment_limits(10, 10.0, 1.0, 1.0);
    assert!(a.is_nan());
}

#[test]
fn published_a_squared_values_give_their_printed_p_values() {
    // Two more A-squared values, from the page's second table (Engine Displacement): 4.4872 for 114 numbers and 6.7941
    // for 226. The first P-value is hard to read in the picture, most likely 3.35764E-11. The second is cut off after
    // "1.08452E-": its exponent is not on the page, and the 1.085E-16 below is the formula of D'Agostino and Stephens
    // worked out in python, not a printed number. The statistic is printed to four decimals: a rounding of 0.00005 in
    // A-squared moves P by about 3e-4 relative. So the first is compared to that, the second to 1e-3.
    let p = anderson_darling_p(4.4872, 114);
    assert!((p - 3.35764e-11).abs() <= 3e-4 * 3.35764e-11, "P {p:e} against 3.35764E-11");
    let p = anderson_darling_p(6.7941, 226);
    assert!((p - 1.085e-16).abs() <= 1e-3 * 1.085e-16, "P {p:e} against 1.085E-16 (worked out in python)");
}
