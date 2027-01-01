//! The scaled Schoenfeld residuals and the proportional-hazards statistics of a Cox fit (T503) against lifelines 0.30.3
//! (Python, CoxPHFitter; not Origin). Its `compute_residuals(..., "scaled_schoenfeld")` gives `d V r` and the fit's
//! coefficients are added here, as R's `residuals(fit, "scaledsch")` does. The data have no tied failure times, so
//! Breslow and Efron agree. lifelines' `proportional_hazard_test` gives the statistics for each time scale.

use argos_calc::cox::{PhTransform, cox};

const T: [f64; 12] = [1.3, 2.1, 2.9, 3.7, 4.5, 5.2, 6.8, 7.4, 8.1, 9.5, 10.6, 11.9];
const E: [bool; 12] = [true, true, true, true, false, true, true, true, true, false, true, true];
const X1: [f64; 12] = [0.5, 1.2, 0.3, 2.0, 0.7, 1.5, 0.9, 1.1, 0.2, 1.8, 0.6, 1.4];
const X2: [f64; 12] = [1.0, 0.0, 1.0, 0.5, 0.2, 1.0, 0.4, 0.8, 0.1, 0.9, 1.0, 0.3];

/// lifelines' coefficients.
const COEF: [f64; 2] = [-0.4468733407791793, 0.42819269405173976];

/// lifelines' scaled Schoenfeld residuals plus the coefficients, one row per failure in time order.
const SCALED: [[f64; 2]; 10] = [
    [-2.290329515743597, 3.725400102277283],
    [1.1996639773025621, -5.204287484969367],
    [-3.2336326753898614, 3.966057943663313],
    [3.561561780513542, -1.2907315204653367],
    [1.30271407638027, 2.954685020966671],
    [-0.29883502209264834, -1.3459338877859188],
    [0.17049246257189143, 1.6348492192454993],
    [-2.6658888605648623, -3.3516566387712357],
    [-1.767608281774176, 2.7653524165295806],
    [-0.4468733407791793, 0.42819269405173976],
];

/// lifelines' proportional-hazards statistics per covariate, for the time scales that it defines as we do. Its `km`
/// scale is the Kaplan-Meier estimate at each failure time including that failure's drop (right-continuous); ours, as
/// R's, is the estimate just before it, so that scale is not compared with it.
const TESTS: [(PhTransform, [f64; 2]); 3] = [
    (PhTransform::Rank, [0.12914238570665967, 0.01248643195881245]),
    (PhTransform::Identity, [0.1926344284915851, 0.0002652020688336281]),
    (PhTransform::Log, [0.00605910795729153, 0.024379202185782847]),
];

fn close(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{what}: {a} vs {b}");
}

#[test]
fn scaled_schoenfeld_residuals_and_tests_match_lifelines() {
    let x: Vec<Vec<f64>> = (0..T.len()).map(|i| vec![X1[i], X2[i]]).collect();
    let m = cox(&x, &T, &E, 0.95).unwrap();
    for j in 0..2 {
        close(m.coefficients[j], COEF[j], "coefficient");
    }
    let scaled = m.scaled_schoenfeld();
    assert_eq!(scaled.len(), SCALED.len());
    for (k, (row, want)) in scaled.iter().zip(&SCALED).enumerate() {
        for j in 0..2 {
            close(row[j], want[j], &format!("scaled residual of failure {k}, covariate {j}"));
        }
    }
    for (transform, want) in TESTS {
        let test = m.ph_test_with(transform);
        for j in 0..2 {
            close(test.per_covariate[j].0, want[j], &format!("{transform:?} statistic of covariate {j}"));
        }
    }
}
