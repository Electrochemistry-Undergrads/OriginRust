//! Starting values of the square waves. The fit has no gradient in the phase, the period and the duty (the sum of squares
//! changes only when an edge passes a point), so these must be right from the start, on all the rows: with 5000 rows an
//! edge that is five points off already doubles the noise.

use super::{min_max, sorted};

/// Phase, duty and period; the high level is from `x0 + k T` for `duty T`.
#[derive(Clone, Copy, Debug)]
struct Wave {
    x0: f64,
    duty: f64,
    period: f64,
}

/// `[a, b, x0, duty, T]` of a square wave with `a` the higher level; the same curve may also be written with the levels the
/// other way round. The duty is 1/2 when `half`.
///
/// The rows are split into the two levels, which gives the edges, each between two rows. An edge is a straight line in
/// its number, so the waves that pass every edge between its two rows are a linear problem in the phase and the period:
/// its middle is taken. With much noise, or with pulses that no row shows, no wave passes all of them; then the best of
/// several numberings is moved in small steps, with the sum of squares over all rows.
pub(super) fn guess(x: &[f64], y: &[f64], half: bool) -> [f64; 5] {
    let (x, y) = sorted(x, y);
    let (from, to) = min_max(&x);
    let span = to - from;
    let rows = Rows::new(x.iter().map(|v| v - from).collect(), &y);
    // Without two levels, or a wave with them: a level.
    let level = [rows.mean, rows.mean, from, 0.5, if span > 0.0 { span } else { 1.0 }];
    if !(span > 0.0 && span.is_finite()) {
        return level;
    }
    // First the data as they are: every row can be a pulse. Then for single bad rows: Y ends at its lowest and highest
    // 1 %, and one row at the other level is no pulse.
    let mut ordered = y.clone();
    ordered.sort_by(f64::total_cmp);
    let few = (y.len() / 100).max(1).min((y.len() - 1) / 2);
    let mut best: Option<(f64, Wave)> = None;
    for (cut, part) in [(0, 0.25), (few, 0.8)] {
        let (low, high) = (ordered[cut], ordered[y.len() - 1 - cut]);
        let held: Vec<f64> = y.iter().map(|v| v.clamp(low, high)).collect();
        let edges = edges(&rows.x, &held, part);
        for step in steps(&edges, half) {
            let (mut wave, room) = through(&edges, step, half, span);
            let exact = room > 0.0 && step.is_infinite();
            if !exact || cut > 0 {
                wave = rows.improved(wave, half);
            }
            let gain = rows.gain(wave);
            // More than rounding: the small steps can move an edge exactly onto a row, with the same gain.
            if best.is_none_or(|b| gain > b.0 * (1.0 + 1e-9)) {
                best = Some((gain, wave));
            }
            if exact {
                // The wave passes all edges: no other numbering is better for this split into two levels.
                break;
            }
        }
    }
    match best.and_then(|(_, w)| rows.levels(w).map(|l| (w, l))) {
        Some((w, (a, b))) => [a, b, (from + w.x0).rem_euclid(w.period), w.duty, w.period],
        None => level,
    }
}

/// The place of an edge is after row `lo` and not after row `hi`.
struct Edge {
    lo: f64,
    hi: f64,
    rising: bool,
}

/// Where the data change between their two levels. Each row belongs to one level so that the sum of squares plus a price
/// for each change is smallest. The price is a `part` of the squared distance of the levels. With 0.25 a noisy row does not
/// make two edges, unless it is nearer to the other level by half of their distance; with more than 0.5 a row on the other
/// level does not either. With many noisy rows some are far off, so the price also grows with the noise.
fn edges(x: &[f64], y: &[f64], part: f64) -> Vec<Edge> {
    let (lo, hi) = min_max(y);
    let mid = lo + 0.5 * (hi - lo);
    let mut high: Vec<bool> = y.iter().map(|v| *v > mid).collect();
    for _ in 0..3 {
        let mean = |level: bool| {
            let of = y.iter().zip(&high).filter(|(_, h)| **h == level);
            let (s, n) = of.fold((0.0, 0.0), |(s, n), (v, _)| (s + (v - mid), n + 1.0));
            s / n
        };
        let (a, b) = (mean(true), mean(false));
        if !((a - b).is_finite() && a > b) {
            return Vec::new();
        }
        let n = y.len() as f64;
        let noise = y.iter().zip(&high).map(|(v, h)| (v - mid - if *h { a } else { b }).powi(2)).sum::<f64>() / n;
        let price = (part * (a - b).powi(2)).max(1.5 * noise * n.ln());
        let split = split(y.iter().map(|v| v - mid), [b, a], price);
        if split == high {
            break;
        }
        high = split;
    }
    (1..x.len()).filter(|&i| high[i] != high[i - 1]).map(|i| Edge { lo: x[i - 1], hi: x[i], rising: high[i] }).collect()
}

