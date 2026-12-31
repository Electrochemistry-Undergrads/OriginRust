//! Calculations on so many points that a cost growing with the square of their number would take minutes.

use argos_calc::dierckx::smoothing_spline;
use argos_calc::{LocalSpan, MeetKind, SmoothMethod, SmoothOptions, intersections, smooth_xy};

/// Numbers from 0 to 1 that look random and are the same in every run.
fn noise(n: usize) -> Vec<f64> {
    let mut s = 88_172_645_463_325_252_u64;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as f64 / (1_u64 << 53) as f64
    };
    (0..n).map(|_| next()).collect()
}

/// Lowess at one point by its definition: all points sorted by their distance, the nearest `q` of them, a straight line.
fn lowess_at(x: &[f64], y: &[f64], i: usize, q: usize) -> f64 {
    let mut order: Vec<usize> = (0..x.len()).collect();
    order.sort_by(|&a, &b| (x[a] - x[i]).abs().total_cmp(&(x[b] - x[i]).abs()));
    let near = &order[..q];
    let h = (x[near[q - 1]] - x[i]).abs();
    let (mut s, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for &j in near {
        let d = x[j] - x[i];
        let w = if h > 0.0 { (1.0 - (d.abs() / h).powi(3)).powi(3) } else { 1.0 };
        s += w;
        sx += w * d;
        sy += w * y[j];
        sxx += w * d * d;
        sxy += w * d * y[j];
    }
    (sxx * sy - sx * sxy) / (s * sxx - sx * sx)
}

#[test]
fn lowess_takes_the_nearest_points_in_any_order_of_x_and_with_equal_x() {
    let n = 600;
    let r = noise(2 * n);
    let y: Vec<f64> = (0..n).map(|i| (i as f64 * 0.02).sin() + r[i]).collect();
    let rising: Vec<f64> = (0..n).map(|i| i as f64 * 0.1).collect();
    let falling: Vec<f64> = rising.iter().map(|v| -v).collect();
    let shuffled: Vec<f64> = r[n..].iter().map(|v| v * 10.0).collect();
    let equal: Vec<f64> = r[n..].iter().map(|v| (v * 200.0).floor()).collect();
    for x in [rising, falling, shuffled, equal] {
        let o = SmoothOptions {
            method: SmoothMethod::Lowess { span: LocalSpan::Points },
            npts: 31,
            ..SmoothOptions::default()
        };
        for (i, got) in smooth_xy(&x, &y, &o).into_iter().enumerate() {
            let want = lowess_at(&x, &y, i, 31);
            assert!((got - want).abs() < 1e-9, "point {i} at {}: {got}, not {want}", x[i]);
        }
    }
}

#[test]
fn lowess_of_a_line_in_100_000_points_is_the_line() {
    let x: Vec<f64> = (0..100_000).map(|i| f64::from(i) * 0.01).collect();
    let y: Vec<f64> = x.iter().map(|v| 3.0 - 0.5 * v).collect();
    let o = SmoothOptions {
        method: SmoothMethod::Lowess { span: LocalSpan::Points },
        npts: 51,
        ..SmoothOptions::default()
    };
    assert!(smooth_xy(&x, &y, &o).iter().zip(&y).all(|(a, b)| (a - b).abs() < 1e-9));
}

#[test]
fn every_crossing_of_two_long_curves_is_found() {
    let x: Vec<f64> = (0..=100_000).map(|i| f64::from(i) * 0.001 + 0.0005).collect();
    let wave: Vec<f64> = x.iter().map(|v| (v * std::f64::consts::PI).sin()).collect();
    let zero = vec![0.0; x.len()];
    let found = intersections(&x, &wave, &x, &zero, false);
    let crossings: Vec<_> = found.iter().filter(|p| p.kind == MeetKind::Crossing).collect();
    assert_eq!(crossings.len(), 100);
    assert!(crossings.iter().zip(1..).all(|(p, k)| (p.x - f64::from(k)).abs() < 1e-6));
}

#[test]
fn a_smoothing_spline_with_thousands_of_knots_leaves_the_residual_sum_asked_for() {
    let n = 20_000;
    let x: Vec<f64> = (0..n).map(|i| i as f64 * 0.01).collect();
    let y: Vec<f64> = x.iter().zip(noise(n)).map(|(v, r)| (v * 0.1).sin() + 0.05 * r).collect();
    let s = 0.3 * 0.05 * 0.05 / 12.0 * n as f64;
    let (spline, fp) = smoothing_spline(&x, &y, s).unwrap();
    assert!(spline.knots.len() > 5_000, "{} knots", spline.knots.len());
    let left: f64 = x.iter().zip(&y).map(|(x, y)| (spline.eval(*x) - y).powi(2)).sum();
    assert!((fp - s).abs() <= 0.001 * s && (left - s).abs() <= 0.0011 * s, "{fp} and {left}, not {s}");
}
