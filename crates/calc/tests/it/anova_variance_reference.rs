//! T773: tests for equal variances, Welch's ANOVA, the Games-Howell comparison and the power of the one-way ANOVA.
//! The numbers come from `tools/anova-variance-ref.py`: mpmath with 60 digits for the F tests, scipy's
//! `studentized_range` and `ncf` for the rest; scipy `levene`, statsmodels `anova_oneway` and pingouin agree.

use argos_calc::{
    EqualVarianceTest, WelchError, anova_one_way, anova_two_way, equal_variance_test, f_test_power, welch_anova,
};

const GROUPS: [&[f64]; 4] = [
    &[4.1, 5.3, 3.8, 4.9, 6.2],
    &[7.4, 9.9, 4.2, 12.1, 8.8, 6.0, 10.7],
    &[5.0, 5.4, 5.1],
    &[2.2, 8.9, 14.3, 6.6, 0.7, 11.8, 3.9, 9.5],
];

/// Model SS, error SS, F and p of the three tests.
const VARIANCE: [(EqualVarianceTest, [f64; 4]); 3] = [
    (
        EqualVarianceTest::LeveneAbsolute,
        [46.15471870306991, 50.03890188748515, 5.841719290924015, 0.005283430632602758],
    ),
    (EqualVarianceTest::LeveneSquared, [1554.7007361021033, 2692.941622705879, 3.656387465770453, 0.03102442885032361]),
    (
        EqualVarianceTest::BrownForsythe,
        [46.55248395445135, 54.690559523809526, 5.3909194008124315, 0.007429678402240604],
    ),
];

/// Groups, difference, standard error, q, degrees of freedom, p and half width of the Games-Howell pairs.
type Pair = (usize, usize, [f64; 6]);
const PAIRS: [Pair; 6] = [
    (
        0,
        1,
        [
            3.582857142857143,
            1.1289517141087635,
            4.4881681830599,
            7.866069385389872,
            0.05296456609372924,
            3.6295201659903205,
        ],
    ),
    (
        0,
        2,
        [
            0.3066666666666667,
            0.44614397277610346,
            0.9720901448676452,
            4.594211278884935,
            0.8974816177839009,
            1.703805864656357,
        ],
    ),
    (
        1,
        2,
        [
            -3.276190476190476,
            1.0508931521489517,
            4.408852598260563,
            6.156841112728063,
            0.07290980576626493,
            3.6087791405635734,
        ],
    ),
    (
        0,
        3,
        [
            2.3775000000000004,
            1.7350192979577244,
            1.93789933547123,
            7.885587093226103,
            0.5494056616661505,
            5.574757215553449,
        ],
    ),
    (
        1,
        3,
        [
            -1.2053571428571428,
            1.978793555951411,
            0.8614503588840838,
            11.45349973802847,
            0.9271292548770987,
            5.916867132637551,
        ],
    ),
    (
        2,
        3,
        [
            2.0708333333333333,
            1.6852704259940476,
            1.7377629965154495,
            7.071101766908494,
            0.6297597016082399,
            5.563596738925424,
        ],
    ),
];

fn close(got: f64, want: f64, rel: f64, what: &str) {
    assert!((got - want).abs() <= rel * want.abs(), "{what}: {got} is not {want}");
}

fn moved(level: f64, unit: f64) -> Vec<Vec<f64>> {
    GROUPS.iter().map(|g| g.iter().map(|v| level + v * unit).collect()).collect()
}

fn refs(groups: &[Vec<f64>]) -> Vec<&[f64]> {
    groups.iter().map(Vec::as_slice).collect()
}

/// Levels and units the data are moved to, and the digits that leaves.
const PLACES: [(f64, f64, f64); 8] = [
    (0.0, 1.0, 1e-12),
    (0.0, 1e-12, 1e-12),
    (0.0, 1e12, 1e-12),
    (0.0, 1e-90, 1e-12),
    (0.0, 1e70, 1e-12),
    (1e6, 1.0, 1e-8),
    (-45000.0, 1e-3, 1e-6),
    (1e12, 100.0, 1e-4),
];

#[test]
fn the_three_tests_for_equal_variance_match_the_reference_in_every_unit() {
    for (level, unit, rel) in PLACES {
        for (test, [model, error, f, p]) in VARIANCE {
            let t = equal_variance_test(&moved(level, unit), test).unwrap();
            assert_eq!((t.model.df, t.error.df), (3.0, 19.0));
            let what = format!("{test:?} {level} {unit}");
            close(t.model.f, f, rel, &what);
            close(t.model.p, p, 10.0 * rel, &what);
            if unit == 1.0 {
                close(t.model.sum_sq, model, rel, &what);
                close(t.error.sum_sq, error, rel, &what);
                close(t.error.mean_sq, error / 19.0, rel, &what);
            }
        }
    }
}

