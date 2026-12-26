//! Kaplan-Meier estimate and rank tests against Origin's `kaplanmeier` X-Function (Origin 2016). The data are ours
//! (14 cases with ties and censoring, two interleaved groups); the runs are `tools/origin-ref/kaplan-suite1.lines.txt`,
//! raw output in `re-workspace/scratch/t29/km1.out` (local). Origin prints 14 digits in its table, 17 elsewhere:
//! tolerance 1e-12 relative for table cells (1e-13 absolute for the 14-digit ones is not needed since we compare
//! the 17-digit cells), 1e-12 for quartile tables.

#![allow(clippy::excessive_precision)]

use argos_calc::{RankTest, kaplan_meier, rank_test};

const T: [f64; 14] = [3.0, 5.0, 5.0, 6.0, 8.0, 8.0, 9.0, 12.0, 12.0, 15.0, 17.0, 20.0, 22.0, 25.0];
const C: [u8; 14] = [0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0];
const G: [u8; 14] = [1, 2, 1, 2, 1, 2, 2, 1, 2, 1, 2, 1, 2, 1];

fn sample(group: Option<u8>) -> (Vec<f64>, Vec<bool>) {
    let idx: Vec<usize> = (0..14).filter(|&i| group.is_none_or(|g| G[i] == g)).collect();
    (idx.iter().map(|&i| T[i]).collect(), idx.iter().map(|&i| C[i] == 1).collect())
}

fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{what}: {a} vs {b}");
}

#[test]
fn single_sample_table_quartiles_and_mean() {
    let (t, c) = sample(None);
    let km = kaplan_meier(&t, &c, 95.0).unwrap();
    assert_eq!((km.n, km.events, km.censored), (14, 10, 4));
    // Origin: survival and Greenwood standard error at the event times (14-digit cells).
    let expect = [
        (3.0, 0.92857142857143, 0.068830293689959),
        (5.0, 0.85714285714286, 0.093521952958282),
        (6.0, 0.77922077922078, 0.11290817938292),
        (8.0, 0.62337662337662, 0.13369309939602),
        (12.0, 0.44526901669759, 0.14299898050865),
        (17.0, 0.33395176252319, 0.14420834510391),
        (20.0, 0.22263450834879, 0.13230158042728),
        (25.0, 0.0, 0.0),
    ];
    assert_eq!(km.steps.len(), expect.len());
    for (s, (t, v, se)) in km.steps.iter().zip(expect) {
        assert_eq!(s.time, t);
        close(s.survival, v, 1e-13, "S");
        close(s.se, se, 1e-12, "SE");
    }
    // Origin's per-case columns: events so far and cases left at risk.
    let events: Vec<usize> = km.rows.iter().map(|r| r.events).collect();
    assert_eq!(events, vec![1, 2, 2, 3, 4, 5, 5, 6, 7, 7, 8, 9, 9, 10]);
    let at_risk: Vec<usize> = km.rows.iter().map(|r| r.at_risk).collect();
    assert_eq!(at_risk, vec![13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0]);
    let shown: Vec<bool> = km.rows.iter().map(|r| r.survival.is_some()).collect();
    assert_eq!(shown, vec![true, true, false, true, false, true, false, false, true, false, true, true, false, true]);
    // Quartiles with limits, mean with standard error and limits.
    let q = |k: usize| (km.quartiles[k].estimate, km.quartiles[k].lower, km.quartiles[k].upper);
    assert_eq!(q(0), (Some(8.0), Some(5.0), Some(12.0)));
    assert_eq!(q(1), (Some(12.0), Some(8.0), Some(20.0)));
    assert_eq!(q(2), (Some(20.0), Some(12.0), Some(25.0)));
    close(km.mean, 14.10760667903525, 1e-12, "mean");
    close(km.mean_se, 2.283045772766588, 1e-12, "mean SE");
    close(km.mean_lower, 9.632919189356322, 1e-12, "mean lower");
    close(km.mean_upper, 18.582294168714178, 1e-12, "mean upper");
}

