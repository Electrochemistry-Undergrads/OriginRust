//! Cross tabulation against numbers measured in Origin 2016 (the `crosstab` X-function, report sheet cells read
//! at full precision; scratch run `re-workspace/scratch/stats-origin/m2/crosstab`, files `A.out.txt` and
//! `fixtures.json`). docs/spec/statistics.md section 15 lists every case.
//!
//! Tolerances:
//! - Pearson, likelihood ratio, Yates, linear association, odds ratio, relative risks, kappa, Bowker: 1e-12
//!   relative (Origin prints 17 digits; our formulas are the same closed forms). chi-square p-values: 5e-6 relative
//!   (the Yates p is compared at 5e-6 absolute): Origin's chi-square tail carries a noise of up to 2.5e-6
//!   relative (Bowker p of kappa_3x3_b, statistic 4 and df 3: 0.26146445 against the exact 0.26146413, 1.2e-6;
//!   kappa_3x3_c: 0.3748101833534989 against 0.3748092614658085, 2.46e-6; Pearson p of the numeric 2 x 2:
//!   0.18883007800059, where the exact value, which Origin's own kappa p-value gives, is 0.18883007821588), so no
//!   tighter bound is honest.
//! - Fisher left, right and two-sided: 5e-9 absolute. Origin's values are not exact hypergeometric sums (table
//!   3,1,1,3: left 0.98571428574962 where the exact value is 0.98571428571428); the largest distance from Argos's
//!   sums over the 595 Fisher tables of suite `crosstab` is 3.7e-9.
//! - A mirror table of exactly the same probability: Origin counts it in the two-sided value of some tables and
//!   not of others, by its rounding. Argos always counts it; the tables where Origin does not are listed below.

#[path = "../fixtures/origin_crosstab.rs"]
mod fixtures;

use argos_calc::Crosstab;
use fixtures::*;

fn table(t: &[&[usize]]) -> Crosstab {
    Crosstab::new(t.iter().map(|r| r.to_vec()).collect()).unwrap()
}

fn rel(name: &str, what: &str, got: f64, want: f64, tol: f64) {
    let err = (got - want).abs() / want.abs().max(1e-300);
    assert!(err <= tol || (got - want).abs() < 1e-300, "{name} {what}: got {got:e}, Origin {want:e}, rel {err:e}");
}

fn abs(name: &str, what: &str, got: f64, want: f64, tol: f64) {
    assert!((got - want).abs() <= tol, "{name} {what}: got {got:e}, Origin {want:e}");
}

/// Tables of `FISHER` where Origin leaves the mirror table out of the two-sided value (a known difference,
/// statistics.md 15.2).
const MIRROR_LEFT_OUT: &[&str] = &[
    "fisher_0",
    "fisher_1",
    "fisher_9",
    "fisher_19",
    "fisher_21",
    "fisher_24",
    "fisher_27",
    "fisher_28",
    "fisher_29",
    "fisher_30",
    "fisher_31",
    "fisher_33",
    "fisher_36",
    "fisher_38",
    "fisher_42",
    "fisher_45",
    "fisher_46",
    "fisher_47",
    "fisher_50",
];

#[test]
fn fisher_matches_origin() {
    assert!(FISHER.len() >= 50);
    for c in FISHER {
        let f = table(c.table).fisher().unwrap();
        abs(c.name, "left", f.p_less, c.left, 5e-9);
        abs(c.name, "right", f.p_greater, c.right, 5e-9);
        if MIRROR_LEFT_OUT.contains(&c.name) {
            assert!(f.p_two_sided - c.two_sided > 1e-6, "{}: listed as a difference but agrees", c.name);
        } else {
            abs(c.name, "two-sided", f.p_two_sided, c.two_sided, 5e-9);
        }
    }
}

