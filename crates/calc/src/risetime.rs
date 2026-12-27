//! Rise time and fall time of a step in a range of rows (Gadgets > Rise Time, T138 and T788).
//!
//! Three curves measured in Origin on 2026-12-07 fix the frame: the low and high reference levels are 10 % and 90 %
//! of the step height between two state levels, the time is the X distance between the crossings of the
//! reference levels, crossings are found by straight interpolation between neighbouring points, and an
//! overshoot does not move a state level.
//!
//! How the state levels are found follows OriginLab's published page of the gadget (section Algorithm): Linear Search
//! (the default) with Average or Maximal Mean, Histogram, and Largest Triangle. Linear Search smooths by adjacent averaging. The
//! window here covers the rows of the range only and shrinks at its ends, as [`crate::smooth()`] does without
//! padding; in a range of up to 199 points the Average levels are therefore the first and the last value. The pictures
//! on Origin's pages show the same (see docs/spec/graphing.md), and the measured curves keep their numbers.

/// Whether a rise or a fall is measured (Origin's Tool list; Auto is Argos's own).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepDirection {
    /// A rise when the range ends higher than it starts, else a fall.
    #[default]
    Auto,
    Rise,
    Fall,
}

/// How Linear Search takes the state levels from the smoothed curve (Low and High Level Determine).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LevelRule {
    /// The means of the first 1 % and of the last 1 % of the points (at least one point each).
    #[default]
    Average,
    /// The smallest and the largest value.
    MaximalMean,
}

/// How the state levels are found (Origin's Method list).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LevelMethod {
    #[default]
    LinearSearch,
    /// The mean of the values in the fullest of equal Y bins, among the lower 40 % and among the upper 40 % of the bins.
    Histogram,
    /// The Y of the point farthest above, and of the point farthest below, the line from the first to the last point.
    LargestTriangle,
}

/// The settings of [`rise_time`]; the defaults are Origin's, but for the direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiseOptions {
    pub direction: StepDirection,
    pub method: LevelMethod,
    /// Typed state levels in place of the method's. Largest Triangle does not take them.
    pub low: Option<f64>,
    pub high: Option<f64>,
    /// The reference levels, in percent of the step height: `0 < from < to < 100`.
    pub from: f64,
    pub to: f64,
    /// Linear Search: how the levels are read, and the points of the smoothing before it.
    pub low_rule: LevelRule,
    pub high_rule: LevelRule,
    pub smooth: usize,
    /// Points of the smoothing of the curve on which the crossings and the velocities are found; 1 is none.
    pub smooth_area: usize,
    /// Linear Search and Histogram: a step lower than this percentage of the Y extent of the range counts as noise.
    pub tolerance: f64,
    /// Histogram: the number of bins.
    pub bins: usize,
    /// Give the noise levels in percent of the step height.
    pub relative_noise: bool,
}

impl Default for RiseOptions {
    fn default() -> Self {
        RiseOptions {
            direction: StepDirection::Auto,
            method: LevelMethod::LinearSearch,
            low: None,
            high: None,
            from: 10.0,
            to: 90.0,
            low_rule: LevelRule::Average,
            high_rule: LevelRule::Average,
            smooth: 50,
            smooth_area: 1,
            tolerance: 0.03,
            bins: 256,
            relative_noise: false,
        }
    }
}

/// The result over a range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiseTime {
    /// True for a rise, false for a fall.
    pub rising: bool,
    /// The low and high state levels (VMin, VMax).
    pub low: f64,
    pub high: f64,
    /// The low and high reference levels (VrefMin, VrefMax).
    pub level_lo: f64,
    pub level_hi: f64,
    /// Where the step crosses the low and the high reference level (T1, T2). In a fall `x_low` is the larger one.
    pub x_low: f64,
    pub x_high: f64,
    /// The X distance between the two crossings (dT), never negative.
    pub time: f64,
    /// The rise or fall range over the time; missing for a step without width.
    pub velocity: f64,
    /// The steepest slope of the curve between the two crossings, in the direction of the step.
    pub max_velocity: f64,
    /// Standard deviation of the points before and after the step, on the low side and on the high side;
    /// missing with fewer than two points there.
    pub noise_low: f64,
    pub noise_high: f64,
}

