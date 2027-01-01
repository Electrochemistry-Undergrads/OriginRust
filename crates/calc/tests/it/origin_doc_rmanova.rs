//! The two-way repeated measures ANOVA's means comparisons, multivariate tests and mixed design (T771).
//!
//! No run of Origin was possible. Two checks: the numbers OriginLab's tutorials print (two-way, 28 subjects,
//! 3 x 2; mixed, 48 subjects, 2 groups x 3 levels), reproduced on data built here to have the printed means and
//! sums of squares (the tutorials' sample files are not used), and `scipy`, `statsmodels` and `pingouin` on a
//! small unbalanced set made with numpy.

use argos_calc::{MeansComparison, RmAnova, RmTerm, RmVaries, compare_to_control, rm_anova, rm_anova_mixed};
use statrs::distribution::{ContinuousCDF, StudentsT};

fn close(got: f64, want: f64, tol: f64) {
    assert!((got - want).abs() <= tol, "{got} against {want}");
}

/// The `m`-th of a set of orthogonal columns of length `n` with mean zero and length one.
fn wave(n: usize, m: usize, s: usize) -> f64 {
    (2.0 / n as f64).sqrt() * (std::f64::consts::PI * (s as f64 + 0.5) * m as f64 / n as f64).cos()
}

/// Orthonormal contrasts of 2 and of 3 levels.
const C2: [f64; 2] = [std::f64::consts::FRAC_1_SQRT_2, -std::f64::consts::FRAC_1_SQRT_2];

fn c3() -> [[f64; 3]; 2] {
    let (a, b) = (0.5f64.sqrt(), (1.0f64 / 6.0).sqrt());
    [[a, -a, 0.0], [b, b, -2.0 * b]]
}

/// 28 subjects x drug (3) x dose (2) with the printed cell means and error sums of squares.
fn drug_dose() -> Vec<Vec<f64>> {
    let drug = [1.0833, 1.05375, 1.0375];
    let delta = [0.1063, -0.03036, 0.01643];
    let (sse_a, sse_b, sse_ab) = (0.56546, 0.15942, 0.75256);
    (0..28)
        .map(|s| {
            (0..6)
                .map(|c| {
                    let (i, j) = (c / 2, c % 2);
                    let mean = drug[i] + if j == 0 { 0.5 } else { -0.5 } * delta[i];
                    let c3 = c3();
                    // Every error stratum has its own waves, so the three sums of squares are exact.
                    let a: f64 = (0..2).map(|k| c3[k][i] * (sse_a / 2.0f64).sqrt() * wave(28, k + 1, s)).sum();
                    let b = C2[j] * f64::sqrt(sse_b) * wave(28, 3, s);
                    let ab: f64 =
                        (0..2).map(|k| c3[k][i] * C2[j] * (sse_ab / 2.0f64).sqrt() * wave(28, k + 4, s)).sum();
                    mean + a / 2.0f64.sqrt() + b / 3.0f64.sqrt() + ab
                })
                .collect()
        })
        .collect()
}

