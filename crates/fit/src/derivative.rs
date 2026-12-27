//! Numeric derivative of a model by one parameter.
//!
//! The usual step, a small fraction of the parameter, fails for a parameter that is large against the scale on which
//! the model changes (the centre of a narrow peak on an axis of years or seconds) and for a tiny one. The step is
//! therefore checked against the values it gives and changed when they show that it is far too long or too short.

/// Bending of the model over the step, as a part of its change, that is still a good derivative.
const BENT: f64 = 1e-4;
/// Bending aimed at with a new step.
const AIM: f64 = 5e-6;

/// Change of the model over the step, as a part of its values, below which rounding shows in the derivative.
const SMALL: f64 = 1e-8;

/// A second, much shorter step is the first over this number (no simple ratio, so that a periodic model does not repeat
/// over both).
const PROBE: f64 = 7.389;

struct Trial {
    up: Vec<f64>,
    down: Vec<f64>,
    /// The step up and down as the numbers hold them.
    h: (f64, f64),
    /// How far the change is from proportional to the step, as a part of it: the largest second difference over the
    /// largest first difference, or what a much shorter step misses of it. Infinite when the model is flat between the
    /// ends.
    bend: f64,
    /// Largest first difference over the largest value.
    change: f64,
    /// The rounding of the values, as a part of the change.
    noise: f64,
}

impl Trial {
    /// Size of the error to expect of this derivative.
    fn error(&self) -> f64 {
        (self.bend * self.bend).max(self.noise)
    }
}

fn trial(p: f64, h: f64, f0: &[f64], values: &mut dyn FnMut(f64) -> Vec<f64>) -> Trial {
    let (hi, lo) = (p + h, p - h);
    let (up, down) = (values(hi), values(lo));
    let probe = p + h / PROBE;
    let near = values(probe);
    let part = (probe - p) / (hi - lo);
    let (mut first, mut second, mut miss, mut size) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut outside = false;
    for (((&u, &d), &f), &v) in up.iter().zip(&down).zip(f0).zip(&near) {
        if u.is_finite() && d.is_finite() && f.is_finite() {
            first = first.max((u - d).abs());
            second = second.max(((u - f) - (f - d)).abs());
            size = size.max(f.abs()).max(u.abs()).max(d.abs());
            // A model that repeats within the step has nearly equal ends that say nothing of its slope.
            if v.is_finite() {
                miss = miss.max((v - f - part * (u - d)).abs());
            }
        } else {
            outside |= f.is_finite();
        }
    }
    let bend = if outside {
        f64::INFINITY
    } else {
        // Differences within the rounding of the values are not bending.
        let bent = if second <= 8.0 * f64::EPSILON * size { 0.0 } else { second / first };
        let missed = if miss <= 1e-12 * size { 0.0 } else { miss / (part * first) };
        bent.max(missed)
    };
    let largest = first.max(second);
    // Values that do not move at all say nothing: such a step is never better than another.
    let noise = if largest > 0.0 { 2.0 * f64::EPSILON * size / largest } else { f64::INFINITY };
    Trial { up, down, h: (hi - p, p - lo), bend, change: if size > 0.0 { first / size } else { 0.0 }, noise }
}

/// Step of the five-point stencil of [`refine`], as a part of the parameter.
const WIDE: f64 = 1e-3;
/// Largest difference, as a part of the derivative, between the two results for the five-point one to be believed.
const AGREE: f64 = 1e-7;

/// Replaces `d`, the derivatives that [`central`] gave at `p`, by those of a five-point stencil with a much longer step,
/// whose rounding noise is about a hundred times smaller (about 1e-13 of the derivative). Only where the two agree: a
/// model that bends, repeats or ends within the long step keeps the short one's result.
pub(crate) fn refine(p: f64, d: &mut [f64], mut values: impl FnMut(f64) -> Vec<f64>) {
    let h = WIDE * p.abs().max(1e-3);
    // The steps as the numbers hold them.
    let h = (p + h) - p;
    let (a2, a1, b1, b2) = (values(p + 2.0 * h), values(p + h), values(p - h), values(p - 2.0 * h));
    let wide: Vec<f64> = (0..d.len()).map(|i| (8.0 * (a1[i] - b1[i]) - (a2[i] - b2[i])) / (12.0 * h)).collect();
    let size = d.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if wide.iter().zip(d.iter()).all(|(w, v)| (w - v).abs() <= AGREE * size) {
        d.copy_from_slice(&wide);
    }
}

