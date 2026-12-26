//! Functions over whole columns (T808): statistics, two-column statistics, lookup and order.
//!
//! They follow OriginLab's published function pages; the moving functions are in [`crate::moving`]. A [`ColumnFn`]
//! says which arguments are columns and which are numbers, and computes from the column values. Missing values are
//! `NaN` in and out.

use crate::dist;
use crate::funcs::{Func, NA};

/// The position of an option, the test of its value and the reason it is refused.
pub(crate) type Check = (usize, fn(f64) -> bool, &'static str);

/// Whether `v` is a whole number from `lo` to `hi`.
pub(crate) fn whole_in(v: f64, lo: f64, hi: f64) -> bool {
    v.fract() == 0.0 && (lo..=hi).contains(&v)
}

/// A function of whole columns and numbers.
#[derive(Debug)]
pub(crate) struct ColumnFn {
    pub lo: usize,
    pub hi: usize,
    /// Positions of the arguments that are columns (all of them when `all` is true).
    pub cols: &'static [usize],
    /// Positions that are a column when they read one, a number otherwise.
    pub flex: &'static [usize],
    pub all: bool,
    /// The result has one value per row (column out), else one number.
    pub vector: bool,
    /// The columns are read as mask flags (1 masked, 0 not), not values.
    pub masks: bool,
    /// Position of a number that, when it depends on `i`, is taken for each element of the first column.
    pub per_element: Option<usize>,
    /// The columns keep their missing cells at the end (`sumproduct` compares their lengths itself).
    pub whole: bool,
    /// Number arguments that are refused when written as a number the function cannot do: position, test and reason.
    pub checks: &'static [Check],
    /// Position of the quoted condition of `countif` and the like.
    pub condition: Option<usize>,
    /// The rows of the result are not those of the columns (`sort`).
    pub reorders: bool,
    /// `cols` are the column arguments' values, `s` the number arguments, both in argument order.
    pub run: fn(cols: &[Vec<f64>], s: &[f64]) -> Vec<f64>,
}

impl ColumnFn {
    pub(crate) const fn new(
        lo: usize,
        hi: usize,
        cols: &'static [usize],
        run: fn(&[Vec<f64>], &[f64]) -> Vec<f64>,
    ) -> Self {
        Self {
            lo,
            hi,
            cols,
            flex: &[],
            all: false,
            vector: false,
            masks: false,
            per_element: None,
            whole: false,
            checks: &[],
            condition: None,
            reorders: false,
            run,
        }
    }

    pub(crate) const fn vector(mut self) -> Self {
        self.vector = true;
        self
    }

    const fn flex(mut self, flex: &'static [usize]) -> Self {
        self.flex = flex;
        self
    }

    const fn all(mut self) -> Self {
        self.all = true;
        self
    }

    const fn per_element(mut self, k: usize) -> Self {
        self.per_element = Some(k);
        self
    }

    pub(crate) const fn checks(mut self, checks: &'static [Check]) -> Self {
        self.checks = checks;
        self
    }

    const fn whole(mut self) -> Self {
        self.whole = true;
        self
    }

    const fn masks(mut self) -> Self {
        self.masks = true;
        self
    }

    const fn reorders(mut self) -> Self {
        self.reorders = true;
        self
    }

    const fn condition(mut self) -> Self {
        self.condition = Some(1);
        self
    }

    /// Whether argument `k` is read as a column; a flexible one is when it reads one.
    pub(crate) fn takes_column(&self, k: usize, node: &crate::ast::Node) -> bool {
        self.all || self.cols.contains(&k) || (self.flex.contains(&k) && crate::parser::reads_whole_column(node))
    }
}

macro_rules! column_fn {
    ($name:literal, $def:expr) => {
        ($name, Func::Column(&$def))
    };
}
pub(crate) use column_fn;

// ---------------------------------------------------------------------------------------------
// Building blocks
// ---------------------------------------------------------------------------------------------

/// The values that are not missing, in order.
pub(crate) fn present(x: &[f64]) -> Vec<f64> {
    x.iter().copied().filter(|v| !v.is_nan()).collect()
}

/// The pairs of rows where both columns have a value.
pub(crate) fn pairs(x: &[f64], y: &[f64]) -> Vec<(f64, f64)> {
    x.iter().zip(y).filter(|(a, b)| !a.is_nan() && !b.is_nan()).map(|(&a, &b)| (a, b)).collect()
}

fn one(v: f64) -> Vec<f64> {
    vec![crate::funcs::finite(v)]
}

/// Mean of values that are all present (a second pass takes off the rounding of the first).
pub(crate) fn mean_of(v: &[f64]) -> f64 {
    if v.is_empty() {
        return NA;
    }
    let n = v.len() as f64;
    let first = v.iter().sum::<f64>() / n;
    first + v.iter().map(|x| x - first).sum::<f64>() / n
}

/// Whether the values are all the same (moments are then 0, not rounding noise).
fn constant(v: &[f64]) -> bool {
    v.windows(2).all(|w| w[0] == w[1])
}

/// Sum of `(x - mean)^p`.
fn moment(v: &[f64], p: i32) -> f64 {
    if constant(v) {
        return 0.0;
    }
    let m = mean_of(v);
    v.iter().map(|x| (x - m).powi(p)).sum()
}

fn sample_sd(v: &[f64]) -> f64 {
    if v.len() < 2 { NA } else { (moment(v, 2) / (v.len() - 1) as f64).sqrt() }
}

/// Sample skewness with the usual correction, `n / ((n-1)(n-2)) * sum(z^3)`.
fn skew(v: &[f64]) -> f64 {
    let n = v.len() as f64;
    let s = sample_sd(v);
    if v.len() < 3 || s <= 0.0 || s.is_nan() {
        return NA;
    }
    n / ((n - 1.0) * (n - 2.0)) * (moment(v, 3) / (s * s * s))
}

/// Sample excess kurtosis with the usual correction.
fn kurt(v: &[f64]) -> f64 {
    let n = v.len() as f64;
    let s = sample_sd(v);
    if v.len() < 4 || s <= 0.0 || s.is_nan() {
        return NA;
    }
    let head = n * (n + 1.0) / ((n - 1.0) * (n - 2.0) * (n - 3.0));
    head * (moment(v, 4) / s.powi(4)) - 3.0 * (n - 1.0) * (n - 1.0) / ((n - 2.0) * (n - 3.0))
}

/// The logarithms of values that must all be above 0.
fn logs(v: &[f64]) -> Option<Vec<f64>> {
    v.iter().map(|&x| (x > 0.0).then(|| x.ln())).collect()
}

/// The geometric or harmonic mean of data that has no logarithms or reciprocals, as the column statistics give it:
/// missing with a negative value, else 0 with a value of 0.
fn of_means(v: &[f64]) -> Option<f64> {
    if v.iter().any(|&x| x < 0.0) { Some(NA) } else { v.contains(&0.0).then_some(0.0) }
}

/// The quantile `p` (0 to 1) of sorted values by Origin's methods 0 to 5 (see "Interpolation of quantiles" in the
/// descriptive statistics help): 0 empirical with averaging, 1 nearest neighbour, 2 empirical, 3 weighted average
/// right, 4 weighted average left, 5 Tukey hinges (only for the median and the quartiles; here the median).
pub(crate) fn quantile(sorted: &[f64], p: f64, method: u8) -> f64 {
    let n = sorted.len();
    if n == 0 || !(0.0..=1.0).contains(&p) {
        return NA;
    }
    let at = |k: usize| sorted[k.clamp(1, n) - 1];
    let np = if method == 3 { (n + 1) as f64 * p } else { n as f64 * p };
    // `n p` that is a whole number but for rounding (7 * 3/7) counts as one.
    let np = if (np - np.round()).abs() < 1e-9 * np.max(1.0) { np.round() } else { np };
    let (j, g) = (np.floor() as usize, np - np.floor());
    let mix = |a: f64, b: f64| (1.0 - g) * a + g * b;
    match method {
        0 | 5 => {
            if g == 0.0 && j >= 1 && j < n {
                0.5 * (at(j) + at(j + 1))
            } else {
                at(j + usize::from(g > 0.0))
            }
        }
        1 => {
            if g == 0.5 {
                if j % 2 == 0 { at(j) } else { at(j + 1) }
            } else {
                at((np + 0.5).floor() as usize)
            }
        }
        2 => at(j + usize::from(g > 0.0)),
        _ => mix(at(j), at(j + 1)),
    }
}

pub(crate) fn sorted(x: &[f64]) -> Vec<f64> {
    let mut v = present(x);
    v.sort_by(f64::total_cmp);
    v
}

/// The most frequent value; the smallest of several (Origin's descriptive statistics help).
fn mode(x: &[f64]) -> f64 {
    let v = sorted(x);
    let (mut best, mut count, mut at) = (NA, 0, 0);
    while at < v.len() {
        let end = at + v[at..].iter().take_while(|&&y| y == v[at]).count();
        if end - at > count {
            (best, count) = (v[at], end - at);
        }
        at = end;
    }
    best
}

/// `lcl` and `ucl`: `mean -/+ t * sd / sqrt(n)` with the two-sided t point of `n - 1` degrees of freedom.
fn limit(x: &[f64], s: &[f64], upper: bool) -> f64 {
    let v = present(x);
    let level = s.first().copied().unwrap_or(0.95);
    if v.len() < 2 || !(level > 0.0 && level < 1.0) {
        return NA;
    }
    let half = dist::t_point(0.5 + level / 2.0, (v.len() - 1) as f64) * sample_sd(&v) / (v.len() as f64).sqrt();
    mean_of(&v) + if upper { half } else { -half }
}

/// `confidence(alpha, std, size[, dist])`: the half width of a confidence interval of a mean.
fn confidence(a: &[f64]) -> f64 {
    let (alpha, std, size) = (a[0], a[1], a[2].floor());
    let kind = a.get(3).copied().unwrap_or(1.0);
    if !(alpha > 0.0 && alpha <= 1.0 && std > 0.0 && size >= 1.0) {
        return NA;
    }
    let point = if kind == 1.0 {
        crate::numeric::normal_point(1.0 - alpha / 2.0)
    } else if kind == 2.0 && size >= 2.0 {
        dist::t_point(1.0 - alpha / 2.0, size - 1.0)
    } else {
        return NA;
    };
    crate::funcs::finite(point * std / size.sqrt())
}

/// Sums of `(x - mx)(y - my)`, `(x - mx)^2` and `(y - my)^2` of pairs.
fn cross(p: &[(f64, f64)]) -> (f64, f64, f64, f64, f64) {
    let x: Vec<f64> = p.iter().map(|a| a.0).collect();
    let y: Vec<f64> = p.iter().map(|a| a.1).collect();
    let (mx, my) = (mean_of(&x), mean_of(&y));
    let sxy = if constant(&x) || constant(&y) { 0.0 } else { p.iter().map(|&(a, b)| (a - mx) * (b - my)).sum() };
    (sxy, moment(&x, 2), moment(&y, 2), mx, my)
}

pub(crate) fn correlation(p: &[(f64, f64)]) -> f64 {
    let (sxy, sxx, syy, ..) = cross(p);
    if p.len() < 2 || sxx <= 0.0 || syy <= 0.0 {
        return NA;
    }
    let r = (sxy / sxx.sqrt() / syy.sqrt()).clamp(-1.0, 1.0);
    // Points on a line give 1 but for the last digits of the square roots.
    if 1.0 - r.abs() <= 4.0 * f64::EPSILON { r.signum() } else { r }
}

/// Slope and intercept of the least-squares line of `y` on `x`.
pub(crate) fn line(p: &[(f64, f64)]) -> (f64, f64) {
    let (sxy, sxx, _, mx, my) = cross(p);
    if p.len() < 2 || sxx <= 0.0 {
        return (NA, NA);
    }
    let b = sxy / sxx;
    (b, my - b * mx)
}

fn covariance(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let p = pairs(&c[0], &c[1]);
    if p.len() < 2 {
        return one(NA);
    }
    match (s.first(), s.get(1)) {
        (Some(&mx), Some(&my)) => one(p.iter().map(|&(a, b)| (a - mx) * (b - my)).sum::<f64>() / (p.len() - 1) as f64),
        _ => one(cross(&p).0 / (p.len() - 1) as f64),
    }
}

/// The mean of `f(observed, predicted)` over the pairs.
fn pair_mean(c: &[Vec<f64>], f: fn(f64, f64) -> f64) -> f64 {
    let v: Vec<f64> = pairs(&c[0], &c[1]).into_iter().map(|(a, b)| f(a, b)).collect();
    mean_of(&v)
}

/// The sum of the products across the columns, a missing value counting as 0; missing when the columns differ in
/// length. A column is as long as its last value, but missing cells at its end make up the length of a longer one.
fn sumproduct(c: &[Vec<f64>], _: &[f64]) -> Vec<f64> {
    let n = c.iter().map(|v| v.iter().rposition(|x| !x.is_nan()).map_or(0, |k| k + 1)).max().unwrap_or(0);
    if c.iter().any(|v| v.len() < n) {
        return one(NA);
    }
    one((0..n).map(|i| c.iter().map(|v| if v[i].is_nan() { 0.0 } else { v[i] }).product::<f64>()).sum())
}

/// `ss(vd[, ref])`: the sum of squared differences from the mean, from a number or from another column.
fn ss(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    if let Some(reference) = c.get(1) {
        return one(pairs(&c[0], reference).iter().map(|&(a, b)| (a - b) * (a - b)).sum());
    }
    let v = present(&c[0]);
    if v.is_empty() {
        return one(NA);
    }
    match s.first() {
        Some(&r) => one(v.iter().map(|x| (x - r) * (x - r)).sum()),
        None => one(moment(&v, 2)),
    }
}

fn percentile(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let v = sorted(&c[0]);
    let at = |p: f64| if p.is_nan() { NA } else { quantile(&v, p / 100.0, 0) };
    match c.get(1) {
        Some(ps) => ps.iter().map(|&p| at(p)).collect(),
        None => one(s.first().map_or(NA, |&p| at(p))),
    }
}

// ---------------------------------------------------------------------------------------------
// Lookup and order
// ---------------------------------------------------------------------------------------------

/// The value looked up, one number or (flexible) a column of them, apart from the columns it is looked up in. `at` is
/// its position among the column arguments, `number` among the number ones, `usual` how many columns there are when
/// it is one number. The answers are worked out here in one pass, so a whole column of values is read only once.
fn looked_up<'a>(
    c: &'a [Vec<f64>],
    s: &[f64],
    at: usize,
    number: usize,
    usual: usize,
) -> (Vec<f64>, Vec<&'a Vec<f64>>, Vec<f64>) {
    let mut cols: Vec<&Vec<f64>> = c.iter().collect();
    let mut numbers = s.to_vec();
    let xs = if cols.len() > usual { cols.remove(at).clone() } else { vec![numbers.remove(number)] };
    (xs, cols, numbers)
}

