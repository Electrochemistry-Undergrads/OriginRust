//! Independent check of the quality, life-data and other statistics tools (T748). References: scipy 1.18,
//! statsmodels 0.15, numpy, closed forms and the definitions in `docs/spec/statistics.md`. None of these numbers
//! come from Origin. The script that wrote the fixtures is not part of the repository.

#[path = "../fixtures/independent_quality.rs"]
mod fixtures;

use argos_calc::binscatter::{Bin, BinRule, binned_scatter};
use argos_calc::mixture::{MixtureKind, MixtureOptions, mixture_design};
use argos_calc::montecarlo::{InputDist, draw, draw_correlated, summarize};
use argos_calc::{RankTest, StemLeafOptions, kaplan_meier, polygon_area, rank_test, stats, stem_and_leaf};
use fixtures::*;

/// `a` within `tol` of `b`, relative to `|b|` when that is above 1.
#[track_caller]
fn close(a: f64, b: f64, tol: f64, what: &str) {
    if b.is_nan() {
        assert!(a.is_nan(), "{what}: {a} vs NaN");
    } else {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{what}: {a} vs {b}");
    }
}

#[test]
fn monte_carlo_draws_are_the_scipy_quantiles_of_the_uniforms() {
    let inputs = [
        InputDist::Normal { mean: 1e6, sd: 0.001 },
        InputDist::Uniform { low: -5.0, high: 3.0 },
        InputDist::Lognormal { mu: -1.0, sigma: 0.7 },
        InputDist::Triangular { low: 2.0, mode: 2.0, high: 5.0 },
        InputDist::Triangular { low: -4.0, mode: 0.0, high: 0.0 },
        InputDist::Triangular { low: 10.0, mode: 13.0, high: 20.0 },
    ];
    let got = draw(&inputs, 40, 12345).unwrap();
    for (j, (g, want)) in got.iter().zip(DRAWS).enumerate() {
        assert_eq!(g.len(), want.len());
        for (i, (&a, &b)) in g.iter().zip(want).enumerate() {
            // statrs' normal quantile against scipy's.
            close(a, b, 1e-9, &format!("input {j} draw {i}"));
        }
    }
}

#[test]
fn monte_carlo_correlated_draws_are_a_gaussian_copula() {
    let inputs = [
        InputDist::Normal { mean: 3.0, sd: 2.0 },
        InputDist::Uniform { low: 0.0, high: 1.0 },
        InputDist::Lognormal { mu: 0.0, sigma: 0.5 },
    ];
    let got = draw_correlated(&inputs, 50, 9, &[(0, 1, 0.8), (0, 2, -0.3), (1, 2, 0.1)]).unwrap();
    for (j, (g, want)) in got.iter().zip(CORRELATED).enumerate() {
        for (i, (&a, &b)) in g.iter().zip(want).enumerate() {
            close(a, b, 1e-8, &format!("input {j} draw {i}"));
        }
    }
}

#[test]
fn monte_carlo_summary_matches_numpy() {
    let s = summarize(SUMMARY_X, Some(1e6 - 1.0), Some(1e6 + 2.0));
    let got = [s.mean, s.sd, s.p05, s.median, s.p95, s.out_of_spec, s.cp, s.cpk];
    for (k, (&a, &b)) in got.iter().zip(SUMMARY).enumerate() {
        close(a, b, 1e-9, &format!("summary {k}"));
    }
}

fn choose(n: usize, k: usize) -> usize {
    (0..k).fold(1, |c, i| c * (n - i) / (i + 1))
}

