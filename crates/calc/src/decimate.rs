//! Decimation as Origin's Analysis > Signal Processing > Decimation (`decimate`, measured;
//! `docs/spec/analysis-tools.md` 13.4): every `d`-th point, optionally after a triangular
//! smoothing.
//!
//! Measured rules:
//!
//! * The result has `ceil(n / d)` points; point `k` is row `k * d` of the input (X and Y).
//!   Factor 1 copies the data.
//! * Origin refuses (the X-Function returns false) fewer than 2 points, and for a factor of 3
//!   or more fewer than `10 * d` points. Factors 1 and 2 have no such limit.
//! * `ave` smooths with a triangle of half width `d`: the moving average of `d + 1` points
//!   applied twice (weights `1, 2, .., d + 1, .., 2, 1` over `(d + 1)^2`), centred on the kept
//!   row, missing rows before the start counted as 0.
//! * `fir` is the same triangle with a half width of `order` (default 30), whatever the factor.
//!   Origin takes an order from 8 to 60.
//! * The triangle is what Origin computes for the FIR filter only while `d` times the X step
//!   is above 0.5 (checked from 0.501 up to steps of 2, and `d` from 1 to 3). At 0.5 or below
//!   (60 points, `d = 1` at step 0.5, 0.25 and 0.1; `d = 2` at step 0.25) Origin's FIR result
//!   is another, oscillating filter that depends on that product. At exactly 0.5 and order 30 it is the
//!   kernel `(1 + 2 cos(4 pi n / 31) - 2 sin(4 pi n / 31)) / 31`, `n = 0..=30`, in place of the 31-point
//!   average in both passes: it gives the three recorded values to 1e-15, and the recorded sum of 1 and
//!   centre weight of 5/31. For smaller products only the centre weights are recorded (13/31 at 0.25,
//!   33/31 at 0.1), which do not settle the kernel: Argos refuses those instead of returning the
//!   triangle. The moving average is not affected.
//! * At the end the second pass reads the first pass only up to the last row, so the kept row
//!   whose window reaches past the end (the last one, when `n` is a multiple of `d`) loses the
//!   weight of the rows past the end: the filtered value of row `i` is the mean of
//!   `a[i..=i + h]` with `a[t]` the mean of rows `t - h..=t` (rows before the start 0) and
//!   `a[t] = 0` for `t >= n`.

/// The smoothing applied before taking every `d`-th point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DecimateFilter {
    /// Origin's `none`.
    #[default]
    None,
    /// Origin's `ave`: the triangle of half width `d`.
    MovingAverage,
    /// Origin's `fir`: the triangle of half width `order`.
    Fir,
}

/// Origin's options of `decimate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecimateOptions {
    /// Origin's `d`: keep every `factor`-th point.
    pub factor: usize,
    pub filter: DecimateFilter,
    /// Origin's `order`, used by the FIR filter only (8 to 60).
    pub order: usize,
}

impl Default for DecimateOptions {
    fn default() -> Self {
        DecimateOptions { factor: 2, filter: DecimateFilter::None, order: DEFAULT_ORDER }
    }
}

/// Origin's default `order`.
pub const DEFAULT_ORDER: usize = 30;
/// The range of `order` Origin takes.
pub const ORDER_RANGE: (usize, usize) = (8, 60);
/// From this factor on Origin wants `MIN_POINTS_PER_FACTOR * d` points.
pub const BIG_FACTOR: usize = 3;
pub const MIN_POINTS_PER_FACTOR: usize = 10;
/// Origin's FIR is the plain triangle only above this `d` times the X step; at this product and the default order it
/// is [`half_step_fir`].
pub const FIR_MIN_SPAN: f64 = 0.5;

/// What Origin's `decimate` refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecimateError {
    /// Fewer than 2 points.
    TooFewPoints,
    ZeroFactor,
    /// A factor of 3 or more needs `10 * d` points: `(factor, needed)`.
    FactorTooBig(usize, usize),
    /// The FIR order is outside 8 to 60.
    BadOrder(usize),
    /// FIR with `d` times the X step below 0.5 (or at 0.5 with an order other than 30), which Origin filters
    /// differently.
    FirStepTooSmall,
}

impl std::fmt::Display for DecimateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecimateError::TooFewPoints => write!(f, "decimation needs at least 2 points"),
            DecimateError::ZeroFactor => write!(f, "the factor must be at least 1"),
            DecimateError::FactorTooBig(d, need) => {
                write!(f, "a factor of {d} needs at least {need} points")
            }
            DecimateError::FirStepTooSmall => {
                write!(
                    f,
                    "the FIR filter is not reproduced when the factor times the X step is below {FIR_MIN_SPAN} (or \
                     {FIR_MIN_SPAN} with an order other than {DEFAULT_ORDER})"
                )
            }
            DecimateError::BadOrder(o) => {
                write!(f, "the FIR order {o} is outside {} to {}", ORDER_RANGE.0, ORDER_RANGE.1)
            }
        }
    }
}

