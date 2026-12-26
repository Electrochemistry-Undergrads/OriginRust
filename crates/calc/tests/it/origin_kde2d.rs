//! Argos's 2D kernel density (`argos_calc::kde2d::density_2d`) against the matrices Origin 2016's
//! Plot > Statistics > 2D Kernel Density made for 20 points (T289; the bandwidths of Bivariate: T782).

#[path = "../fixtures/kde2d_origin.rs"]
mod fixtures;

use argos_calc::kde2d::{Density2d, GRID_2D, Kde2dMethod, Kde2dOptions, density_2d};

fn argos(method: Kde2dMethod) -> Density2d {
    density_2d(&fixtures::X, &fixtures::Y, &Kde2dOptions { method, ..Kde2dOptions::default() }).unwrap()
}

/// The largest difference relative to the matrix's peak.
fn worst(d: &Density2d, origin: &[[f64; 32]; 32]) -> f64 {
    let peak = origin.iter().flatten().fold(0.0f64, |a, b| a.max(*b));
    (0..GRID_2D)
        .flat_map(|r| (0..GRID_2D).map(move |c| (r, c)))
        .map(|(r, c)| (d.z[r * GRID_2D + c] - origin[r][c]).abs() / peak)
        .fold(0.0, f64::max)
}

#[test]
fn the_grid_is_origins_32_by_32_quarter_range_extent() {
    let d = argos(Kde2dMethod::Bivariate);
    assert_eq!((d.x.len(), d.y.len()), (32, 32));
    for (v, from, to) in [(&d.x, fixtures::X_FROM, fixtures::X_TO), (&d.y, fixtures::Y_FROM, fixtures::Y_TO)] {
        for (k, g) in v.iter().enumerate() {
            let want = from + (to - from) * k as f64 / 31.0;
            assert!((g - want).abs() < 1e-12, "{k}: {g} against {want}");
        }
    }
}

#[test]
fn rule_of_thumb_matches_origin() {
    let d = argos(Kde2dMethod::RuleOfThumb);
    // Origin's bandwidths, fitted to its matrix: 0.412003 and 0.386052.
    assert!((d.wx - 0.412003).abs() < 2e-6 && (d.wy - 0.386052).abs() < 2e-6, "{} {}", d.wx, d.wy);
    let e = worst(&d, &fixtures::RULE_OF_THUMB);
    assert!(e < 1e-12, "worst difference {e} of the peak");
}

#[test]
fn bivariate_matches_origin() {
    let d = argos(Kde2dMethod::Bivariate);
    assert_eq!(d.method, Kde2dMethod::Bivariate);
    // Origin's bandwidths, fitted to its matrix (the fit leaves 4e-16 of the peak).
    assert!((d.wx / 0.732_065_697_001_639 - 1.0).abs() < 1e-12, "wx {}", d.wx);
    assert!((d.wy / 0.662_595_787_414_124 - 1.0).abs() < 1e-12, "wy {}", d.wy);
    let e = worst(&d, &fixtures::BIVARIATE);
    assert!(e < 1e-12, "worst difference {e} of the peak");
}
