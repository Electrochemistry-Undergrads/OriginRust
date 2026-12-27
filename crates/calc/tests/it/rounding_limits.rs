//! F, t and p that would be made of rounding (T762): equal lanes, constant columns, exact lines and effects without
//! error. Their results are exact, so no reference is needed. A small spread on a high level is a real one; its numbers
//! are those without the level, from `tools/rounding-ref.py` (scipy, statsmodels).

use argos_calc::acf::autocorrelation;
use argos_calc::anova::ptukey_upper;
use argos_calc::arima::{ArimaOrder, Method, fit_with};
use argos_calc::binscatter::{BinRule, binned_scatter, linear_fit};
use argos_calc::capability::{CapModel, CapabilityError, WithinSigma, capability, subgroup_sd};
use argos_calc::changepoint::{ChangeKind, ChangePointError, Penalty, change_points};
use argos_calc::correlation::{CorrKind, correlation};
use argos_calc::doe::{effects, split_plot_effects};
use argos_calc::hypothesis::{Tail, ttest_one, ttest_paired};
use argos_calc::kmeans::{KmeansOptions, kmeans};
use argos_calc::normality::{anderson_darling, dagostino, lilliefors, shapiro_wilk};
use argos_calc::outlier::{dixon_q, grubbs};
use argos_calc::partcorr::{PartialCorrError, partial_correlation};
use argos_calc::qpcr::{relative_quantification, standard_curve};
use argos_calc::quantreg::quantile_regression;
use argos_calc::stability::{StabilityModel, StabilityOptions, stability};
use argos_calc::stationarity::{AdfTerms, KpssNull, StationarityError, adf, kpss};
use argos_calc::stats::{VarianceDivisor, more_stats, row_stats, stats, stats_with};
use argos_calc::trend::{TrendKind, fit};
use argos_calc::western::{Western, quantify, quantify_log2};

const V: [f64; 10] = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0, 5.0, 3.0];
const W: [f64; 10] = [2.0, 7.0, 1.0, 8.0, 2.0, 8.0, 1.0, 8.0, 2.0, 8.0];
const Z: [f64; 10] = [1.0, 2.0, 2.0, 5.0, 3.0, 7.0, 7.0, 8.0, 4.0, 6.0];
const U: [f64; 10] = [2.0, 1.0, 5.0, 3.0, 9.0, 4.0, 8.0, 7.0, 6.0, 1.0];
/// A high level that leaves `V`, `W` and `Z` exact.
const LEVEL: f64 = 1e12;
const UNITS: [f64; 4] = [1e-12, 0.1, 1.0, 1e12];

fn close(got: f64, want: f64, rel: f64, what: &str) {
    assert!((got - want).abs() <= rel * want.abs(), "{what}: got {got}, want {want}");
}

fn raised(v: &[f64]) -> Vec<f64> {
    v.iter().map(|v| v + LEVEL).collect()
}

fn near_constant(unit: f64) -> Vec<f64> {
    // 0.1 + 0.2 is the number after 0.3.
    (0..11).map(|i| if i % 3 == 0 { (0.1 + 0.2) * unit } else { 0.3 * unit }).collect()
}

/// Lanes of three groups with these ratios; the bands stand on `background`.
fn blot(ratio: [f64; 3], background: f64, log2: bool) -> Western {
    let loading = [0.3, 1.7, 2.9, 7.1];
    let (mut groups, mut target, mut load) = (Vec::new(), Vec::new(), Vec::new());
    for l in loading {
        for (g, r) in ["c", "a", "h"].iter().zip(ratio) {
            groups.push(g.to_string());
            target.push(background + r * l);
            load.push(background + l);
        }
    }
    let run = if log2 { quantify_log2 } else { quantify };
    run(&groups, &target, &load, background, "c", 0.95).unwrap()
}