impl std::error::Error for DecimateError {}

/// The smoothed value at the `kept` rows of `y` for the triangle of half width `h`.
fn triangle(y: &[f64], h: usize, kept: impl Iterator<Item = usize>) -> Vec<f64> {
    let n = y.len();
    let b = h.saturating_add(1) as f64;
    // a[t]: mean of rows t-h..=t, rows before the start 0, defined for t < n only.
    let mut a = vec![0.0; n];
    let mut run = 0.0;
    for t in 0..n {
        run += y[t];
        if t > h {
            run -= y[t - h - 1];
        }
        a[t] = run / b;
    }
    kept.map(|i| {
        let end = i.saturating_add(h).min(n - 1);
        a[i..=end].iter().sum::<f64>() / b
    })
    .collect()
}

/// The smoothed value at the `kept` rows for Origin's FIR kernel of order 30 at `d` times the X step = 0.5: the kernel
/// over the rows up to each row, then over the first pass from each row on. The start (rows before it count as 0) is in
/// the three recorded values; the end is taken from [`triangle`] and is not measured for this kernel.
fn half_step_fir(y: &[f64], kept: impl Iterator<Item = usize>) -> Vec<f64> {
    let b = (DEFAULT_ORDER + 1) as f64;
    let h: Vec<f64> = (0..=DEFAULT_ORDER)
        .map(|n| {
            let (sin, cos) = (4.0 * std::f64::consts::PI * n as f64 / b).sin_cos();
            (1.0 + 2.0 * cos - 2.0 * sin) / b
        })
        .collect();
    let a: Vec<f64> = (0..y.len()).map(|t| h.iter().zip(y[..=t].iter().rev()).map(|(h, v)| h * v).sum()).collect();
    kept.map(|i| h.iter().zip(&a[i..]).map(|(h, v)| h * v).sum()).collect()
}

/// Every `factor`-th point of `(x, y)`, smoothed first as `options.filter` says. Only the rows
/// both slices have are used.
pub fn decimate(x: &[f64], y: &[f64], options: &DecimateOptions) -> Result<(Vec<f64>, Vec<f64>), DecimateError> {
    let n = y.len().min(x.len());
    let d = options.factor;
    if d == 0 {
        return Err(DecimateError::ZeroFactor);
    }
    if n < 2 {
        return Err(DecimateError::TooFewPoints);
    }
    // `n < 10 * d` without the product, which overflows for a huge factor.
    if d >= BIG_FACTOR && (d > n || n / MIN_POINTS_PER_FACTOR < d) {
        return Err(DecimateError::FactorTooBig(d, d.saturating_mul(MIN_POINTS_PER_FACTOR)));
    }
    let rows = || (0..n).step_by(d);
    let ys = match options.filter {
        DecimateFilter::None => rows().map(|i| y[i]).collect(),
        DecimateFilter::MovingAverage => triangle(&y[..n], d, rows()),
        DecimateFilter::Fir => {
            if !(ORDER_RANGE.0..=ORDER_RANGE.1).contains(&options.order) {
                return Err(DecimateError::BadOrder(options.order));
            }
            let step = (x[n - 1] - x[0]).abs() / (n - 1) as f64;
            let span = step * d as f64;
            if span > FIR_MIN_SPAN * (1.0 + 1e-9) {
                triangle(&y[..n], options.order, rows())
            } else if span >= FIR_MIN_SPAN * (1.0 - 1e-9) && options.order == DEFAULT_ORDER {
                half_step_fir(&y[..n], rows())
            } else {
                return Err(DecimateError::FirStepTooSmall);
            }
        }
    };
    Ok((rows().map(|i| x[i]).collect(), ys))
}