#[test]
fn two_groups_quartiles_means_and_rank_tests() {
    let (t1, c1) = sample(Some(1));
    let (t2, c2) = sample(Some(2));
    let a = kaplan_meier(&t1, &c1, 95.0).unwrap();
    let b = kaplan_meier(&t2, &c2, 95.0).unwrap();
    let q =
        |k: &argos_calc::KaplanMeier, i: usize| (k.quartiles[i].estimate, k.quartiles[i].lower, k.quartiles[i].upper);
    assert_eq!(q(&a, 0), (Some(8.0), Some(3.0), Some(20.0)));
    assert_eq!(q(&a, 1), (Some(20.0), Some(8.0), Some(25.0)));
    assert_eq!(q(&a, 2), (Some(25.0), Some(12.0), Some(25.0)));
    // Group 2: the upper limit is never reached for the median and the third quartile; Origin gives the largest
    // event time (17).
    assert_eq!(q(&b, 0), (Some(6.0), Some(5.0), Some(17.0)));
    assert_eq!(q(&b, 1), (Some(12.0), Some(6.0), Some(17.0)));
    assert_eq!(q(&b, 2), (Some(17.0), Some(8.0), Some(17.0)));
    close(a.mean, 15.428571428571427, 1e-12, "mean 1");
    close(a.mean_se, 3.5793992687830216, 1e-12, "se 1");
    close(a.mean_lower, 8.413077775467702, 1e-12, "lcl 1");
    close(a.mean_upper, 22.444065081675152, 1e-12, "ucl 1");
    close(b.mean, 12.428571428571429, 1e-12, "mean 2");
    close(b.mean_se, 2.4269035222248196, 1e-12, "se 2");
    close(b.mean_lower, 7.6719279310573807, 1e-12, "lcl 2");
    close(b.mean_upper, 17.185214926085479, 1e-12, "ucl 2");
    // Last censored case (group 2, time 22): the mean is cut off there.
    assert_eq!(b.last_time, 22.0);

    let groups = vec![(t1, c1), (t2, c2)];
    let expect = [
        (RankTest::LogRank, 0.2541932625715298, 0.614137863881765),
        (RankTest::Breslow, 0.18804410911201394, 0.66454950555552528),
        (RankTest::TaroneWare, 0.2396608603154573, 0.62445119350136813),
    ];
    for (test, chi, p) in expect {
        let r = rank_test(&groups, test).unwrap();
        assert_eq!(r.df, 1);
        close(r.chi_square, chi, 1e-12, test.name());
        close(r.p, p, 1e-6, test.name()); // Origin's own chi-square tail differs from the exact one by about 4e-8
    }
}