#[test]
fn missing_and_unusable_groups() {
    use EqualVarianceTest::{BrownForsythe, LeveneAbsolute, LeveneSquared};
    // Missing numbers and empty groups change nothing.
    let mut holes = moved(0.0, 1.0);
    holes[1].insert(2, f64::NAN);
    holes.push(vec![f64::NAN]);
    for test in EqualVarianceTest::ALL {
        assert_eq!(
            format!("{:?}", equal_variance_test(&holes, test)),
            format!("{:?}", equal_variance_test(&GROUPS, test))
        );
        let none: [&[&[f64]]; 4] = [&[], &[&[1.0, 2.0]], &[&[1.0], &[2.0]], &[&[1.0, f64::INFINITY], &[2.0, 3.0]]];
        for groups in none {
            assert_eq!(equal_variance_test(groups, test), None);
        }
        // Two numbers per group: their deviations are equal, so nothing varies within a group.
        for level in [0.0, 1e6, -3e9] {
            let pairs = [vec![level + 0.1, level + 0.7], vec![level + 3.3, level + 9.1], vec![level + 5.0; 4]];
            let t = equal_variance_test(&pairs, test).unwrap();
            assert_eq!(t.error.sum_sq, 0.0, "{test:?} {level}");
            assert!(t.model.sum_sq > 0.0 && t.model.f.is_nan() && t.model.p.is_nan());
        }
        // The same shape on two levels: the deviations differ by rounding only.
        let same = [vec![0.1, 0.4, 1.1, 1.7], vec![1000.1, 1000.4, 1001.1, 1001.7]];
        let t = equal_variance_test(&same, test).unwrap();
        assert_eq!((t.model.sum_sq, t.model.f, t.model.p), (0.0, 0.0, 1.0), "{test:?}");
        // Constant groups have no deviations at all.
        let t = equal_variance_test(&[[3.0; 3], [0.1; 3]], test).unwrap();
        assert!(t.model.sum_sq == 0.0 && t.model.f.is_nan());
    }
    // By hand: the deviations a, b, b of a group add 2/3 (a - b)^2, and both groups have the same ones.
    for (test, sum) in [(LeveneAbsolute, 4.0 / 27.0), (LeveneSquared, 4.0 / 27.0), (BrownForsythe, 4.0 / 3.0)] {
        let t = equal_variance_test(&[[0.0, 1.0, 1.0], [2.0, 2.0, 1.0]], test).unwrap();
        assert_eq!((t.model.sum_sq, t.model.p), (0.0, 1.0), "{test:?}");
        close(t.error.sum_sq, sum, 1e-14, "error SS");
    }
}

#[test]
fn welch_and_games_howell_match_the_reference_in_every_unit() {
    for (level, unit, rel) in PLACES {
        let groups = moved(level, unit);
        let r = welch_anova(&refs(&groups)).unwrap();
        close(r.f, 3.4566392031733812, rel, "F");
        assert_eq!(r.df1, 3.0);
        close(r.df2, 9.548036417549572, rel, "second DF");
        close(r.p, 0.0615206734109971, 10.0 * rel, "p");
        for (g, (i, j, [diff, se, q, df, p, half])) in r.games_howell(0.05).iter().zip(PAIRS) {
            let c = g.pair;
            let what = format!("{i} {j} at {level} {unit}");
            assert_eq!((c.i, c.j), (i, j));
            close(c.diff, diff * unit, 20.0 * rel, &what);
            close(c.se, se * unit, rel, &what);
            close(c.stat, q, 20.0 * rel, &what);
            close(g.df, df, rel, &what);
            close(c.p, p, (20.0 * rel).max(1e-8), &what);
            close((c.ucl - c.lcl) / 2.0, half * unit, rel.max(1e-8), &what);
            close((c.ucl + c.lcl) / 2.0, diff * unit, 200.0 * rel, &what);
            assert!(!c.significant);
        }
    }
}