/// [`decimate`] of the rows where X and Y both have a value, as Origin 2016's `decimate` does with missing values
/// (T673, measured 2026-12-08): those rows are left out, the others decimated (and filtered), and a missing row is
/// put back into the result at each left-out row's own index, the later rows moving down; an index past the
/// result's end is reached with rows of 0 (60 points with row 50 missing, factor 2: 30 values, 19 zeros, a missing
/// row).
pub fn decimate_skipping_missing(
    x: &[f64],
    y: &[f64],
    options: &DecimateOptions,
) -> Result<(Vec<f64>, Vec<f64>), DecimateError> {
    let n = y.len().min(x.len());
    let gap = |i: usize| x[i].is_nan() || y[i].is_nan();
    let missing: Vec<usize> = (0..n).filter(|&i| gap(i)).collect();
    if missing.is_empty() {
        return decimate(x, y, options);
    }
    let (cx, cy): (Vec<f64>, Vec<f64>) = (0..n).filter(|&i| !gap(i)).map(|i| (x[i], y[i])).unzip();
    let (mut dx, mut dy) = decimate(&cx, &cy, options)?;
    for &i in &missing {
        if i > dx.len() {
            dx.resize(i, 0.0);
            dy.resize(i, 0.0);
        }
        dx.insert(i, f64::NAN);
        dy.insert(i, f64::NAN);
    }
    Ok((dx, dy))
}

#[cfg(test)]
#[allow(clippy::excessive_precision)] // the digits as Origin printed them
mod tests {
    use super::*;

    /// T673 probe p3 (re-workspace scratch): X = 1, 1.5, .. 30.5 and Y = 1, 11, .., 591, with cells set missing.
    fn gappy(missing_x: &[usize], missing_y: &[usize]) -> (Vec<f64>, Vec<f64>) {
        let mut x: Vec<f64> = (0..60).map(|i| 1.0 + 0.5 * i as f64).collect();
        let mut y: Vec<f64> = (0..60).map(|i| 1.0 + 10.0 * i as f64).collect();
        for &r in missing_x {
            x[r - 1] = f64::NAN;
        }
        for &r in missing_y {
            y[r - 1] = f64::NAN;
        }
        (x, y)
    }

    /// `v` with missing values as `None`, for comparing.
    fn holes(v: &[f64]) -> Vec<Option<f64>> {
        v.iter().map(|x| (!x.is_nan()).then_some(*x)).collect()
    }

    #[test]
    fn missing_rows_are_left_out_and_put_back_as_origin_2016_does() {
        let o = |factor, filter| DecimateOptions { factor, filter, order: 30 };
        let n = None;
        // Rows 5 and 9 missing, factor 2: the 58 others decimated, missing rows at indices 4 and 8.
        let (x, y) = gappy(&[], &[5, 9]);
        let (dx, dy) = decimate_skipping_missing(&x, &y, &o(2, DecimateFilter::None)).unwrap();
        assert_eq!(dy.len(), 31);
        let want = [Some(1.0), Some(21.0), Some(51.0), Some(71.0), n, Some(101.0), Some(121.0), Some(141.0), n];
        assert_eq!(holes(&dy[..9]), want);
        assert_eq!(holes(&dx[..6]), [Some(1.0), Some(2.0), Some(3.5), Some(4.5), n, Some(6.0)]);
        let (_, dy) = decimate_skipping_missing(&x, &y, &o(2, DecimateFilter::MovingAverage)).unwrap();
        close(&dy[..4], &[5.1111111111111107, 22.111111111111107, 47.666666666666657, 74.333333333333329]);
        assert!(dy[4].is_nan());
        close(&dy[5..6], &[99.888888888888872]);
        close(&dy[30..], &[384.0]);
        // X missing in row 4 and Y in row 7, factor 3: both rows left out.
        let (x, y) = gappy(&[4], &[7]);
        let (dx, dy) = decimate_skipping_missing(&x, &y, &o(3, DecimateFilter::None)).unwrap();
        assert_eq!(dy.len(), 22);
        let want = [Some(1.0), Some(41.0), Some(81.0), n, Some(111.0), Some(141.0), n, Some(171.0)];
        assert_eq!(holes(&dy[..8]), want);
        assert_eq!(holes(&dx[..5]), [Some(1.0), Some(3.0), Some(5.0), n, Some(6.5)]);
        // Row 1 missing: everything moves down one row.
        let (x, y) = gappy(&[], &[1]);
        let (_, dy) = decimate_skipping_missing(&x, &y, &o(3, DecimateFilter::None)).unwrap();
        assert_eq!(holes(&dy[..3]), [n, Some(11.0), Some(41.0)]);
        assert_eq!(dy.len(), 21);
        // Row 50 missing, factor 2: 30 values, rows of 0 up to index 49, which is missing.
        let (x, y) = gappy(&[], &[50]);
        let (dx, dy) = decimate_skipping_missing(&x, &y, &o(2, DecimateFilter::None)).unwrap();
        assert_eq!(dy.len(), 50);
        assert_eq!((dy[29], dx[29]), (591.0, 30.5));
        assert!(dy[30..49].iter().chain(&dx[30..49]).all(|&v| v == 0.0));
        assert!(dy[49].is_nan() && dx[49].is_nan());
        // Without missing values it is plain decimation.
        let (x, y) = gappy(&[], &[]);
        let plain = o(2, DecimateFilter::None);
        assert_eq!(decimate_skipping_missing(&x, &y, &plain), decimate(&x, &y, &plain));
    }