/// The derivatives at `p` of the values that `values` gives for a parameter value, by central differences with a step
/// near `step`; `f0` are the values at `p`. Where the model is not defined on one side, the other side is used.
pub(crate) fn central(p: f64, step: f64, f0: &[f64], mut values: impl FnMut(f64) -> Vec<f64>) -> Vec<f64> {
    let mut best = trial(p, step, f0, &mut values);
    if best.bend > BENT && (best.bend.is_infinite() || best.bend > 100.0 * best.noise) {
        // Too long. A kink in the model bends at every step; then nothing gets better and the first step stays.
        let shortest = (64.0 * f64::EPSILON * p.abs()).max(step * 1e-15);
        let mut h = step;
        let mut bend = best.bend;
        for _ in 0..12 {
            if h <= shortest {
                break;
            }
            h = (h * (AIM / bend).clamp(1e-3, 0.1)).max(shortest);
            let next = trial(p, h, f0, &mut values);
            bend = next.bend;
            let lost = next.noise > best.error();
            if next.error() < 0.5 * best.error() {
                best = next;
            }
            // Good enough, or so short that rounding is all that is left of the change.
            if bend <= BENT || lost {
                break;
            }
        }
        // A parameter far smaller than the usual step (1e-25 for the square of a width of a picometre): a step of its
        // own size.
        if best.bend > BENT && p != 0.0 && 1e-5 * p.abs() < h {
            let next = trial(p, 1e-5 * p.abs(), f0, &mut values);
            if next.error() < 0.5 * best.error() {
                best = next;
            }
        }
    } else if best.change < SMALL {
        // Too short: the change is lost in the rounding of the values.
        let mut h = step;
        for _ in 0..8 {
            h *= 100.0;
            let next = trial(p, h, f0, &mut values);
            if next.bend > BENT {
                break;
            }
            if next.change > best.change && next.error() <= best.error() {
                best = next;
            }
            if best.change >= 100.0 * SMALL {
                break;
            }
        }
    }
    let (above, below) = best.h;
    (0..f0.len())
        .map(|i| {
            let (u, d, f) = (best.up[i], best.down[i], f0[i]);
            match (u.is_finite(), d.is_finite()) {
                (true, false) => (u - f) / above,
                (false, true) => (f - d) / below,
                _ => (u - d) / (above + below),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The largest error of the derivative of `f` by its parameter at `p`, against the exact `d`.
    fn error(p: f64, xs: &[f64], f: impl Fn(f64, f64) -> f64, d: impl Fn(f64, f64) -> f64) -> f64 {
        let at = |v: f64| xs.iter().map(|x| f(v, *x)).collect::<Vec<f64>>();
        let got = central(p, 6e-6 * p.abs().max(1e-3), &at(p), at);
        let want: Vec<f64> = xs.iter().map(|x| d(p, *x)).collect();
        let size = want.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        got.iter().zip(&want).fold(0.0f64, |m, (a, b)| m.max((a - b).abs())) / size
    }

    #[test]
    fn a_narrow_peak_far_from_zero_has_the_right_derivative() {
        for (centre, width) in [(5.0, 1.0), (1e3, 0.05), (1e6, 1.0), (1.7e9, 5.0), (-1e12, 40.0)] {
            let xs: Vec<f64> = (-20..=20).map(|i| centre + width * f64::from(i) / 5.0).collect();
            let gauss = |c: f64, x: f64| (-0.5 * ((x - c) / width).powi(2)).exp();
            let e = error(centre, &xs, gauss, |c, x| gauss(c, x) * (x - c) / (width * width));
            assert!(e < 1e-6, "centre {centre}, width {width}: {e:e}");
        }
    }

    #[test]
    fn the_five_point_stencil_removes_the_rounding_noise_of_a_smooth_model() {
        let xs: Vec<f64> = (1..=40).map(|i| f64::from(i) / 5.0).collect();
        let at = |t: f64| xs.iter().map(|x| 0.5 + 2.2 * (-x / t).exp()).collect::<Vec<f64>>();
        let want: Vec<f64> = xs.iter().map(|x| 2.2 * (-x / 1.8f64).exp() * x / (1.8 * 1.8)).collect();
        let size = want.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let worst = |d: &[f64]| d.iter().zip(&want).fold(0.0f64, |m, (a, b)| m.max((a - b).abs())) / size;
        let mut d = central(1.8, 6e-6 * 1.8, &at(1.8), at);
        let short = worst(&d);
        refine(1.8, &mut d, at);
        assert!(worst(&d) < 2e-12 && short > 5.0 * worst(&d), "{short:e} then {:e}", worst(&d));
        // A kink inside the long step: the short step's result is kept.
        let at = |v: f64| vec![(v - 1.0005).max(0.0), v];
        let mut d = central(1.0, 6e-6, &at(1.0), at);
        let short = d.clone();
        refine(1.0, &mut d, at);
        assert_eq!(d, short);
    }

    #[test]
    fn tiny_parameters_and_large_values_have_the_right_derivative() {
        // A decay time of nanoseconds, far below the smallest usual step.
        let xs: Vec<f64> = (0..20).map(|i| f64::from(i) * 5e-10).collect();
        let e = error(2e-9, &xs, |t, x| (-x / t).exp(), |t, x| (-x / t).exp() * x / (t * t));
        assert!(e < 1e-6, "{e:e}");
        // An offset that starts at 0 under values of 1e9.
        let e = error(0.0, &[1.0, 2.0, 3.0], |y0, x| y0 + 1e9 * x, |_, _| 1.0);
        assert!(e < 1e-6, "{e:e}");
    }

    #[test]
    fn an_edge_of_the_domain_and_a_kink_keep_a_derivative() {
        // sqrt(p) at p = 0 has values on one side only.
        let at = |v: f64| vec![(1.0 + v).ln() + if v < 0.0 { f64::NAN } else { 0.0 }];
        let d = central(0.0, 6e-9, &at(0.0), at);
        assert!((d[0] - 1.0).abs() < 1e-6, "{d:?}");
        let at = |v: f64| vec![(1.0 - v).max(0.0), (2.0 - v).max(0.0)];
        let d = central(1.0, 6e-6, &at(1.0), at);
        assert!((d[0] + 0.5).abs() < 1e-9 && (d[1] + 1.0).abs() < 1e-9, "{d:?}");
        // A kink at the parameter bends at every step until rounding hides it: a step that short is not better.
        let at = |v: f64| vec![(1000.0 - v).max(0.0), 1000.0 + (2000.0 - v).max(0.0)];
        let d = central(1000.0, 6e-3, &at(1000.0), at);
        assert!((d[0] + 0.5).abs() < 1e-6 && (d[1] + 1.0).abs() < 1e-6, "{d:?}");
    }

    #[test]
    fn a_kink_on_a_high_level_keeps_its_first_derivative() {
        // Shorter and shorter steps end where the values no longer move: that is not a derivative of 0.
        let xs: Vec<f64> = (0..=20).map(f64::from).collect();
        for level in [0.0, 1e3, 1e4, 1e6] {
            let at = |c: f64| xs.iter().map(|x| level + 3.0 * (x - c).max(0.0)).collect::<Vec<f64>>();
            let d = central(1.0, 6e-6, &at(1.0), at);
            for (x, d) in xs.iter().zip(&d) {
                let want = if *x > 1.0 {
                    -3.0
                } else if *x < 1.0 {
                    0.0
                } else {
                    -1.5
                };
                assert!((d - want).abs() < 1e-3, "level {level}, x {x}: {d}");
            }
        }
    }

    #[test]
    fn a_model_undefined_on_both_sides_of_the_first_step_gets_a_shorter_one() {
        // A sigmoid at 1.7e9 whose exponential overflows 1e4 away counts as undefined there.
        let xs: Vec<f64> = (0..61).map(|i| 1.7e9 + f64::from(i) / 6.0).collect();
        let sigmoid = |c: f64, x: f64| {
            let e = ((x - c) / 0.8).exp();
            if e.is_finite() && e > 0.0 { 1.0 / (1.0 + e) } else { f64::NAN }
        };
        let e = error(1.7e9 + 5.0, &xs, sigmoid, |c, x| sigmoid(c, x) * (1.0 - sigmoid(c, x)) / 0.8);
        assert!(e < 1e-6, "{e:e}");
    }

    #[test]
    fn a_periodic_model_is_not_differentiated_over_whole_periods() {
        for (centre, w) in [(1e6, 1.0), (1e6, 1.5), (1e6, 3.0), (1e9, 1.2), (1.7e9, 1.7), (0.4, 1.0)] {
            let xs: Vec<f64> = (0..61).map(|i| centre + f64::from(i) / 6.0).collect();
            let k = std::f64::consts::PI / w;
            let e = error(centre, &xs, |c, x| 1.0 + 3.0 * (k * (x - c)).sin(), |c, x| -3.0 * k * (k * (x - c)).cos());
            assert!(e < 1e-6, "centre {centre}, half period {w}: {e:e}");
        }
    }

    #[test]
    fn a_small_peak_on_a_high_level_keeps_its_derivative() {
        // The values hold a change of 1 on 1e9 to about 1e-7.
        let xs: Vec<f64> = (-20..=20).map(|i| 1e6 + f64::from(i) / 5.0).collect();
        let gauss = |c: f64, x: f64| (-0.5 * (x - c).powi(2)).exp();
        let e = error(1e6, &xs, |c, x| 1e9 + gauss(c, x), |c, x| gauss(c, x) * (x - c));
        assert!(e < 1e-3, "{e:e}");
    }
}