#[test]
fn two_way_comparisons_give_the_numbers_of_the_printed_tables() {
    let r = rm_anova(&drug_dose(), &[3, 2], true).unwrap();
    let ss: Vec<(f64, f64)> = r.effects.iter().map(|e| (e.ss, e.ss_error)).collect();
    for ((got, err), (want, want_err)) in ss.iter().zip([(0.06038, 0.56546), (0.03982, 0.15942), (0.13506, 0.75256)]) {
        close(*got, want, 2e-5);
        close(*err, want_err, 1e-9);
    }
    // Drug: one pooled error mean square, the DF of the drug's own error.
    let (df, drug) = r.compare_factor(RmTerm::A, MeansComparison::Bonferroni, 0.05);
    assert_eq!(df, 54.0);
    for (c, (diff, t, p, lcl, ucl)) in drug.iter().zip([
        (0.02955, 1.49462, 0.4225, -0.0193, 0.0784),
        (0.0458, 2.31657, 0.07305, -0.00305, 0.09465),
        (0.01625, 0.82195, 1.0, -0.0326, 0.0651),
    ]) {
        close(c.diff, diff, 1e-10);
        close(c.se, 0.01977, 5e-6);
        close(c.stat, t, 2e-4);
        close(c.p, p, 1e-4);
        close(c.lcl, lcl, 1e-5);
        close(c.ucl, ucl, 1e-5);
    }
    let (df, dose) = r.compare_factor(RmTerm::B, MeansComparison::Bonferroni, 0.05);
    assert_eq!((df, dose.len()), (27.0, 1));
    close(dose[0].diff, 0.03079, 1e-5);
    close(dose[0].se, 0.01614, 5e-6);
    close(dose[0].stat, 1.90751, 2e-4);
    close(dose[0].p, 0.06714, 2e-5);
    close(dose[0].lcl, -0.00233, 1e-5);
    close(dose[0].ucl, 0.06391, 1e-5);
    // Cells: the Bonferroni factor is that of all 15 pairs of cells.
    let (df, d) = r.compare_cells(RmTerm::B, 0, MeansComparison::Bonferroni, 0.05);
    assert_eq!((df, d.len()), (54.0, 1));
    close(d[0].se, 0.02796, 5e-6);
    close(d[0].stat, 3.80208, 2e-4);
    close(d[0].p, 0.0055, 1e-5);
    close(d[0].lcl, 0.02043, 2e-5);
    close(d[0].ucl, 0.19218, 2e-5);
    assert!(d[0].significant);
    let (_, a) = r.compare_cells(RmTerm::A, 0, MeansComparison::Bonferroni, 0.05);
    for (c, (diff, t, p)) in
        a.iter().zip([(0.09788, 3.50078, 0.01408), (0.09074, 3.24531, 0.03025), (-0.00714, 0.25548, 1.0)])
    {
        close(c.diff, diff, 2e-5);
        close(c.stat, t, 5e-4);
        close(c.p, p, 5e-5);
    }
    // No cell comparisons without the interaction, none for the interaction itself, and the levels of the
    // factors are compared the same way.
    let off = rm_anova(&drug_dose(), &[3, 2], false).unwrap();
    assert!(off.compare_cells(RmTerm::A, 0, MeansComparison::Tukey, 0.05).1.is_empty());
    assert!(r.compare_factor(RmTerm::Ab, MeansComparison::Tukey, 0.05).1.is_empty());
    // With the interaction off, its sum of squares and DF join the pooled mean square (measured in Origin,
    // statistics.md 15.4); the t keeps the DF of the factor's own error.
    let pooled = (0.56546 + 0.15942 + 0.75256 + off_ab_ss(&r)) / (54.0 + 27.0 + 54.0 + 2.0);
    for (term, own_df, other_levels) in [(RmTerm::A, 54.0, 2.0), (RmTerm::B, 27.0, 3.0)] {
        let (df, list) = off.compare_factor(term, MeansComparison::Bonferroni, 0.05);
        assert_eq!(df, own_df);
        close(list[0].se, (2.0 * pooled / (28.0 * other_levels)).sqrt(), 1e-9);
    }
}