/// The K of Origin's footnote "K cell(s) with expected count(s) less than 5" (0: no footnote), read from the
/// report tree of 40 tables (26 of them random).
const WARNINGS: &[(&[&[usize]], usize)] = &[
    (&[&[5, 5], &[5, 5]], 0),
    (&[&[6, 6], &[6, 6]], 0),
    (&[&[20, 2], &[20, 2]], 0),
    (&[&[4, 4], &[4, 4]], 6),
    (&[&[2, 1], &[1, 2]], 9),
    (&[&[2, 20], &[2, 20]], 9),
    (&[&[20, 20], &[2, 2]], 3),
    (&[&[2, 2], &[20, 20]], 3),
    (&[&[1, 1, 1], &[9, 9, 9]], 4),
    (&[&[9, 9, 9], &[1, 1, 1]], 4),
    (&[&[1, 9], &[1, 9], &[1, 9], &[1, 9]], 15),
    (&[&[3, 30], &[30, 30]], 0),
    (&[&[30, 30], &[3, 30]], 0),
    (&[&[1, 30], &[1, 30]], 9),
    (&[&[10, 0, 1], &[8, 1, 5], &[9, 0, 8], &[3, 0, 1]], 4),
    (&[&[1, 0, 4, 3, 0], &[6, 4, 0, 1, 5], &[5, 4, 0, 4, 4], &[3, 0, 1, 0, 4], &[6, 1, 2, 3, 1]], 18),
    (&[&[26, 21, 5, 3], &[18, 18, 20, 6]], 0),
    (&[&[22, 2], &[18, 1], &[19, 6], &[15, 21]], 0),
    (&[&[9, 7, 5, 4], &[3, 12, 2, 11], &[12, 3, 1, 9], &[4, 8, 7, 5], &[11, 7, 4, 9]], 0),
    (&[&[13, 5], &[24, 10]], 0),
    (&[&[0, 10, 1, 12, 8], &[9, 12, 5, 5, 11], &[5, 9, 7, 9, 12]], 6),
    (&[&[2, 3], &[5, 5], &[1, 0], &[5, 5], &[2, 5]], 15),
    (&[&[12, 28, 21, 11], &[0, 30, 14, 11], &[5, 19, 3, 15], &[1, 6, 24, 9], &[4, 23, 7, 12]], 20),
    (&[&[1, 3, 3, 4, 2], &[1, 6, 3, 6, 4], &[2, 5, 3, 2, 5], &[3, 1, 1, 0, 1], &[1, 1, 5, 1, 0]], 30),
    (&[&[4, 0, 2], &[6, 8, 5], &[9, 9, 5], &[2, 11, 8], &[9, 10, 10]], 4),
    (&[&[25, 17, 12, 12, 12], &[12, 3, 15, 20, 12]], 0),
    (&[&[1, 3, 1], &[0, 2, 4]], 12),
    (&[&[4, 1], &[4, 0]], 6),
    (&[&[6, 1], &[4, 3], &[1, 5], &[2, 2]], 12),
    (&[&[0, 6, 3, 3, 3], &[3, 2, 0, 1, 0], &[5, 2, 5, 2, 3], &[6, 5, 1, 4, 0]], 24),
    (&[&[5, 4, 0, 6], &[4, 2, 5, 6], &[0, 5, 6, 2]], 15),
    (&[&[12, 3, 8], &[8, 12, 8], &[5, 10, 3], &[9, 12, 12]], 0),
    (&[&[11, 12, 3], &[3, 8, 7], &[5, 11, 0]], 0),
    (&[&[4, 3, 11, 9], &[5, 7, 12, 11]], 5),
    (&[&[1, 0, 1, 3], &[1, 2, 1, 3], &[4, 4, 6, 0], &[3, 5, 2, 6]], 20),
    (&[&[12, 11], &[12, 3]], 0),
    (&[&[12, 10, 5], &[1, 12, 11], &[6, 7, 6], &[11, 1, 11], &[2, 2, 2]], 4),
    (&[&[28, 14, 25], &[20, 4, 19]], 0),
    (&[&[4, 4, 1, 0], &[0, 6, 5, 5], &[0, 4, 5, 1], &[3, 6, 1, 6], &[6, 1, 0, 2]], 25),
    (&[&[7, 24, 18, 10], &[8, 17, 13, 26], &[4, 1, 29, 23]], 0),
];

