//! Independent reference checks (T746, lane A) of the three-way ANOVA, the repeated measures ANOVA and the partial
//! correlation on synthetic data that Origin was never measured on. The references are statsmodels 0.15
//! (`anova_lm(typ=3)` with sum-to-zero coding, `AnovaRM`), scipy 1.18 (`levene`) and numpy (orthonormal contrast
//! scores for Mauchly and the epsilons, least-squares residuals for the partial correlation). Also: the
//! Anderson-Darling test far from normality (scipy log-CDF form, mpmath), Poisson rate tests (scipy) and
//! Cochran-Mantel-Haenszel (statsmodels `StratifiedTable`).

#[path = "fixtures/independent_tests_anova.rs"]
mod data;

use argos_calc::{
    RmCorrection as Correction, RmTerm, Tail, ThreeWayEffect as Effect, ThreeWayTerms, anderson_darling,
    anova_three_way, cmh, partial_correlation, poisson_difference_interval, poisson_exact_interval, poisson_one,
    poisson_two, rm_anova,
};
use data::*;

fn close(got: f64, want: f64, rel: f64, what: &str) {
    assert!((got - want).abs() <= rel * want.abs(), "{what}: got {got}, want {want}");
}

/// statsmodels `anova_lm(typ=3)`: df, SS, F, p per term, then the residual df and SS. The data are an unbalanced
/// 2 x 3 x 4 design (67 numbers, cells of 1 to 5, one missing value).
fn three_way(terms: ThreeWayTerms, effects: &[Effect], want: &[f64], offset: f64, rel: f64) {
    let y: Vec<f64> = A3_Y.iter().map(|v| v + offset).collect();
    let r = anova_three_way(&A3_A, &A3_B, &A3_C, &y, terms).unwrap();
    for (k, &e) in effects.iter().enumerate() {
        let row = r.row_of(e).unwrap();
        let w = &want[4 * k..4 * k + 4];
        let what = e.letters();
        assert_eq!(row.df, w[0], "{what} df");
        close(row.sum_sq, w[1], rel, &format!("{what} SS"));
        close(row.f, w[2], rel, &format!("{what} F"));
        close(row.p, w[3], rel.max(1e-7), &format!("{what} p"));
    }
    let n = want.len();
    assert_eq!(r.error.df, want[n - 2]);
    close(r.error.sum_sq, want[n - 1], rel, "error SS");
}

const NO_INTERACTIONS: ThreeWayTerms = ThreeWayTerms { ab: false, ac: false, bc: false, abc: false };

#[test]
fn three_way_unbalanced_full_model_is_type_three() {
    three_way(ThreeWayTerms::default(), &Effect::ALL, &A3_FULL, 0.0, 1e-9);
}

#[test]
fn three_way_unbalanced_with_interactions_switched_off() {
    let no_abc = ThreeWayTerms { abc: false, ..ThreeWayTerms::default() };
    three_way(no_abc, &Effect::ALL[..6], &A3_NOABC, 0.0, 1e-9);
    let only_ab = ThreeWayTerms { ab: true, ..NO_INTERACTIONS };
    three_way(only_ab, &Effect::ALL[..4], &A3_ONLYAB, 0.0, 1e-9);
    three_way(NO_INTERACTIONS, &Effect::ALL[..3], &A3_MAIN, 0.0, 1e-9);
}

#[test]
fn three_way_keeps_its_digits_on_a_large_offset() {
    // 1e6 + y: the data hold about 1e-10 of the signal.
    three_way(ThreeWayTerms::default(), &Effect::ALL, &A3_FULL, 1e6, 1e-6);
}

#[test]
fn three_way_levene_on_data_with_spread_is_scipy_mean_centred() {
    let r = anova_three_way(&A3_A, &A3_B, &A3_C, &A3_Y, ThreeWayTerms::default()).unwrap();
    let l = r.levene().unwrap();
    close(l.model.f, A3_LEVENE[0], 1e-10, "Levene F");
    close(l.model.p, A3_LEVENE[1], 1e-9, "Levene p");
}

/// `want`: SS, SS error, F, Mauchly W, chi-square, its p, GG, HF, p assumed, p GG, p HF, p lower bound.
fn check_effect(e: &argos_calc::RmEffect, want: &[f64], what: &str) {
    let s = e.sphericity.unwrap();
    for (got, want, name) in [
        (e.ss, want[0], "SS"),
        (e.ss_error, want[1], "SS error"),
        (e.rows[0].f, want[2], "F"),
        (s.w, want[3], "W"),
        (s.chi_sq, want[4], "chi-square"),
        (s.p, want[5], "Mauchly p"),
        (s.greenhouse_geisser, want[6], "GG"),
        (s.huynh_feldt, want[7], "HF"),
        (e.rows[0].p, want[8], "p assumed"),
        (e.rows[1].p, want[9], "p GG"),
        (e.rows[2].p, want[10], "p HF"),
        (e.rows[3].p, want[11], "p lower"),
    ] {
        close(got, want, 1e-7, &format!("{what} {name}"));
    }
}