#[test]
fn dunnett_of_the_factors_is_against_the_control_with_the_pooled_error() {
    let r = rm_anova(&drug_dose(), &[3, 2], true).unwrap();
    // The pooled mean square of the three error terms: (0.56546 + 0.15942 + 0.75256) / (54 + 27 + 54).
    let pooled = (0.56546 + 0.15942 + 0.75256) / 135.0;
    // Drug (A, three levels) against level 1 (control 0): each mean is over 28 subjects x 2 doses, so
    // SE = sqrt(2 * MSE / 56) and the DF is the drug's own error DF, 54.
    let (df, drug) = r.compare_factor_with_control(RmTerm::A, 0, 0.05);
    assert_eq!((df, drug.len()), (54.0, 2));
    let means: Vec<f64> = r.level_stats(RmTerm::A, 0.05).iter().map(|l| l.mean).collect();
    // Independent checks: the one-way Dunnett of this crate fed with the same means, SE and DF (the same function,
    // so this checks the mapping of the levels and of the error), and the critical value of the two comparisons
    // (|t| at which the family's half width is reached) lies above the unadjusted t(0.975, 54) = 2.0049 and below
    // the Sidak value for the family (per comparison 1 - 0.95^(1/2), two-sided); with positive correlation
    // between the comparisons the Sidak value is an upper bound of the exact one.
    let one_way: Vec<(usize, f64)> = means.iter().map(|&m| (56, m)).collect();
    let want = compare_to_control(&one_way, 0, pooled, 54.0, 0.05);
    let t = |p: f64| StudentsT::new(0.0, 1.0, 54.0).unwrap().inverse_cdf(p);
    let (unadjusted, sidak) = (t(0.975), t(1.0 - (1.0 - 0.95f64.sqrt()) / 2.0));
    for (c, w) in drug.iter().zip(&want) {
        assert_eq!((c.i, c.j), (0, w.j));
        close(c.se, (2.0 * pooled / 56.0).sqrt(), 1e-9);
        close(c.diff, means[c.j] - means[0], 1e-12);
        close(c.p, w.p, 1e-12);
        close(c.lcl, w.lcl, 1e-12);
        close(c.ucl, w.ucl, 1e-12);
        let d = (c.ucl - c.lcl) / 2.0 / c.se;
        assert!(d > unadjusted && d < sidak, "{d} not in [{unadjusted}, {sidak}]");
    }
    // Dose (B, two levels) against level 2 (control 1): two levels make one comparison, so Dunnett's p and limits
    // are those of the unadjusted t test (Fisher's LSD). SE = sqrt(2 * MSE / 84) and the DF is 27.
    let (df, dose) = r.compare_factor_with_control(RmTerm::B, 1, 0.05);
    let (df_lsd, lsd) = r.compare_factor(RmTerm::B, MeansComparison::FisherLsd, 0.05);
    assert_eq!((df, df_lsd, dose.len(), lsd.len()), (27.0, 27.0, 1, 1));
    assert_eq!((dose[0].i, dose[0].j), (1, 0));
    close(dose[0].se, (2.0 * pooled / 84.0).sqrt(), 1e-9);
    close(dose[0].se, lsd[0].se, 1e-12);
    close(dose[0].p, lsd[0].p, 1e-6);
    close((dose[0].ucl - dose[0].lcl) / 2.0, (lsd[0].ucl - lsd[0].lcl) / 2.0, 1e-6);
    // No control past the levels, no Dunnett of the cells.
    assert!(r.compare_factor_with_control(RmTerm::A, 3, 0.05).1.is_empty());
    assert!(r.compare_factor_with_control(RmTerm::B, 2, 0.05).1.is_empty());
    assert!(r.compare_factor_with_control(RmTerm::Ab, 0, 0.05).1.is_empty());
    // With the interaction off, the pooled mean square and the DF of the factor's own error are the same as for
    // the other comparisons (statistics.md 15.4), so the standard errors follow.
    let off = rm_anova(&drug_dose(), &[3, 2], false).unwrap();
    let pooled_off = (0.56546 + 0.15942 + 0.75256 + off_ab_ss(&r)) / 137.0;
    for (term, control, own_df, other_levels) in [(RmTerm::A, 0, 54.0, 2.0), (RmTerm::B, 1, 27.0, 3.0)] {
        let (df, list) = off.compare_factor_with_control(term, control, 0.05);
        assert_eq!(df, own_df);
        assert!(!list.is_empty());
        for c in &list {
            close(c.se, (2.0 * pooled_off / (28.0 * other_levels)).sqrt(), 1e-9);
        }
    }
}

fn off_ab_ss(full: &RmAnova) -> f64 {
    full.effect(RmTerm::Ab).unwrap().ss
}

