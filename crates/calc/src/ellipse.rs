//! Prediction ellipse of two columns (the confidence ellipse of Origin's scatter matrix): the boundary of the
//! region where a new point of the same bivariate normal falls with the chosen probability.
//!
//! With the sample means m, the sample covariance S (divisor n - 1) and n pairs, the boundary is
//! `(p - m)' S^-1 (p - m) = c^2` with `c^2 = (n + 1)(n - 1) / n * (a^(-2 / (n - 2)) - 1)`, where `a = 1 - level`.
//! That is `2(n + 1)(n - 1) / (n (n - 2))` times the F quantile with 2 and n - 2 degrees of freedom, which has this
//! closed form. Which ellipse Origin draws is not measured: the prediction ellipse is Argos's choice, as it is the
//! one that encloses the points.

use crate::util;

/// The ellipse of one pair of columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipse {
    /// The sample means of X and Y.
    pub mean_x: f64,
    pub mean_y: f64,
    /// Half of the extent along X and along Y: `c` times the sample standard deviations.
    pub half_x: f64,
    pub half_y: f64,
    /// The sample correlation, in -1 ..= 1.
    pub r: f64,
    /// The scale `c` of the boundary `(p - m)' S^-1 (p - m) = c^2`.
    pub c: f64,
}

impl Ellipse {
    /// The point of the boundary at angle `t` (radians), in the data units of the two columns.
    pub fn point(&self, t: f64) -> (f64, f64) {
        let s = (1.0 - self.r * self.r).max(0.0).sqrt();
        (self.mean_x + self.half_x * t.cos(), self.mean_y + self.half_y * (self.r * t.cos() + s * t.sin()))
    }
}