#[test]
fn western_lanes_with_equal_ratios_have_no_error() {
    for background in [0.0, 0.7, 1000.3] {
        for log2 in [false, true] {
            let w = blot([0.6, 0.9, 0.6], background, log2);
            assert!(w.groups.iter().all(|(_, g)| (g.sd_ratio, g.sd_fold) == (0.0, 0.0)), "{:?}", w.groups);
            assert_eq!((w.anova.f, w.anova.p), (f64::INFINITY, 0.0), "background {background}");
            // Tukey: c - a, c - h, a - h; Dunnett and Welch: a and h against c.
            assert_eq!(w.pairs.iter().map(|p| p.p).collect::<Vec<_>>(), [0.0, 1.0, 0.0]);
            assert_eq!((w.groups[1].1.p_dunnett, w.groups[2].1.p_dunnett), (0.0, 1.0));
            assert!(w.groups[1].1.p == 0.0 && w.groups[2].1.p.is_nan());
            let same = blot([0.7; 3], background, log2);
            assert!(same.anova.f.is_nan() && same.anova.p.is_nan(), "{:?}", same.anova);
            assert!(same.pairs.iter().all(|p| p.p == 1.0));
        }
    }
}

#[test]
fn a_real_spread_of_lanes_near_the_background_counts() {
    // The ratios 1, 1.25, 1.5; 2, 2.5, 2.25; 1, 1.5, 1.25 of loading bands 4 above a background of 1e12.
    let ratios = [1.0, 1.25, 1.5, 2.0, 2.5, 2.25, 1.0, 1.5, 1.25];
    let groups: Vec<String> = (0..9).map(|i| ["c", "a", "h"][i / 3].to_string()).collect();
    let target: Vec<f64> = ratios.iter().map(|r| LEVEL + 4.0 * r).collect();
    let w = quantify(&groups, &target, &[LEVEL + 4.0; 9], LEVEL, "c", 0.95).unwrap();
    close(w.anova.f, 16.0, 1e-9, "F");
    close(w.anova.p, 0.003936433882490159, 1e-9, "p");
    close(w.pairs[0].p, 0.006493721153864596, 1e-7, "Tukey");
    close(w.pairs[1].p, 1.0, 1e-9, "Tukey");
    close(w.groups[1].1.p, 0.00804989310083771, 1e-9, "Welch");
}

#[test]
fn means_far_apart_in_units_of_their_error_take_no_time() {
    // Before T762 the panels of the integral grew with q: a q of 1e15 ran for hours.
    close(ptukey_upper(1e4, 3.0, 2.0), 3.653986551835979e-8, 1e-6, "q = 1e4");
    close(ptukey_upper(1e5, 4.0, 1.0), 1.6426454345967582e-5, 1e-6, "q = 1e5");
    for q in [1e10, 1e15, 1e300] {
        assert!(ptukey_upper(q, 3.0, 6.0) < 1e-40);
        assert_eq!(ptukey_upper(q, 3.0, 1e6), 0.0);
    }
}

#[test]
fn kmeans_variables_without_error() {
    for unit in UNITS {
        let cluster = |i: usize| i % 3;
        let place: Vec<f64> = (0..11).map(|i| (10.0 * cluster(i) as f64 + 0.3) * unit).collect();
        let r = kmeans(&[place, near_constant(unit)], &KmeansOptions::default()).unwrap();
        assert_eq!((r.anova[0].ms_error, r.anova[0].f, r.anova[0].p), (0.0, f64::INFINITY, 0.0), "unit {unit}");
        assert_eq!((r.sd[1], r.anova[1].ms_between, r.anova[1].ms_error), (0.0, 0.0, 0.0));
        assert!(r.anova[1].f.is_nan() && r.anova[1].p.is_nan());
        assert!(r.clusters.iter().all(|c| c.max_distance <= 1e-15 * unit), "{:?}", r.clusters);
    }
    // As many clusters as rows: no error degrees of freedom.
    let r = kmeans(&[vec![0.1, 0.7, 5.0]], &KmeansOptions::default()).unwrap();
    assert!(r.anova[0].f.is_nan() && r.anova[0].p.is_nan());
}

#[test]
fn a_real_spread_within_clusters_far_from_0_counts() {
    let r = kmeans(&[raised(&V)], &KmeansOptions { clusters: 2, ..Default::default() }).unwrap();
    close(r.anova[0].f, 16.287557603686633, 1e-9, "F");
    close(r.anova[0].p, 0.003757701807530951, 1e-9, "p");
}