#[test]
fn two_way_multivariate_tests_give_the_printed_statistics() {
    // Hotelling's one eigenvalue of an effect is fixed by the means and by the error covariance of its two contrast
    // scores, which the sums of squares leave open: one axis of the covariance is laid along the mean scores and the
    // share of the error on it is chosen to give the printed Pillai trace. F, DF and Wilks then follow.
    let base = drug_dose();
    let full = rm_anova(&base, &[3, 2], true).unwrap();
    let c3 = c3();
    let mut data = base.clone();
    for (term, sse, pillai, waves) in [(RmTerm::A, 0.56546, 0.13300, [1, 2]), (RmTerm::Ab, 0.75256, 0.27164, [4, 5])] {
        // The score of contrast k is the k-th row of c3 over the levels of A (times that of B for A*B).
        let score = |row: &[f64], k: usize| -> f64 {
            (0..6)
                .map(|c| {
                    let b = if term == RmTerm::A { std::f64::consts::FRAC_1_SQRT_2 } else { C2[c % 2] };
                    c3[k][c / 2] * b * row[c]
                })
                .sum()
        };
        let mean = [0, 1].map(|k| base.iter().map(|r| score(r, k)).sum::<f64>() / 28.0);
        let norm = mean[0].hypot(mean[1]);
        let u = [mean[0] / norm, mean[1] / norm];
        let axes = [u, [-u[1], u[0]]];
        let lambda = pillai / (1.0 - pillai);
        let share = full.effect(term).unwrap().ss / (lambda * sse);
        assert!(share > 0.0 && share < 1.0, "{share}");
        for (s, row) in data.iter_mut().enumerate() {
            for k in 0..2 {
                let old = (sse / 2.0).sqrt() * wave(28, waves[k], s);
                let new: f64 = [share, 1.0 - share]
                    .iter()
                    .enumerate()
                    .map(|(m, part)| (sse * part).sqrt() * wave(28, waves[m], s) * axes[m][k])
                    .sum();
                for (c, v) in row.iter_mut().enumerate() {
                    let b = if term == RmTerm::A { std::f64::consts::FRAC_1_SQRT_2 } else { C2[c % 2] };
                    *v += c3[k][c / 2] * b * (new - old);
                }
            }
        }
    }
    let r = rm_anova(&data, &[3, 2], true).unwrap();
    for (term, pillai, f, df, df_error) in [
        (RmTerm::A, 0.13300, 1.99423, 2.0, 26.0),
        (RmTerm::B, 0.19986, 6.74428, 1.0, 27.0),
        (RmTerm::Ab, 0.27164, 4.8482, 2.0, 26.0),
    ] {
        let e = r.effect(term).unwrap();
        close(e.ss_error, full.effect(term).unwrap().ss_error, 1e-9);
        let m = e.multivariate.unwrap();
        close(m.pillai, pillai, 2e-5);
        close(m.wilks, 1.0 - pillai, 2e-5);
        // The dose F repeats the printed sums of squares, which carry four or five digits.
        close(m.f, f, 1e-3);
        assert_eq!((m.df, m.df_error), (df, df_error));
    }
}

/// 48 subjects in two groups of 24 with three weights, with the printed means, sums of squares, standard errors
/// and Mauchly's W.
fn weights() -> (Vec<Vec<f64>>, Vec<usize>) {
    let level = [83.28479, 74.66625, 67.05729];
    let group = [82.84583, 67.15972];
    let grand = (group[0] + group[1]) / 2.0;
    let c = (318.3098f64 / 48.0 / 2.0).sqrt();
    let inter = [c, 0.0, -c];
    // The error covariance, pooled within the groups: variances from the printed standard errors of the weights,
    // the covariances solved for the printed between error and Mauchly's W.
    let se: [f64; 3] = [2.20515, 1.59795, 1.23317];
    let v = se.map(|s| 48.0 * s * s);
    let (ab, ac) = (120.0, 43.068252178171576);
    let bc = (3.0 * 273.53654 - v[0] - v[1] - v[2]) / 2.0 - ab - ac;
    let cov = [[v[0], ab, ac], [ab, v[1], bc], [ac, bc, v[2]]];
    let mut l = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..=i {
            let s: f64 = cov[i][j] * 46.0 - (0..j).map(|k| l[i][k] * l[j][k]).sum::<f64>();
            l[i][j] = if i == j { s.sqrt() } else { s / l[j][j] };
        }
    }
    let mut data = Vec::new();
    let mut groups = Vec::new();
    for s in 0..48 {
        let g = s / 24;
        groups.push(g);
        data.push(
            (0..3)
                .map(|j| {
                    let sign = if g == 0 { 1.0 } else { -1.0 };
                    let z: f64 = (0..3).map(|k| l[j][k] * wave(24, k + 1, s % 24) * 0.5f64.sqrt()).sum();
                    level[j] + group[g] - grand + sign * inter[j] + z
                })
                .collect(),
        );
    }
    (data, groups)
}

