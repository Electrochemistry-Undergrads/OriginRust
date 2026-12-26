//! Grouped and moving functions over columns (T808), following OriginLab's published pages: `ave`, `movavg`,
//! `movrms`, `movslope`, `movcoef`, `emovavg`, `mmovavg`, `tmovavg` and `wmovavg`.
//!
//! `missing` of the moving functions: 0 leaves missing values out of a window (default), 1 makes a window with one
//! missing, 2 leaves them out but keeps a missing row missing.

use crate::funcs::{Func, NA, finite};
use crate::stats_fn::{Check, ColumnFn, column_fn, line, mean_of, present, quantile, sorted, whole_in};

/// The rows `i - back ..= i + forward` that exist.
fn window(n: usize, i: usize, back: usize, forward: usize) -> std::ops::Range<usize> {
    i.saturating_sub(back)..n.min(i.saturating_add(forward).saturating_add(1))
}

/// A window size or offset: a whole number from 0, the fraction cut off.
fn offset(x: f64) -> Option<usize> {
    (x >= 0.0).then(|| x.min(1e9) as usize)
}

/// The statistic of each row's window, with the `missing` rule. `rows` are the columns' row values; a window drops
/// the rows where any column is missing.
fn moving(
    columns: &[&[f64]],
    back: usize,
    forward: usize,
    missing: f64,
    stat: impl Fn(&[Vec<f64>]) -> f64,
) -> Vec<f64> {
    let n = columns.iter().map(|c| c.len()).min().unwrap_or(0);
    let gap = |k: usize| columns.iter().any(|c| c[k].is_nan());
    (0..n)
        .map(|i| {
            if missing == 2.0 && gap(i) {
                return NA;
            }
            let w = window(n, i, back, forward);
            if missing == 1.0 && w.clone().any(&gap) {
                return NA;
            }
            let kept: Vec<Vec<f64>> =
                columns.iter().map(|c| w.clone().filter(|&k| !gap(k)).map(|k| c[k]).collect()).collect();
            if kept[0].is_empty() { NA } else { finite(stat(&kept)) }
        })
        .collect()
}

fn valid_missing(m: f64) -> bool {
    matches!(m, 0.0..=2.0) && m.fract() == 0.0
}

fn refused(n: usize) -> Vec<f64> {
    vec![NA; n]
}

fn movavg(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let missing = s.get(2).copied().unwrap_or(0.0);
    match (offset(s[0]), offset(s[1])) {
        (Some(b), Some(f)) if valid_missing(missing) => moving(&[&c[0]], b, f, missing, |w| mean_of(&w[0])),
        _ => refused(c[0].len()),
    }
}

fn movrms(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let missing = s.get(2).copied().unwrap_or(0.0);
    let forward = s.get(1).copied().unwrap_or(s[0]);
    match (offset(s[0]), offset(forward)) {
        (Some(b), Some(f)) if valid_missing(missing) => {
            moving(&[&c[0]], b, f, missing, |w| mean_of(&w[0].iter().map(|x| x * x).collect::<Vec<_>>()).sqrt())
        }
        _ => refused(c[0].len()),
    }
}

/// The correlation in each window as the page's example prints it: each column's mean and variance are those of its
/// own values, the mean of the products that of the rows where both have one. With a missing value in a window the
/// result can be past -1 or 1, as the example's -1.19763.
fn movcoef(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let missing = s.get(2).copied().unwrap_or(0.0);
    let n = c[0].len().min(c[1].len());
    let (Some(back), Some(forward), true) = (offset(s[0]), offset(s[1]), valid_missing(missing)) else {
        return refused(n);
    };
    let gap = |k: usize| c[0][k].is_nan() || c[1][k].is_nan();
    (0..n)
        .map(|i| {
            let w = window(n, i, back, forward);
            if (missing == 2.0 && gap(i)) || (missing == 1.0 && w.clone().any(gap)) {
                return NA;
            }
            let (a, b) = (present(&c[0][w.clone()]), present(&c[1][w.clone()]));
            let p = crate::stats_fn::pairs(&c[0][w.clone()], &c[1][w]);
            let (ma, mb) = (mean_of(&a), mean_of(&b));
            let spread = |v: &[f64], m: f64| {
                if v.windows(2).all(|x| x[0] == x[1]) { 0.0 } else { v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() }
            };
            let (va, vb) = (spread(&a, ma) / a.len() as f64, spread(&b, mb) / b.len() as f64);
            if p.len() < 2 || va <= 0.0 || vb <= 0.0 {
                return NA;
            }
            let count = p.len() as f64;
            let (x, y): (Vec<f64>, Vec<f64>) = p.iter().copied().unzip();
            // mean(xy) - ma mb, written about the means so that shifted data keep their digits.
            let cross = p.iter().map(|&(x, y)| (x - ma) * (y - mb)).sum::<f64>() / count
                + ma * (mean_of(&y) - mb)
                + mb * (mean_of(&x) - ma);
            finite(cross / (va.sqrt() * vb.sqrt()))
        })
        .collect()
}

