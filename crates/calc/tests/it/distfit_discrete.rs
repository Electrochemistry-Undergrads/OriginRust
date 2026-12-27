//! Discrete distribution fit (Binomial and Poisson): the numbers of `fit_discrete`. The reference numbers are from
//! scipy 1.18 and statsmodels (`proportion_confint(method="wilson")`, `binom.logpmf`, `poisson.logpmf`) with
//! z = `norm.ppf(0.975)`, computed outside Argos. They are not Origin's output: the discrete fit is not measured in
//! Origin; the formulas follow OriginLab's published help (see the spec, section 16.1).

use argos_calc::{DiscreteError, DiscreteFamily, fit_discrete};

/// Relative agreement with the reference numbers (scipy prints about 16 digits; 1e-9 is a loose enough bound).
#[track_caller]
fn close(what: &str, got: f64, want: f64) {
    let tol = 1e-9 * want.abs().max(1.0);
    assert!((got - want).abs() <= tol, "{what}: got {got:?}, reference {want:?}");
}

#[test]
fn binomial_data_a_matches_the_reference() {
    // Each value is a count of successes out of N = 10 trials; m = 10 values, so n = 100 trials in all.
    let f = fit_discrete(DiscreteFamily::Binomial, &[3.0, 5.0, 2.0, 4.0, 6.0, 3.0, 4.0, 5.0, 2.0, 6.0], 10).unwrap();
    assert_eq!(f.n, 10);
    close("p", f.estimate, 0.4);
    close("lower", f.lower, 0.3094012864);
    close("upper", f.upper, 0.4979974132);
    close("SD of estimate", f.se, 0.04898979486);
    close("logL", f.log_likelihood, -17.66556994);
    close("AIC", f.aic, 37.33113988);
    close("BIC", f.bic, 37.63372497);
}

#[test]
fn poisson_data_b_matches_the_reference() {
    let f = fit_discrete(DiscreteFamily::Poisson, &[2.0, 4.0, 3.0, 5.0, 1.0, 0.0, 3.0, 2.0, 6.0, 4.0, 3.0, 3.0], 1)
        .unwrap();
    assert_eq!(f.n, 12);
    close("lambda", f.estimate, 3.0);
    close("lower", f.lower, 2.020018008);
    close("upper", f.upper, 3.979981992);
    close("SD of estimate", f.se, 0.5);
    close("logL", f.log_likelihood, -22.72614046);
    close("AIC", f.aic, 47.45228092);
    close("BIC", f.bic, 47.93718757);
}

#[test]
fn binomial_all_zeros_gives_p_zero_and_a_zero_likelihood() {
    let f = fit_discrete(DiscreteFamily::Binomial, &[0.0, 0.0, 0.0], 5).unwrap();
    close("p", f.estimate, 0.0);
    close("lower", f.lower, 0.0);
    close("upper", f.upper, 0.2038833009);
    close("SD", f.se, 0.0);
    close("logL", f.log_likelihood, 0.0);
}

#[test]
fn binomial_all_full_gives_p_one() {
    let f = fit_discrete(DiscreteFamily::Binomial, &[5.0, 5.0], 5).unwrap();
    close("p", f.estimate, 1.0);
    close("lower", f.lower, 0.7224672001);
    close("upper", f.upper, 1.0);
    assert!(f.upper <= 1.0 && f.lower >= 0.0, "limits stay in [0, 1]");
}

#[test]
fn binomial_single_value_with_twenty_trials() {
    let f = fit_discrete(DiscreteFamily::Binomial, &[7.0], 20).unwrap();
    close("p", f.estimate, 0.35);
    close("lower", f.lower, 0.1811918241);
    close("upper", f.upper, 0.5671457233);
    close("SD", f.se, 0.106653645);
    close("logL", f.log_likelihood, -1.690641534);
}

#[test]
fn poisson_single_value_limits() {
    let f = fit_discrete(DiscreteFamily::Poisson, &[7.0], 1).unwrap();
    close("lambda", f.estimate, 7.0);
    close("lower", f.lower, 1.814422718);
    close("upper", f.upper, 12.18557728);
    close("SD", f.se, 2.645751311);
}