#[test]
fn mixture_designs_have_the_lattice_and_centroid_points() {
    let base = |q, kind, degree| MixtureOptions {
        components: q,
        kind,
        degree,
        axial: false,
        centroid: false,
        replicates: 1,
        totals: vec![1.0],
        lower: vec![],
        randomize: false,
        seed: 1,
    };
    for q in 2..=6 {
        for (kind, m) in [(MixtureKind::SimplexLattice, 1), (MixtureKind::SimplexLattice, 4)]
            .into_iter()
            .chain([(MixtureKind::SimplexCentroid, 1)])
        {
            let d = mixture_design(&base(q, kind, m)).unwrap();
            let want = match kind {
                MixtureKind::SimplexLattice => choose(q + m - 1, m),
                MixtureKind::SimplexCentroid => (1 << q) - 1,
            };
            assert_eq!(d.blend_count, want, "q {q} m {m}");
            assert_eq!(d.runs.len(), want);
            for (i, z) in d.blends.iter().enumerate() {
                close(z.iter().sum(), 1.0, 1e-12, "sum");
                assert!(d.blends[..i].iter().all(|o| o.iter().zip(z).any(|(a, b)| (a - b).abs() > 1e-9)));
                for &v in z {
                    let nonzero = z.iter().filter(|v| **v > 0.0).count() as f64;
                    let ok = match kind {
                        MixtureKind::SimplexLattice => (v * m as f64 - (v * m as f64).round()).abs() < 1e-12,
                        MixtureKind::SimplexCentroid => v == 0.0 || (v - 1.0 / nonzero).abs() < 1e-12,
                    };
                    assert!(v >= 0.0 && ok, "{z:?}");
                }
            }
        }
    }
    // x_i = L_i + (T - sum L) z_i, the totals in the order given.
    let mut o = base(3, MixtureKind::SimplexLattice, 2);
    o.totals = vec![100.0, 40.0];
    o.lower = vec![10.0, 5.0, 0.0];
    let d = mixture_design(&o).unwrap();
    assert_eq!(d.runs.len(), 12);
    for (i, run) in d.runs.iter().enumerate() {
        let t = if i < 6 { 100.0 } else { 40.0 };
        for (k, (&x, l)) in run.iter().zip([10.0, 5.0, 0.0]).enumerate() {
            close(x, l + (t - 15.0) * d.blends[i][k], 1e-12, "amount");
        }
    }
}

#[test]
fn kaplan_meier_with_ties_and_censoring_matches_statsmodels() {
    let km = kaplan_meier(KM_T, KM_CENSORED, 0.95).unwrap();
    assert_eq!(km.steps.len(), KM_STEPS.len());
    for (s, &(t, v, se)) in km.steps.iter().zip(KM_STEPS) {
        assert_eq!(s.time, t);
        close(s.survival, v, 1e-12, "S");
        close(s.se, se, 1e-12, "Greenwood SE");
    }
}

fn groups(t: &[f64], c: &[bool], sizes: &[usize]) -> Vec<(Vec<f64>, Vec<bool>)> {
    let mut at = 0;
    sizes
        .iter()
        .map(|&n| {
            at += n;
            (t[at - n..at].to_vec(), c[at - n..at].to_vec())
        })
        .collect()
}

const TESTS: [RankTest; 3] = [RankTest::LogRank, RankTest::Breslow, RankTest::TaroneWare];

#[test]
fn rank_tests_of_three_groups_with_ties_match_statsmodels() {
    let g = groups(KM_T, KM_CENSORED, &KM_SIZES);
    for (test, (chi, p)) in TESTS.into_iter().zip(RANK) {
        let r = rank_test(&g, test).unwrap();
        assert_eq!(r.df, 2);
        close(r.chi_square, chi, 1e-10, "chi-square");
        close(r.p, p, 1e-10, "p");
    }
}

/// A third group censored before the first event is never compared: it carries no information, so the statistic
/// is that of the other two (the covariance matrix of the three is singular).
#[test]
fn a_group_censored_before_the_first_event_does_not_change_the_rank_tests() {
    let g = vec![
        (vec![1.0, 2.0, 3.0, 4.0, 5.0], vec![false; 5]),
        (vec![10.0, 11.0, 12.0, 13.0, 14.0], vec![false; 5]),
        (vec![0.5, 0.6], vec![true; 2]),
    ];
    for (test, (chi, _)) in TESTS.into_iter().zip(EARLY) {
        let r = rank_test(&g, test).unwrap();
        close(r.chi_square, chi, 1e-10, "chi-square");
    }
}

/// `kaplan_meier` leaves negative times out; the rank test of the same cases has to as well.
#[test]
fn rank_tests_leave_negative_times_out_as_the_estimator_does() {
    let g = vec![(vec![1.0, 2.0, -3.0, 4.0], vec![false; 4]), (vec![3.0, 5.0, -6.0, 8.0], vec![false; 4])];
    assert_eq!(kaplan_meier(&g[0].0, &g[0].1, 0.95).unwrap().n, 3);
    let r = rank_test(&g, RankTest::LogRank).unwrap();
    close(r.chi_square, NO_NEGATIVE_LOGRANK, 1e-10, "chi-square");
}