#[test]
fn the_small_expected_count_footnote_counts_as_origin_does() {
    for (t, k) in WARNINGS {
        assert_eq!(table(t).small_expected_footnote_count(), *k, "{t:?}");
    }
}

#[test]
fn yates_matches_origin() {
    for c in YATES {
        let y = table(c.table).yates().unwrap();
        abs(c.name, "chi-square", y.statistic, c.chi_square, 1e-12);
        assert_eq!(y.df, 1.0);
        abs(c.name, "p", y.p, c.p, 5e-6); // absolute, see the header
    }
}

#[test]
fn numeric_two_by_two_report_matches_origin() {
    let t = table(NUM2X2_TABLE);
    let p = t.pearson();
    rel("num2x2", "Pearson", p.statistic, NUM2X2_PEARSON, 1e-12);
    rel("num2x2", "Pearson p", p.p, NUM2X2_PEARSON_P, 5e-6);
    let g = t.likelihood_ratio();
    rel("num2x2", "LR", g.statistic, NUM2X2_LR, 1e-12);
    rel("num2x2", "LR p", g.p, NUM2X2_LR_P, 5e-6);
    let y = t.yates().unwrap();
    rel("num2x2", "continuity", y.statistic, NUM2X2_CONTINUITY, 1e-12);
    rel("num2x2", "continuity p", y.p, NUM2X2_CONTINUITY_P, 5e-6);
    // Linear association with the codes 1 and 2 as the level values.
    let l = t.linear_association(&[1.0, 2.0], &[1.0, 2.0]).unwrap();
    rel("num2x2", "linear association", l.statistic, NUM2X2_LINEAR_ASSOCIATION, 1e-12);
    rel("num2x2", "linear association p", l.p, NUM2X2_LINEAR_P, 5e-6);
    assert_eq!(l.df, 1.0);
    let f = t.fisher().unwrap();
    abs("num2x2", "left", f.p_less, NUM2X2_FISHER_LEFT, 5e-9);
    abs("num2x2", "right", f.p_greater, NUM2X2_FISHER_RIGHT, 5e-9);
    abs("num2x2", "two-sided", f.p_two_sided, NUM2X2_FISHER_TWO, 5e-9);
    let k = t.kappa(0.05).unwrap();
    rel("num2x2", "kappa", k.value, NUM2X2_KAPPA, 1e-12);
    rel("num2x2", "kappa se", k.se, NUM2X2_KAPPA_SE, 1e-12);
    rel("num2x2", "kappa lcl", k.lcl, NUM2X2_KAPPA_LCL, 1e-12);
    rel("num2x2", "kappa ucl", k.ucl, NUM2X2_KAPPA_UCL, 1e-12);
    rel("num2x2", "kappa z", k.z, NUM2X2_KAPPA_Z, 1e-12);
    rel("num2x2", "kappa p one", k.p_one_sided, NUM2X2_KAPPA_P_ONE, 1e-8);
    rel("num2x2", "kappa p two", k.p_two_sided, NUM2X2_KAPPA_P_TWO, 1e-8);
    let b = t.bowker().unwrap();
    rel("num2x2", "bowker", b.statistic, NUM2X2_BOWKER_CHISQ, 1e-12);
    rel("num2x2", "bowker p", b.p, NUM2X2_BOWKER_P, 5e-6);
    assert_eq!(b.df, 1.0);
}

#[test]
fn odds_ratio_and_relative_risks_match_origin() {
    for c in RATIOS {
        let t = table(c.table);
        let o = t.odds_ratio(0.05).unwrap();
        rel(c.name, "odds ratio", o.value, c.odds[0], 1e-12);
        rel(c.name, "odds lcl", o.lcl, c.odds[1], 1e-12);
        rel(c.name, "odds ucl", o.ucl, c.odds[2], 1e-12);
        for (i, r) in t.relative_risks(0.05).unwrap().iter().enumerate() {
            rel(c.name, &format!("rr{i}"), r.value, c.rr[i][0], 1e-12);
            rel(c.name, &format!("rr{i} lcl"), r.lcl, c.rr[i][1], 1e-12);
            rel(c.name, &format!("rr{i} ucl"), r.ucl, c.rr[i][2], 1e-12);
        }
    }
}

