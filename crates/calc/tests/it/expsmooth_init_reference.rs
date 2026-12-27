//! Exponential smoothing with estimated initial states (T528) against numpy and statsmodels, made by
//! `tools/expsmooth-init-ref.py` (none of these numbers come from Origin). For given constants the SSE agrees to
//! 1e-9 relative, the initial states and forecasts to 1e-7; with fitted constants the SSE is not above statsmodels'.

#[path = "../fixtures/expsmooth_init_reference.rs"]
mod fixtures;

use argos_calc::expsmooth::{Damping, Init, SmoothModel, smooth_with_init};

fn model(name: &str) -> SmoothModel {
    match name {
        "simple" => SmoothModel::Simple,
        "holt" => SmoothModel::Holt,
        "mul" => SmoothModel::WintersMultiplicative,
        _ => SmoothModel::WintersAdditive,
    }
}

#[test]
fn estimated_initial_states_match_numpy_and_statsmodels() {
    for c in fixtures::CASES {
        let damping = if c.phi == 1.0 { Damping::None } else { Damping::Given(c.phi) };
        let s = smooth_with_init(
            c.y,
            model(c.model),
            c.period,
            Some(c.constants),
            damping,
            c.forecast.len(),
            0.95,
            Init::Estimated,
        )
        .unwrap();
        assert!((s.sse - c.sse).abs() <= 1e-9 * c.sse, "{}: SSE {} vs {}", c.name, s.sse, c.sse);
        for (a, b) in s.initial.iter().zip(c.initial) {
            assert!((a - b).abs() <= 1e-7 * b.abs().max(1.0), "{}: initial {:?} vs {:?}", c.name, s.initial, c.initial);
        }
        for (a, b) in s.forecast.iter().zip(c.forecast) {
            assert!(
                (a - b).abs() <= 1e-7 * b.abs().max(1.0),
                "{}: forecast {:?} vs {:?}",
                c.name,
                s.forecast,
                c.forecast
            );
        }
    }
}

#[test]
fn fitted_constants_reach_statsmodels_optimum() {
    for (name, y, m, period, sse) in fixtures::FITTED {
        let s = smooth_with_init(y, model(m), *period, None, Damping::None, 1, 0.95, Init::Estimated).unwrap();
        assert!(s.sse <= sse * (1.0 + 1e-6), "{name}: {} vs statsmodels {sse}", s.sse);
    }
}
