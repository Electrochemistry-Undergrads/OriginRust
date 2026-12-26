//! Accelerated failure time regression with arbitrary censoring against numpy and scipy, made by
//! `tools/lifereg-interval-ref.py` (T515; none of these numbers come from Origin). Log-likelihood to 1e-8,
//! coefficients and scale to 1e-6, standard errors (finite-difference Hessians on both sides) to 1e-4.

#[path = "../fixtures/lifereg_interval_reference.rs"]
mod fixtures;

use argos_calc::lifedata::{LifeDist, Obs};
use argos_calc::lifereg::life_regression_arbitrary;

fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{what}: {a} vs {b}");
}

#[test]
fn interval_censored_life_regression_matches_scipy() {
    let x: Vec<Vec<f64>> = fixtures::X.iter().map(|r| r.to_vec()).collect();
    let obs: Vec<Obs> =
        fixtures::START.iter().zip(fixtures::END).map(|(a, b)| Obs::from_columns(*a, *b).unwrap()).collect();
    for (name, b, se, scale, ll) in fixtures::FITS {
        let dist = match *name {
            "weibull" => LifeDist::Weibull,
            "lognormal" => LifeDist::Lognormal,
            _ => LifeDist::Exponential,
        };
        let f = life_regression_arbitrary(&x, &obs, dist).unwrap();
        close(f.log_likelihood, *ll, 1e-8, &format!("{name} log-likelihood"));
        for i in 0..3 {
            close(f.coefficients[i], b[i], 1e-6, &format!("{name} coefficient {i}"));
            close(f.se[i], se[i], 1e-4, &format!("{name} se {i}"));
        }
        close(f.scale, *scale, 1e-6, &format!("{name} scale"));
    }
}