#[test]
fn equal_differences_of_pairs() {
    for unit in UNITS {
        let b: Vec<f64> = V.iter().map(|v| (v + 0.7) * unit).collect();
        let a: Vec<f64> = b.iter().map(|v| v + 0.1 * unit).collect();
        let t = ttest_paired(&a, &b, 0.0, Tail::Two, 0.05).unwrap();
        assert_eq!((t.se, t.p), (0.0, 0.0), "unit {unit}");
        // The difference that is tested: nothing to test it with.
        assert_eq!(ttest_paired(&a, &b, 0.1 * unit, Tail::Two, 0.05), None, "unit {unit}");
    }
    let t = ttest_paired(&raised(&V), &raised(&W), 0.0, Tail::Two, 0.05).unwrap();
    close(t.t, -0.6469966392206306, 1e-12, "t");
    close(t.p, 0.5337858366853893, 1e-12, "p");
}

#[test]
fn a_column_constant_but_for_rounding_has_no_spread() {
    for unit in UNITS {
        let c = near_constant(unit);
        assert_eq!(ttest_one(&c, 0.3 * unit, Tail::Two, 0.05), None);
        assert!(grubbs(&c, 0.05).is_err() && dixon_q(&c[..8], 0.05).is_err());
        assert!(shapiro_wilk(&c).is_none() && lilliefors(&c).is_none() && anderson_darling(&c).is_none());
        assert!(dagostino(&c).omnibus.is_none());
        assert!(correlation(&c[..10], &W, CorrKind::Pearson).r.is_nan());
        assert!(autocorrelation(&c, 3).is_err());
        for kind in [ChangeKind::Mean, ChangeKind::MeanVariance] {
            let r = change_points(&c, kind, Penalty::Bic, 2);
            assert!(matches!(r, Err(ChangePointError::ConstantSeries)), "{r:?}");
        }
        for how in [WithinSigma::Ranges, WithinSigma::Pooled, WithinSigma::Sbar] {
            assert_eq!(subgroup_sd(&c, &vec![4; c.len() / 4], how, true).unwrap().0, 0.0, "{how:?}");
        }
        let k = capability(&c, Some(0.0), Some(unit), 1, CapModel::Normal);
        assert!(matches!(k, Err(CapabilityError::NoSpread)), "{k:?}");
        assert!(adf(&c, AdfTerms::Constant, None).is_err() && kpss(&c, KpssNull::Level, None).is_err());
        let line = fit(TrendKind::Linear, &V, &c[..10]).unwrap();
        assert_eq!((line.r2, line.coeffs[1]), (None, 0.0));
    }
}

#[test]
fn a_small_spread_on_a_high_level_is_no_rounding() {
    let (v, w, z) = (raised(&V), raised(&W), raised(&Z));
    let r = correlation(&v, &w, CorrKind::Pearson);
    close(r.r, 0.10492284287735881, 1e-12, "r");
    close(r.p, 0.7729913615627264, 1e-12, "p of r");
    close(shapiro_wilk(&v).unwrap().statistic, 0.9346566588472818, 1e-9, "W");
    close(grubbs(&v, 0.05).unwrap().g, 2.0649296419562355, 1e-12, "G");
    let p = partial_correlation(&[&v, &w], &[&z], false, false).unwrap();
    close(p.r(0, 1), -0.0950415023233526, 1e-9, "partial r");
    close(p.p(0, 1), 0.807834557013493, 1e-9, "p of partial r");
    close(autocorrelation(&v, 1).unwrap()[0].acf, -0.14408014571948996, 1e-12, "ACF");
    let line = fit(TrendKind::Linear, &W, &v).unwrap();
    // From fitted values near 1e12, which are rounded to 1e-4.
    close(line.r2.unwrap(), 0.01100880295746709, 1e-7, "R2");
    close(line.coeffs[1], 0.07849133537206972, 1e-9, "slope");
}