/// `movslope(vx, vy[, n])`: the slope in a centred window of `n` rows (an even `n` is one more); the ends and a
/// window with a missing value are missing. Without `n`, the slope of all the data as one value.
fn movslope(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let n = c[0].len().min(c[1].len());
    let slope = |a: &[f64], b: &[f64]| {
        let p: Vec<(f64, f64)> = crate::stats_fn::pairs(a, b);
        line(&p).0
    };
    let Some(&width) = s.first() else {
        return vec![finite(slope(&c[0][..n], &c[1][..n]))];
    };
    let Some(width) = offset(width).filter(|w| *w >= 2) else {
        return refused(n);
    };
    let half = width / 2;
    (0..n)
        .map(|i| {
            if i < half || i + half >= n {
                return NA;
            }
            let (a, b) = (&c[0][i - half..=i + half], &c[1][i - half..=i + half]);
            if a.iter().chain(b).any(|v| v.is_nan()) { NA } else { finite(slope(a, b)) }
        })
        .collect()
}

/// `emovavg(vd, n[, method])` with `alpha = 2 / (n + 1)`: method 0 starts at row `n` from the mean of the first `n`
/// rows blended with row `n`, method 1 starts at row 1 with its value. A missing row is missing and leaves the
/// average as it was.
fn emovavg(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let v = &c[0];
    let method = s.get(1).copied().unwrap_or(0.0);
    let Some(n) = offset(s[0]).filter(|n| *n >= 1) else {
        return refused(v.len());
    };
    let alpha = 2.0 / (n as f64 + 1.0);
    let mut average: Option<f64> = None;
    let mut out = refused(v.len());
    for (i, &x) in v.iter().enumerate() {
        if method == 0.0 && i + 1 < n {
            continue;
        }
        if method == 0.0 && i + 1 == n {
            let first = mean_of(&present(&v[..n]));
            average = (!first.is_nan() && !x.is_nan()).then_some((1.0 - alpha) * first + alpha * x);
        } else if !x.is_nan() {
            average = Some(average.map_or(x, |e| (1.0 - alpha) * e + alpha * x));
        }
        if let (false, Some(e)) = (x.is_nan(), average) {
            out[i] = finite(e);
        }
    }
    if method != 0.0 && method != 1.0 { refused(v.len()) } else { out }
}

/// `mmovavg(vd, n)`: from the mean of the first `n` rows at row `n`, each later row `(1 - 1/n) M + x / n`.
fn mmovavg(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let v = &c[0];
    let Some(n) = offset(s[0]).filter(|n| *n >= 1) else {
        return refused(v.len());
    };
    let mut out = refused(v.len());
    if n > v.len() {
        return out;
    }
    let mut average = mean_of(&present(&v[..n]));
    out[n - 1] = finite(average);
    for (i, &x) in v.iter().enumerate().skip(n) {
        if !x.is_nan() {
            average = if average.is_nan() { x } else { average + (x - average) / n as f64 };
            out[i] = finite(average);
        }
    }
    out
}

/// `tmovavg(vd, n[, missing])`: two backward moving averages of `floor(n/2) + 1` rows one after the other; the
/// first `2 floor(n/2)` rows are missing (as in the page's example).
fn tmovavg(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let v = &c[0];
    let missing = s.get(1).copied().unwrap_or(0.0);
    let Some(n) = offset(s[0]).filter(|n| *n >= 1 && valid_missing(missing)) else {
        return refused(v.len());
    };
    let half = n / 2;
    // The first pass, without its partial windows.
    let mut first = moving(&[v], half, 0, missing, |w| mean_of(&w[0]));
    first.iter_mut().take(half).for_each(|x| *x = NA);
    let mut out = moving(&[&first], half, 0, missing, |w| mean_of(&w[0]));
    out.iter_mut().take(2 * half).for_each(|x| *x = NA);
    out
}

/// `wmovavg(vd, vw)`: from row `len(vw)` on, the weighted mean of the rows ending there, `vw` in order. A missing
/// value or weight is left out with its weight.
fn wmovavg(c: &[Vec<f64>], _: &[f64]) -> Vec<f64> {
    let (v, w) = (&c[0], &c[1]);
    let n = w.len();
    (0..v.len())
        .map(|i| {
            if n == 0 || i + 1 < n {
                return NA;
            }
            let (mut sum, mut weight) = (0.0, 0.0);
            for (&x, &w) in v[i + 1 - n..=i].iter().zip(w) {
                if !x.is_nan() && !w.is_nan() {
                    sum += w * x;
                    weight += w;
                }
            }
            if weight == 0.0 { NA } else { finite(sum / weight) }
        })
        .collect()
}