/// Origin's confidence level follows the option (`sig` 0.1 gave 1.09636 .. 51.30618 for a table with odds
/// ratio 7.5; recorded to 5 digits in the earlier screenshot run), the default 0.05 is the 1.96 above.
#[test]
fn ratio_limits_follow_alpha() {
    let t = table(&[&[12, 5], &[3, 9]]);
    let wide = t.odds_ratio(0.01).unwrap();
    let narrow = t.odds_ratio(0.10).unwrap();
    assert!(wide.lcl < narrow.lcl && narrow.ucl < wide.ucl);
}

/// A zero cell: measured on one table, [[5,0],[1,4]] (c03_2x2_zero of the earlier screenshot run, empty cell
/// b): the odds ratio and its limits are `--` (NaN); a zero relative risk is 0 with limits 0 and 0; an
/// undefined one (zero denominator) is `--`. An empty a, c or d was not measured; Argos treats them like b
/// (the second table below is that unmeasured choice, not an Origin number).
#[test]
fn zero_cells_follow_origin() {
    let t = table(&[&[5, 0], &[1, 4]]);
    let o = t.odds_ratio(0.05).unwrap();
    assert!(o.value.is_nan() && o.lcl.is_nan() && o.ucl.is_nan());
    let rr = t.relative_risks(0.05).unwrap();
    assert!(rr[0].value.is_finite() && rr[1].value.is_finite());
    assert_eq!((rr[2].value, rr[2].lcl, rr[2].ucl), (0.0, 0.0, 0.0));
    assert!(rr[3].value.is_nan());
    // An empty a gives an odds ratio of 0 with limits 0 and 0 (T700, below).
    let t = table(&[&[0, 4], &[3, 5]]);
    let o = t.odds_ratio(0.05).unwrap();
    assert_eq!((o.value, o.lcl, o.ucl), (0.0, 0.0, 0.0));
    let rr = t.relative_risks(0.05).unwrap();
    assert_eq!((rr[0].value, rr[0].lcl, rr[0].ucl), (0.0, 0.0, 0.0));
    assert!(rr[1].value.is_nan() && rr[1].lcl.is_nan());
    assert!(rr[2].value.is_finite() && rr[3].value.is_finite());
}

#[test]
fn kappa_and_bowker_match_origin() {
    for c in KAPPA {
        let t = table(c.table);
        rel(c.name, "Pearson", t.pearson().statistic, c.pearson, 1e-12);
        rel(c.name, "LR", t.likelihood_ratio().statistic, c.lr, 1e-12);
        let k = t.kappa(0.05).unwrap();
        rel(c.name, "kappa", k.value, c.kappa, 1e-12);
        rel(c.name, "se", k.se, c.se, 1e-12);
        rel(c.name, "lcl", k.lcl, c.lcl, 1e-12);
        rel(c.name, "ucl", k.ucl, c.ucl, 1e-12);
        rel(c.name, "z", k.z, c.z, 1e-12);
        rel(c.name, "p one", k.p_one_sided, c.p_one, 1e-8);
        rel(c.name, "p two", k.p_two_sided, c.p_two, 1e-8);
        let b = t.bowker().unwrap();
        rel(c.name, "bowker", b.statistic, c.bowker, 1e-12);
        assert_eq!(b.df, c.bowker_df, "{}", c.name);
        rel(c.name, "bowker p", b.p, c.bowker_p, 5e-6);
    }
}

/// Residual definitions measured on a 2 x 2 table in the earlier screenshot run: (O - E) / sqrt(E) was
/// 6/sqrt(14) = 1.60357 for the cell (a, x); the adjusted residual 3.1053.
#[test]
fn residual_definitions() {
    // Counts 20 10 / 8 22 (N = 60): E(a, x) = 30 * 28 / 60 = 14, O - E = 6.
    let t = table(&[&[20, 10], &[8, 22]]);
    assert!((t.residual(0, 0) - 6.0).abs() < 1e-12);
    assert!((t.std_residual(0, 0) - 6.0 / 14f64.sqrt()).abs() < 1e-12);
    assert!((t.std_residual(0, 0) - 1.60357).abs() < 1e-5);
    assert!((t.adj_residual(0, 0) - 6.0 / (14.0f64 * 0.5 * (1.0 - 28.0 / 60.0)).sqrt()).abs() < 1e-12);
    assert!((t.adj_residual(0, 0) - 3.1053).abs() < 1e-4);
}