#[test]
fn poisson_all_zeros_is_zero_everywhere() {
    let f = fit_discrete(DiscreteFamily::Poisson, &[0.0, 0.0, 0.0], 1).unwrap();
    close("lambda", f.estimate, 0.0);
    close("lower", f.lower, 0.0);
    close("upper", f.upper, 0.0);
    close("SD", f.se, 0.0);
    close("logL", f.log_likelihood, 0.0);
}

#[test]
fn poisson_lower_limit_is_not_clipped_at_zero() {
    // Two values, 0 and 1: lambda 0.5 and the standard error sqrt(0.5 / 2) = 0.5, so the lower limit
    // 0.5 - 1.96 * 0.5 is below zero; the formula is kept as it is.
    let f = fit_discrete(DiscreteFamily::Poisson, &[0.0, 1.0], 1).unwrap();
    assert!(f.lower < 0.0, "lower limit {} should be negative", f.lower);
}

#[test]
fn missing_values_are_left_out_of_the_count() {
    let with = fit_discrete(DiscreteFamily::Poisson, &[2.0, f64::NAN, 4.0], 1).unwrap();
    let without = fit_discrete(DiscreteFamily::Poisson, &[2.0, 4.0], 1).unwrap();
    assert_eq!(with.n, 2);
    assert_eq!(with, without);
}

#[test]
fn refusals_name_the_problem() {
    assert_eq!(fit_discrete(DiscreteFamily::Poisson, &[], 1), Err(DiscreteError::Empty));
    assert_eq!(fit_discrete(DiscreteFamily::Poisson, &[f64::NAN], 1), Err(DiscreteError::Empty));
    assert_eq!(fit_discrete(DiscreteFamily::Poisson, &[2.5], 1), Err(DiscreteError::NotWhole(2.5)));
    assert_eq!(
        fit_discrete(DiscreteFamily::Binomial, &[f64::INFINITY], 5),
        Err(DiscreteError::NotWhole(f64::INFINITY))
    );
    assert_eq!(fit_discrete(DiscreteFamily::Poisson, &[-1.0], 1), Err(DiscreteError::Negative(-1.0)));
    assert_eq!(
        fit_discrete(DiscreteFamily::Binomial, &[6.0], 5),
        Err(DiscreteError::AboveTrials { value: 6.0, trials: 5 })
    );
    assert_eq!(fit_discrete(DiscreteFamily::Binomial, &[1.0], 0), Err(DiscreteError::NoTrials));
}

#[test]
fn poisson_ignores_the_sample_size() {
    let a = fit_discrete(DiscreteFamily::Poisson, &[2.0, 3.0], 1).unwrap();
    let b = fit_discrete(DiscreteFamily::Poisson, &[2.0, 3.0], 50).unwrap();
    assert_eq!(a.estimate, b.estimate);
    assert_eq!(a.lower, b.lower);
}

#[test]
fn family_names_and_parameter_names() {
    assert_eq!(DiscreteFamily::Binomial.name(), "Binomial");
    assert_eq!(DiscreteFamily::Poisson.name(), "Poisson");
    assert_eq!(DiscreteFamily::Binomial.param_name(), "Probability p");
    assert_eq!(DiscreteFamily::Poisson.param_name(), "Mean lambda");
}

#[test]
fn binomial_limits_are_exactly_zero_and_one_at_the_edges() {
    // Ten zeros out of N = 10: p = 0, the lower limit is exactly 0 (not a rounding error such as 3e-18).
    let zeros = fit_discrete(DiscreteFamily::Binomial, &[0.0; 10], 10).unwrap();
    assert_eq!(zeros.estimate, 0.0);
    assert_eq!(zeros.lower, 0.0, "lower limit at p = 0");
    // One value of 10 out of N = 10: p = 1, the upper limit is exactly 1 (not 0.9999999999999999).
    let ones = fit_discrete(DiscreteFamily::Binomial, &[10.0], 10).unwrap();
    assert_eq!(ones.estimate, 1.0);
    assert_eq!(ones.upper, 1.0, "upper limit at p = 1");
}