/// Why there is no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiseError {
    TooFewPoints,
    /// The percentages of the reference levels are not `0 < from < to < 100`.
    Percentages,
    /// The high state level is not above the low one (by more than rounding, or than the tolerance).
    NoStep,
    /// The curve does not go from one reference level to the other in the direction asked for.
    NoRise,
    NoFall,
}

impl std::fmt::Display for RiseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            RiseError::TooFewPoints => "too few points in the range",
            RiseError::Percentages => "the percentages of the step height must be above 0, below 100 and in order",
            RiseError::NoStep => "no step in the range",
            RiseError::NoRise => "no rise between the reference levels in the range",
            RiseError::NoFall => "no fall between the reference levels in the range",
        })
    }
}

/// The mean, exact for equal values.
fn mean(v: impl ExactSizeIterator<Item = f64> + Clone) -> f64 {
    let n = v.len() as f64;
    let first = v.clone().next().unwrap_or(f64::NAN);
    first + v.map(|y| (y - first) / n).sum::<f64>()
}

fn sd(v: &[f64]) -> f64 {
    if v.len() < 2 {
        return f64::NAN;
    }
    let m = mean(v.iter().copied());
    (v.iter().map(|y| (y - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt()
}

/// Adjacent averaging of point `i` with `points` points; the window shrinks evenly at the ends of `y`.
fn averaged(y: &[f64], i: usize, points: usize) -> f64 {
    let half = (points / 2).min(i).min(y.len() - 1 - i);
    if half == 0 { y[i] } else { mean(y[i - half..=i + half].iter().copied()) }
}

fn extent(v: impl Iterator<Item = f64>) -> (f64, f64) {
    v.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| (a.min(y), b.max(y)))
}

/// The number of points in the first and in the last 1 %.
fn one_percent(n: usize) -> usize {
    (n / 100).max(1)
}

/// The levels of the first and of the last 1 % of the points, after smoothing.
fn end_levels(y: &[f64], points: usize) -> (f64, f64) {
    let (n, k) = (y.len(), one_percent(y.len()));
    (mean((0..k).map(|i| averaged(y, i, points))), mean((n - k..n).map(|i| averaged(y, i, points))))
}

fn histogram_levels(y: &[f64], bins: usize) -> (f64, f64) {
    let bins = bins.max(3);
    let (min, max) = extent(y.iter().copied());
    let width = (max - min) / bins as f64;
    // A value on the edge of two bins belongs to the upper one, whatever its last bits say.
    let bin = |v: f64| {
        let t = (v - min) / width;
        let edge = t.round();
        (if (t - edge).abs() < 1e-9 { edge } else { t } as usize).min(bins - 1)
    };
    let mut count = vec![0usize; bins];
    for &v in y {
        count[bin(v)] += 1;
    }
    let side = bins * 2 / 5;
    let level = |b: usize| {
        let v: Vec<f64> = y.iter().copied().filter(|&v| bin(v) == b).collect();
        mean(v.iter().copied())
    };
    // The lower 40 % holds at least the smallest value and the upper 40 % the largest one. Equally full
    // bins: the outermost one.
    let low = (0..side.max(1)).max_by_key(|&b| (count[b], std::cmp::Reverse(b))).unwrap_or(0);
    let high = (bins - side.max(1)..bins).max_by_key(|&b| (count[b], b)).unwrap_or(bins - 1);
    (level(low), level(high))
}

/// The low and the high level by the largest triangle on each side of the line through the end points.
fn triangle_levels(x: &[f64], y: &[f64]) -> Option<(f64, f64)> {
    let n = x.len();
    let (dx, dy) = (x[n - 1] - x[0], y[n - 1] - y[0]);
    if dx == 0.0 {
        return None;
    }
    let (min, max) = extent(y.iter().copied());
    // Points that lie on the line but for rounding make no triangle.
    let near = 1e-12 * (max - min) + 4.0 * f64::EPSILON * min.abs().max(max.abs());
    let (mut above, mut below) = (near, -near);
    let (mut low, mut high) = (y[0].min(y[n - 1]), y[0].max(y[n - 1]));
    for (&u, &v) in x.iter().zip(y) {
        let height = (v - y[0]) - dy * ((u - x[0]) / dx);
        if height > above {
            (above, high) = (height, v);
        }
        if height < below {
            (below, low) = (height, v);
        }
    }
    Some((low, high))
}

/// `v`, or `level` when they differ by rounding only: a stretch of equal values on a level is then met at the same
/// end whatever the last bit of the level.
fn snapped(v: f64, level: f64, rounding: f64) -> f64 {
    if (v - level).abs() <= rounding { level } else { v }
}

/// The segments that hold the step in `y` (rising): the last crossing of `lo` before the first
/// crossing of `hi` that follows one.
fn step(y: &[f64], lo: f64, hi: f64, rounding: f64) -> Option<(usize, usize)> {
    let mut start = None;
    for i in 0..y.len() - 1 {
        let up = |level: f64| snapped(y[i], level, rounding) < level && snapped(y[i + 1], level, rounding) >= level;
        if up(lo) {
            start = Some(i);
        }
        if up(hi)
            && let Some(s) = start
        {
            return Some((s, i));
        }
    }
    None
}

/// The rise (or fall) time over rows `first..=last` (0-based). Missing points are skipped: the line joins their
/// neighbours. X that runs downwards is read from its small end.
pub fn rise_time(
    x: &[f64],
    y: &[f64],
    (first, last): (usize, usize),
    opts: &RiseOptions,
) -> Result<RiseTime, RiseError> {
    let end = (last + 1).min(x.len()).min(y.len());
    let (mut xs, mut ys): (Vec<f64>, Vec<f64>) =
        (first..end).filter(|&i| x[i].is_finite() && y[i].is_finite()).map(|i| (x[i], y[i])).unzip();
    if xs.len() < 2 {
        return Err(RiseError::TooFewPoints);
    }
    if !(opts.from > 0.0 && opts.from < opts.to && opts.to < 100.0) {
        return Err(RiseError::Percentages);
    }
    if xs[xs.len() - 1] < xs[0] {
        xs.reverse();
        ys.reverse();
    }
    let n = ys.len();
    let (min, max) = extent(ys.iter().copied());
    if max <= min || !(max - min).is_finite() {
        return Err(RiseError::NoStep);
    }

    let linear = opts.method == LevelMethod::LinearSearch;
    let (head, tail) = end_levels(&ys, if linear { opts.smooth } else { 1 });
    let rising = match opts.direction {
        StepDirection::Auto => tail >= head,
        StepDirection::Rise => true,
        StepDirection::Fall => false,
    };
    let (mut low, mut high) = match opts.method {
        LevelMethod::Histogram => histogram_levels(&ys, opts.bins),
        LevelMethod::LargestTriangle => triangle_levels(&xs, &ys).ok_or(RiseError::NoStep)?,
        LevelMethod::LinearSearch => {
            let (mut low, mut high) = if rising { (head, tail) } else { (tail, head) };
            if opts.low_rule == LevelRule::MaximalMean || opts.high_rule == LevelRule::MaximalMean {
                let (a, b) = extent((0..n).map(|i| averaged(&ys, i, opts.smooth)));
                low = if opts.low_rule == LevelRule::MaximalMean { a } else { low };
                high = if opts.high_rule == LevelRule::MaximalMean { b } else { high };
            }
            (low, high)
        }
    };
    let typed = opts.method != LevelMethod::LargestTriangle;
    if typed {
        low = opts.low.unwrap_or(low);
        high = opts.high.unwrap_or(high);
    }
    let height = high - low;
    let noise = if typed && (opts.low.is_none() || opts.high.is_none()) {
        opts.tolerance.max(0.0) / 100.0 * (max - min)
    } else {
        0.0
    };
    let rounding = 16.0 * f64::EPSILON * low.abs().max(high.abs());
    if height.partial_cmp(&noise.max(rounding)) != Some(std::cmp::Ordering::Greater) {
        return Err(RiseError::NoStep);
    }
    let level_lo = low + opts.from / 100.0 * height;
    let level_hi = low + opts.to / 100.0 * height;

    let curve: Vec<f64> = (0..n).map(|i| averaged(&ys, i, opts.smooth_area)).collect();
    // A fall is a rise of the curve upside down.
    let sign = if rising { 1.0 } else { -1.0 };
    let up: Vec<f64> = curve.iter().map(|v| sign * v).collect();
    let (from, to) = if rising { (level_lo, level_hi) } else { (-level_hi, -level_lo) };
    let none = if rising { RiseError::NoRise } else { RiseError::NoFall };
    // Never a noticeable part of the step.
    let rounding = rounding.min(1e-6 * height);
    let (a, b) = step(&up, from, to, rounding).ok_or(none)?;
    let at = |i: usize, level: f64| {
        xs[i] + (level - up[i]) / (snapped(up[i + 1], level, rounding) - up[i]) * (xs[i + 1] - xs[i])
    };
    let (start, stop) = (at(a, from), at(b, to));
    let time = (stop - start).abs();
    let slopes = (a..=b)
        .filter(|&i| xs[i + 1] > xs[i])
        .map(|i| (up[i + 1] - up[i]) / (xs[i + 1] - xs[i]))
        .fold(f64::NAN, f64::max);
    let unit = if opts.relative_noise { 100.0 / height } else { 1.0 };
    let (before, after) = (sd(&ys[..=a]) * unit, sd(&ys[b + 1..]) * unit);
    let ordered = |p: (f64, f64)| if rising { p } else { (p.1, p.0) };
    let (x_low, x_high) = ordered((start, stop));
    let (noise_low, noise_high) = ordered((before, after));
    Ok(RiseTime {
        rising,
        low,
        high,
        level_lo,
        level_hi,
        x_low,
        x_high,
        time,
        velocity: if time > 0.0 { (level_hi - level_lo) / time } else { f64::NAN },
        max_velocity: if time > 0.0 { slopes } else { f64::NAN },
        noise_low,
        noise_high,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULTS: RiseOptions = RiseOptions {
        direction: StepDirection::Auto,
        method: LevelMethod::LinearSearch,
        low: None,
        high: None,
        from: 10.0,
        to: 90.0,
        low_rule: LevelRule::Average,
        high_rule: LevelRule::Average,
        smooth: 50,
        smooth_area: 1,
        tolerance: 0.03,
        bins: 256,
        relative_noise: false,
    };

    fn grid() -> Vec<f64> {
        (0..=60).map(|i| f64::from(i) * 0.1).collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_missing_point_in_the_step_joins_its_neighbours() {
        assert_eq!(RiseOptions::default(), DEFAULTS, "Origin's defaults");
        let x = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
        let r = rise_time(&x, &[0.0, 0.0, f64::NAN, 10.0, 10.0, 10.0], (0, 5), &DEFAULTS).unwrap();
        assert!((r.x_low - 1.2).abs() < 1e-12 && (r.x_high - 2.8).abs() < 1e-12, "{r:?}");
    }

    #[test]
    fn a_ramp_rises_between_its_10_and_90_percent_points() {
        // 0 until x = 2, a ramp to 10 at x = 4, then flat: measured in Origin (2026-12-07), time 1.6 and range 8.
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&t| ((t - 2.0) * 5.0).clamp(0.0, 10.0)).collect();
        for rows in [(0, 60), (6, 46)] {
            let r = rise_time(&x, &y, rows, &DEFAULTS).unwrap();
            assert!(r.rising);
            assert_eq!((r.low, r.high), (0.0, 10.0));
            assert!(close(r.x_low, 2.2) && close(r.x_high, 3.8) && close(r.time, 1.6), "{r:?}");
            assert!(close(r.level_hi - r.level_lo, 8.0) && close(r.velocity, 5.0) && close(r.max_velocity, 5.0));
        }
        // The mirror image falls in the same time.
        let down: Vec<f64> = y.iter().map(|v| 10.0 - v).collect();
        let f = rise_time(&x, &down, (0, 60), &DEFAULTS).unwrap();
        assert!(!f.rising && close(f.time, 1.6) && close(f.x_high, 2.2) && close(f.x_low, 3.8), "{f:?}");
        assert!(close(f.velocity, 5.0), "a fall range over a fall time");
    }

    #[test]
    fn an_overshoot_does_not_move_the_state_levels() {
        // Origin showed low 2, high 12, rise range 8, rise time 1.6 on this curve (2026-12-07).
        let x = grid();
        let y: Vec<f64> = x
            .iter()
            .map(|&t| {
                let over = if (4.0..=4.5).contains(&t) { 2.0 * (1.0 - (t - 4.0) / 0.5) } else { 0.0 };
                2.0 + 10.0 * ((t - 2.0) / 2.0).clamp(0.0, 1.0) + over
            })
            .collect();
        for method in [LevelMethod::LinearSearch, LevelMethod::Histogram] {
            for rows in [(0, 60), (6, 46)] {
                let r = rise_time(&x, &y, rows, &RiseOptions { method, ..DEFAULTS });
                if method == LevelMethod::Histogram && rows.1 == 46 {
                    continue; // Two points at 12: no plateau to count.
                }
                let r = r.unwrap();
                assert!(close(r.low, 2.0) && close(r.high, 12.0) && close(r.time, 1.6), "{method:?} {r:?}");
                assert!(close(r.level_hi - r.level_lo, 8.0));
            }
        }
        // Largest Triangle takes the peak itself, the point farthest above the line.
        let t = rise_time(&x, &y, (0, 60), &RiseOptions { method: LevelMethod::LargestTriangle, ..DEFAULTS }).unwrap();
        assert!(close(t.low, 2.0) && close(t.high, 14.0), "{t:?}");
    }

    #[test]
    fn the_printed_results_of_origins_help_follow_from_their_levels() {
        // Printed on OriginLab's Rise Time page (Histogram) and tutorial (Linear Search). The data are Origin's sample
        // file, so only the way from the levels to the times is checked: two points per crossing, chosen on the
        // line through the printed crossings (rows one apart, as the sample's).
        for (low, high, lo, hi, t1, t2, dt) in [
            (1.02257, 2.89037, 1.20935, 2.70359, 759.13545, 759.84248, 0.70703),
            (-0.22525, 3.9647, 0.19375, 3.54571, 433.08395, 459.85931, 26.77536),
        ] {
            let slope = if dt < 1.0 { (hi - lo) / (t2 - t1) } else { 3.0 };
            let (a, b) = (f64::floor(t1), f64::floor(t2));
            let mut p = vec![(a - 1.0, low), (a, lo - slope * (t1 - a))];
            if b > a {
                p.extend([(a + 1.0, lo + slope * (a + 1.0 - t1)), (b, hi - slope * (t2 - b))]);
                assert!(p[2].1 < hi && p[3].1 < hi);
            }
            p.extend([(b + 1.0, hi + slope * (b + 1.0 - t2)), (b + 2.0, high)]);
            let (x, y): (Vec<f64>, Vec<f64>) = p.into_iter().unzip();
            let r = rise_time(&x, &y, (0, x.len() - 1), &DEFAULTS).unwrap();
            for (got, want) in [
                (r.low, low),
                (r.high, high),
                (r.level_lo, lo),
                (r.level_hi, hi),
                (r.x_low, t1),
                (r.x_high, t2),
                (r.time, dt),
            ] {
                assert!((got - want).abs() < 2e-5, "{got} against the printed {want}");
            }
        }
    }

    #[test]
    fn a_noise_peak_before_the_step_is_not_its_start() {
        let y = [0.0, 1.2, 0.0, 0.3, 5.0, 10.0, 8.0, 10.0];
        let x: Vec<f64> = (0..8).map(f64::from).collect();
        let r = rise_time(&x, &y, (0, 7), &DEFAULTS).unwrap();
        assert!(close(r.x_low, 3.0 + 0.7 / 4.7) && close(r.x_high, 4.8), "{r:?}");
    }

    #[test]
    fn typed_levels_percentages_and_the_direction_are_followed() {
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&t| ((t - 2.0) * 5.0).clamp(0.0, 10.0)).collect();
        let run = |o: RiseOptions| rise_time(&x, &y, (0, 60), &o);
        let r = run(RiseOptions { low: Some(1.0), high: Some(9.0), from: 25.0, to: 75.0, ..DEFAULTS }).unwrap();
        assert!(close(r.level_lo, 3.0) && close(r.level_hi, 7.0) && close(r.time, 0.8), "{r:?}");
        let t = run(RiseOptions { method: LevelMethod::LargestTriangle, low: Some(1.0), ..DEFAULTS }).unwrap();
        assert!(close(t.low, 0.0) && close(t.high, 10.0), "Largest Triangle takes no typed level: {t:?}");
        assert_eq!(run(RiseOptions { direction: StepDirection::Fall, ..DEFAULTS }), Err(RiseError::NoStep));
        let fall = RiseOptions { direction: StepDirection::Fall, method: LevelMethod::Histogram, ..DEFAULTS };
        assert_eq!(run(fall), Err(RiseError::NoFall));
        for (from, to) in [(90.0, 10.0), (0.0, 90.0), (10.0, 100.0), (f64::NAN, 90.0)] {
            assert_eq!(run(RiseOptions { from, to, ..DEFAULTS }), Err(RiseError::Percentages));
        }
        assert_eq!(run(RiseOptions { low: Some(9.0), high: Some(1.0), ..DEFAULTS }), Err(RiseError::NoStep));
    }

    #[test]
    fn data_without_a_step_are_refused() {
        let x = grid();
        assert_eq!(rise_time(&x, &[1.0; 61], (0, 60), &DEFAULTS), Err(RiseError::NoStep));
        // A pulse starts and ends at the same level: the step between the ends is rounding, or below the tolerance.
        for end in [0.1 + 1e-16, 0.1001] {
            let mut pulse = vec![0.1; 61];
            pulse[30] = 5.0;
            pulse[60] = end;
            assert_eq!(rise_time(&x, &pulse, (0, 60), &DEFAULTS), Err(RiseError::NoStep));
        }
        assert_eq!(rise_time(&x, &x, (5, 5), &DEFAULTS), Err(RiseError::TooFewPoints));
        assert_eq!(rise_time(&x, &x, (70, 90), &DEFAULTS), Err(RiseError::TooFewPoints));
        assert_eq!(rise_time(&[], &[], (0, 0), &DEFAULTS), Err(RiseError::TooFewPoints));
        // A straight line has no corner: Largest Triangle takes its ends.
        let line = RiseOptions { method: LevelMethod::LargestTriangle, ..DEFAULTS };
        let r = rise_time(&x, &x, (0, 60), &line).unwrap();
        assert!(close(r.low, 0.0) && close(r.high, 6.0) && close(r.time, 4.8), "{r:?}");
    }

    #[test]
    fn shifted_scaled_reversed_and_vertical_steps() {
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&t| ((t - 2.0) * 5.0).clamp(0.0, 10.0)).collect();
        let methods = [LevelMethod::LinearSearch, LevelMethod::Histogram, LevelMethod::LargestTriangle];
        for method in methods {
            let o = RiseOptions { method, ..DEFAULTS };
            for (scale, shift) in [(1e-9, 0.0), (1e12, 0.0), (1.0, 1e6), (1e-3, -40.0)] {
                let v: Vec<f64> = y.iter().map(|v| v * scale + shift).collect();
                let r = rise_time(&x, &v, (0, 60), &o).unwrap();
                assert!((r.time - 1.6).abs() < 1e-6, "{method:?} {scale} {shift}: {r:?}");
            }
            // X running downwards: the same step, read from the small end.
            let (rx, ry): (Vec<f64>, Vec<f64>) = x.iter().rev().zip(y.iter().rev()).map(|(a, b)| (*a, *b)).unzip();
            let r = rise_time(&rx, &ry, (0, 60), &o).unwrap();
            assert!(r.rising && close(r.time, 1.6) && close(r.x_low, 2.2), "{method:?} {r:?}");
        }
        // Two points at one X: no width, so no velocity.
        let v = rise_time(&[0.0, 1.0, 1.0, 2.0], &[0.0, 0.0, 5.0, 5.0], (0, 3), &DEFAULTS).unwrap();
        assert!(v.time == 0.0 && v.velocity.is_nan() && v.max_velocity.is_nan(), "{v:?}");
        assert_eq!((v.noise_low, v.noise_high), (0.0, 0.0));
    }

    #[test]
    fn a_flat_stretch_on_a_reference_level_gives_the_same_times_at_every_scale() {
        // 0, 3, 6 ... 30: the reference levels 3 and 27 are values of the data themselves.
        let mut steps = vec![0.0; 4];
        steps.extend((1..=9).flat_map(|k| [f64::from(k) * 3.0; 5]));
        steps.extend([30.0; 4]);
        let x: Vec<f64> = (0..steps.len()).map(|i| i as f64).collect();
        let last = x.len() - 1;
        for method in [LevelMethod::LinearSearch, LevelMethod::Histogram] {
            let o = RiseOptions { method, bins: 10, ..DEFAULTS };
            for smooth_area in [1, 3] {
                let o = RiseOptions { smooth_area, ..o };
                let want = rise_time(&x, &steps, (0, last), &o).unwrap();
                if smooth_area == 1 && method == LevelMethod::LinearSearch {
                    assert_eq!((want.x_low, want.x_high, want.time), (4.0, 44.0, 40.0), "the start of each stretch");
                }
                for scale in [0.1, 0.3, 0.7, 1.1, 1e-9, 1e9 / 3.0] {
                    for (sign, shift) in [(1.0, 0.0), (1.0, 0.1), (-1.0, 0.0), (-1.0, 7.3)] {
                        if sign < 0.0 && method == LevelMethod::Histogram {
                            continue; // A value on an edge belongs to the upper bin, so the mirror image has other bins.
                        }
                        // Divided too: other last bits.
                        for v in [
                            steps.iter().map(|v| sign * v * scale + shift * scale).collect::<Vec<f64>>(),
                            steps.iter().map(|v| sign * v / (1.0 / scale) + shift * scale).collect(),
                        ] {
                            let r = rise_time(&x, &v, (0, last), &o).unwrap();
                            let (a, b) = if r.rising { (r.x_low, r.x_high) } else { (r.x_high, r.x_low) };
                            assert!(
                                close(a, want.x_low) && close(b, want.x_high),
                                "{o:?} {scale} {sign} {shift}: {r:?}"
                            );
                            assert!(close(r.max_velocity / scale, want.max_velocity), "{r:?}");
                        }
                    }
                }
            }
        }
    }
}