/// T700, measured in Origin 2016 (re-workspace/scratch/t700, `crosstab` with the levels a and b in both columns, report
/// cells at 17 digits).
#[test]
fn empty_cells_negative_kappa_and_bowker_pairs_match_origin() {
    // Odds ratio: an empty b or c is `--`, an empty a or d 0 with limits 0 and 0.
    for (t, zero) in
        [([[0, 5], [3, 4]], true), ([[5, 0], [1, 4]], false), ([[5, 3], [0, 4]], false), ([[5, 3], [4, 0]], true)]
    {
        let o = table(&[&t[0], &t[1]]).odds_ratio(0.05).unwrap();
        if zero {
            assert_eq!((o.value, o.lcl, o.ucl), (0.0, 0.0, 0.0), "{t:?}");
        } else {
            assert!(o.value.is_nan() && o.lcl.is_nan() && o.ucl.is_nan(), "{t:?}");
        }
    }
    // A negative kappa: Prob>z is the tail beyond |Z|; sig 0.1 narrows the limits and the odds ratio's.
    let t = table(&[&[1, 6], &[5, 2]]);
    let k = t.kappa(0.05).unwrap();
    let name = "kneg";
    rel(name, "kappa", k.value, -0.5714285714285714, 1e-12);
    rel(name, "se", k.se, 0.21707883928846922, 1e-12);
    rel(name, "lcl", k.lcl, -0.9968952782397295, 1e-12);
    rel(name, "ucl", k.ucl, -0.14596186461741334, 1e-12);
    rel(name, "z", k.z, -2.1602468994692865, 1e-12);
    rel(name, "p one", k.p_one_sided, 0.015376780629637304, 1e-8);
    rel(name, "p two", k.p_two_sided, 0.030753561259274607, 1e-8);
    let k = t.kappa(0.1).unwrap();
    rel(name, "lcl 0.1", k.lcl, -0.9284914875666256, 1e-12);
    rel(name, "ucl 0.1", k.ucl, -0.2143656552905172, 1e-12);
    let o = t.odds_ratio(0.1).unwrap();
    rel(name, "or", o.value, 0.06666666666666667, 1e-12);
    rel(name, "or lcl 0.1", o.lcl, 0.007045627372396398, 1e-12);
    rel(name, "or ucl 0.1", o.ucl, 0.6308088988437057, 1e-12);
    let b = t.bowker().unwrap();
    rel(name, "mcnemar", b.statistic, 0.09090909090909091, 1e-12);
    rel(name, "mcnemar p", b.p, 0.7630246006912752, 5e-6);
    // Bowker counts every pair in its df, also the empty ones.
    for (t, stat, p) in [
        ([[4, 2, 0], [3, 5, 1], [0, 2, 6]], 0.5333333333333333, 0.9115095167225193),
        ([[4, 0, 0], [0, 5, 1], [0, 2, 6]], 0.3333333333333333, 0.9536421771442072),
    ] {
        let b = table(&[&t[0], &t[1], &t[2]]).bowker().unwrap();
        rel("bowker", "statistic", b.statistic, stat, 1e-12);
        assert_eq!(b.df, 3.0, "{t:?}");
        rel("bowker", "p", b.p, p, 5e-6);
    }
    let k = table(&[&[12, 4, 2], &[3, 10, 5], &[1, 6, 14]]).kappa(0.1).unwrap();
    rel("kap3", "lcl 0.1", k.lcl, 0.28750480644119314, 1e-12);
    rel("kap3", "ucl 0.1", k.ucl, 0.6041618602254734, 1e-12);
}