#[test]
fn an_exact_line_correlates_exactly() {
    for unit in UNITS {
        let y: Vec<f64> = V.iter().map(|v| (0.3 - 0.7 * v) * unit).collect();
        let r = correlation(&V, &y, CorrKind::Pearson);
        assert!(r.r == -1.0 && r.p.is_nan(), "{r:?}");
        // The control gives a variable, or the two leave the same.
        let r = partial_correlation(&[&y, &W], &[&V], false, false);
        assert_eq!(r, Err(PartialCorrError::Singular(0, 1)));
        let sum: Vec<f64> = V.iter().zip(&W).map(|(v, w)| (v + 0.1 * w) * unit).collect();
        let r = partial_correlation(&[&sum, &W], &[&V], false, false).unwrap();
        assert!(r.r(0, 1) == 1.0 && r.p(0, 1).is_nan(), "{}", r.r(0, 1));
    }
    // A control that the others give adds nothing, whether the numbers are exact or rounded.
    let two = partial_correlation(&[&V, &Z], &[&W, &U], false, false).unwrap().r(0, 1);
    for by in [1.0, 0.1] {
        let third: Vec<f64> = W.iter().zip(U).map(|(a, b)| by * a + by * b).collect();
        let r = partial_correlation(&[&V, &Z], &[&W, &U, &third], false, false).unwrap();
        close(r.r(0, 1), two, 1e-12, "three controls");
    }
    // Close to a line but not on it: r^2 = 1 - 1e-14 has a probability.
    let near: Vec<f64> = V.iter().zip(&W).map(|(v, w)| v + 1e-7 * w).collect();
    let r = correlation(&V, &near, CorrKind::Pearson);
    assert!(r.p > 0.0 && r.p < 1e-50, "{r:?}");
}

#[test]
fn series_that_follow_their_model_exactly() {
    for unit in UNITS {
        let ramp: Vec<f64> = (0..20).map(|i| (0.1 + 0.3 * f64::from(i)) * unit).collect();
        assert_eq!(adf(&ramp, AdfTerms::Trend, None).unwrap_err(), StationarityError::Singular);
        assert_eq!(kpss(&ramp, KpssNull::Trend, None).unwrap_err(), StationarityError::NoError);
        let r = change_points(&ramp, ChangeKind::Mean, Penalty::Bic, 1);
        assert!(matches!(r, Err(ChangePointError::EqualSteps)), "{r:?}");
    }
}

#[test]
fn stability_batches_on_exact_lines() {
    // Batch b: 100 + shift b - (0.3 + turn b) t.
    let model = |shift: f64, turn: f64| {
        let points: Vec<(usize, f64, f64)> = (0..12)
            .map(|i| (i % 2, 3.0 * f64::from(i as u8 / 2), (i % 2) as f64))
            .map(|(b, t, k)| (b, t, 100.0 + shift * k - (0.3 + turn * k) * t))
            .collect();
        let s = stability(&points, StabilityOptions { lower: Some(90.0), ..Default::default() }).unwrap();
        assert_eq!(s.mse, 0.0);
        (s.model, s.p_slopes, s.p_intercepts)
    };
    assert_eq!(model(0.0, 0.0), (StabilityModel::Pooled, 1.0, 1.0));
    assert_eq!(model(0.7, 0.0), (StabilityModel::CommonSlope, 1.0, 0.0));
    let (name, slopes, _) = model(0.7, 0.1);
    assert_eq!((name, slopes), (StabilityModel::Separate, 0.0));
}

#[test]
fn wells_with_equal_differences() {
    let groups: Vec<String> = (0..9).map(|i| ["c", "a", "h"][i % 3].to_string()).collect();
    let reference: Vec<f64> = (0..9).map(|i| 15.1 + 0.37 * f64::from(i)).collect();
    let target: Vec<f64> = reference.iter().enumerate().map(|(i, r)| r + [4.3, 5.9, 4.3][i % 3]).collect();
    let r = relative_quantification(&groups, &target, &reference, "c", 2.0, 2.0, 0.95).unwrap();
    assert!(r.iter().all(|(_, g)| g.sd_dct == 0.0), "{r:?}");
    assert!(r[1].1.p == 0.0 && r[2].1.p.is_nan(), "{r:?}");
    // Equal Ct have no slope, so no efficiency either.
    let s = standard_curve(&[1.0, 10.0, 100.0, 1000.0], &[24.1; 4]).unwrap();
    assert!(s.slope == 0.0 && s.factor.is_nan() && s.r2.is_nan(), "{s:?}");
}

