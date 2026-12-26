//! T776: the numbers printed in the report pictures of OriginLab's published tutorials of the Time Series Analysis app
//! (decomposition, trend analysis, moving average, single and double exponential smoothing). The three series are
//! public: the airline passengers of Box and Jenkins, the flow of the Nile at Aswan (Cobb 1978) and the electricity
//! sales of South Australia in Hyndman and Athanasopoulos, "Forecasting: Principles and Practice" (`elecsales`).

use argos_calc::decompose::DecomposeModel;
use argos_calc::expsmooth::{Damping, Init, SeasonUpdate, SmoothModel, smooth_as};
use argos_calc::timeseries::{TrendModel, accuracy, arima_weights, decompose_line, moving_average, trend_analysis};

const PASSENGERS: [f64; 144] = [
    112.0, 118.0, 132.0, 129.0, 121.0, 135.0, 148.0, 148.0, 136.0, 119.0, 104.0, 118.0, 115.0, 126.0, 141.0, 135.0,
    125.0, 149.0, 170.0, 170.0, 158.0, 133.0, 114.0, 140.0, 145.0, 150.0, 178.0, 163.0, 172.0, 178.0, 199.0, 199.0,
    184.0, 162.0, 146.0, 166.0, 171.0, 180.0, 193.0, 181.0, 183.0, 218.0, 230.0, 242.0, 209.0, 191.0, 172.0, 194.0,
    196.0, 196.0, 236.0, 235.0, 229.0, 243.0, 264.0, 272.0, 237.0, 211.0, 180.0, 201.0, 204.0, 188.0, 235.0, 227.0,
    234.0, 264.0, 302.0, 293.0, 259.0, 229.0, 203.0, 229.0, 242.0, 233.0, 267.0, 269.0, 270.0, 315.0, 364.0, 347.0,
    312.0, 274.0, 237.0, 278.0, 284.0, 277.0, 317.0, 313.0, 318.0, 374.0, 413.0, 405.0, 355.0, 306.0, 271.0, 306.0,
    315.0, 301.0, 356.0, 348.0, 355.0, 422.0, 465.0, 467.0, 404.0, 347.0, 305.0, 336.0, 340.0, 318.0, 362.0, 348.0,
    363.0, 435.0, 491.0, 505.0, 404.0, 359.0, 310.0, 337.0, 360.0, 342.0, 406.0, 396.0, 420.0, 472.0, 548.0, 559.0,
    463.0, 407.0, 362.0, 405.0, 417.0, 391.0, 419.0, 461.0, 472.0, 535.0, 622.0, 606.0, 508.0, 461.0, 390.0, 432.0,
];

const NILE: [f64; 100] = [
    1120.0, 1160.0, 963.0, 1210.0, 1160.0, 1160.0, 813.0, 1230.0, 1370.0, 1140.0, 995.0, 935.0, 1110.0, 994.0, 1020.0,
    960.0, 1180.0, 799.0, 958.0, 1140.0, 1100.0, 1210.0, 1150.0, 1250.0, 1260.0, 1220.0, 1030.0, 1100.0, 774.0, 840.0,
    874.0, 694.0, 940.0, 833.0, 701.0, 916.0, 692.0, 1020.0, 1050.0, 969.0, 831.0, 726.0, 456.0, 824.0, 702.0, 1120.0,
    1100.0, 832.0, 764.0, 821.0, 768.0, 845.0, 864.0, 862.0, 698.0, 845.0, 744.0, 796.0, 1040.0, 759.0, 781.0, 865.0,
    845.0, 944.0, 984.0, 897.0, 822.0, 1010.0, 771.0, 676.0, 649.0, 846.0, 812.0, 742.0, 801.0, 1040.0, 860.0, 874.0,
    848.0, 890.0, 744.0, 749.0, 838.0, 1050.0, 918.0, 986.0, 797.0, 923.0, 975.0, 815.0, 1020.0, 906.0, 901.0, 1170.0,
    912.0, 746.0, 919.0, 718.0, 714.0, 740.0,
];

const ELECTRICITY: [f64; 20] = [
    2354.34, 2379.71, 2318.52, 2468.99, 2386.09, 2569.47, 2575.72, 2762.72, 2844.5, 3000.7, 3108.1, 3357.5, 3075.7,
    3180.6, 3221.6, 3176.2, 3430.6, 3527.48, 3637.89, 3655.0,
];

/// `got` rounds to the printed number: half a unit of its last digit.
fn printed(got: f64, want: f64, unit: f64) {
    assert!((got - want).abs() <= 0.5 * unit * (1.0 + 1e-6), "{got} against the printed {want}");
}