fn subjects(flat: &[f64], k: usize) -> Vec<Vec<f64>> {
    flat.chunks(k).map(<[f64]>::to_vec).collect()
}

#[test]
fn one_way_repeated_measures_with_strong_non_sphericity_and_offset() {
    let r = rm_anova(&subjects(&RM1, 5), &[5], false).unwrap();
    let e = r.effect(RmTerm::A).unwrap();
    check_effect(e, &RM1_REF, "one-way");
    let m = e.multivariate.unwrap();
    close(m.f, RM1_MV[0], 1e-7, "multivariate F");
    assert_eq!((m.df, m.df_error), (RM1_MV[1], RM1_MV[2]));
    close(m.p, RM1_MV[3], 1e-7, "multivariate p");
    close(m.wilks, RM1_MV[4], 1e-7, "Wilks");
}

#[test]
fn two_way_repeated_measures_3_by_4() {
    let r = rm_anova(&subjects(&RM2, 12), &[3, 4], true).unwrap();
    for (term, want) in [(RmTerm::A, &RM2_A), (RmTerm::B, &RM2_B), (RmTerm::Ab, &RM2_AB)] {
        check_effect(r.effect(term).unwrap(), want, &format!("{term:?}"));
    }
}

#[test]
fn repeated_measures_corrections_with_no_more_subjects_than_contrasts() {
    // 3 subjects, 4 levels: Mauchly's W does not exist, but Box's epsilon tr(S)^2 / (d tr(S S)) does (0.4504
    // here), and so do the corrected p-values (as R's anova.mlm and SPSS give them).
    let y = vec![vec![1.0, 2.0, 4.0, 9.0], vec![2.0, 2.5, 3.0, 4.0], vec![1.5, 3.5, 6.0, 7.5]];
    let r = rm_anova(&y, &[4], false).unwrap();
    let e = r.effect(RmTerm::A).unwrap();
    let [gg, hf, p, p_gg, p_hf, p_lower] = RMS_REF;
    let row = |c: Correction| e.rows.iter().find(|r| r.correction == c).unwrap();
    close(row(Correction::Assumed).p, p, 1e-9, "p assumed");
    close(row(Correction::LowerBound).p, p_lower, 1e-9, "p lower");
    close(row(Correction::GreenhouseGeisser).df, 3.0 * gg, 1e-9, "GG df");
    close(row(Correction::GreenhouseGeisser).p, p_gg, 1e-9, "GG p");
    close(row(Correction::HuynhFeldt).df, 3.0 * hf, 1e-9, "HF df");
    close(row(Correction::HuynhFeldt).p, p_hf, 1e-9, "HF p");
}

#[test]
fn partial_correlation_with_three_controls_one_of_them_offset() {
    // Listwise: residuals of the least-squares fits on the three controls; df = n - 2 - 3.
    let cols: [&[f64]; 6] = [&PC0, &PC1, &PC2, &PC3, &PC4, &PC5];
    let r = partial_correlation(&cols[..3], &cols[3..], true, false).unwrap();
    for (k, (i, j)) in [(0, 1), (0, 2), (1, 2)].into_iter().enumerate() {
        close(r.r(i, j), PC_LISTWISE[3 * k], 1e-7, "r");
        close(r.p(i, j), PC_LISTWISE[3 * k + 1], 1e-7, "p");
        assert_eq!(r.df(i, j), PC_LISTWISE[3 * k + 2]);
    }
}

#[test]
fn partial_correlation_of_a_variable_fully_explained_by_the_controls_is_not_a_number() {
    // x = z1 + z2 leaves no residual, so its partial correlation is 0/0.
    let z1 = [0.3, 1.7, 2.2, 3.9, 5.1, 5.8, 7.4, 8.0, 9.6, 10.1];
    let z2 = [2.1, 0.4, 3.3, 1.2, 4.8, 2.5, 6.0, 3.1, 5.5, 4.2];
    let x: Vec<f64> = z1.iter().zip(&z2).map(|(a, b)| a + b).collect();
    let y = [1.0, 4.0, 2.0, 8.0, 5.0, 7.0, 3.0, 9.0, 6.0, 10.0];
    if let Ok(r) = partial_correlation(&[&x, &y], &[&z1, &z2], false, false) {
        panic!("got r = {}, p = {} instead of a refusal", r.r(0, 1), r.p(0, 1));
    }
}