/// With two groups Welch's F is the square of Welch's t, and Games-Howell has its p.
#[test]
fn two_groups_are_welchs_t_test() {
    let (a, b) = (GROUPS[1], GROUPS[3]);
    let r = welch_anova(&[a, b]).unwrap();
    let t = argos_calc::ttest_two(a, b, 0.0, argos_calc::Tail::Two, 0.05, false).unwrap();
    close(r.f, t.t * t.t, 1e-12, "F");
    close(r.df2, t.df, 1e-12, "DF");
    close(r.p, t.p, 1e-10, "p");
    let g = r.games_howell(0.05)[0];
    close(g.df, t.df, 1e-12, "DF");
    close(g.pair.p, t.p, 1e-8, "p");
}

#[test]
fn welch_names_what_it_cannot_do() {
    assert_eq!(welch_anova(&[GROUPS[0]]), Err(WelchError::TooFewGroups));
    assert_eq!(welch_anova(&[GROUPS[0], &[1.0, f64::NAN]]), Err(WelchError::TooFewData { group: 1, n: 1 }));
    assert_eq!(welch_anova(&[GROUPS[0], &[1.0, f64::INFINITY]]), Err(WelchError::NotFinite));
    // A group without variance has no weight; the pairs with another group still have a standard error.
    let r = welch_anova(&[GROUPS[0], &[0.1; 7], GROUPS[2], &[0.1; 3]]).unwrap();
    assert!(r.constant == Some(1) && r.f.is_nan() && r.p.is_nan() && r.df2.is_nan());
    let pairs = r.games_howell(0.05);
    let (varied, both) = (pairs[0], pairs[4]);
    assert!((varied.df - 4.0).abs() < 1e-12 && varied.pair.p > 0.0 && varied.pair.significant, "{varied:?}");
    assert_eq!((both.pair.i, both.pair.j, both.pair.p, both.pair.stat), (1, 3, 1.0, 0.0));
    assert!(both.df.is_nan() && !both.pair.significant);
    // The same means up to rounding: F is 0, not noise.
    let a = [0.1, 0.4, 0.7];
    let r = welch_anova(&[&a, &[0.4 - 0.05, 0.4 + 0.05], &[0.4 - 7.0, 0.4, 0.4 + 7.0]]).unwrap();
    assert_eq!((r.f, r.p), (0.0, 1.0));
    // Spreads that differ by many powers of ten.
    let r = welch_anova(&[&[1.0, 1.0 + 1e-9, 1.0 - 1e-9], &[2.0, 900.0, -800.0], &[3.0, 4.0, 5.5]]).unwrap();
    assert!(r.f.is_finite() && r.p > 0.0 && r.p < 1.0 && r.df2 >= 2.0, "{r:?}");
}

/// Two groups with the same mean beside different ones: their difference is 0 and not the rounding of the two means, and
/// a real difference that is small against the level stays.
#[test]
fn equal_means_beside_another_group_differ_by_zero() {
    let a = [1000.0, 999.9, 1000.3, 1000.3, 999.9, 999.8, 999.8];
    let b = [1000.1, 999.9, 999.9, 1000.3, 1000.0, 999.8];
    for unit in [1.0, 1e-12, 1e90, -1.0] {
        let at = |g: &[f64]| g.iter().map(|v| v * unit).collect::<Vec<f64>>();
        // The third group is far away; its size must not decide what counts as rounding between the other two.
        let far = at(&[3e12, 5e12, 4e12]);
        let near = at(&[1000.4, 1000.1, 1000.2]);
        let r = welch_anova(&[&at(&a), &at(&b), &near, &far]).unwrap();
        let pairs = r.games_howell(0.05);
        let same = pairs[0].pair;
        assert_eq!((same.diff, same.stat, same.p), (0.0, 0.0, 1.0), "{unit}");
        assert!(same.ucl > 0.0 && same.lcl == -same.ucl, "{same:?}");
        // The exact mean of `near` is 1000 + 7/30.
        for (g, i) in [(pairs[1], 0), (pairs[2], 1)] {
            assert_eq!((g.pair.i, g.pair.j), (i, 2));
            close(g.pair.diff, 7.0 / 30.0 * unit, 1e-11, "difference");
        }
    }
    // Whole numbers near 1e12, as times in milliseconds are: the means differ by 0.1 with a standard error of 0.045.
    let times = |ones: usize| (0..1000).map(|i| 1.7e12 + f64::from(u8::from(i % 10 < ones))).collect::<Vec<f64>>();
    let r = welch_anova(&[&times(5), &times(6), &times(5)]).unwrap();
    let pairs = r.games_howell(0.05);
    close(pairs[0].pair.diff, 0.1, 1e-9, "difference");
    close(pairs[0].pair.stat, 0.1 * (2.0 * 999.0 / 0.49_f64).sqrt(), 1e-9, "q");
    assert!(pairs[0].pair.significant);
    assert_eq!(pairs[1].pair.diff, 0.0);
}

