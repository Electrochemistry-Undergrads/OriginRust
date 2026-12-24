//! The measures of association of a cross tabulation (`argos_calc::association`) and Tarone's test, against
//! - the numbers OriginLab prints in its tutorial "Cross Tabulation and Chi-square" (5 digits),
//! - mpmath and statsmodels (`tools/crosstab-assoc-ref.py`), 1e-11 relative. The asymptotic standard errors there come
//!   from numeric differentiation, not from a formula.

#[path = "fixtures/crosstab_association.rs"]
mod fixtures;

use argos_calc::{Association, Crosstab, Measure, association, cmh};
use fixtures::*;

fn table(t: &[&[usize]]) -> Crosstab {
    Crosstab::new(t.iter().map(|r| r.to_vec()).collect()).unwrap()
}

fn all(a: &Association) -> [Measure; 12] {
    let d = [a.somers_d, a.lambda, a.uncertainty];
    let [s, l, u] = d.map(|x| [x.c_given_r, x.r_given_c, x.symmetric]);
    [a.gamma, a.tau_b, a.tau_c, s[0], s[1], s[2], l[0], l[1], l[2], u[0], u[1], u[2]]
}

fn close(what: &str, got: f64, want: f64, tol: f64) {
    assert!(
        (want.is_nan() && got.is_nan()) || (got - want).abs() <= tol * want.abs(),
        "{what}: got {got:e}, reference {want:e}"
    );
}

/// Pearson, likelihood ratio, phi, V, the contingency coefficient and the p-values printed for the two layers and the total of the
/// tutorial's tables of counts (docs.originlab.com/tutorials/crosstab).
#[test]
fn the_printed_numbers_of_the_tutorial() {
    let printed = [
        ("tutorial, first layer", [24.88134, 27.39901, 0.49634, 0.35096, 0.44459], [0.0, 0.0]),
        ("tutorial, second layer", [2.61078, 2.68512, 0.15694, 0.11097, 0.15504], [0.62491, 0.61182]),
        ("tutorial, total", [20.67931, 22.06371, 0.31607, 0.2235, 0.30137], [3.66559e-4, 1.94652e-4]),
    ];
    for (name, want, p_values) in printed {
        let t = table(TABLES.iter().find(|r| r.name == name).unwrap().counts);
        let a = association(&t);
        let got =
            [t.pearson().statistic, t.likelihood_ratio().statistic, a.phi.value, a.cramer_v.value, a.contingency.value];
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() <= 0.500001e-5, "{name}: got {g}, printed {w}");
        }
        for (p, w) in [(t.pearson().p, p_values[0]), (t.likelihood_ratio().p, p_values[1])] {
            // Printed as "<0.0001" for the first layer.
            assert!(if w == 0.0 { p < 1e-4 } else { (p / w - 1.0).abs() < 1e-5 }, "{name}: p {p}, printed {w}");
        }
        let sum: f64 =
            (0..t.rows()).flat_map(|i| (0..t.cols()).map(move |j| (i, j))).map(|(i, j)| t.contribution(i, j)).sum();
        close("sum of the contributions", sum, t.pearson().statistic, 1e-14);
    }
}

#[test]
fn values_and_standard_errors() {
    for r in TABLES {
        let a = association(&table(r.counts));
        // The nearly independent table has values near 1e-6 and 1e-12 of a sum near 1: fewer digits are left.
        let tol = if r.name == "nearly independent" { 1e-8 } else { 1e-11 };
        for (g, w) in [a.phi.value.abs(), a.cramer_v.value, a.contingency.value].iter().zip(r.chi) {
            close(r.name, *g, w, tol);
        }
        for (i, (g, w)) in all(&a).iter().zip(r.measures).enumerate() {
            let name = format!("{} measure {i}", r.name);
            close(&format!("{name} value"), g.value, w[0], tol);
            // NaN: lambda has no derivative there (a tie); Argos's own rule is tested below.
            if !w[1].is_nan() {
                close(&format!("{name} se"), g.se, w[1], tol);
                close(&format!("{name} ase"), g.ase, w[2], tol);
            }
        }
    }
}