#[test]
fn partial_correlation_with_linearly_dependent_controls_is_that_of_the_independent_ones() {
    // z3 = z1 + z2 adds nothing: either refuse, or give the value of controlling for z1 and z2.
    let z1 = [0.3, 1.7, 2.2, 3.9, 5.1, 5.8, 7.4, 8.0, 9.6, 10.1];
    let z2 = [2.1, 0.4, 3.3, 1.2, 4.8, 2.5, 6.0, 3.1, 5.5, 4.2];
    let z3: Vec<f64> = z1.iter().zip(&z2).map(|(a, b)| a + b).collect();
    let x = [2.0, 1.0, 5.0, 3.0, 9.0, 4.0, 8.0, 7.0, 6.0, 10.0];
    let y = [1.0, 4.0, 2.0, 8.0, 5.0, 7.0, 3.0, 9.0, 6.0, 10.0];
    let two = partial_correlation(&[&x, &y], &[&z1, &z2], false, false).unwrap().r(0, 1);
    if let Ok(r) = partial_correlation(&[&x, &y], &[&z1, &z2, &z3], false, false) {
        close(r.r(0, 1), two, 1e-6, "r");
    }
}

#[test]
fn repeated_measures_greenhouse_geisser_of_a_singular_covariance() {
    // Levels 2 and 3 are equal in every subject: the contrasts have rank 1 of 2, so epsilon = 1/2 exactly and the
    // corrected F(1, 4) = 16 has p = 0.016130089900092546 (scipy f.sf).
    let y = [[1.0, 4.0, 4.0], [2.0, 3.0, 3.0], [1.0, 6.0, 6.0], [3.0, 5.0, 5.0], [2.0, 7.0, 7.0]];
    let r = rm_anova(&y.map(|v| v.to_vec()), &[3], false).unwrap();
    let row = r.effect(RmTerm::A).unwrap().rows[1];
    close(row.f, 16.0, 1e-9, "F");
    close(row.df, 1.0, 1e-9, "GG df");
    close(row.p, 0.016_130_089_900_092_546, 1e-9, "GG p");
}

#[test]
fn anderson_darling_statistic_with_a_far_outlier() {
    // 99 normal scores and one value of 1000 (z = 9.9): 1 - CDF must not be formed by subtraction.
    let r = anderson_darling(&AD_OUTLIER).unwrap();
    close(r.statistic, AD_OUTLIER_A2[0], 1e-9, "A2");
}

#[test]
fn anderson_darling_p_far_from_normality_is_not_one() {
    // 1900 zeros and 100 ones: A2 is above 500, so p is 0 for every purpose. The D'Agostino-Stephens
    // exponential exp(1.2937 - 5.709 a + 0.0186 a^2) turns upwards at a = 153 and must not be used there.
    let mut x = vec![0.0; 1900];
    x.extend([1.0; 100]);
    let r = anderson_darling(&x).unwrap();
    assert!(r.statistic > 500.0, "A2 {}", r.statistic);
    assert!(r.p < 1e-6, "p {} for A2 {}", r.p, r.statistic);
}

#[test]
fn poisson_rates_with_large_counts_and_a_non_zero_difference() {
    let r = poisson_one(1043, 250, 3.5, 1.1, Tail::Two).unwrap();
    close(r.z, POIS1[0], 1e-12, "z");
    close(r.p_exact, POIS1[1], 1e-8, "exact p");
    let (lo, hi) = poisson_exact_interval(1043, 250, 3.5, Tail::Two, 0.99);
    close(lo, POIS1[2], 1e-8, "lower");
    close(hi, POIS1[3], 1e-8, "upper");
    close(poisson_exact_interval(1043, 250, 3.5, Tail::Lower, 0.99).1, POIS1[4], 1e-8, "one-sided upper");
    // 57 in 40 x 0.5 against 23 in 25 x 2, test difference 1.5 (unpooled even with "pooled" ticked).
    let d = poisson_two((57, 40), (23, 25), (0.5, 2.0), 1.5, true, Tail::Upper).unwrap();
    close(d.z, POIS2[0], 1e-12, "z two");
    close(d.p_normal, POIS2[1], 1e-9, "p two");
    let (lo, _) = poisson_difference_interval((57, 40), (23, 25), (0.5, 2.0), Tail::Upper, 0.95);
    close(lo, POIS2[2], 1e-9, "one-sided lower");
}

#[test]
fn cochran_mantel_haenszel_of_four_unequal_layers() {
    let strata: Vec<[[f64; 2]; 2]> = CMH_STRATA.chunks(4).map(|c| [[c[0], c[1]], [c[2], c[3]]]).collect();
    let c = cmh(&strata, 0.05).unwrap();
    let bd = c.breslow_day.unwrap();
    for (got, want, what) in [
        (c.corrected.statistic, CMH_REF[0], "corrected"),
        (c.corrected.p, CMH_REF[1], "corrected p"),
        (c.uncorrected.statistic, CMH_REF[2], "uncorrected"),
        (c.uncorrected.p, CMH_REF[3], "uncorrected p"),
        (c.odds_ratio, CMH_REF[4], "odds ratio"),
        (c.odds_ratio_limits.0, CMH_REF[5], "odds ratio lower"),
        (c.odds_ratio_limits.1, CMH_REF[6], "odds ratio upper"),
        (bd.statistic, CMH_REF[7], "Breslow-Day"),
        (bd.p, CMH_REF[8], "Breslow-Day p"),
    ] {
        close(got, want, 1e-7, what);
    }
}