/// scipy `ncf.sf(f.isf(0.05, 3, N - 4), 3, N - 4, SS model / MSE * N / 23)`.
#[test]
fn power_of_the_one_way_table_for_total_sample_sizes() {
    let r = anova_one_way(&GROUPS).unwrap();
    let sizes = [23.0, 50.0, 100.0, 200.0, 20000.0, 4.0, 1e9];
    let want = [0.31945174636078005, 0.6907067638619799, 0.9593326622227131, 0.9997771958908357, 1.0];
    let got = r.powers(0.05, &sizes);
    for (g, w) in got.iter().zip(want) {
        close(*g, w, 1e-9, "power");
    }
    // Four numbers leave four groups no error degrees of freedom.
    assert!(got[5].is_nan() && got[6] == 1.0, "{got:?}");
    // Without an effect the power is alpha; without error it does not exist.
    let flat = anova_one_way(&[&[1.0, 3.0], &[1.0, 3.0]]).unwrap();
    close(flat.powers(0.01, &[60.0])[0], 0.01, 1e-9, "no effect");
    assert!(anova_one_way(&[&[1.0, 1.0], &[2.0, 2.0]]).unwrap().powers(0.05, &[60.0])[0].is_nan());
}

/// In a two-way table with one factor that does nothing to the others, each term has the power of its own F.
#[test]
fn two_way_powers_and_effect_sizes_follow_the_table() {
    let a = [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1];
    let b = [0, 0, 1, 1, 2, 2, 0, 0, 1, 1, 2, 2];
    let y = [1.0, 2.0, 4.0, 5.5, 3.0, 2.5, 3.0, 5.0, 8.0, 9.0, 2.0, 4.5];
    let r = anova_two_way(&a, &b, &y, true).unwrap();
    // scipy: SS / MSE and the degrees of freedom of the table in the formulas of the specification.
    let ncp = |ss: f64, size: f64| ss / r.error.mean_sq * size / 12.0;
    for row in [r.factor_a, r.factor_b, r.interaction_row.unwrap()] {
        let got = r.powers(&row, 0.05, &[12.0, 50.0]);
        assert_eq!(got[0], argos_calc::f_test_power(row.df, 6.0, ncp(row.sum_sq, 12.0), 0.05).unwrap());
        assert_eq!(got[1], argos_calc::f_test_power(row.df, 44.0, ncp(row.sum_sq, 50.0), 0.05).unwrap());
        let e = r.effect_size(&row);
        close(e.eta_squared, row.sum_sq / r.total.sum_sq, 1e-14, "eta");
        close(e.partial_eta_squared, row.sum_sq / (row.sum_sq + r.error.sum_sq), 1e-14, "partial eta");
    }
    // The cells of the design, as groups, give the test for equal variances.
    assert_eq!(r.equal_variance_test(EqualVarianceTest::BrownForsythe).unwrap().model.df, 5.0);
    let one = anova_one_way(&GROUPS).unwrap();
    let e = one.effect_size();
    close(e.eta_squared, one.r_squared, 1e-14, "eta");
    close(e.partial_omega_squared, e.omega_squared, 1e-12, "omega");
    close(e.cohen_f, (e.eta_squared / (1.0 - e.eta_squared)).sqrt(), 1e-12, "Cohen's f");
}

/// Both sides of the limit where the numerator's spread is left out, against scipy `ncf.sf`, and nearly exact tables.
#[test]
fn power_of_a_very_large_noncentrality() {
    for (df1, df2, ncp, alpha, want) in [
        (1.0, 1.0, 9e6, 1e-4, 0.3625298546861),
        (1.0, 1.0, 1.1e7, 1e-4, 0.39761525681155),
        (3.0, 1.0, 1.1e7, 1e-4, 0.20551195527329),
        (2.0, 2.0, 2e7, 1e-7, 0.632120595423),
    ] {
        close(f_test_power(df1, df2, ncp, alpha).unwrap(), want, 2e-7, &format!("{df1} {df2} {ncp}"));
    }
    for ncp in [1e9, 1e15, 1e17, 1e30, 1e300] {
        assert_eq!(f_test_power(3.0, 10.0, ncp, 0.05), Some(1.0), "{ncp}");
    }
}