#[test]
fn turning_the_table_swaps_the_directions() {
    let t = table(&[&[12, 5, 2], &[3, 9, 8]]);
    let turned = table(&[&[12, 3], &[5, 9], &[2, 8]]);
    let (a, b) = (association(&t), association(&turned));
    for (x, y) in [(a.somers_d, b.somers_d), (a.lambda, b.lambda), (a.uncertainty, b.uncertainty)] {
        for (p, q) in [(x.c_given_r, y.r_given_c), (x.r_given_c, y.c_given_r), (x.symmetric, y.symmetric)] {
            close("value", p.value, q.value, 1e-14);
            close("se", p.se, q.se, 1e-14);
            close("ase", p.ase, q.ase, 1e-14);
        }
    }
    // Reversing the order of one variable turns the sign of the ordinal measures and nothing else.
    let reversed = association(&table(&[&[3, 9, 8], &[12, 5, 2]]));
    close("gamma", reversed.gamma.value, -a.gamma.value, 1e-14);
    close("tau-b", reversed.tau_b.value, -a.tau_b.value, 1e-14);
    close("lambda", reversed.lambda.symmetric.value, a.lambda.symmetric.value, 1e-14);
    close("phi", reversed.phi.value, a.phi.value, 1e-14);
}

#[test]
fn independent_and_perfect_tables_are_exact() {
    // Every row has the same shares: 0 without rounding noise.
    let a = association(&table(&[&[3, 7, 11], &[9, 21, 33], &[30, 70, 110]]));
    assert_eq!((a.phi.value, a.cramer_v.value, a.contingency.value), (0.0, 0.0, 0.0));
    for m in all(&a) {
        assert_eq!(m.value, 0.0);
    }
    assert_eq!(a.uncertainty.symmetric.se, 0.0);
    // One level of each variable per case: 1, with no error of its own.
    for counts in [&[&[5usize, 0, 0][..], &[0, 7, 0], &[0, 0, 13]][..], &[&[3, 0], &[0, 4]]] {
        let a = association(&table(counts));
        for (i, m) in all(&a).iter().enumerate().filter(|(i, _)| *i != 2) {
            assert_eq!((m.value, m.ase), (1.0, 0.0), "measure {i}");
        }
        close("V", a.cramer_v.value, 1.0, 1e-15);
        assert!(a.cramer_v.value <= 1.0 && a.uncertainty.c_given_r.se > 0.0);
    }
    // Phi of a 2 x 2 table keeps the sign of the correlation; V does not.
    let a = association(&table(&[&[3, 17], &[11, 4]]));
    assert!(a.phi.value < 0.0 && a.cramer_v.value == -a.phi.value);
}

#[test]
fn undefined_measures_are_empty() {
    // One level, or a negative count.
    assert!(association(&table(&[&[3, 7]])).phi.value.is_nan());
    let negative = Crosstab::weighted(vec![vec![3, -1], vec![4, 9]]).unwrap();
    assert!(all(&association(&negative)).iter().all(|m| m.value.is_nan() && m.se.is_nan() && m.ase.is_nan()));
    // The smallest table there is.
    let a = association(&table(&[&[1, 0], &[0, 1]]));
    assert_eq!((a.gamma.value, a.gamma.ase), (1.0, 0.0));
    // Lambda with a tied row: the second row has 5 in both columns and counts for the column with the larger total,
    // so knowing the row changes no guess and the error is 0.
    let a = association(&table(&[&[4, 9], &[5, 5]]));
    assert_eq!((a.lambda.c_given_r.value, a.lambda.c_given_r.se), (0.0, 0.0));
}

#[test]
fn very_large_weights_do_not_overflow() {
    let big = 1_000_000_000_000_000i64;
    let t = Crosstab::weighted(vec![vec![3 * big, big], vec![big, 2 * big]]).unwrap();
    assert!(t.fisher().is_none(), "not a list of 10^15 tables");
    let small = association(&table(&[&[3, 1], &[1, 2]]));
    let a = association(&t);
    for (x, y) in all(&a).iter().zip(all(&small)) {
        close("scaled", x.value, y.value, 1e-14);
        close("scaled error", x.ase * (big as f64).sqrt(), y.ase, 1e-12);
    }
    // Sums past the range of the counts are cut off: no numbers instead of wrong ones.
    let t = Crosstab::weighted(vec![vec![i64::MAX, 1], vec![1, i64::MAX]]).unwrap();
    assert!(association(&t).phi.value.is_nan());
}

#[test]
fn tarone_beside_breslow_day() {
    let m = cmh(&STRATA, 0.05).unwrap();
    let (bd, t) = (m.breslow_day.unwrap(), m.tarone.unwrap());
    close("Breslow-Day", bd.statistic, BRESLOW_DAY, 1e-10);
    close("Breslow-Day p", bd.p, BRESLOW_DAY_P, 1e-10);
    close("Tarone", t.statistic, TARONE, 1e-10);
    close("Tarone p", t.p, TARONE_P, 1e-10);
    assert_eq!(t.df, 2.0);
    close("odds ratio", m.odds_ratio, ODDS_RATIO, 1e-13);
    close("SE of its logarithm", m.log_odds_ratio_se, LOG_ODDS_RATIO_SE, 1e-13);
}
