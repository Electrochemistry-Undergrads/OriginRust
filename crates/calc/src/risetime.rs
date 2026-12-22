//! Rise time and fall time of a step in a range of rows (Gadgets > Rise Time, T138), measured against Origin on
//! 2026-12-07: the state levels are the plateaus of the range (see `state_levels`), not its extremes,
//! the low and high levels are 10 % and 90 % of it (by default), and the time is the X distance between the
//! first crossing of the first level and the next crossing of the other one, crossings found by straight
//! interpolation between neighbouring points. A range whose last value is below its first is a fall.

/// The result over a range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiseTime {
    /// True for a rise (the range ends higher than it starts), false for a fall.
    pub rising: bool,
    /// The smallest and largest Y of the range.
    pub low: f64,
    pub high: f64,
    /// The two levels (low + 10 % and low + 90 % of the amplitude by default).
    pub level_lo: f64,
    pub level_hi: f64,
    /// Where the curve crosses the first level and then the other one.
    pub x_start: f64,
    pub x_end: f64,
    /// `x_end - x_start`.
    pub time: f64,
}

/// The X where the curve, from row `from` on, first crosses `level` in the direction `up`. Missing points are
/// skipped: the line joins their neighbours, as in the level crossings and the integral.
fn crossing(x: &[f64], y: &[f64], from: usize, to: usize, level: f64, up: bool) -> Option<(usize, f64)> {
    let points: Vec<usize> = (from..=to).filter(|&i| x[i].is_finite() && y[i].is_finite()).collect();
    for pair in points.windows(2) {
        let (i, j) = (pair[0], pair[1]);
        let (y0, y1) = (y[i], y[j]);
        let hit = if up { y0 < level && y1 >= level } else { y0 > level && y1 <= level };
        if hit {
            let t = (level - y0) / (y1 - y0);
            return Some((i, x[i] + t * (x[j] - x[i])));
        }
    }
    None
}

/// The low and high state levels: the mean of the values in the fullest of 100 equal Y bins of the lower half
/// of the range, and of the upper half. An overshoot or a spike therefore does not move a state level, which
/// Origin's gadget showed (a plateau of 12 after a peak of 14 gave a high state of 12).
fn state_levels(v: &[f64], min: f64, max: f64) -> (f64, f64) {
    const BINS: usize = 100;
    let width = (max - min) / BINS as f64;
    let bin = |y: f64| (((y - min) / width) as usize).min(BINS - 1);
    let mut count = [0usize; BINS];
    let mut sum = [0.0f64; BINS];
    for &y in v {
        let b = bin(y);
        count[b] += 1;
        sum[b] += y;
    }
    let pick = |range: std::ops::Range<usize>| {
        let b = range.max_by_key(|&b| (count[b], std::cmp::Reverse(b))).unwrap_or(0);
        sum[b] / count[b].max(1) as f64
    };
    let low = pick(0..BINS / 2);
    // Prefer the fullest upper bin; ties go to the higher one.
    let high_bin = (BINS / 2..BINS).max_by_key(|&b| (count[b], b)).unwrap_or(BINS - 1);
    (low, sum[high_bin] / count[high_bin].max(1) as f64)
}

/// The rise (or fall) time over rows `first..=last` (0-based) with the levels at `lo_pct` and `hi_pct`
/// percent of the amplitude; `None` with fewer than two points, no amplitude or no crossing.
pub fn rise_time(x: &[f64], y: &[f64], (first, last): (usize, usize), lo_pct: f64, hi_pct: f64) -> Option<RiseTime> {
    let last = last.min(x.len().min(y.len()).checked_sub(1)?);
    if first >= last {
        return None;
    }
    let finite: Vec<f64> = y[first..=last].iter().copied().filter(|v| v.is_finite()).collect();
    let (min, max) = finite.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    if max <= min {
        return None;
    }
    let (low, high) = state_levels(&finite, min, max);
    if high <= low {
        return None;
    }
    let rising = finite.last()? >= finite.first()?;
    let level_lo = low + lo_pct / 100.0 * (high - low);
    let level_hi = low + hi_pct / 100.0 * (high - low);
    let (start_level, end_level) = if rising { (level_lo, level_hi) } else { (level_hi, level_lo) };
    let (i, x_start) = crossing(x, y, first, last, start_level, rising)?;
    let (_, x_end) = crossing(x, y, i, last, end_level, rising)?;
    Some(RiseTime { rising, low, high, level_lo, level_hi, x_start, x_end, time: x_end - x_start })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_point_in_the_step_joins_its_neighbours() {
        let x = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
        let r = rise_time(&x, &[0.0, 0.0, f64::NAN, 10.0, 10.0, 10.0], (0, 5), 10.0, 90.0).unwrap();
        assert!((r.x_start - 1.2).abs() < 1e-12 && (r.x_end - 2.8).abs() < 1e-12, "{r:?}");
    }

    #[test]
    fn a_ramp_rises_between_its_10_and_90_percent_points() {
        // 0 until x = 2, a ramp to 10 at x = 4, then flat.
        let x: Vec<f64> = (0..=60).map(|i| f64::from(i) * 0.1).collect();
        let y: Vec<f64> = x.iter().map(|&t| ((t - 2.0) * 5.0).clamp(0.0, 10.0)).collect();
        let r = rise_time(&x, &y, (0, 60), 10.0, 90.0).unwrap();
        assert!(r.rising);
        assert_eq!((r.low, r.high), (0.0, 10.0));
        assert!((r.x_start - 2.2).abs() < 1e-9 && (r.x_end - 3.8).abs() < 1e-9, "{r:?}");
        assert!((r.time - 1.6).abs() < 1e-9);
        // The mirror image falls in the same time.
        let down: Vec<f64> = y.iter().map(|v| 10.0 - v).collect();
        let f = rise_time(&x, &down, (0, 60), 10.0, 90.0).unwrap();
        assert!(!f.rising && (f.time - 1.6).abs() < 1e-9, "{f:?}");
        assert!(rise_time(&x, &vec![1.0; 61], (0, 60), 10.0, 90.0).is_none(), "no amplitude");
        assert!(rise_time(&x, &y, (5, 5), 10.0, 90.0).is_none());
    }

    #[test]
    fn an_overshoot_does_not_move_the_state_levels() {
        // Origin showed low 2, high 12, rise range 8, rise time 1.6 on this curve (2026-12-07).
        let x: Vec<f64> = (0..=60).map(|i| f64::from(i) * 0.1).collect();
        let y: Vec<f64> = x
            .iter()
            .map(|&t| {
                let over = if (4.0..=4.5).contains(&t) { 2.0 * (1.0 - (t - 4.0) / 0.5) } else { 0.0 };
                2.0 + 10.0 * ((t - 2.0) / 2.0).clamp(0.0, 1.0) + over
            })
            .collect();
        let r = rise_time(&x, &y, (0, 60), 10.0, 90.0).unwrap();
        assert!((r.low - 2.0).abs() < 1e-9 && (r.high - 12.0).abs() < 1e-9, "{r:?}");
        assert!((r.level_hi - r.level_lo - 8.0).abs() < 1e-9);
        assert!((r.time - 1.6).abs() < 1e-9, "{r:?}");
    }
}