/// Second run (`kaplan-suite2.lines.txt`, raw output `km3.out`): the largest time censored or an event, and
/// three groups (one with a single case) in the rank tests.
#[test]
fn censored_largest_time_and_three_groups() {
    let t: Vec<f64> = vec![2.0, 4.0, 4.0, 7.0, 9.0, 11.0, 11.0, 14.0, 16.0, 19.0, 23.0, 23.0];
    let q =
        |k: &argos_calc::KaplanMeier, i: usize| (k.quartiles[i].estimate, k.quartiles[i].lower, k.quartiles[i].upper);
    // Last two cases censored: the mean is cut off at 23, the variance has no D / (D - 1).
    let c: Vec<bool> = [0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 1, 1].iter().map(|&x| x == 1).collect();
    let a = kaplan_meier(&t, &c, 95.0).unwrap();
    assert_eq!((a.n, a.events, a.censored), (12, 8, 4));
    assert_eq!(q(&a, 0), (Some(4.0), Some(4.0), Some(16.0)));
    assert_eq!(q(&a, 1), (Some(14.0), Some(9.0), Some(19.0)));
    assert_eq!(q(&a, 2), (Some(19.0), Some(14.0), Some(19.0)));
    close(a.mean, 13.395833333333334, 1e-12, "mean a");
    close(a.mean_se, 2.179882736344541, 1e-12, "se a");
    close(a.mean_lower, 9.1233416795774112, 1e-12, "lcl a");
    close(a.mean_upper, 17.668324987089257, 1e-12, "ucl a");
    // Last two cases events: the curve reaches 0 and the factor 10/9 applies.
    let c: Vec<bool> = [0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0].iter().map(|&x| x == 1).collect();
    let b = kaplan_meier(&t, &c, 95.0).unwrap();
    assert_eq!(q(&b, 2), (Some(19.0), Some(14.0), Some(23.0)));
    close(b.mean_se, 2.29779815964302, 1e-12, "se b");
    close(b.mean_lower, 8.8922316966905974, 1e-12, "lcl b");
    close(b.mean_upper, 17.89943496997607, 1e-12, "ucl b");

    // Three groups; the third has one case.
    let t: Vec<f64> =
        vec![2.0, 4.0, 4.0, 7.0, 9.0, 11.0, 11.0, 14.0, 16.0, 19.0, 23.0, 23.0, 5.0, 6.0, 10.0, 12.0, 12.0, 18.0, 21.0];
    let c: Vec<bool> = [0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 1, 1, 0, 0, 0, 1, 0, 0, 0].iter().map(|&x| x == 1).collect();
    let g: [usize; 19] = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3];
    let groups: Vec<(Vec<f64>, Vec<bool>)> = (1..=3)
        .map(|k| {
            let idx: Vec<usize> = (0..19).filter(|&i| g[i] == k).collect();
            (idx.iter().map(|&i| t[i]).collect(), idx.iter().map(|&i| c[i]).collect())
        })
        .collect();
    let g2 = kaplan_meier(&groups[1].0, &groups[1].1, 95.0).unwrap();
    close(g2.mean, 11.5, 1e-12, "mean g2");
    close(g2.mean_se, 2.3533368744071566, 1e-12, "se g2");
    close(g2.mean_lower, 6.8875444826719141, 1e-12, "lcl g2");
    close(g2.mean_upper, 16.112455517328087, 1e-12, "ucl g2");
    let expect = [
        (RankTest::LogRank, 1.2370946449099147, 0.53872648624554631),
        (RankTest::Breslow, 0.99190554042815171, 0.60899046137046531),
        (RankTest::TaroneWare, 1.1083149132282886, 0.57455628078914545),
    ];
    for (test, chi, p) in expect {
        let r = rank_test(&groups, test).unwrap();
        assert_eq!(r.df, 2);
        close(r.chi_square, chi, 1e-12, test.name());
        close(r.p, p, 1e-6, test.name()); // Origin's own chi-square tail differs from the exact one by about 4e-8
    }
}

/// Origin's survival-function sheet with `sfci:=1` (`kaplan-plots2.lines.txt`, raw output `plots/k2.out`, local): the
/// limits of the curve are `S -/+ z se` without a cut-off at 1 (the first rows exceed 1) and 0.
#[test]
fn curve_limits_are_linear_and_not_cut_off() {
    // (time, S, upper, lower) per group at 95 percent.
    let g1 = [
        (3.0, 0.8571428571428571, 1.1163677216739256, 0.59791799261178857),
        (8.0, 0.68571428571428572, 1.050844262977237, 0.32058430845133451),
        (12.0, 0.51428571428571423, 0.91386215529465864, 0.11470927327676989),
        (20.0, 0.25714285714285712, 0.66569966530008107, -0.15141395101436683),
        (25.0, 0.0, 0.0, 0.0),
    ];
    let g2 = [
        (6.0, 0.7142857142857143, 1.048943575369615, 0.37962785320181353),
        (8.0, 0.5714285714285714, 0.93802789055273683, 0.20482925230440596),
        (12.0, 0.38095238095238093, 0.77165206341474812, -0.0097473015099862059),
        (17.0, 0.19047619047619047, 0.51887821282394331, -0.13792583187156238),
    ];
    for (group, rows) in [(Some(1), &g1[..]), (Some(2), &g2[..])] {
        let (t, c) = sample(group);
        let km = kaplan_meier(&t, &c, 95.0).unwrap();
        // Group 2's steps start at 5 (censored, no step), so match by time.
        for &(time, s, hi, lo) in rows {
            let step = km.steps.iter().find(|st| st.time == time).unwrap_or_else(|| panic!("no step at {time}"));
            close(step.survival, s, 1e-12, "S");
            close(step.upper, hi, 1e-12, "upper");
            close(step.lower, lo, 1e-12, "lower");
        }
    }
    // One sample at 95 percent.
    let (t, c) = sample(None);
    let km = kaplan_meier(&t, &c, 95.0).unwrap();
    let s3 = &km.steps[0];
    close(s3.upper, 1.0634763252490635, 1e-12, "upper at 3");
    close(s3.lower, 0.79366653189379366, 1e-12, "lower at 3");
    let last = km.steps.last().unwrap();
    close(last.lower, -0.0, 1e-12, "lower at 25");
}