#[test]
fn the_mixed_design_gives_the_numbers_of_the_printed_tables() {
    let (data, groups) = weights();
    let r = rm_anova_mixed(&data, &groups, true).unwrap();
    let b = r.effect(RmTerm::B).unwrap();
    let s = b.sphericity.unwrap();
    close(s.w, 0.82327, 1e-4);
    close(s.chi_sq, 8.75143, 2e-3);
    close(s.p, 0.01258, 2e-5);
    close(s.greenhouse_geisser, 0.84981, 5e-5);
    close(s.huynh_feldt, 0.89821, 5e-5);
    close(b.ss, 6328.11622, 0.05);
    close(b.ss_error, 7149.81058, 0.05);
    close(b.rows[0].f, 40.71343, 1e-3);
    assert_eq!((b.rows[0].df, b.rows[0].df_error), (2.0, 92.0));
    close(b.rows[2].df, 1.79641, 1e-4);
    close(b.rows[2].df_error, 82.63493, 5e-3);
    let ab = r.effect(RmTerm::Ab).unwrap();
    close(ab.ss, 318.3098, 1e-6);
    close(ab.rows[0].f, 2.04792, 5e-5);
    for (row, p) in ab.rows.iter().zip([0.13484, 0.14282, 0.14025, 0.15917]) {
        close(row.p, p, 2e-5);
    }
    close(r.intercept.ss, 810060.00111, 0.5);
    close(r.intercept.f, 2961.43253, 0.05);
    close(r.factor.ss, 8857.94694, 0.01);
    close(r.factor.f, 32.38305, 1e-3);
    close(r.error.ss, 12582.68074, 0.05);
    assert_eq!(r.error.df, 46.0);

    let weight = r.level_stats(RmTerm::B, 0.05);
    for (l, (mean, se, lcl, ucl)) in weight.iter().zip([
        (83.28479, 2.20515, 78.84606, 87.72352),
        (74.66625, 1.59795, 71.44974, 77.88276),
        (67.05729, 1.23317, 64.57505, 69.53953),
    ]) {
        close(l.mean, mean, 1e-5);
        close(l.se, se, 2e-5);
        close(l.lcl, lcl, 5e-5);
        close(l.ucl, ucl, 5e-5);
    }
    let gender = r.level_stats(RmTerm::A, 0.05);
    close(gender[0].mean, 82.84583, 1e-5);
    close(gender[0].se, 1.94913, 1e-5);
    close(gender[1].lcl, 63.23632, 5e-5);
    close(gender[1].ucl, 71.08312, 5e-5);

    // The within comparisons take the within error alone.
    let (df, pairs) = r.compare_factor(RmTerm::B, MeansComparison::Bonferroni, 0.05);
    assert_eq!(df, 92.0);
    for (c, (diff, t, lcl, ucl)) in pairs.iter().zip([
        (8.61854, 4.78945, 4.23043, 13.00666),
        (16.2275, 9.01787, 11.83939, 20.61561),
        (7.60896, 4.22841, 3.22084, 11.99707),
    ]) {
        close(c.diff, diff, 2e-5);
        close(c.se, 1.79948, 1e-5);
        close(c.stat, t, 5e-5);
        close(c.lcl, lcl, 5e-5);
        close(c.ucl, ucl, 5e-5);
    }
    close(pairs[2].p, 1.66392e-4, 1e-8);
}

/// Three groups of 5, 7 and 9 subjects, four levels (numpy, seed 771).
const UNBALANCED: [[f64; 4]; 21] = [
    [8.9, 8.7, 9.9, 10.87],
    [8.86, 11.54, 11.94, 12.8],
    [12.02, 13.77, 13.82, 14.19],
    [8.44, 9.13, 10.63, 12.49],
    [11.77, 12.67, 14.02, 13.89],
    [10.26, 14.26, 12.28, 15.15],
    [12.03, 11.46, 12.55, 14.97],
    [12.58, 12.86, 11.73, 15.11],
    [11.01, 11.86, 12.31, 13.69],
    [12.01, 14.51, 13.7, 14.92],
    [12.68, 12.78, 12.27, 15.48],
    [9.06, 9.19, 11.75, 11.65],
    [13.78, 15.11, 12.15, 17.68],
    [15.03, 16.76, 17.42, 19.01],
    [11.21, 12.81, 13.03, 15.26],
    [12.58, 12.02, 15.5, 17.2],
    [12.45, 12.75, 13.59, 16.93],
    [12.74, 14.34, 14.95, 15.57],
    [12.83, 14.61, 13.52, 15.4],
    [13.27, 14.92, 15.88, 17.31],
    [12.73, 14.69, 14.57, 16.13],
];

fn unbalanced() -> (Vec<Vec<f64>>, Vec<usize>) {
    let groups = (0..21)
        .map(|s| {
            if s < 5 {
                0
            } else if s < 12 {
                1
            } else {
                2
            }
        })
        .collect();
    (UNBALANCED.iter().map(|r| r.to_vec()).collect(), groups)
}