/// `index(x, vd[, ctrl])`: the 1-based row of `x` in a strictly monotonic column: the closest (ctrl 0), the one
/// before it (1) or after it (2) in the order of the data. -2 when the column is not strictly monotonic or has
/// missing values.
fn index(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let (xs, cols, s) = looked_up(c, s, 0, 0, 1);
    let v = cols[0];
    let ctrl = s.first().copied().unwrap_or(0.0);
    let up = v.windows(2).all(|w| w[1] > w[0]);
    let down = v.windows(2).all(|w| w[1] < w[0]);
    if v.is_empty() || v.iter().any(|a| a.is_nan()) || !(up || down) {
        return vec![-2.0; xs.len()];
    }
    if !matches!(ctrl, 0.0..=2.0) || ctrl.fract() != 0.0 {
        return vec![NA; xs.len()];
    }
    xs.iter().map(|&x| row_of(v, x, down && !up, ctrl as u8)).collect()
}

/// The 1-based row of `x` in the strictly monotonic `v`.
fn row_of(v: &[f64], x: f64, down: bool, ctrl: u8) -> f64 {
    if x.is_nan() {
        return NA;
    }
    // The first row past `x`; rows before it are on the near side.
    let after = v.partition_point(|&a| if down { a >= x } else { a <= x });
    if after > 0 && v[after - 1] == x {
        return after as f64;
    }
    let k = match ctrl {
        1 => after.checked_sub(1),
        2 => (after < v.len()).then_some(after),
        _ => {
            if after == 0 {
                Some(0)
            } else if after == v.len() {
                Some(after - 1)
            } else if (v[after] - x).abs() < (x - v[after - 1]).abs() {
                Some(after)
            } else {
                Some(after - 1)
            }
        }
    };
    k.map_or(NA, |k| (k + 1) as f64)
}