/// `ave(vd, size[, stats])`: one value per group of `size` rows (the last may be shorter): 1 mean (default), 2 sd,
/// 3 standard error, 4 min, 5 max, 6 median, 7 sum, 8 root mean square.
fn ave(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let stats = s.get(1).copied().unwrap_or(1.0);
    let Some(size) = offset(s[0]).filter(|n| *n >= 1) else {
        return Vec::new();
    };
    c[0].chunks(size)
        .map(|group| {
            let v = present(group);
            if v.is_empty() {
                return NA;
            }
            let count = v.len() as f64;
            let sd = || crate::funcs::aggregate(crate::funcs::Agg::Sd, &v);
            finite(match stats {
                1.0 => mean_of(&v),
                2.0 => sd(),
                3.0 => sd() / count.sqrt(),
                4.0 => v.iter().copied().fold(f64::INFINITY, f64::min),
                5.0 => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                6.0 => quantile(&sorted(&v), 0.5, 0),
                7.0 => v.iter().sum(),
                8.0 => (v.iter().map(|x| x * x).sum::<f64>() / count).sqrt(),
                _ => NA,
            })
        })
        .collect()
}

const AVE: &[Check] = &[
    (1, |v| v >= 1.0, "the group size of ave is at least 1"),
    (2, |v| whole_in(v, 1.0, 8.0), "the statistic of ave is a whole number from 1 to 8"),
];
const MOVAVG: &[Check] = &[
    (1, |v| v >= 0.0, "the rows before of movavg is at least 0"),
    (2, |v| v >= 0.0, "the rows after of movavg is at least 0"),
    (3, |v| whole_in(v, 0.0, 2.0), "the missing option is 0, 1 or 2"),
];
const MOVRMS: &[Check] = &[
    (1, |v| v >= 0.0, "the rows before of movrms is at least 0"),
    (2, |v| v >= 0.0, "the rows after of movrms is at least 0"),
    (3, |v| whole_in(v, 0.0, 2.0), "the missing option is 0, 1 or 2"),
];
const MOVSLOPE: &[Check] = &[(2, |v| v >= 2.0, "the window of movslope is at least 2")];
const MOVCOEF: &[Check] = &[
    (2, |v| v >= 0.0, "the rows before of movcoef is at least 0"),
    (3, |v| v >= 0.0, "the rows after of movcoef is at least 0"),
    (4, |v| whole_in(v, 0.0, 2.0), "the missing option is 0, 1 or 2"),
];
const EMOVAVG: &[Check] = &[
    (1, |v| v >= 1.0, "the period of emovavg is at least 1"),
    (2, |v| whole_in(v, 0.0, 1.0), "the method of emovavg is 0 or 1"),
];
const MMOVAVG: &[Check] = &[(1, |v| v >= 1.0, "the period of mmovavg is at least 1")];
const TMOVAVG: &[Check] = &[
    (1, |v| v >= 1.0, "the period of tmovavg is at least 1"),
    (2, |v| whole_in(v, 0.0, 2.0), "the missing option is 0, 1 or 2"),
];

pub(crate) static TABLE: &[(&str, Func)] = &[
    column_fn!("ave", ColumnFn::new(2, 3, &[0], ave).vector().checks(AVE)),
    column_fn!("movavg", ColumnFn::new(3, 5, &[0], movavg).vector().checks(MOVAVG)),
    column_fn!("movrms", ColumnFn::new(2, 5, &[0], movrms).vector().checks(MOVRMS)),
    column_fn!("movslope", ColumnFn::new(2, 3, &[0, 1], movslope).vector().checks(MOVSLOPE)),
    column_fn!("movcoef", ColumnFn::new(4, 5, &[0, 1], movcoef).vector().checks(MOVCOEF)),
    column_fn!("emovavg", ColumnFn::new(2, 3, &[0], emovavg).vector().checks(EMOVAVG)),
    column_fn!("mmovavg", ColumnFn::new(2, 2, &[0], mmovavg).vector().checks(MMOVAVG)),
    column_fn!("tmovavg", ColumnFn::new(2, 4, &[0], tmovavg).vector().checks(TMOVAVG)),
    column_fn!("wmovavg", ColumnFn::new(2, 3, &[0, 1], wmovavg).vector()),
];