#[test]
fn unequal_groups_give_the_type_iii_tables_of_statsmodels() {
    // Sums of squares and hypothesis tests of the orthonormal contrast scores by numpy least squares with sum
    // coding; multivariate tests by statsmodels `mv_test` (Hotelling-Lawley's F recomputed in the common
    // 2 (s n + 1) form; statsmodels prints McKeon's).
    let (data, groups) = unbalanced();
    let r = rm_anova_mixed(&data, &groups, true).unwrap();
    let (b, ab) = (r.effect(RmTerm::B).unwrap(), r.effect(RmTerm::Ab).unwrap());
    close(b.ss, 105.62559097513589, 1e-9);
    close(ab.ss, 4.754997460317464, 1e-9);
    close(b.ss_error, 40.476364444444435, 1e-9);
    close(b.rows[0].f, 46.972119745635965, 1e-9);
    close(ab.rows[0].f, 1.057283126343897, 1e-9);
    close(ab.rows[1].p, 0.39695313253184894, 1e-6);
    let s = b.sphericity.unwrap();
    close(s.w, 0.7224244458998133, 1e-10);
    close(s.chi_sq, 5.4371040956354335, 1e-9);
    close(s.p, 0.3648919446656147, 1e-6);
    close(s.greenhouse_geisser, 0.8531362203720837, 1e-10);
    close(s.huynh_feldt, 1.0, 0.0);

    let m = b.multivariate.unwrap();
    close(m.pillai, 0.943363, 1e-6);
    close(m.hotelling, 16.656326, 1e-6);
    close(m.f, 88.833741, 1e-6);
    assert_eq!((m.df, m.df_error), (3.0, 16.0));
    let m = ab.multivariate.unwrap();
    let want = [
        ("Pillai's Trace", 0.352696, 1.213261, 6.0, 34.0),
        ("Wilks' Lambda", 0.67275, 1.169042, 6.0, 32.0),
        ("Hotelling's Trace", 0.448614, 30.0 * 0.448614 / 12.0, 6.0, 30.0),
        ("Roy's Largest Root", 0.336068, 1.904387, 3.0, 17.0),
    ];
    for ((name, value, t), (w_name, w_value, f, d1, d2)) in m.tests().into_iter().zip(want) {
        assert_eq!(name, w_name);
        close(value, w_value, 1e-6);
        close(t.f, f, 5e-6);
        assert_eq!((t.df, t.df_error), (d1, d2), "{name}");
    }

    close(r.intercept.ss, 13242.774675338558, 1e-7);
    close(r.factor.ss, 136.0868825396832, 1e-9);
    close(r.error.ss, 114.84884126984123, 1e-9);
    close(r.factor.f, 10.664295166718157, 1e-9);
    close(r.factor.p, 0.0008812053489444678, 1e-9);
    // Least squares means: of the groups' cell means, with the variances pooled within the groups.
    let cell = [[9.998, 11.162], [11.375714285714285, 12.417142857142858], [12.957777777777777, 14.223333333333336]];
    let level = r.level_stats(RmTerm::B, 0.05);
    for j in 0..2 {
        close(level[j].mean, (cell[0][j] + cell[1][j] + cell[2][j]) / 3.0, 1e-12);
    }
    let var: f64 = 1.751000388007054;
    close(level[0].se, (var * (0.2 + 1.0 / 7.0 + 1.0 / 9.0)).sqrt() / 3.0, 1e-12);
    close(r.level_stats(RmTerm::Ab, 0.05)[4].se, (var / 7.0).sqrt(), 1e-12);
    let (df, pairs) = r.compare_factor(RmTerm::A, MeansComparison::FisherLsd, 0.05);
    assert_eq!(df, 18.0);
    close(pairs[0].se, (6.380491181657846_f64 / 4.0 * (0.2 + 1.0 / 7.0)).sqrt(), 1e-10);
    // Simple effects: within a group the within error, at a level the pooled variance of that level.
    let (df, within) = r.compare_cells(RmVaries::Within, 2, MeansComparison::FisherLsd, 0.05);
    assert_eq!((df, within.len()), (54.0, 6));
    close(within[0].se, (2.0_f64 * 0.7495623045267488 / 9.0).sqrt(), 1e-10);
    let (df, between) = r.compare_cells(RmVaries::Between, 0, MeansComparison::Bonferroni, 0.05);
    assert_eq!((df, between.len()), (18.0, 3));
    close(between[0].diff, 9.998 - 11.375714285714285, 1e-12);
    close(between[0].se, (var * (0.2 + 1.0 / 7.0)).sqrt(), 1e-10);
    // Holm steps down from the number of all pairs of cells and lists by p.
    let (_, holm) = r.compare_cells(RmVaries::Within, 0, MeansComparison::HolmBonferroni, 0.05);
    assert!(holm.windows(2).all(|w| w[0].p <= w[1].p));
    close(holm[0].alpha, 0.05 / 66.0, 1e-15);
    assert!(holm[0].lcl.is_nan());
    assert!(r.compare_factor(RmTerm::B, MeansComparison::Dunnett, 0.05).1.is_empty());
}