/// `list(val, vd)`: the first row whose value is `val` (as `==` compares), 0 when there is none.
fn list(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let (xs, cols, _) = looked_up(c, s, 0, 0, 1);
    // The first row of each value; -0 and 0 are one, and so are the missing values.
    let key = |v: f64| if v.is_nan() { f64::NAN.to_bits() } else { (v + 0.0).to_bits() };
    let mut rows = std::collections::HashMap::new();
    for (k, &v) in cols[0].iter().enumerate() {
        rows.entry(key(v)).or_insert(k + 1);
    }
    let equal = |a: f64, b: f64| crate::funcs::apply_bin(crate::funcs::BinOp::Eq, a, b) != 0.0;
    let missing_is_equal = equal(NA, NA);
    xs.iter()
        .map(|&x| if x.is_nan() && !missing_is_equal { 0.0 } else { rows.get(&key(x)).map_or(0.0, |&k| k as f64) })
        .collect()
}

/// Linear interpolation of `vy` over ascending `vx` through the pairs at `k` and `k + 1`.
fn segment(p: &[(f64, f64)], k: usize, x: f64) -> f64 {
    let ((x0, y0), (x1, y1)) = (p[k], p[k + 1]);
    if x1 == x0 { y0 } else { y0 + (y1 - y0) * ((x - x0) / (x1 - x0)) }
}

