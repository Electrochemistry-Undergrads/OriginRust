//! Rise and fall times of noisy steps against numpy (`tools/rise-time-ref.py`, T788), which follows the algorithm on
//! OriginLab's page of the Rise Time gadget. No number here comes from Origin.

#[path = "../fixtures/rise_time_reference.rs"]
#[rustfmt::skip]
mod fx;

use argos_calc::risetime::{LevelMethod, LevelRule, RiseOptions, StepDirection, rise_time};

#[test]
fn every_method_matches_numpy() {
    let base = RiseOptions::default();
    let average = base;
    let less = RiseOptions { smooth: 3, ..base };
    let maximal = RiseOptions { low_rule: LevelRule::MaximalMean, high_rule: LevelRule::MaximalMean, ..base };
    let histogram = RiseOptions { method: LevelMethod::Histogram, ..base };
    let coarse = RiseOptions { bins: 40, ..histogram };
    let triangle = RiseOptions { method: LevelMethod::LargestTriangle, ..base };
    let area = RiseOptions { from: 20.0, to: 80.0, smooth_area: 7, ..base };
    let options = [average, less, maximal, histogram, coarse, triangle, area];
    for (case, x, y, rising, want) in [
        (
            0,
            fx::X0,
            fx::Y0,
            true,
            [
                fx::AVERAGE0,
                fx::AVERAGE_SMOOTH_30,
                fx::MAXIMAL_MEAN0,
                fx::HISTOGRAM0,
                fx::HISTOGRAM_400,
                fx::TRIANGLE0,
                fx::AREA0,
            ],
        ),
        (
            1,
            fx::X1,
            fx::Y1,
            true,
            [
                fx::AVERAGE1,
                fx::AVERAGE_SMOOTH_31,
                fx::MAXIMAL_MEAN1,
                fx::HISTOGRAM1,
                fx::HISTOGRAM_401,
                fx::TRIANGLE1,
                fx::AREA1,
            ],
        ),
        (
            2,
            fx::X2,
            fx::Y2,
            false,
            [
                fx::AVERAGE2,
                fx::AVERAGE_SMOOTH_32,
                fx::MAXIMAL_MEAN2,
                fx::HISTOGRAM2,
                fx::HISTOGRAM_402,
                fx::TRIANGLE2,
                fx::AREA2,
            ],
        ),
    ] {
        for (k, (opts, want)) in options.iter().zip(want).enumerate() {
            let asked = if rising { StepDirection::Rise } else { StepDirection::Fall };
            let r = rise_time(x, y, (0, x.len() - 1), &RiseOptions { direction: asked, ..*opts }).unwrap();
            assert_eq!(rise_time(x, y, (0, x.len() - 1), opts), Ok(r), "Auto finds the direction");
            let got = [
                r.low,
                r.high,
                r.level_lo,
                r.level_hi,
                r.x_low,
                r.x_high,
                r.time,
                r.velocity,
                r.max_velocity,
                r.noise_low,
                r.noise_high,
            ];
            for (j, (g, w)) in got.iter().zip(want).enumerate() {
                assert!((g - w).abs() <= 1e-9 * w.abs().max(1.0), "case {case}, options {k}, value {j}: {g} vs {w}");
            }
            let relative = RiseOptions { relative_noise: true, ..*opts };
            let p = rise_time(x, y, (0, x.len() - 1), &relative).unwrap();
            assert!((p.noise_low - 100.0 * r.noise_low / (r.high - r.low)).abs() < 1e-9);
        }
    }
}
