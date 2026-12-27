//! The automatic axis range in the cases graphing spec section 4 listed as not measured, against Origin 2016
//! (measured 2026-12-08 with `plotxy` and `layer -a`, `re-workspace/scratch/autorange-more`, local only):
//! Rescale Margins above 16 %, all-negative data, column plots with other margins and negative columns, and log
//! axes with margins other than 8 %.

use argos_core::autorange::{column_range, constant_range, label_range, linear_range, log_range};

fn near(a: f64, b: f64, scale: f64) -> bool {
    (a - b).abs() <= 1e-9 * scale.abs().max(1e-300)
}

/// Origin's line-plot axes: (lo, hi, margin %, from, to, step).
const LINE: [(f64, f64, f64, f64, f64, f64); 47] = [
    (0.0, 10.0, 20.0, -2.5, 12.5, 5.0),
    (0.0, 10.0, 25.0, -2.5, 12.5, 5.0),
    (0.0, 10.0, 30.0, -5.0, 15.0, 5.0),
    (0.0, 10.0, 40.0, -5.0, 15.0, 5.0),
    (0.0, 10.0, 50.0, -5.0, 15.0, 5.0),
    (0.0, 30.0, 25.0, -10.0, 40.0, 10.0),
    (0.0, 30.0, 30.0, -10.0, 40.0, 10.0),
    (0.0, 30.0, 40.0, -15.0, 45.0, 10.0),
    (0.0, 30.0, 50.0, -15.0, 45.0, 10.0),
    (0.0, 3.0, 20.0, -1.0, 4.0, 1.0),
    (0.0, 3.0, 25.0, -1.0, 4.0, 1.0),
    (0.0, 3.0, 30.0, -1.0, 4.0, 1.0),
    (0.0, 3.0, 40.0, -1.5, 4.5, 1.0),
    (0.0, 3.0, 50.0, -1.5, 4.5, 1.0),
    (-10.0, -1.0, 8.0, -11.0, 0.0, 2.0),
    (-100.0, -3.0, 8.0, -125.0, 25.0, 50.0),
    (-30.0, 0.0, 8.0, -33.0, 3.0, 2.0),
    (-2.5, -0.5, 8.0, -3.0, 0.0, 1.0),
    (0.0, 30.0, 18.0, -7.5, 37.5, 5.0),
    (0.0, 30.0, 20.0, -7.5, 37.5, 5.0),
    (0.0, 30.0, 22.0, -7.5, 37.5, 5.0),
    (0.0, 30.0, 12.0, -4.0, 34.0, 2.0),
    (0.0, 30.0, 16.0, -5.0, 35.0, 2.0),
    (0.0, 15.0, 12.0, -2.0, 17.0, 2.0),
    (0.0, 15.0, 16.0, -3.0, 18.0, 2.0),
    (0.0, 15.0, 18.0, -3.0, 18.0, 2.0),
    (0.0, 15.0, 20.0, -3.0, 18.0, 2.0),
    (0.0, 15.0, 22.0, -4.0, 19.0, 2.0),
    (0.0, 15.0, 25.0, -4.0, 19.0, 2.0),
    (0.0, 15.0, 30.0, -5.0, 20.0, 2.0),
    (0.0, 15.0, 50.0, -8.0, 23.0, 2.0),
    (0.0, 20.0, 12.0, -3.0, 23.0, 2.0),
    (0.0, 20.0, 16.0, -4.0, 24.0, 2.0),
    (0.0, 20.0, 18.0, -4.0, 24.0, 2.0),
    (0.0, 20.0, 20.0, -4.0, 24.0, 2.0),
    (0.0, 20.0, 22.0, -5.0, 25.0, 2.0),
    (0.0, 20.0, 25.0, -5.0, 25.0, 2.0),
    (0.0, 20.0, 30.0, -6.0, 26.0, 2.0),
    (0.0, 20.0, 50.0, -10.0, 30.0, 2.0),
    (0.0, 25.0, 12.0, -3.0, 28.0, 2.0),
    (0.0, 25.0, 16.0, -4.0, 29.0, 2.0),
    (0.0, 25.0, 18.0, -5.0, 30.0, 2.0),
    (0.0, 25.0, 20.0, -5.0, 30.0, 2.0),
    (0.0, 25.0, 22.0, -6.0, 31.0, 2.0),
    (0.0, 25.0, 25.0, -7.0, 32.0, 2.0),
    (0.0, 25.0, 30.0, -8.0, 33.0, 2.0),
    (0.0, 25.0, 50.0, -15.0, 40.0, 10.0),
];