/// `table(vd, vref, d[, option])`: `vref` at `d` of the ascending `vd`: -1 linear (default), 0 the value equal to or
/// left of `d`, 1 equal or right, 2 the closest.
fn table(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let (ds, cols, s) = looked_up(c, s, 2, 0, 2);
    let p: Vec<(f64, f64)> = cols[0].iter().zip(cols[1]).filter(|(a, _)| !a.is_nan()).map(|(&a, &b)| (a, b)).collect();
    let option = s.first().copied().unwrap_or(-1.0);
    ds.iter().map(|&d| crate::funcs::finite(table_at(&p, d, option))).collect()
}

fn table_at(p: &[(f64, f64)], d: f64, option: f64) -> f64 {
    if p.is_empty() || d.is_nan() {
        return NA;
    }
    let right = p.partition_point(|a| a.0 < d);
    let exact = p.get(right).filter(|a| a.0 == d).map(|a| a.1);
    let left = if exact.is_some() { Some(right) } else { right.checked_sub(1) };
    let at = |k: Option<usize>| k.and_then(|k| p.get(k)).map_or(NA, |a| a.1);
    match option {
        -1.0 => match exact {
            Some(y) => y,
            None if right == 0 || right == p.len() => NA,
            None => segment(p, right - 1, d),
        },
        0.0 => at(left),
        1.0 => at(Some(right)),
        2.0 => {
            let k = match (left, p.get(right)) {
                (Some(l), Some(r)) => Some(if r.0 - d < d - p[l].0 { right } else { l }),
                (Some(l), None) => Some(l),
                (None, _) => Some(right),
            };
            at(k)
        }
        _ => NA,
    }
}