#[test]
fn decomposition_of_the_passengers() {
    let d = decompose_line(&PASSENGERS, 12, DecomposeModel::Multiplicative, true, 12).unwrap();
    let [icpt, slope] = d.coefficients[..] else { panic!("two coefficients") };
    printed(icpt.value, 88.4158, 1e-4);
    printed(icpt.se, 2.78749, 1e-5);
    printed(icpt.t, 31.71874, 1e-5);
    printed(icpt.p, 2.5572e-66, 1e-70);
    printed(slope.value, 2.64471, 1e-5);
    printed(slope.se, 0.03335, 1e-5);
    printed(slope.t, 79.29055, 1e-5);
    // Origin prints 1.83634E-119; the exact tail of that t with 142 degrees of freedom is 1.83715E-119 (mpmath).
    assert!((slope.p / 1.83716086e-119 - 1.0).abs() < 1e-7, "{:e}", slope.p);
    printed(d.accuracy.mape, 5.43686, 1e-5);
    printed(d.accuracy.mad, 13.13896, 1e-5);
    printed(d.accuracy.msd, 286.00164, 1e-5);
    // The bars of the pictures of the seasonal analysis, read to about half a pixel: the largest index in July, the
    // smallest in November, and the shares of the spread, highest in February.
    for (k, v) in [(0, 0.91), (1, 0.875), (6, 1.255), (7, 1.21), (10, 0.80)] {
        assert!((d.indices[k] - v).abs() < 0.01, "{:?}", d.indices);
    }
    for (k, v) in [10.1, 13.0, 12.4, 10.9, 7.8, 7.6, 8.5, 8.2, 6.7, 5.2, 4.4, 4.9].into_iter().enumerate() {
        assert!((d.variation[k] - v).abs() < 0.12, "{:?}", d.variation);
    }
    // The first residual is data minus fit: it is drawn near +29.
    assert!((d.residual[0] - 29.0).abs() < 1.0, "{}", d.residual[0]);
}

#[test]
fn moving_average_of_the_nile() {
    let m = moving_average(&NILE, 10, false, 5, 0.95).unwrap();
    printed(m.accuracy.mape, 13.97211, 1e-5);
    printed(m.accuracy.mad, 118.35333, 1e-5);
    printed(m.accuracy.msd, 22635.23467, 1e-5);
    // The limits are drawn near 580 and 1170 for each of the five forecasts.
    assert!((m.lower[0] - 580.0).abs() < 5.0 && (m.upper[4] - 1170.0).abs() < 5.0, "{m:?}");
}

#[test]
fn single_smoothing_of_the_nile() {
    let s = smooth_as(
        &NILE,
        SmoothModel::Simple,
        0,
        Some(&[0.5]),
        Damping::None,
        3,
        0.95,
        Init::FirstPoints(4),
        SeasonUpdate::NewLevel,
    )
    .unwrap();
    let a = accuracy(&NILE, &s.fitted);
    for (got, want) in [
        (a.rmsd(), 145.587_469_066_849_7),
        (a.mad, 114.765_283_419_193_96),
        (a.msd, 21_195.711_149_290_92),
        (a.mape, 13.123692281105546),
    ] {
        assert!((got / want - 1.0).abs() < 1e-14, "{got} against {want}");
    }
}

#[test]
fn optimal_arima_constant_of_the_nile() {
    // Origin's window shows 0.245910047465792. The least sum of squares is at 0.245728117 (numpy); Gauss-Newton steps
    // on the backcast residuals from ma = 0.1 pass 0.245910039 on their way there, so the printed constant looks like a search that ended early.
    let w = arima_weights(&NILE, false).unwrap();
    assert!((w[0] - 0.245728117).abs() < 1e-7, "{w:?}");
    assert!((w[0] / 0.245910047465792 - 1.0).abs() < 1e-3, "{w:?}");
}

#[test]
fn exponential_growth_of_the_electricity_sales() {
    let t = trend_analysis(&ELECTRICITY, TrendModel::Exponential, 5).unwrap();
    let [b0, b1] = t.coefficients[..] else { panic!("two coefficients") };
    printed(b0.value, 2233.57905, 1e-5);
    printed(b0.se, 39.58146, 1e-5);
    printed(b0.t, 56.42993, 1e-5);
    printed(b1.value, 1.02579, 1e-5);
    printed(b1.se, 0.00152, 1e-5);
    printed(b1.t, 675.98256, 1e-5);
    printed(t.accuracy.mape, 2.56694, 1e-5);
    printed(t.accuracy.mad, 74.71564, 1e-5);
    printed(t.accuracy.msd, 11608.87423, 1e-5);
}

#[test]
fn optimal_arima_constants_of_the_electricity_sales() {
    // Origin prints 0.68127 and 3.26719E-4; the likelihood is largest at the edge gamma = 0, where a search ends with
    // the digits its own tolerance gives.
    let w = arima_weights(&ELECTRICITY, true).unwrap();
    assert!((w[0] - 0.68127).abs() < 1e-4 && w[1] < 5e-4, "{w:?}");
}
