//! The fitted density of every process capability model against mpmath with 400 digits (T760): values near 50000, 1e-6,
//! 1e12 and 1e-12, Box-Cox with lambda from -20 to 20.

#[path = "../fixtures/capability_density_reference.rs"]
mod reference;

use argos_calc::capability::{CapModel, CapOptions, capability_with, fitted_density};
use reference::{CASES, JOHNSON};

fn close(got: f64, want: f64, tol: f64, what: &str) {
    assert!((got - want).abs() <= tol * want.abs(), "{what}: {got} instead of {want}");
}

#[test]
fn the_fitted_density_is_exact_in_any_unit() {
    for (name, lambda, data, usl, points, above) in CASES {
        let model = match *name {
            "boxcox" => CapModel::BoxCox,
            "normal" => CapModel::Normal,
            "lognormal" => CapModel::Lognormal,
            _ => CapModel::Weibull,
        };
        let options = CapOptions { lambda: *lambda, ..Default::default() };
        let c = capability_with(data, None, Some(*usl), 1, model, options).unwrap();
        let what = format!("{name}, lambda {lambda:?}, values near {}", data[0]);
        for (x, f) in *points {
            close(fitted_density(model, &c.params, *x), *f, 1e-9, &format!("{what}, density at {x}"));
        }
        close(c.expected_overall.above, *above, 2e-9, &format!("{what}, parts per million above {usl}"));
    }
}

#[test]
fn the_johnson_density_is_exact_and_zero_outside_its_range() {
    for (params, points) in JOHNSON {
        for (x, f) in *points {
            close(fitted_density(CapModel::Johnson, params, *x), *f, 1e-9, &format!("{params:?} at {x}"));
        }
    }
}

#[test]
fn the_density_at_zero_is_the_limit_there() {
    let at_zero = |model, params: &[f64]| fitted_density(model, params, 0.0);
    // Weibull: shape 2, 1 and 0.5 with scale 4.
    assert_eq!([2.0, 1.0, 0.5].map(|k| at_zero(CapModel::Weibull, &[k, 4.0])), [0.0, 0.25, f64::INFINITY]);
    assert_eq!(at_zero(CapModel::Lognormal, &[0.0, 1.0]), 0.0);
    // Box-Cox: lambda 1 is the normal density of x - 1.
    let boxcox = |lambda| at_zero(CapModel::BoxCox, &[0.0, 1.0, lambda, 1.0, 0.0, 1.0]);
    close(boxcox(1.0), (-0.5f64).exp() / (2.0 * std::f64::consts::PI).sqrt(), 1e-15, "lambda 1 at 0");
    assert_eq!([-3.0, 0.0, 0.5, 2.0].map(boxcox), [0.0, 0.0, f64::INFINITY, 0.0]);
    for model in [CapModel::Weibull, CapModel::Lognormal, CapModel::BoxCox] {
        assert_eq!(fitted_density(model, &[1.0, 1.0, 1.0, 1.0, 0.0, 1.0], -1.0), 0.0, "{model:?}");
    }
}