#[test]
fn line_axes_with_large_margins_and_negative_data() {
    let mut bad = Vec::new();
    for (lo, hi, m, from, to, step) in LINE {
        let (f, t, s) = linear_range(lo, hi, m);
        if !(near(f, from, hi - lo) && near(t, to, hi - lo) && near(s, step, step)) {
            bad.push(format!("{lo}..{hi} at {m} %: got {f}..{t} step {s}, Origin {from}..{to} step {step}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Origin's column-plot axes (the base end at 0 gets no margin): (lo, hi, margin %, from, to, step).
const COLUMNS: [(f64, f64, f64, f64, f64, f64); 17] = [
    (1.0, 4.0, 2.0, 0.0, 4.5, 1.0),
    (1.0, 4.0, 16.0, 0.0, 5.0, 1.0),
    (1.0, 4.0, 25.0, 0.0, 5.0, 1.0),
    (1.0, 10.0, 2.0, 0.0, 12.5, 5.0),
    (1.0, 10.0, 16.0, 0.0, 12.5, 5.0),
    (1.0, 10.0, 25.0, 0.0, 12.5, 5.0),
    (1.0, 100.0, 2.0, 0.0, 125.0, 50.0),
    (1.0, 100.0, 16.0, 0.0, 125.0, 50.0),
    (1.0, 100.0, 25.0, 0.0, 125.0, 50.0),
    (-4.0, -1.0, 8.0, -4.5, 0.0, 1.0),
    (-10.0, -1.0, 8.0, -11.0, 0.0, 2.0),
    (-3.0, 2.0, 8.0, -4.0, 3.0, 2.0),
    (-100.0, -3.0, 8.0, -125.0, 25.0, 50.0),
    (-2.5, -0.5, 8.0, -3.0, 0.0, 1.0),
    (-30.0, -5.0, 8.0, -32.0, 0.0, 2.0),
    (-7.0, -1.0, 8.0, -8.0, 0.0, 2.0),
    (-12.0, -2.0, 8.0, -15.0, 0.0, 5.0),
];

#[test]
fn column_axes_with_other_margins_and_negative_columns() {
    let mut bad = Vec::new();
    for (lo, hi, m, from, to, step) in COLUMNS {
        let (a, b) = (lo.min(0.0), hi.max(0.0));
        let (f, t, s) = column_range(lo, hi, 0.0, m);
        if !(near(f, from, b - a) && near(t, to, b - a) && near(s, step, step)) {
            bad.push(format!("columns {lo}..{hi} at {m} %: got {f}..{t} step {s}, Origin {from}..{to} step {step}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Origin's log axes: (lo, hi, margin %, from, to).
const LOG: [(f64, f64, f64, f64, f64); 15] = [
    (1.0, 1000.0, 4.0, 0.7, 2000.0),
    (1.0, 1000.0, 16.0, 0.3, 4000.0),
    (1.0, 1000.0, 25.0, 0.1, 6000.0),
    (2.06, 8.0, 4.0, 1.8888888888888888, 8.555555555555555),
    (2.06, 8.0, 16.0, 1.5555555555555554, 10.0),
    (2.06, 8.0, 25.0, 1.4444444444444444, 11.333333333333332),
    (1.5, 150.0, 4.0, 1.0, 200.0),
    (1.5, 150.0, 16.0, 0.7, 400.0),
    (1.5, 150.0, 25.0, 0.4, 500.0),
    (1.0, 1e6, 4.0, 0.1, 1e7),
    (1.0, 1e6, 16.0, 0.1, 1e7),
    (1.0, 1e6, 25.0, 0.01, 1e8),
    (3.0, 30.0, 4.0, 2.0, 40.0),
    (3.0, 30.0, 16.0, 2.0, 50.0),
    (3.0, 30.0, 25.0, 1.0, 60.0),
];

#[test]
fn log_axes_with_other_margins() {
    let mut bad = Vec::new();
    for (lo, hi, m, from, to) in LOG {
        let r = log_range(lo, hi, m);
        if !(near(r.from, from, from) && near(r.to, to, to)) {
            bad.push(format!("log {lo}..{hi} at {m} %: got {}..{}, Origin {from}..{to}", r.from, r.to));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn text_label_axes_keep_every_row() {
    // Origin 2016: a line graph over a text X column of n rows (positions 1..n): step 1, limits with the 8 % margin
    // rounded out to half steps.
    let cases = [
        (3.0, 0.5, 3.5),
        (4.0, 0.5, 4.5),
        (5.0, 0.5, 5.5),
        (7.0, 0.5, 7.5),
        (10.0, 0.0, 11.0),
        (12.0, 0.0, 13.0),
        (15.0, -0.5, 16.5),
        (20.0, -1.0, 22.0),
        (25.0, -1.0, 27.0),
        (30.0, -1.5, 32.5),
        (40.0, -2.5, 43.5),
    ];
    for (n, from, to) in cases {
        assert_eq!(label_range(1.0, n, 8.0), (from, to, 1.0), "{n} rows");
    }
}

#[test]
#[allow(clippy::excessive_precision)] // the digits as Origin printed them
fn constant_data_take_origins_own_range() {
    // T689 (re-workspace/scratch/t689): a line plot of ten rows of the constant c (and a single point), `layer -a`.
    let cases = [
        (0.0, -1.0, 1.0, 0.5),
        (5.0, 3.5, 6.5, 1.0),
        (-3.0, -3.7, -2.3000000000000003, 0.5),
        (0.001, -0.9991, 1.0011, 0.5),
        (1000.0, 899.0, 1101.0, 50.0),
        (2.5e6, 2249999.0, 2750001.0, 200000.0),
        (1.0, -0.099999999999999978, 2.1, 0.5),
        (10.0, 8.0, 12.0, 1.0),
        (0.5, -0.55, 1.55, 0.5),
        (-0.2, -1.18, 0.78, 0.5),
        (7.0, 5.3, 8.7000000000000011, 1.0),
        (123.0, 109.7, 136.3, 2.0),
        (-1000.0, -1099.0, -901.0, 50.0),
    ];
    for (c, from, to, step) in cases {
        let (f, t, s) = constant_range(c).unwrap();
        assert!(
            (f - from).abs() < 1e-9 * from.abs().max(1.0) && (t - to).abs() < 1e-9 * to.abs().max(1.0),
            "{c}: {f}..{t}"
        );
        assert_eq!(s, step, "{c}");
    }
    // Log axes: the same rule on log10 of the value.
    let logs = [
        (5.0, 0.4256699612603923, 58.730947154400951),
        (1000.0, 50.118723362727195, 19952.623149688789),
        (1.0, 0.1, 10.0),
        (0.03, 0.004259995391188702, 0.21126783420037112),
    ];
    for (c, from, to) in logs {
        let r = log_range(c, c, 8.0);
        assert!((r.from / from - 1.0).abs() < 1e-9 && (r.to / to - 1.0).abs() < 1e-9, "{c}: {}..{}", r.from, r.to);
    }
}

#[test]
fn constant_data_edge_cases_keep_a_usable_range() {
    // T692: where the measured rule gives no usable range the caller falls back (None), and log ranges stay finite.
    assert!(constant_range(-10.0).is_none(), "0.9c - 1 and 1.1c + 1 meet at -10");
    assert!(constant_range(-10.000000001).is_none());
    assert!(constant_range(1.7e308).is_none() && constant_range(-1.7e308).is_none());
    assert!(constant_range(1e300).is_some());
    for c in [1e280, 1e300, f64::MAX, 1e-296, 1e-300, 5e-324, 1e-10] {
        let r = log_range(c, c, 8.0);
        assert!(r.from > 0.0 && r.to.is_finite() && r.to > r.from, "{c}: {}..{}", r.from, r.to);
    }
    // A ratio past the largest double is a wide range, not constant data.
    let r = log_range(1e-200, 1e200, 8.0);
    assert!(r.from <= 1e-200 && r.to >= 1e200, "{}..{}", r.from, r.to);
    let r = log_range(1e-310, 1.0, 8.0);
    assert!(r.from > 0.0 && r.to.is_finite() && r.to >= 1.0, "{}..{}", r.from, r.to);
}