type Q = (Option<f64>, Option<f64>, Option<f64>);

/// One sample as Origin 2016's `kaplanmeier` reported it (T728, `re-workspace/scratch/t728/km1.out.txt` and
/// `km2.out.txt`, local): quartiles 25, 50 and 75 % as (estimate, lower, upper) and the mean, its standard error and
/// limits (NaN where Origin's cell is empty).
fn check_sample(name: &str, t: &[f64], cens: &[u8], quartiles: [Q; 3], mean: [f64; 4]) {
    let c: Vec<bool> = cens.iter().map(|&v| v == 1).collect();
    let km = kaplan_meier(t, &c, 95.0).unwrap();
    for (q, want) in km.quartiles.iter().zip(quartiles) {
        assert_eq!((q.estimate, q.lower, q.upper), want, "{name}: {} %", q.percent);
    }
    let got = [km.mean, km.mean_se, km.mean_lower, km.mean_upper];
    for (g, w) in got.iter().zip(mean) {
        if w.is_nan() {
            assert!(g.is_nan(), "{name}: mean values {got:?}, Origin {mean:?}");
        } else {
            close(*g, w, 1e-12, name);
        }
    }
}

/// The step where the curve drops to 0 takes no part in the quartile limits, and the largest-event-time fallback of
/// the upper limit needs a lower limit; one event that ends the curve leaves the standard error of the mean empty;
/// negative times are left out, 0 is a time; one case or no event gives no estimate or mean (T728).
#[test]
fn edge_cases_follow_origin_2016() {
    let nan = f64::NAN;
    let none = (None, None, None);
    let q = |e: f64, l: Option<f64>, u: Option<f64>| (Some(e), l, u);
    // Events at 1 and 10 of ten cases.
    let t10: Vec<f64> = (1..=10).map(f64::from).collect();
    check_sample(
        "events 1, 10",
        &t10,
        &[0, 1, 1, 1, 1, 1, 1, 1, 1, 0],
        [q(10.0, Some(1.0), Some(10.0)), q(10.0, None, None), q(10.0, None, None)],
        [9.1, 1.2074767078498865, 6.7333891404432293, 11.46661085955677],
    );
    check_sample(
        "events 1, 10 of five",
        &[1.0, 2.0, 3.0, 4.0, 10.0],
        &[0, 1, 1, 1, 0],
        [q(10.0, Some(1.0), Some(10.0)), q(10.0, Some(1.0), Some(10.0)), q(10.0, None, None)],
        [8.2, 2.2768399153212333, 3.7374757674071564, 12.662524232592842],
    );
    // A single event, at the largest time: D / (D - 1) is 1/0.
    check_sample(
        "one event last",
        &[1.0, 2.0, 3.0, 4.0, 5.0],
        &[1, 1, 1, 1, 0],
        [q(5.0, None, None), q(5.0, None, None), q(5.0, None, None)],
        [5.0, nan, nan, nan],
    );
    // A single event, first: the curve does not reach 0 and the factor is 1.
    check_sample(
        "one event first",
        &[1.0, 2.0, 3.0, 4.0, 5.0],
        &[0, 1, 1, 1, 1],
        [none, none, none],
        [4.2, 0.71554175279993282, 2.79756393507747, 5.60243606492253],
    );
    // Two tied events end the curve: factor 2 times a variance of 0.
    check_sample(
        "tied events last",
        &[1.0, 2.0, 3.0, 5.0, 5.0],
        &[1, 1, 1, 0, 0],
        [q(5.0, None, None), q(5.0, None, None), q(5.0, None, None)],
        [5.0, 0.0, 5.0, 5.0],
    );
    check_sample(
        "two events",
        &[1.0, 2.0],
        &[0, 0],
        [q(1.0, Some(1.0), Some(2.0)), q(1.0, Some(1.0), Some(2.0)), q(2.0, Some(1.0), Some(2.0))],
        [1.5, 0.5, 0.5200180077299732, 2.4799819922700266],
    );
    // Time 0 is a time; negative times are left out (N = 3 of five).
    check_sample(
        "event at 0",
        &[0.0, 1.0, 2.0, 3.0, 4.0],
        &[0, 0, 1, 0, 1],
        [q(1.0, Some(0.0), Some(3.0)), q(3.0, Some(0.0), Some(3.0)), none],
        [2.3, 0.70498226928058272, 0.91826014247074, 3.6817398575292595],
    );
    check_sample(
        "negative times",
        &[-1.0, -2.0, 3.0, 4.0, 5.0],
        &[0, 0, 0, 1, 0],
        [q(3.0, Some(3.0), Some(5.0)), q(5.0, Some(3.0), Some(5.0)), q(5.0, Some(3.0), Some(5.0))],
        [4.333333333333333, 0.769800358919501, 2.8245523545651041, 5.842114312101562],
    );
    let km = kaplan_meier(&[-2.0, 1.0, 3.0, 4.0, 6.0], &[false, false, true, false, false], 95.0).unwrap();
    assert_eq!((km.n, km.events, km.censored), (4, 3, 1));
    // One case, or no event: Origin prints 0 for the mean (once -2.5E-212); Argos gives none.
    check_sample("one case", &[5.0], &[0], [none, none, none], [nan, nan, nan, nan]);
    let km = kaplan_meier(&[5.0], &[false], 95.0).unwrap();
    assert_eq!(km.rows[0].survival, None, "Origin's table shows -- for the one case");
    check_sample("no event", &[1.0, 2.0, 3.0], &[1, 1, 1], [none, none, none], [nan, nan, nan, nan]);
}

