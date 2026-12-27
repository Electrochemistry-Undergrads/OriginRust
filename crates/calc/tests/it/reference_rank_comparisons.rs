//! Dunn's and Nemenyi's comparisons (T791) against numpy and scipy (Z from the definition written out in numpy,
//! adjustments by statsmodels `multipletests`, Nemenyi by `scipy.stats.studentized_range` with infinite degrees of
//! freedom). The mileage table is the one OriginLab's tutorial "Non-parametric Statistics Overview" prints, with the
//! chi-square 12.59645, p 0.0056 of its report.

use argos_calc::{PAdjust, RankPair, adjust_p, dunn, dunn_blocks, friedman, kruskal_wallis, nemenyi};

const GMC: [f64; 7] = [26.1, 28.4, 24.3, 26.2, 27.8, 30.6, 28.1];
const INFINITI: [f64; 6] = [32.2, 34.3, 29.5, 35.6, 32.5, 30.2];
const SAAB: [f64; 5] = [24.5, 23.5, 26.4, 27.1, 29.9];
const KIA: [f64; 4] = [28.4, 34.2, 29.5, 32.2];

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-10 * b.abs().max(1.0), "{a} != {b}");
}

/// `((i, j), diff, se, z, p, Bonferroni, Holm)`
type Expected = ((usize, usize), f64, f64, f64, f64, f64, f64);

fn check(run: impl Fn(PAdjust) -> Vec<RankPair>, expected: &[Expected]) {
    for adjust in PAdjust::ALL {
        let got = run(adjust);
        assert_eq!(got.len(), expected.len());
        for (c, &((i, j), diff, se, z, p, bonferroni, holm)) in got.iter().zip(expected) {
            assert_eq!((c.i, c.j), (i, j));
            close(c.diff, diff);
            close(c.se, se);
            close(c.stat, z);
            close(c.p, p);
            close(
                c.p_adjusted,
                match adjust {
                    PAdjust::None => p,
                    PAdjust::Bonferroni => bonferroni,
                    PAdjust::Holm => holm,
                },
            );
        }
    }
}

#[test]
fn dunn_of_the_tutorial_mileage() {
    let groups: [&[f64]; 4] = [&GMC, &INFINITI, &SAAB, &KIA];
    let k = kruskal_wallis(&groups).unwrap();
    assert_eq!(format!("{:.5} {:.4}", k.chi_square, k.p), "12.59645 0.0056");
    check(
        |a| dunn(&groups, a),
        &[
            (
                (0, 1),
                10.047619047619047,
                3.6096368872851863,
                2.7835539588514893,
                0.00537669182853443,
                0.032260150971206575,
                0.02688345914267215,
            ),
            ((0, 2), -1.5857142857142854, 3.7990331745359227, -0.41739943108235456, 0.6763862709452966, 1.0, 1.0),
            (
                (1, 2),
                -11.633333333333333,
                3.9287301555236187,
                -2.9610924835286503,
                0.0030654987253547995,
                0.018392992352128795,
                0.018392992352128795,
            ),
            (
                (0, 3),
                7.339285714285714,
                4.06662205841487,
                1.8047621856323912,
                0.07111190407738194,
                0.4266714244642916,
                0.2133357122321458,
            ),
            ((1, 3), -2.708333333333332, 4.188040417627621, -0.6466827115454412, 0.5178373144730621, 1.0, 1.0),
            (
                (2, 3),
                8.925,
                4.352339272489812,
                2.0506213880000077,
                0.04030383187066263,
                0.24182299122397577,
                0.16121532748265052,
            ),
        ],
    );
}

#[test]
fn dunn_with_ties_and_missing_numbers() {
    let groups: [&[f64]; 3] =
        [&[1.0, 2.0, 3.0, f64::NAN, 3.0, 5.0], &[2.0, 3.0, 3.0, 4.0], &[6.0, 6.0, 7.0, 8.0, 9.0, 3.0]];
    check(
        |a| dunn(&groups, a),
        &[
            (
                (0, 1),
                0.7750000000000004,
                2.9404810102139023,
                0.26356232103115124,
                0.7921171955934057,
                1.0,
                0.7921171955934057,
            ),
            (
                (0, 2),
                6.733333333333334,
                2.6542867394533878,
                2.536776917598574,
                0.011187822114852974,
                0.03356346634455892,
                0.03356346634455892,
            ),
            (
                (1, 2),
                5.958333333333334,
                2.8294791713232987,
                2.105805688100091,
                0.03522123454972926,
                0.10566370364918778,
                0.07044246909945852,
            ),
        ],
    );
}

#[test]
fn dunn_and_nemenyi_after_friedman() {
    let cols: [&[f64]; 3] = [
        &[31.0, 31.0, 45.0, 21.0, 42.0, 32.0, 29.0, 50.0],
        &[27.0, 28.0, 29.0, 18.0, 36.0, 17.0, 29.0, 41.0],
        &[24.0, 18.0, 46.0, 48.0, 24.0, 40.0, 29.0, 33.0],
    ];
    let f = friedman(&cols).unwrap();
    let sums: Vec<f64> = f.groups.iter().map(|g| g.rank_sum).collect();
    assert_eq!(sums, [20.0, 13.0, 15.0]);
    check(
        |a| dunn_blocks(&sums, f.n, a),
        &[
            ((0, 1), -0.875, 0.5, -1.75, 0.08011831372763417, 0.24035494118290252, 0.24035494118290252),
            ((0, 2), -0.625, 0.5, -1.25, 0.2112995473337107, 0.6338986420011321, 0.4225990946674214),
            ((1, 2), 0.25, 0.5, 0.5, 0.6170750774519738, 1.0, 0.6170750774519738),
        ],
    );
    let expected = [
        (2.4748737341529163, 0.18675814190038842),
        (1.7677669529663687, 0.4237284314482518),
        (0.7071067811865475, 0.8713081045015412),
    ];
    for (c, (q, p)) in nemenyi(&sums, f.n).iter().zip(expected) {
        close(c.stat, q);
        assert!((c.p_adjusted - p).abs() < 1e-9, "{} != {p}", c.p_adjusted);
        assert_eq!(c.p, c.p_adjusted);
    }
}

#[test]
fn comparisons_of_constant_data_say_nothing_differs() {
    for n in [3, 700] {
        let a = vec![0.1; n];
        let b = vec![0.1; n + 1];
        let c = dunn(&[&a, &b], PAdjust::Bonferroni);
        assert_eq!((c[0].diff, c[0].se, c[0].stat, c[0].p_adjusted), (0.0, 0.0, 0.0, 1.0));
    }
    // Treatments tied in every block still have the standard error of the blocks.
    let c = nemenyi(&[6.0, 6.0, 6.0], 3);
    assert_eq!((c[0].stat, c[0].p), (0.0, 1.0));
    assert!(dunn(&[&[1.0]], PAdjust::None).is_empty());
    assert!(dunn(&[&[1.0], &[f64::NAN]], PAdjust::None).is_empty());
    assert_eq!(adjust_p(&[0.04, 0.01, 0.03], PAdjust::Holm), [0.06, 0.03, 0.06]);
    assert!(adjust_p(&[], PAdjust::Holm).is_empty());
}