#[test]
fn balanced_groups_match_pingouin() {
    // pingouin.mixed_anova on the first five subjects of each group.
    let (data, groups) = unbalanced();
    let keep = |s: &usize| (0..10).contains(s) || (12..17).contains(s);
    let data: Vec<Vec<f64>> = (0..21).filter(keep).map(|s| data[s].clone()).collect();
    let groups: Vec<usize> = (0..21).filter(keep).map(|s| groups[s]).collect();
    let r = rm_anova_mixed(&data, &groups, true).unwrap();
    close(r.factor.f, 6.565605247726726, 1e-9);
    close(r.effects[0].rows[0].f, 38.29431152945416, 1e-9);
    close(r.effects[1].rows[0].f, 1.7907796474596493, 1e-9);
}

#[test]
fn without_the_interaction_it_is_part_of_the_within_error() {
    // The additive model A + subjects + B, checked with statsmodels `ols` and numpy.
    let (data, groups) = unbalanced();
    let r = rm_anova_mixed(&data, &groups, false).unwrap();
    assert_eq!(r.effects.len(), 1);
    let b = &r.effects[0];
    close(b.ss, 118.19601309523804, 1e-9);
    close(b.ss_error, 45.231361904761904, 1e-9);
    close(b.rows[0].f, 52.262858387553656, 1e-9);
    assert_eq!(b.rows[0].df_error, 60.0);
    let s = b.sphericity.unwrap();
    close(s.w, 0.769528101098746, 1e-10);
    close(s.chi_sq, 4.9048067334834045, 1e-9);
    close(s.greenhouse_geisser, 0.8724887242225539, 1e-10);
    close(r.factor.ss, 136.0868825396832, 1e-9);
    assert!(r.compare_cells(RmVaries::Within, 0, MeansComparison::Tukey, 0.05).1.is_empty());
}

#[test]
fn shifted_flat_and_impossible_designs() {
    let (data, groups) = unbalanced();
    let a = rm_anova_mixed(&data, &groups, true).unwrap();
    let shifted: Vec<Vec<f64>> = data.iter().map(|r| r.iter().map(|v| v + 1e9).collect()).collect();
    let s = rm_anova_mixed(&shifted, &groups, true).unwrap();
    close(s.effects[0].rows[0].f, a.effects[0].rows[0].f, 1e-5);
    close(s.factor.f, a.factor.f, 1e-5);
    // Every number the same: no statistic from rounding noise.
    let flat = vec![vec![0.1, 0.1, 0.1]; 6];
    let f = rm_anova_mixed(&flat, &[0, 0, 0, 1, 1, 1], true).unwrap();
    assert!(f.effects.iter().all(|e| e.ss == 0.0 && e.rows[0].f.is_nan() && e.multivariate.is_none()));
    assert!(f.factor.f.is_nan() && f.error.ss == 0.0);
    // Equal subject means and no equal numbers: the intercept has nothing to be tested against.
    let level = [[1.0, 5.0], [5.0, 1.0], [2.0, 4.0], [4.0, 2.0]].map(|r| r.to_vec());
    let one = rm_anova(&level, &[2], false).unwrap();
    assert!(one.intercept.ss > 0.0 && one.intercept.f.is_nan() && one.intercept.p.is_nan());
    let mixed = rm_anova_mixed(&level, &[0, 0, 1, 1], true).unwrap();
    assert!(mixed.error.ss == 0.0 && mixed.intercept.f.is_nan() && mixed.intercept.p.is_nan());
    // One subject per group leaves no error; a group without subjects is a mistake.
    assert!(rm_anova_mixed(&data[..2], &[0, 1], true).is_err());
    assert!(rm_anova_mixed(&data[..4], &[0, 0, 2, 2], true).is_err());
    assert!(rm_anova_mixed(&data[..4], &[0, 0, 0, 0], true).is_err());
}