/// The prediction ellipse of the pairs of `x` and `y` where both are finite, at `level` (0 to 1, for example 0.95).
/// None with fewer than three pairs, a level outside (0, 1), or a column without spread (constant, or equal up to
/// rounding). A perfectly correlated pair gives a degenerate ellipse: a segment.
pub fn prediction_ellipse(x: &[f64], y: &[f64], level: f64) -> Option<Ellipse> {
    if !(level > 0.0 && level < 1.0) {
        return None;
    }
    let (xs, ys): (Vec<f64>, Vec<f64>) =
        x.iter().zip(y).filter(|(a, b)| a.is_finite() && b.is_finite()).map(|(a, b)| (*a, *b)).unzip();
    let n = xs.len();
    if n < 3 || util::flat(&xs) || util::flat(&ys) {
        return None;
    }
    let (cx, cy) = (util::centred(&xs), util::centred(&ys));
    let sxx: f64 = cx.iter().map(|v| v * v).sum();
    let syy: f64 = cy.iter().map(|v| v * v).sum();
    let sxy: f64 = cx.iter().zip(&cy).map(|(a, b)| a * b).sum();
    if sxx <= 0.0 || syy <= 0.0 {
        return None;
    }
    let nf = n as f64;
    let a = 1.0 - level;
    let c2 = (nf + 1.0) * (nf - 1.0) / nf * (a.powf(-2.0 / (nf - 2.0)) - 1.0);
    let c = c2.sqrt();
    // The product sxx * syy is used where it is a normal number (the usual scales, unchanged); where it underflows or
    // overflows, the roots of each sum are used instead.
    let product = sxx * syy;
    let r = if product.is_normal() { sxy / product.sqrt() } else { sxy / sxx.sqrt() / syy.sqrt() }.clamp(-1.0, 1.0);
    Some(Ellipse {
        mean_x: util::mean(&xs),
        mean_y: util::mean(&ys),
        half_x: c * (sxx / (nf - 1.0)).sqrt(),
        half_y: c * (syy / (nf - 1.0)).sqrt(),
        r,
        c,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> (Vec<f64>, Vec<f64>) {
        ((1..=8).map(f64::from).collect(), vec![2.0, 1.0, 4.0, 3.0, 6.0, 5.0, 8.0, 7.0])
    }

    /// Reference values from numpy (covariance matrix and its eigenvalues, computed outside this code):
    /// means 4.5 and 4.5, variances 6 and 6, covariance 38/7, r = 0.90476..., c^2 = 13.501038730684888,
    /// half width and half height 9.00034623690163, semi-axes 12.42165792 and 2.77756715.
    #[test]
    fn the_numbers_of_the_example_match_numpy() {
        let (x, y) = example();
        let e = prediction_ellipse(&x, &y, 0.95).unwrap();
        assert!((e.mean_x - 4.5).abs() < 1e-12 && (e.mean_y - 4.5).abs() < 1e-12);
        assert!((e.c * e.c - 13.501_038_730_684_888).abs() < 1e-9);
        assert!((e.half_x - 9.000_346_236_901_63).abs() < 1e-9);
        assert!((e.half_y - 9.000_346_236_901_63).abs() < 1e-9);
        assert!((e.r - 38.0 / 42.0).abs() < 1e-12);
        // Semi-axes 12.42165792 (along the diagonal) and 2.77756715, from the eigenvalues of c^2 S.
        // At angle 0 the boundary is at the right end of the horizontal extent, shifted along the correlation.
        let (px, py) = e.point(0.0);
        assert!((px - (4.5 + 9.000_346_236_901_63)).abs() < 1e-9);
        assert!((py - (4.5 + 9.000_346_236_901_63 * 38.0 / 42.0)).abs() < 1e-9);
        // The largest and smallest distances from the centre are the semi-axes.
        let dist: Vec<f64> = (0..20_000)
            .map(|k| {
                let (px, py) = e.point(k as f64 * std::f64::consts::TAU / 20_000.0);
                ((px - 4.5).powi(2) + (py - 4.5).powi(2)).sqrt()
            })
            .collect();
        let max = dist.iter().cloned().fold(0.0, f64::max);
        let min = dist.iter().cloned().fold(f64::INFINITY, f64::min);
        assert!((max - 12.421_657_92).abs() < 1e-6, "{max}");
        assert!((min - 2.777_567_15).abs() < 1e-6, "{min}");
    }

    /// Every boundary point satisfies (p - m)' S^-1 (p - m) = c^2, with S the sample covariance of the example.
    #[test]
    fn every_boundary_point_has_the_same_mahalanobis_distance() {
        let (x, y) = example();
        let e = prediction_ellipse(&x, &y, 0.95).unwrap();
        // S = [[6, 38/7], [38/7, 6]]: its inverse has determinant 6*6 - (38/7)^2.
        let (s11, s12, s22) = (6.0, 38.0 / 7.0, 6.0);
        let det = s11 * s22 - s12 * s12;
        for k in 0..64 {
            let t = k as f64 * std::f64::consts::TAU / 64.0;
            let (px, py) = e.point(t);
            let (dx, dy) = (px - e.mean_x, py - e.mean_y);
            let d2 = (s22 * dx * dx - 2.0 * s12 * dx * dy + s11 * dy * dy) / det;
            assert!((d2 - e.c * e.c).abs() < 1e-10, "angle {t}: {d2}");
        }
    }

    /// The share of the example's points inside the ellipse, from numpy's squared distances
    /// (2.45, 2.45, 1.05, 1.05, 1.05, 1.05, 2.45, 2.45 against c^2 = 13.50): all eight are inside.
    #[test]
    fn all_points_of_the_example_are_inside() {
        let (x, y) = example();
        let e = prediction_ellipse(&x, &y, 0.95).unwrap();
        let (s11, s12, s22) = (6.0, 38.0 / 7.0, 6.0);
        let det = s11 * s22 - s12 * s12;
        let inside = x.iter().zip(&y).filter(|(px, py)| {
            let (dx, dy) = (*px - e.mean_x, *py - e.mean_y);
            (s22 * dx * dx - 2.0 * s12 * dx * dy + s11 * dy * dy) / det <= e.c * e.c
        });
        assert_eq!(inside.count(), 8);
    }

    #[test]
    fn too_few_pairs_or_a_constant_column_give_none() {
        assert!(prediction_ellipse(&[1.0, 2.0], &[1.0, 3.0], 0.95).is_none());
        assert!(prediction_ellipse(&[1.0, 2.0, 3.0], &[5.0, 5.0, 5.0], 0.95).is_none());
        assert!(prediction_ellipse(&[4.0, 4.0, 4.0, 4.0], &[1.0, 2.0, 3.0, 5.0], 0.95).is_none());
        assert!(prediction_ellipse(&example().0, &example().1, 1.0).is_none());
    }

    #[test]
    fn missing_pairs_are_left_out() {
        let (mut x, mut y) = example();
        x.push(f64::NAN);
        y.push(3.0);
        x.push(100.0);
        y.push(f64::INFINITY);
        assert_eq!(prediction_ellipse(&x, &y, 0.95), prediction_ellipse(&example().0, &example().1, 0.95));
    }

    /// The correlation must not depend on the scale of the data: sxx * syy leaves the f64 range at 1e-82 (it
    /// underflows to 0 and the ratio became 1) and at 1e78 (it overflows to infinity and the ratio became 0).
    #[test]
    fn the_correlation_survives_very_small_and_very_large_scales() {
        let (x, y) = example();
        for scale in [1e-82, 1.0, 1e78] {
            let xs: Vec<f64> = x.iter().map(|v| v * scale).collect();
            let ys: Vec<f64> = y.iter().map(|v| v * scale).collect();
            let e = prediction_ellipse(&xs, &ys, 0.95).unwrap();
            assert!((e.r - 38.0 / 42.0).abs() < 1e-12, "scale {scale}: r = {}", e.r);
        }
    }

    #[test]
    fn a_perfect_line_gives_a_segment() {
        let x: Vec<f64> = (1..=5).map(f64::from).collect();
        let y: Vec<f64> = x.iter().map(|v| 2.0 * v + 1.0).collect();
        let e = prediction_ellipse(&x, &y, 0.9).unwrap();
        assert!((e.r - 1.0).abs() < 1e-12);
        let (px, py) = e.point(0.7);
        assert!((py - e.mean_y - 2.0 * (px - e.mean_x)).abs() < 1e-9);
    }
}
