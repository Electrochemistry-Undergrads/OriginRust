//! Numbers printed in OriginLab's published help for the one-way ANOVA (T773): the pictures of the tutorial "One Way
//! ANOVA" (Levene's table, the ANOVA table, the Tukey table and the power of four groups of 20) and of the app page
//! "Effect Size for ANOVA". The data themselves are Origin's sample files and are not here: groups with the printed
//! means and error sum of squares have the same tables.

use argos_calc::{MeansComparison, anova_one_way, effect_size};

/// Four groups of 20 numbers with these means, and the error sum of squares `sse`.
fn four_groups(means: [f64; 4], sse: f64) -> Vec<Vec<f64>> {
    let a = (sse / 80.0).sqrt();
    means.iter().map(|m| (0..20).map(|i| if i % 2 == 0 { m + a } else { m - a }).collect()).collect()
}

fn printed(got: f64, want: f64, digits: i32) {
    assert!((got - want).abs() <= 0.6 * 10f64.powi(-digits), "{got} is not the printed {want}");
}

#[test]
fn the_tutorials_table_tukey_comparison_and_power_come_out() {
    let groups = four_groups([0.0, 2.26308, -2.46538, -10.93833], 3932.05317);
    let refs: Vec<&[f64]> = groups.iter().map(Vec::as_slice).collect();
    let r = anova_one_way(&refs).unwrap();
    printed(r.model.sum_sq, 1996.36652, 2);
    printed(r.error.mean_sq, 51.73754, 5);
    printed(r.f, 12.86214, 4);
    assert!(r.p < 1e-4);
    // Mean difference, q, p and limits of each row; the standard error is 2.27459 for all.
    let rows = [
        (2.26308, 1.40706, 0.75274, -3.71181, 8.23796),
        (-2.46538, 1.53284, 0.70039, -8.44027, 3.5095),
        (-4.72846, 2.93989, 0.16935, -10.70334, 1.24643),
        (-10.93833, 6.80085, 0.0, -16.91322, -4.96345),
        (-13.20141, 8.20791, 0.0, -19.1763, -7.22653),
        (-8.47295, 5.26801, 0.00207, -14.44784, -2.49807),
    ];
    for (c, (diff, q, p, lcl, ucl)) in r.compare(MeansComparison::Tukey, 0.05).iter().zip(rows) {
        printed(c.diff, diff, 5);
        printed(c.se, 2.27459, 5);
        printed(c.stat, q, 5);
        printed(c.p, p, 4);
        printed(c.lcl, lcl, 4);
        printed(c.ucl, ucl, 4);
    }
    // "Actual Power: Alpha 0.05, Sample Size 80, Power 0.99976": the sample size is that of all the groups.
    printed(r.powers(0.05, &[80.0])[0], 0.99976, 5);
}

/// Levene's table of the tutorial has the F and p of a one-way ANOVA with its sums of squares.
#[test]
fn the_tutorials_levene_table_is_a_one_way_anova() {
    // Two groups `d` above and two `d` below have the sum of squares 80 d^2.
    let d = (18.06843_f64 / 80.0).sqrt();
    let groups = four_groups([d, d, -d, -d], 1323.76846);
    let refs: Vec<&[f64]> = groups.iter().map(Vec::as_slice).collect();
    let r = anova_one_way(&refs).unwrap();
    printed(r.model.mean_sq, 6.02281, 5);
    printed(r.error.mean_sq, 17.41801, 5);
    printed(r.f, 0.34578, 5);
    printed(r.p, 0.79229, 5);
}

/// The app prints eta-squared 0.20009 and 0.34406 for two factors of 1 and 2 degrees of freedom in a balanced additive
/// table of 24 numbers; the other three measures follow from them.
#[test]
fn the_effect_size_app_uses_these_formulas() {
    let error = 1.0 - 0.20009 - 0.34406;
    for (eta, df, partial, omega, partial_omega) in
        [(0.20009, 1.0, 0.30504, 0.17334, 0.24477), (0.34406, 2.0, 0.43012, 0.29182, 0.35301)]
    {
        let e = effect_size((eta, df), (error, 20.0), 1.0, 24.0);
        assert_eq!(e.eta_squared, eta);
        // The printed digits of the two eta-squared go into the others.
        for (got, want) in
            [(e.partial_eta_squared, partial), (e.omega_squared, omega), (e.partial_omega_squared, partial_omega)]
        {
            assert!((got - want).abs() < 1.5e-5, "{got} is not the printed {want}");
        }
    }
}