/// Rank tests of three groups, two of them a single case (one censored, one event), and of four groups (T728).
#[test]
fn rank_tests_of_more_groups_and_single_case_groups() {
    let three = vec![
        (vec![1.0, 2.0, 3.0, 4.0], vec![false, true, false, false]),
        (vec![6.0], vec![true]),
        (vec![7.0], vec![false]),
    ];
    for (test, chi, p) in [
        (RankTest::LogRank, 3.24, 0.19789869908361468),
        (RankTest::Breslow, 2.5714285714285712, 0.27645304627333767),
        (RankTest::TaroneWare, 2.9426707739260274, 0.22961864828192036),
    ] {
        let r = rank_test(&three, test).unwrap();
        close(r.chi_square, chi, 1e-12, "chi-square");
        assert_eq!(r.df, 2);
        close(r.p, p, 1e-6, "p");
    }
    let t =
        [2., 4., 4., 7., 9., 11., 11., 14., 16., 19., 23., 23., 5., 6., 10., 12., 12., 18., 21., 3., 8., 13., 20., 22.];
    let c = [0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 1, 1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 1];
    let g = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 4, 4, 4, 4, 4];
    let four: Vec<(Vec<f64>, Vec<bool>)> = (1..=4)
        .map(|k| {
            let rows = (0..t.len()).filter(|&i| g[i] == k);
            (rows.clone().map(|i| t[i]).collect(), rows.map(|i| c[i] == 1).collect())
        })
        .collect();
    for (test, chi, p) in [
        (RankTest::LogRank, 1.9555167386990713, 0.58169053949052851),
        (RankTest::Breslow, 1.427270384503565, 0.699155054649724),
        (RankTest::TaroneWare, 1.693173394608456, 0.63845265597958079),
    ] {
        let r = rank_test(&four, test).unwrap();
        close(r.chi_square, chi, 1e-12, "chi-square");
        assert_eq!(r.df, 3);
        close(r.p, p, 1e-6, "p");
    }
}