/// `interp(x, vx, vy[, method, bound, smooth, extrap])`, linear only (method 0). `extrap`: 0 the line of the two
/// end points, 1 missing, 2 the end value.
fn interp(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let (xs, cols, s) = looked_up(c, s, 0, 0, 2);
    let method = s.first().copied().unwrap_or(0.0);
    let extrap = s.get(3).copied().unwrap_or(0.0);
    let mut p = pairs(cols[0], cols[1]);
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    if method != 0.0 || p.len() < 2 {
        return vec![NA; xs.len()];
    }
    let (first, last) = (p[0], p[p.len() - 1]);
    let value = |x: f64| {
        if x.is_nan() {
            NA
        } else if x < first.0 || x > last.0 {
            match extrap {
                0.0 => segment(&p, if x < first.0 { 0 } else { p.len() - 2 }, x),
                2.0 if x < first.0 => first.1,
                2.0 => last.1,
                _ => NA,
            }
        } else {
            let right = p.partition_point(|a| a.0 < x).max(1);
            segment(&p, right - 1, x)
        }
    };
    xs.iter().map(|&x| crate::funcs::finite(value(x))).collect()
}

/// `integrate(vd)`: the running area by the trapezoid rule with the row number as x; missing rows are left out and
/// stay missing.
fn integrate(c: &[Vec<f64>], _: &[f64]) -> Vec<f64> {
    let mut area = 0.0;
    let mut last: Option<(usize, f64)> = None;
    c[0].iter()
        .enumerate()
        .map(|(i, &y)| {
            if y.is_nan() {
                return NA;
            }
            if let Some((k, was)) = last {
                area += 0.5 * (y + was) * (i - k) as f64;
            }
            last = Some((i, y));
            crate::funcs::finite(area)
        })
        .collect()
}