#[test]
fn effects_without_error() {
    let level = |i: usize, bit: usize| if i >> bit & 1 == 1 { 1.0 } else { -1.0 };
    let x: Vec<Vec<f64>> = (0..16).map(|i| (0..3).map(|j| level(i, j)).collect()).collect();
    for unit in UNITS {
        let y: Vec<f64> = x.iter().map(|r| (1000.7 + 0.3 * r[0] + 1.1 * r[2]) * unit).collect();
        let e = effects(&x, &y).unwrap();
        assert_eq!(e.mse, 0.0, "unit {unit}");
        for t in &e.effects {
            let real = t.term == "A" || t.term == "C";
            assert!(if real { t.p == 0.0 } else { t.coefficient == 0.0 && t.p.is_nan() }, "{t:?}");
        }
        // Saturated (Lenth): the terms without effect are 0, not a scatter of 1e-16.
        let e = effects(&x[..8], &y[..8]).unwrap();
        assert!(e.effects.iter().filter(|t| t.term != "A" && t.term != "C").all(|t| t.effect == 0.0), "{e:?}");
        // Split plot: plots of two runs differ, the subplot factor has no error.
        let x2: Vec<Vec<f64>> = (0..16).map(|i| vec![level(i, 1), level(i, 0)]).collect();
        let plots: Vec<usize> = (0..16).map(|i| i / 2).collect();
        let y: Vec<f64> = (0..16).map(|i| (3.1 + 0.7 * x2[i][1] + 0.01 * V[i / 2]) * unit).collect();
        let s = split_plot_effects(&x2, &y, &plots, 1).unwrap();
        assert_eq!(s.fit.effects[1].p, 0.0, "{:?}", s.fit.effects);
        assert!(s.fit.effects[0].p > 0.01 && s.fit.effects[2].p.is_nan(), "{:?}", s.fit.effects);
    }
}

#[test]
fn a_column_constant_but_for_rounding_in_descriptive_statistics_and_lines() {
    for unit in UNITS {
        let c = near_constant(unit);
        let s = stats(&c);
        assert!((s.sd, s.sem, s.variance) == (0.0, 0.0, 0.0) && s.skewness.is_nan() && s.kurtosis.is_nan(), "{s:?}");
        assert_eq!(row_stats(&c).sd, 0.0);
        let w: Vec<f64> = (0..c.len()).map(|i| 0.3 + i as f64).collect();
        for w in [None, Some(&w[..])] {
            let (s, m) = (stats_with(&c, w, VarianceDivisor::N), more_stats(&c, w, VarianceDivisor::N));
            assert!(s.sd == 0.0 && s.skewness.is_nan(), "{s:?}");
            assert_eq!((m.corrected_ss, m.mean_abs_dev), (0.0, 0.0));
        }
        let x: Vec<f64> = (0..11).map(|i| 0.7 * f64::from(i)).collect();
        assert_eq!(linear_fit(&x, &c).1, 0.0);
        assert_eq!(binned_scatter(&x, &c, BinRule::EqualCount(2)).unwrap()[0].y_sd, 0.0);
        let q = quantile_regression(&[&x], &c, 0.5, true).unwrap();
        assert!(q.se.iter().chain(&q.p_values).all(|v| v.is_nan()) && q.pseudo_r2.is_nan(), "{q:?}");
    }
    let s = stats(&raised(&V));
    close(s.variance, 6.1, 1e-12, "variance");
}

#[test]
fn arima_of_a_series_that_follows_the_model_exactly() {
    let order = ArimaOrder { p: 1, constant: true, ..Default::default() };
    // The fits are independent: each unit runs on its own thread.
    std::thread::scope(|s| {
        for unit in UNITS {
            s.spawn(move || {
                // A constant, and one that jumps to and fro (AR 1 = -1).
                let jumps: Vec<f64> = (0..30).map(|i| (0.1 + 0.7 * f64::from(i % 2)) * unit).collect();
                for y in [near_constant(unit), jumps] {
                    for method in [Method::Css, Method::Ml] {
                        let Ok(a) = fit_with(&y, order, 2, method) else { continue };
                        assert!(
                            a.sigma2 > 1e-20 * unit * unit || (a.ss == 0.0 && a.se.iter().all(|s| s.is_nan())),
                            "{a:?}"
                        );
                    }
                }
            });
        }
    });
}