/// For each value whether it belongs to the second of the two levels, with a `price` for each change of the level.
fn split(y: impl Iterator<Item = f64>, levels: [f64; 2], price: f64) -> Vec<bool> {
    // The smallest sums that end on each level, and for each value whether the best way to it comes from the other one.
    let mut sum = [0.0f64; 2];
    let mut changed = Vec::new();
    for v in y {
        let change = [sum[1] + price < sum[0], sum[0] + price < sum[1]];
        let before = [sum[0].min(sum[1] + price), sum[1].min(sum[0] + price)];
        sum = [before[0] + (v - levels[0]).powi(2), before[1] + (v - levels[1]).powi(2)];
        changed.push(change);
    }
    let mut level = usize::from(sum[1] < sum[0]);
    let mut out = vec![false; changed.len()];
    for (o, change) in out.iter_mut().zip(&changed).rev() {
        *o = level == 1;
        if change[level] {
            level = 1 - level;
        }
    }
    out
}

fn places(edges: &[Edge], rising: bool) -> Vec<f64> {
    edges.iter().filter(|e| e.rising == rising).map(|e| 0.5 * (e.lo + e.hi)).collect()
}

/// Periods to number the edges with: infinite (each edge is one after the last), and the usual and a small distance
/// between edges of a kind, for data in which some pulses fell between two rows.
fn steps(edges: &[Edge], half: bool) -> Vec<f64> {
    let mut d: Vec<f64> = [true, false]
        .iter()
        .flat_map(|r| places(edges, *r).windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>())
        .collect();
    if half {
        // Twice from an edge to the next: with a gap in X there may be no two edges of a kind one period apart.
        d.extend(edges.windows(2).map(|w| w[1].lo + w[1].hi - w[0].lo - w[0].hi));
    }
    d.sort_by(f64::total_cmp);
    let mut out = vec![f64::INFINITY];
    if !d.is_empty() {
        out.extend([d[d.len() / 2], d[d.len() / 4], d[0]]);
    }
    out.retain(|v| *v > 0.0);
    out.dedup();
    out
}

/// Edges that `improved` may look for: at 100 000 rows this many searches take a few hundredths of a second.
const EDGES: f64 = 1.25e5;

/// Bounds of the places of the edges of one kind: edge `k` is at `phase + k T`, between `lo` and `hi`.
type Bounds = Vec<(f64, f64, f64)>;

/// The phase that leaves the most room to all bounds with this period, and the room (below 0: some are not met).
fn phase(bounds: &Bounds, period: f64) -> (f64, f64) {
    let (lo, hi) = bounds.iter().fold((f64::NEG_INFINITY, f64::INFINITY), |(lo, hi), (k, l, h)| {
        (lo.max(l - k * period), hi.min(h - k * period))
    });
    (0.5 * (lo + hi), hi - lo)
}

/// The mean number of the edges, and their mean phase with this period, from the middle between their bounds.
fn middle(bounds: &Bounds, period: f64) -> (f64, f64) {
    let two = bounds.iter().filter(|(_, l, h)| l.is_finite() && h.is_finite());
    let (n, k, x) = two.fold((0.0, 0.0, 0.0), |(n, k, x), (i, l, h)| (n + 1.0, k + i, x + 0.5 * (l + h)));
    (k / n, (x - k * period) / n)
}

/// The period by least squares, with a phase for each kind of edge.
fn slope(kinds: &[&Bounds]) -> Option<f64> {
    let (mut kk, mut kx) = (0.0, 0.0);
    for b in kinds {
        let (mean, at) = middle(b, 0.0);
        for (k, l, h) in b.iter().filter(|(_, l, h)| l.is_finite() && h.is_finite()) {
            kk += (k - mean).powi(2);
            kx += (k - mean) * (0.5 * (l + h) - at);
        }
    }
    (kk > 0.0).then_some(kx / kk)
}