    // Probe p11 (re-workspace scratch): 31 points at X = 1, 1.5, .. 16.
    const Y: [f64; 31] = [
        7.0, 11.0, 12.0, 4.0, 6.0, 1.0, 2.0, 4.0, 7.0, 16.0, 6.0, 12.0, 20.0, 0.0, 14.0, 15.0, 14.0, 12.0, 15.0, 18.0,
        6.0, 12.0, 2.0, 15.0, 7.0, 0.0, 8.0, 16.0, 13.0, 15.0, 12.0,
    ];

    fn xs() -> Vec<f64> {
        (0..31).map(|i| 1.0 + 0.5 * i as f64).collect()
    }

    fn close(got: &[f64], want: &[f64]) {
        assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-12 * w.abs().max(1.0), "{got:?} vs {want:?}");
        }
    }

    fn run(factor: usize, filter: DecimateFilter, order: usize) -> (Vec<f64>, Vec<f64>) {
        decimate(&xs(), &Y, &DecimateOptions { factor, filter, order }).unwrap()
    }

    #[test]
    fn without_a_filter_every_dth_row_is_kept() {
        let (x, y) = run(3, DecimateFilter::None, 30);
        close(&x, &[1.0, 2.5, 4.0, 5.5, 7.0, 8.5, 10.0, 11.5, 13.0, 14.5, 16.0]);
        close(&y, &[7.0, 4.0, 2.0, 16.0, 20.0, 15.0, 15.0, 12.0, 7.0, 16.0, 12.0]);
        let (x, y) = run(1, DecimateFilter::None, 30);
        assert_eq!((x.len(), y), (31, Y.to_vec()));
    }

    #[test]
    fn the_moving_average_is_the_triangle_with_the_end_rule() {
        let (_, y) = run(3, DecimateFilter::MovingAverage, 30);
        close(&y, &[5.5625, 6.4375, 4.3125, 9.8125, 11.6875, 12.6875, 13.5625, 10.0, 7.5625, 11.0, 3.5]);
        let (_, y) = run(2, DecimateFilter::MovingAverage, 30);
        close(
            &y,
            &[
                6.1111111111111107,
                8.7777777777777768,
                4.6666666666666661,
                3.2222222222222219,
                7.6666666666666661,
                11.222222222222221,
                11.555555555555554,
                11.777777777777775,
                13.888888888888888,
                13.888888888888889,
                10.555555555555554,
                8.11111111111111,
                6.7777777777777768,
                8.4444444444444429,
                13.444444444444443,
                4.4444444444444438,
            ],
        );
    }

    #[test]
    fn the_fir_filter_is_the_triangle_of_the_order() {
        let (x, y) = run(2, DecimateFilter::Fir, 8);
        assert_eq!(x.len(), 16);
        close(
            &y,
            &[
                3.8765432098765431,
                5.0617283950617278,
                5.9012345679012332,
                6.7407407407407405,
                8.0740740740740744,
                9.30864197530864,
                10.76543209876543,
                11.654320987654316,
                12.086419753086417,
                11.555555555555554,
                10.753086419753084,
                10.209876543209875,
                7.5308641975308621,
                5.2098765432098748,
                3.1481481481481479,
                1.0864197530864197,
            ],
        );
    }

    #[test]
    fn what_origin_refuses_is_refused() {
        let o = |factor, filter, order| DecimateOptions { factor, filter, order };
        let none = DecimateFilter::None;
        let ok = |n: usize, o: DecimateOptions| {
            let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
            decimate(&x, &vec![0.0; n], &o)
        };
        assert_eq!(ok(1, o(2, none, 30)), Err(DecimateError::TooFewPoints));
        assert!(ok(2, o(2, none, 30)).is_ok());
        assert_eq!(ok(12, o(0, none, 30)), Err(DecimateError::ZeroFactor));
        assert!(ok(30, o(3, none, 30)).is_ok());
        assert_eq!(ok(29, o(3, none, 30)), Err(DecimateError::FactorTooBig(3, 30)));
        assert_eq!(ok(59, o(6, DecimateFilter::MovingAverage, 30)), Err(DecimateError::FactorTooBig(6, 60)));
        assert!(ok(60, o(2, DecimateFilter::Fir, 60)).is_ok());
        assert_eq!(ok(60, o(2, DecimateFilter::Fir, 61)), Err(DecimateError::BadOrder(61)));
        assert_eq!(ok(60, o(2, DecimateFilter::Fir, 7)), Err(DecimateError::BadOrder(7)));
        // The order does not matter without the FIR filter.
        assert!(ok(60, o(2, none, 1)).is_ok());
    }

    #[test]
    fn a_huge_factor_is_refused_not_overflowed() {
        let o = DecimateOptions { factor: usize::MAX, filter: DecimateFilter::MovingAverage, order: 30 };
        let x: Vec<f64> = (0..100).map(f64::from).collect();
        assert_eq!(decimate(&x, &x, &o), Err(DecimateError::FactorTooBig(usize::MAX, usize::MAX)));
        let o = DecimateOptions { factor: usize::MAX / 5, ..o };
        assert!(matches!(decimate(&x, &x, &o), Err(DecimateError::FactorTooBig(..))));
    }

    // Probe p14 (re-workspace scratch): 60 points at X = 1, 2, .. 60, `d = 1`, default order.
    const P4: [f64; 60] = [
        4.0, 18.0, 2.0, 8.0, 3.0, 15.0, 14.0, 15.0, 20.0, 12.0, 6.0, 3.0, 15.0, 0.0, 12.0, 13.0, 19.0, 0.0, 14.0, 8.0,
        7.0, 18.0, 3.0, 10.0, 0.0, 0.0, 0.0, 20.0, 17.0, 0.0, 12.0, 6.0, 13.0, 0.0, 16.0, 7.0, 14.0, 15.0, 17.0, 7.0,
        11.0, 7.0, 7.0, 14.0, 9.0, 0.0, 13.0, 17.0, 20.0, 3.0, 5.0, 20.0, 9.0, 3.0, 10.0, 16.0, 13.0, 16.0, 6.0, 9.0,
    ];

    #[test]
    fn fir_with_factor_one_is_the_order_30_triangle() {
        let x: Vec<f64> = (1..=60).map(f64::from).collect();
        let o = DecimateOptions { factor: 1, filter: DecimateFilter::Fir, order: 30 };
        let (_, y) = decimate(&x, &P4, &o).unwrap();
        assert_eq!(y.len(), 60);
        close(&y[..3], &[4.9989594172736727, 5.2965660770031215, 5.5702393340270548]);
        close(&y[28..32], &[9.4578563995837648, 9.4984391259105063, 9.2112382934443264, 8.9115504682622237]);
        close(&y[57..], &[1.0145681581685744, 0.66389177939646193, 0.327783558792924]);
    }

    /// The input at `step` between the X values, FIR of `order`.
    fn stepped(step: f64, factor: usize, order: usize) -> Result<(Vec<f64>, Vec<f64>), DecimateError> {
        let x: Vec<f64> = (0..60).map(|i| 1.0 + step * i as f64).collect();
        decimate(&x, &P4, &DecimateOptions { factor, filter: DecimateFilter::Fir, order })
    }

    #[test]
    fn fir_at_half_a_step_is_origins_oscillating_kernel() {
        // Probes p12 to p18: Origin's first three values at step 0.5, factor 1.
        let (_, y) = stepped(0.5, 1, 30).unwrap();
        assert_eq!(y.len(), 60);
        close(&y[..3], &[3.8274402148869662, 5.6599095268221635, 7.2131135270130722]);
        // Factor 2 at step 0.25 gives the same values at every other row (recorded too).
        let (_, half) = stepped(0.25, 2, 30).unwrap();
        close(&half, &y.iter().copied().step_by(2).collect::<Vec<_>>());
        // The recorded properties of the kernel: a sum of 1 and the centre weight 5/31.
        let ones = half_step_fir(&[1.0; 100], 50..51);
        close(&ones, &[1.0]);
        let mut impulse = vec![0.0; 100];
        impulse[50] = 1.0;
        close(&half_step_fir(&impulse, 50..51), &[5.0 / 31.0]);
    }

    #[test]
    fn fir_is_refused_where_origin_filters_differently() {
        assert_eq!(stepped(0.25, 1, 30), Err(DecimateError::FirStepTooSmall));
        assert_eq!(stepped(0.1, 2, 30), Err(DecimateError::FirStepTooSmall));
        assert_eq!(stepped(0.5, 1, 10), Err(DecimateError::FirStepTooSmall));
        assert!(stepped(0.501, 1, 30).is_ok());
        assert!(stepped(0.2, 3, 30).is_ok());
        assert!(stepped(2.0, 1, 30).is_ok());
    }
}