/// `derivative(vx[, n])`: the average of the slopes to the previous and the next row (one slope at the ends), `n`
/// times over.
fn derivative(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let n = s.first().copied().unwrap_or(1.0);
    if !(0.0..=100.0).contains(&n) || n.fract() != 0.0 {
        return vec![NA; c[0].len()];
    }
    let mut v = c[0].clone();
    for _ in 0..n as usize {
        v = (0..v.len())
            .map(|i| {
                let back = i.checked_sub(1).map(|k| v[i] - v[k]);
                let ahead = v.get(i + 1).map(|next| next - v[i]);
                crate::funcs::finite(match (back, ahead) {
                    (Some(a), Some(b)) => 0.5 * (a + b),
                    (Some(a), None) => a,
                    (None, Some(b)) => b,
                    (None, None) => NA,
                })
            })
            .collect();
    }
    v
}

/// `unique(vs[, sort, occurrence, sort2])` of numbers: `sort` 1 ascending (default), 2 descending, 0 as they come;
/// `occurrence` 0 keeps the first of equal values, 1 the last; `sort2` 1 and 2 order by how often a value occurs.
fn unique(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let order = s.first().copied().unwrap_or(1.0);
    let keep_last = s.get(1).copied().unwrap_or(0.0) == 1.0;
    let by_count = s.get(2).copied().unwrap_or(0.0);
    let mut seen: Vec<(f64, usize, usize)> = Vec::new(); // value, row kept, how often
    let mut at = std::collections::HashMap::new();
    for (row, &x) in c[0].iter().enumerate().filter(|(_, x)| !x.is_nan()) {
        // -0 and 0 are one value.
        let k = *at.entry((x + 0.0).to_bits()).or_insert_with(|| {
            seen.push((x, row, 0));
            seen.len() - 1
        });
        seen[k].2 += 1;
        if keep_last {
            seen[k].1 = row;
        }
    }
    seen.sort_by_key(|v| v.1);
    if order == 1.0 {
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
    } else if order == 2.0 {
        seen.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    if by_count == 1.0 {
        seen.sort_by_key(|v| v.2);
    } else if by_count == 2.0 {
        seen.sort_by_key(|v| std::cmp::Reverse(v.2));
    }
    seen.into_iter().map(|v| v.0).collect()
}

/// `peaks(vd, width, minht)`: the 1-based rows that are the largest of the `width` rows on each side (the first of
/// equal ones) and at least `minht` above the value `width` rows before or after.
fn peaks(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let v = &c[0];
    let (width, minht) = (s[0].trunc(), s[1]);
    if !(1.0..=1e9).contains(&width) || minht.is_nan() {
        return Vec::new();
    }
    let w = width as usize;
    (w..v.len().saturating_sub(w))
        .filter(|&i| {
            let y = v[i];
            (i - w..i).all(|k| !v[k].is_nan() && v[k] < y)
                && (i + 1..=i + w).all(|k| !v[k].is_nan() && v[k] <= y)
                && (y - v[i - w] >= minht || y - v[i + w] >= minht)
        })
        .map(|i| (i + 1) as f64)
        .collect()
}

/// `treplace(vd, val1, val2[, cnd])`: the values that pass the comparison with `val1` become `val2`. The bits of
/// `cnd` (12 by default): 1 less, 2 equal, 4 greater, 8 compare the absolute value, 16 give `val2` the value's sign,
/// 32 make the others missing. A missing `val1` tests for missing values (bit 2) or for present ones.
fn treplace(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let (val1, val2) = (s[0], s[1]);
    let cnd = s.get(2).copied().unwrap_or(12.0);
    if !(0.0..64.0).contains(&cnd) || cnd.fract() != 0.0 {
        return vec![NA; c[0].len()];
    }
    let cnd = cnd as u8;
    // With less, equal and greater all set, less is ignored.
    let test = if cnd & 7 == 7 { 6 } else { cnd & 7 };
    c[0].iter()
        .map(|&x| {
            let pass = if val1.is_nan() {
                x.is_nan() == (cnd & 2 != 0)
            } else {
                let y = if cnd & 8 != 0 { x.abs() } else { x };
                !y.is_nan()
                    && ((test & 1 != 0 && y < val1) || (test & 2 != 0 && y == val1) || (test & 4 != 0 && y > val1))
            };
            match (pass, cnd & 16 != 0 && x < 0.0) {
                (true, false) => val2,
                (true, true) => -val2,
                (false, _) if cnd & 32 != 0 => NA,
                (false, _) => x,
            }
        })
        .collect()
}

/// `ismasked(n, vd)`: the number of masked cells of `vd` for `n = 0`, else whether row `n` of its column is masked
/// (the page's example: `n` counts from the top of the column also when `vd` is a range of it). The second column of
/// flags is that of the whole column.
fn ismasked(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let n = s[0];
    if n == 0.0 {
        return one(c[0].iter().filter(|&&m| m != 0.0).count() as f64);
    }
    one(if n.fract() == 0.0 && n >= 1.0 && n <= c[1].len() as f64 { c[1][n as usize - 1] } else { NA })
}

// ---------------------------------------------------------------------------------------------
// The conditional functions: `run` gets the values of the rows that meet the condition.
// ---------------------------------------------------------------------------------------------

fn sum_of(c: &[Vec<f64>], _: &[f64]) -> Vec<f64> {
    one(present(&c[0]).iter().sum())
}

fn mean_if(c: &[Vec<f64>], _: &[f64]) -> Vec<f64> {
    one(mean_of(&present(&c[0])))
}

const LEVEL: &[Check] = &[(1, |v| v > 0.0 && v < 1.0, "the confidence level is between 0 and 1")];

pub(crate) static TABLE: &[(&str, Func)] = &[
    column_fn!("skew", ColumnFn::new(1, 1, &[0], |c, _| one(skew(&present(&c[0]))))),
    column_fn!("kurt", ColumnFn::new(1, 1, &[0], |c, _| one(kurt(&present(&c[0]))))),
    column_fn!(
        "geomean",
        ColumnFn::new(1, 1, &[0], |c, _| {
            let v = present(&c[0]);
            one(of_means(&v).unwrap_or_else(|| logs(&v).map_or(NA, |l| mean_of(&l).exp())))
        })
    ),
    column_fn!(
        "geosd",
        ColumnFn::new(1, 1, &[0], |c, _| one(logs(&present(&c[0])).map_or(NA, |l| sample_sd(&l).exp())))
    ),
    column_fn!(
        "harmean",
        ColumnFn::new(1, 1, &[0], |c, _| {
            let v = present(&c[0]);
            one(of_means(&v).unwrap_or_else(|| 1.0 / mean_of(&v.iter().map(|x| 1.0 / x).collect::<Vec<_>>())))
        })
    ),
    column_fn!(
        "mad",
        ColumnFn::new(1, 1, &[0], |c, _| {
            let v = present(&c[0]);
            let m = mean_of(&v);
            one(mean_of(&v.iter().map(|x| (x - m).abs()).collect::<Vec<_>>()))
        })
    ),
    column_fn!("mode", ColumnFn::new(1, 1, &[0], |c, _| one(mode(&c[0])))),
    column_fn!(
        "percentile",
        ColumnFn::new(2, 2, &[0], percentile).flex(&[1]).vector().checks(&[(
            1,
            |p| (0.0..=100.0).contains(&p),
            "the percentage of percentile is from 0 to 100"
        )])
    ),
    column_fn!("lcl", ColumnFn::new(1, 2, &[0], |c, s| one(limit(&c[0], s, false))).checks(LEVEL)),
    column_fn!("ucl", ColumnFn::new(1, 2, &[0], |c, s| one(limit(&c[0], s, true))).checks(LEVEL)),
    ("confidence", Func::Span(confidence, 3, 4)),
    column_fn!("ss", ColumnFn::new(1, 2, &[0], ss).flex(&[1]).per_element(1)),
    column_fn!(
        "sumsq",
        ColumnFn::new(1, usize::MAX, &[], |c, _| one(c.iter().flat_map(|v| present(v)).map(|x| x * x).sum())).all()
    ),
    column_fn!("sumproduct", ColumnFn::new(1, usize::MAX, &[], sumproduct).all().whole()),
    column_fn!(
        "rms",
        ColumnFn::new(1, 1, &[0], |c, _| {
            let v: Vec<f64> = present(&c[0]).iter().map(|x| x * x).collect();
            one(mean_of(&v).sqrt())
        })
    ),
    column_fn!("correl", ColumnFn::new(2, 2, &[0, 1], |c, _| one(correlation(&pairs(&c[0], &c[1]))))),
    column_fn!("cov", ColumnFn::new(2, 4, &[0, 1], covariance)),
    column_fn!("slope", ColumnFn::new(2, 2, &[0, 1], |c, _| one(line(&pairs(&c[0], &c[1])).0))),
    column_fn!("intercept", ColumnFn::new(2, 2, &[0, 1], |c, _| one(line(&pairs(&c[0], &c[1])).1))),
    column_fn!(
        "forecast",
        ColumnFn::new(3, 3, &[1, 2], |c, s| {
            let (xs, cols, _) = looked_up(c, s, 0, 0, 2);
            let (b, a) = line(&pairs(cols[0], cols[1]));
            xs.iter().map(|x| crate::funcs::finite(a + b * x)).collect()
        })
        .flex(&[0])
        .vector()
    ),
    column_fn!("mae", ColumnFn::new(2, 2, &[0, 1], |c, _| one(pair_mean(c, |o, p| (p - o).abs())))),
    column_fn!("mbe", ColumnFn::new(2, 2, &[0, 1], |c, _| one(pair_mean(c, |o, p| p - o)))),
    column_fn!("rmse", ColumnFn::new(2, 2, &[0, 1], |c, _| one(pair_mean(c, |o, p| (p - o) * (p - o)).sqrt()))),
    column_fn!(
        "index",
        ColumnFn::new(2, 3, &[1], index).flex(&[0]).vector().checks(&[(
            2,
            |v| whole_in(v, 0.0, 2.0),
            "the ctrl of index is 0, 1 or 2"
        )])
    ),
    column_fn!("list", ColumnFn::new(2, 2, &[1], list).flex(&[0]).vector()),
    column_fn!(
        "table",
        ColumnFn::new(3, 4, &[0, 1], table).flex(&[2]).vector().checks(&[(
            3,
            |v| whole_in(v, -1.0, 2.0),
            "the option of table is -1, 0, 1 or 2"
        )])
    ),
    column_fn!(
        "interp",
        ColumnFn::new(3, 7, &[1, 2], interp).flex(&[0]).vector().checks(&[
            (3, |v| v == 0.0, "only linear interpolation (method 0) is available in interp"),
            (6, |v| whole_in(v, 0.0, 2.0), "the extrap of interp is 0, 1 or 2"),
        ])
    ),
    column_fn!("integrate", ColumnFn::new(1, 1, &[0], integrate).vector()),
    column_fn!(
        "derivative",
        ColumnFn::new(1, 2, &[0], derivative).vector().checks(&[(
            1,
            |v| whole_in(v, 0.0, 100.0),
            "the order of derivative is a whole number from 0 to 100"
        )])
    ),
    column_fn!("sort", ColumnFn::new(1, 1, &[0], |c, _| sorted(&c[0])).vector().reorders()),
    column_fn!("reverse", ColumnFn::new(1, 1, &[0], |c, _| c[0].iter().rev().copied().collect()).vector().reorders()),
    column_fn!("dropna", ColumnFn::new(1, 1, &[0], |c, _| present(&c[0])).vector().reorders()),
    column_fn!(
        "unique",
        ColumnFn::new(1, 4, &[0], unique).vector().reorders().checks(&[
            (1, |v| whole_in(v, 0.0, 2.0), "the sort of unique is 0, 1 or 2"),
            (2, |v| whole_in(v, 0.0, 1.0), "the occurrence of unique is 0 or 1"),
            (3, |v| whole_in(v, 0.0, 2.0), "the sort2 of unique is 0, 1 or 2"),
        ])
    ),
    column_fn!(
        "peaks",
        ColumnFn::new(3, 3, &[0], peaks).vector().reorders().checks(&[(
            1,
            |v| v >= 1.0,
            "the width of peaks is at least 1"
        )])
    ),
    column_fn!(
        "treplace",
        ColumnFn::new(3, 4, &[0], treplace).vector().checks(&[(
            3,
            |v| whole_in(v, 0.0, 63.0),
            "the cnd of treplace is a whole number from 0 to 63"
        )])
    ),
    column_fn!("ismasked", ColumnFn::new(2, 2, &[1], ismasked).masks()),
    column_fn!("countif", ColumnFn::new(2, 2, &[0], |c, _| one(c[0].len() as f64)).condition()),
    column_fn!("sumif", ColumnFn::new(2, 2, &[0], sum_of).condition()),
    column_fn!("averageif", ColumnFn::new(2, 2, &[0], mean_if).condition()),
    column_fn!(
        "maxifs",
        ColumnFn::new(2, 2, &[0], |c, _| one(present(&c[0]).into_iter().reduce(f64::max).unwrap_or(NA))).condition()
    ),
    column_fn!(
        "minifs",
        ColumnFn::new(2, 2, &[0], |c, _| one(present(&c[0]).into_iter().reduce(f64::min).unwrap_or(NA))).condition()
    ),
];