/// The wave that passes the edges, numbered with `step`, with the most room, and that room.
fn through(edges: &[Edge], step: f64, half: bool, span: f64) -> (Wave, f64) {
    // The number of each edge of a kind, from 0. The step is known to about one row, too little for a gap in X with many
    // periods: the edges numbered so far give it better. An edge in such a gap has no place.
    let kind = |rising: bool| -> Bounds {
        let mut k = 0.0;
        let mut seen: Option<(f64, f64)> = None;
        let mut out = Vec::new();
        for e in edges.iter().filter(|e| e.rising == rising && e.hi - e.lo < step) {
            let at = 0.5 * (e.lo + e.hi);
            if let Some((first, last)) = seen {
                let step = if k > 0.0 && step.is_finite() { (last - first) / k } else { step };
                k += ((at - last) / step).round().max(1.0);
            }
            seen = Some((seen.map_or(at, |s| s.0), at));
            out.push((k, e.lo, e.hi));
        }
        out
    };
    let (mut rises, mut falls) = (kind(true), kind(false));
    // The next edges on both sides are outside the data.
    let close = |b: &mut Bounds, by: f64| {
        if let (Some(first), Some(last)) = (b.first().map(|v| v.0), b.last().map(|v| v.0)) {
            b.push((first - by, f64::NEG_INFINITY, 0.0));
            b.push((last + by, span, f64::INFINITY));
        }
    };
    if half {
        // One kind of edge, half a period apart.
        if let (Some(r), Some(f)) = (rises.first(), falls.first()) {
            let apart = 0.5 * (f.1 + f.2 - r.1 - r.2);
            let by =
                if step.is_finite() { (apart / step - 0.5).round() } else { f64::from(u8::from(apart > 0.0)) - 1.0 };
            falls.iter_mut().for_each(|v| v.0 += by);
        }
        falls.iter_mut().for_each(|v| v.0 += 0.5);
        rises.append(&mut falls);
        rises.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    if step.is_finite() {
        // A pulse may be lost beside the first and the last one too.
    } else if half {
        close(&mut rises, 0.5);
    } else {
        close(&mut rises, 1.0);
        close(&mut falls, 1.0);
    }
    let room = |t: f64| {
        let of = |b: &Bounds| if b.is_empty() { f64::INFINITY } else { phase(b, t).1 };
        of(&rises).min(of(&falls))
    };
    // The room is a concave function of the period: a search that leaves out a third each time.
    let (mut lo, mut hi) = (0.0, 2.2 * span);
    for _ in 0..90 {
        let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if room(a) <= room(b) { lo = a } else { hi = b }
    }
    let mut period = 0.5 * (lo + hi);
    if room(period) <= 0.0 {
        // No wave passes all: least squares, in which one bad edge counts for less.
        period = slope(&[&rises, &falls]).filter(|t| *t > 0.0).unwrap_or(period);
    }
    let place = |b: &Bounds| if room(period) > 0.0 { phase(b, period).0 } else { middle(b, period).1 };
    let (r, f) = (place(&rises), place(&falls));
    let wave = match (half, rises.is_empty(), falls.is_empty()) {
        (true, ..) => Wave { x0: r, duty: 0.5, period },
        (_, true, _) => Wave { x0: f - 0.5 * period, duty: 0.5, period },
        (_, _, true) => Wave { x0: r, duty: 0.5, period },
        _ => Wave { x0: r, duty: ((f - r) / period).rem_euclid(1.0), period },
    };
    (wave, room(period))
}

/// The data in the order of X, with the sums of Y up to each row, so that the sum of squares of a wave over all rows needs
/// only a search for its edges.
struct Rows {
    x: Vec<f64>,
    sums: Vec<f64>,
    mean: f64,
}

impl Rows {
    fn new(x: Vec<f64>, y: &[f64]) -> Rows {
        let mean = y.iter().sum::<f64>() / y.len().max(1) as f64;
        let mut sums = vec![0.0; y.len() + 1];
        for (i, v) in y.iter().enumerate() {
            sums[i + 1] = sums[i] + (v - mean);
        }
        Rows { x, sums, mean }
    }

    /// Rows on the high level, and the sum of their Y over the mean; `None` when all rows are on one level, and for a wave
    /// with more periods than rows, which the data do not show and which would take long.
    fn high(&self, w: Wave) -> Option<(f64, f64)> {
        let all = self.x.len() as f64;
        let last = *self.x.last()?;
        if !(w.period * all > last && w.period.is_finite() && w.x0.is_finite()) {
            return None;
        }
        let first = w.x0.rem_euclid(w.period);
        let (mut n, mut sum) = (0.0, 0.0);
        let mut k = -1.0;
        loop {
            let start = first + k * w.period;
            if start > last {
                return (n > 0.0 && n < all).then_some((n, sum));
            }
            let i = self.x.partition_point(|v| *v < start);
            let j = i + self.x[i..].partition_point(|v| *v <= start + w.duty * w.period);
            n += (j - i) as f64;
            sum += self.sums[j] - self.sums[i];
            k += 1.0;
        }
    }

    /// What the wave takes off the sum of squares about the mean, with its levels by least squares.
    fn gain(&self, w: Wave) -> f64 {
        let all = self.x.len() as f64;
        self.high(w).map_or(0.0, |(n, sum)| sum * sum / n + sum * sum / (all - n))
    }

    fn levels(&self, w: Wave) -> Option<(f64, f64)> {
        let all = self.x.len() as f64;
        self.high(w).map(|(n, sum)| (self.mean + sum / n, self.mean - sum / (all - n)))
    }

    /// Moves the edges by small steps as long as the sum of squares falls: the first and the last edge of the data, which
    /// give the phase and the period, and the width of the pulse.
    fn improved(&self, start: Wave, half: bool) -> Wave {
        let span = self.x[self.x.len() - 1];
        let row = span / self.x.len() as f64;
        let periods = (span / start.period).round().max(1.0);
        let wave = |p: [f64; 3]| {
            let period = (p[1] - p[0]) / periods;
            Wave { x0: p[0], duty: if half { 0.5 } else { p[2] / period }, period }
        };
        let first = start.x0.rem_euclid(start.period);
        let mut at = [first, first + periods * start.period, start.duty * start.period];
        let mut best = self.gain(start);
        // One round looks at each edge for every direction.
        let mut rounds = (EDGES / 27.0 / periods) as usize;
        let mut step = 8.0 * row;
        while step > 0.2 * row && rounds > 0 {
            rounds -= 1;
            let mut next = None;
            for k in 0..if half { 9 } else { 27 } {
                let by = [k % 3, k / 3 % 3, k / 9].map(|d| [0.0, step, -step][d as usize]);
                let p = [at[0] + by[0], at[1] + by[1], at[2] + by[2]];
                let w = wave(p);
                if !(w.period > 0.0 && w.duty > 0.0 && w.duty < 1.0) {
                    continue;
                }
                let gain = self.gain(w);
                if gain > best {
                    best = gain;
                    next = Some(p);
                }
            }
            match next {
                Some(p) => at = p,
                None => step *= 0.5,
            }
        }
        wave(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Data that are no square wave give finite starting values that are no worse than a level, and at once: the window
    /// computes them after every change.
    #[test]
    fn other_data_give_a_finite_start_that_is_no_worse_than_a_level() {
        let noise = |i: usize| (37.0 * (i + 1) as f64).sin() + (59.0 * (i * i + 1) as f64).cos();
        for n in [1, 2, 3, 7, 60, 400] {
            for by in 0..5 {
                // Even, tightening, very uneven and repeated X, and one place for all.
                let place = |i: usize| match by {
                    0 => i as f64,
                    1 => (i as f64).sqrt(),
                    2 => 1.2f64.powi(i as i32),
                    3 => (i / 3) as f64,
                    _ => 4.0,
                };
                let x: Vec<f64> = (0..n).map(place).collect();
                let curves: [&dyn Fn(usize) -> f64; 5] = [
                    &noise,
                    &|i| f64::from(u8::from(i % 2 == 0)),
                    &|i| i as f64,
                    &|i| if i == n / 2 { 1e6 } else { noise(i) },
                    &|_| 2.0,
                ];
                for (which, curve) in curves.iter().enumerate() {
                    let y: Vec<f64> = (0..n).map(curve).collect();
                    let mean = y.iter().sum::<f64>() / n as f64;
                    let level: f64 = y.iter().map(|v| (v - mean).powi(2)).sum();
                    for half in [true, false] {
                        let [a, b, x0, duty, period] = guess(&x, &y, half);
                        let wave = |x: f64| if ((x - x0) / period).rem_euclid(1.0) <= duty { a } else { b };
                        let sum: f64 = x.iter().zip(&y).map(|(x, y)| (wave(*x) - y).powi(2)).sum();
                        assert!(period > 0.0 && period.is_finite(), "{n} {by} {which} {half}: period {period}");
                        assert!(sum <= level * (1.0 + 1e-9) + 1e-9, "{n} {by} {which} {half}: {sum}, level {level}");
                    }
                }
            }
        }
    }

    /// A period far below the distance of the rows once was counted through the whole range of X.
    #[test]
    fn a_wave_with_more_periods_than_rows_is_not_counted() {
        let rows = Rows::new(vec![0.0, 1.0, 2.0], &[1.0, 2.0, 1.0]);
        for (x0, period) in [(0.0, 1e-300), (0.0, 0.0), (f64::NAN, 1.0), (0.0, f64::INFINITY)] {
            assert!(rows.high(Wave { x0, duty: 0.5, period }).is_none(), "x0 {x0}, period {period}");
        }
    }
}