#[test]
fn control_chart_constants_match_quadrature() {
    for n in 2..=10 {
        // The six decimals of the table.
        close(argos_calc::qc::d2(n).unwrap(), D2[n - 2], 1e-6, "d2");
        close(argos_calc::qc::d3(n).unwrap(), D3[n - 2], 1e-6, "d3");
    }
}

#[track_caller]
fn check_bins(got: &[Bin], want: &[(f64, f64, f64, usize, f64, f64, f64)]) {
    assert_eq!(got.len(), want.len());
    for (b, &(from, to, xm, n, ym, sd, ci)) in got.iter().zip(want) {
        assert_eq!(b.n, n);
        for (a, w) in [(b.x_from, from), (b.x_to, to), (b.x_mean, xm), (b.y_mean, ym), (b.y_sd, sd)] {
            close(a, w, 1e-12, "bin");
        }
        close(argos_calc::binscatter::BinError::Ci95.of(b), ci, 1e-9, "95 % half-width");
    }
}

#[test]
fn binned_scatter_matches_numpy() {
    check_bins(&binned_scatter(BIN_X, BIN_Y, BinRule::EqualCount(4)).unwrap(), BIN_COUNT);
    check_bins(&binned_scatter(BIN_X, BIN_Y, BinRule::EqualWidth(4)).unwrap(), BIN_WIDTH);
}

/// Bins of width 0.1 are [k/10, (k+1)/10): the decimal 0.3 opens the fourth bin.
#[test]
fn binned_scatter_of_a_decimal_width_puts_an_edge_value_in_the_upper_bin() {
    let x = [0.0, 0.1, 0.2, 0.3, 0.4, 0.6, 0.7];
    let bins = binned_scatter(&x, &x, BinRule::Width(0.1)).unwrap();
    let means: Vec<f64> = bins.iter().map(|b| b.x_mean).collect();
    assert_eq!(means, x, "one point a bin");
}

#[test]
fn stem_and_leaf_keeps_the_last_digit_of_large_values() {
    let o = StemLeafOptions { leaf_unit: Some(0.1), auto_split: false, max_leaves: 50, trim_outliers: false };
    let s = stem_and_leaf(&[10_009_999.5, 10_009_999.7], &o).unwrap();
    assert_eq!(s.lines.len(), 1);
    assert_eq!(s.lines[0].leaves, "57");
}

/// Equal values have no spread: SD 0, and no skewness or kurtosis (scipy gives NaN).
#[test]
fn descriptive_statistics_of_equal_values_have_no_shape() {
    for (v, n) in [(0.1, 3), (0.7, 6)] {
        let s = stats(&vec![v; n]);
        assert_eq!(s.sd, 0.0, "{n} times {v}");
        assert!(s.skewness.is_nan() && s.kurtosis.is_nan(), "{n} times {v}: {} {}", s.skewness, s.kurtosis);
    }
}

/// NIST StRD NumAcc4: mean 10000000.2 and SD 0.1 exactly (1001 values).
#[test]
fn descriptive_statistics_at_a_large_offset_match_nist_numacc4() {
    let mut v = vec![10_000_000.2];
    for _ in 0..500 {
        v.extend([10_000_000.1, 10_000_000.3]);
    }
    let s = stats(&v);
    close(s.mean, 10_000_000.2, 1e-13, "mean");
    // The inputs themselves are only exact to about 2e-9.
    assert!((s.sd - 0.1).abs() < 1e-9, "sd {}", s.sd);
}

/// An L-shaped hexagon far from the origin: area 3, centroid (5/6, 5/6), perimeter 8.
#[test]
fn polygon_area_at_a_large_offset_is_the_closed_form() {
    let o = 1e9;
    let x = [0.0, 2.0, 2.0, 1.0, 1.0, 0.0].map(|v| v + o);
    let y = [0.0, 0.0, 1.0, 1.0, 2.0, 2.0].map(|v| v - o);
    let p = polygon_area(&x, &y).unwrap();
    close(p.signed_area, 3.0, 1e-12, "area");
    close(p.perimeter, 8.0, 1e-12, "perimeter");
    let c = p.centroid.unwrap();
    assert!((c.0 - o - 5.0 / 6.0).abs() < 1e-6 && (c.1 + o - 5.0 / 6.0).abs() < 1e-6, "{c:?}");
}
