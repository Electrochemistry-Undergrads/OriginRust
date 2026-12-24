//! The XPS baselines of Origin's Peak Analyzer: Shirley and Tougaard (T781, analysis-tools.md 11.9).
//!
//! The formulas are those of OriginLab's Algorithms (Peak Analyzer) page. With `t` the distance from
//! the end of the range where the baseline starts at 0 (the high kinetic energy, low binding energy
//! end), `F` the Final Height (the Y value of that end) and `D` the Y value of the other end less `F`:
//!
//! - Shirley: `B(t) = k * integral from 0 to t of (I - F - B)`, with `k` such that `B` is `D` at the
//!   other end, repeated from `B = 0` until it stays the same;
//! - Tougaard: `B(t) = k * integral from 0 to t of (I - F) s / (1643 + s^2)^2`, `s` the distance to the
//!   point integrated over; `k` makes `B` equal to `D` at the other end or is given.
//!
//! The page writes Tougaard as a recurrence, but one pass from `B = 0` is what Origin draws: it
//! follows the baseline in the picture of the Peak Analyzer quick start page, and further passes would
//! add `D` again each time.

/// The constant of the Tougaard kernel (eV squared), as the page prints it.
pub const TOUGAARD_C: f64 = 1643.0;

/// The most rows the Tougaard sum takes (its time grows with the square of the rows).
pub const TOUGAARD_MAX_ROWS: usize = 50_000;

/// Passes after which a Shirley baseline that still moves is given up.
const SHIRLEY_MAX_PASSES: usize = 500;

/// Origin's Method and, for Tougaard, its Option. `None` is the ticked Auto box.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum XpsMethod {
    Shirley {
        final_height: Option<f64>,
    },
    /// Tougaard, Option Final Height: the scattering factor follows from the two ends.
    TougaardHeight {
        final_height: Option<f64>,
    },
    /// Tougaard, Option Adjustable Parameter: the scattering factor is given (Auto: the one of the
    /// Final Height option); the height at the start is the data's.
    TougaardParameter {
        parameter: Option<f64>,
    },
}

/// Origin's Computation Range. `None` is the ticked Auto box: the first or last point.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum XpsRange {
    /// Row 1 and Row 2, counted from 1 in the data given.
    Rows(Option<usize>, Option<usize>),
    /// Energy(X) 1 and Energy(X) 2.
    Energy(Option<f64>, Option<f64>),
}

impl XpsRange {
    /// The same rows counted from a later first row (`first` rows cut off before it).
    pub fn cut_before(self, first: usize) -> XpsRange {
        match self {
            XpsRange::Rows(a, b) => {
                XpsRange::Rows(a.map(|r| r.saturating_sub(first)), b.map(|r| r.saturating_sub(first)))
            }
            e => e,
        }
    }

    /// Whether a row (counted from 1) lies in the range; `x1` and `x2` are the first and last X of
    /// the data, which the Auto boxes of Energy(X) 1 and 2 stand for.
    fn holds(self, row: usize, x: f64, (x1, x2): (f64, f64)) -> bool {
        match self {
            XpsRange::Rows(a, b) => {
                let (a, b) = (a.unwrap_or(1), b.unwrap_or(usize::MAX));
                (a.min(b)..=a.max(b)).contains(&row)
            }
            XpsRange::Energy(a, b) => {
                let (a, b) = (a.unwrap_or(x1), b.unwrap_or(x2));
                (a.min(b)..=a.max(b)).contains(&x)
            }
        }
    }
}

/// The end of the range where the baseline starts at 0. Origin has no such setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum XpsStart {
    /// The end with the lower Y value (the low X end when both are equal).
    #[default]
    Auto,
    /// The low X end: X is a binding energy.
    LowX,
    /// The high X end: X is a kinetic energy.
    HighX,
}

/// The settings of the XPS baseline.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct XpsOptions {
    pub method: XpsMethod,
    pub range: XpsRange,
    #[serde(default)]
    pub start: XpsStart,
    /// Add the Final Height, so that the baseline lies under the data (the curve Origin's help calls
    /// "snapped into spectrum"). Without it the baseline starts at 0 as Origin's does, and the data
    /// less the baseline stand on the Final Height.
    #[serde(default)]
    pub snap: bool,
}

impl Default for XpsOptions {
    fn default() -> Self {
        XpsOptions {
            method: XpsMethod::Shirley { final_height: None },
            range: XpsRange::Rows(None, None),
            start: XpsStart::Auto,
            snap: false,
        }
    }
}

/// What the Auto boxes stand for on some data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XpsAuto {
    /// First and last row of the computation range, counted from 1, and their X values.
    pub rows: (usize, usize),
    pub energies: (f64, f64),
    /// The Y value of the end where the baseline starts.
    pub final_height: f64,
    /// The scattering factor of the Final Height option (Tougaard methods only, when it exists).
    pub parameter: Option<f64>,
}

/// An XPS baseline and how it was made.
#[derive(Debug, Clone, PartialEq)]
pub struct XpsBaseline {
    /// One value per row; NaN where X or Y is missing.
    pub baseline: Vec<f64>,
    pub final_height: f64,
    /// The scattering factor `k`: per X unit for Shirley, X units squared for Tougaard; 0 when both
    /// ends are at the Final Height.
    pub factor: f64,
    /// Passes of the Shirley iteration (1 for Tougaard).
    pub passes: usize,
    /// X where the baseline is 0, and at the other end of the range.
    pub start_x: f64,
    pub end_x: f64,
}

/// The range's points, ordered from the end where the baseline is 0.
struct Range {
    /// Indices into the data given.
    rows: Vec<usize>,
    /// Distance along X from the first point.
    t: Vec<f64>,
    y: Vec<f64>,
}

const TOO_FEW: &str = "the XPS baseline needs at least three points with different X in its range";
const NOT_NUMBERS: &str = "the numbers of the XPS baseline are too large or not numbers";

fn range_points(x: &[f64], y: &[f64], o: &XpsOptions) -> Result<Range, &'static str> {
    let mut rows: Vec<usize> = (0..x.len().min(y.len())).filter(|&i| x[i].is_finite() && y[i].is_finite()).collect();
    let (Some(&first), Some(&last)) = (rows.first(), rows.last()) else { return Err(TOO_FEW) };
    rows.retain(|&i| o.range.holds(i + 1, x[i], (x[first], x[last])));
    let mut different: Vec<f64> = rows.iter().map(|&i| x[i]).collect();
    different.dedup();
    if different.len() < 3 {
        return Err(TOO_FEW);
    }
    let rising = different.windows(2).all(|w| w[1] > w[0]);
    if !rising && !different.windows(2).all(|w| w[1] < w[0]) {
        return Err("the X values of the XPS baseline must rise or fall steadily");
    }
    let (first, last) = (rows[0], rows[rows.len() - 1]);
    let (low, high) = if rising { (first, last) } else { (last, first) };
    let from_low = match o.start {
        XpsStart::Auto => y[low] <= y[high],
        XpsStart::LowX => true,
        XpsStart::HighX => false,
    };
    if from_low != rising {
        rows.reverse();
    }
    let x0 = x[rows[0]];
    let t: Vec<f64> = rows.iter().map(|&i| (x[i] - x0).abs()).collect();
    let y: Vec<f64> = rows.iter().map(|&i| y[i]).collect();
    if t.iter().any(|v| !v.is_finite()) {
        return Err(NOT_NUMBERS);
    }
    Ok(Range { rows, t, y })
}

/// The step `d` between the ends, 0 when it is only rounding of the data's own size.
fn step(last: f64, height: f64) -> f64 {
    let d = last - height;
    if d.abs() <= 1e-13 * last.abs().max(height.abs()) { 0.0 } else { d }
}

/// The Tougaard sum at the point `i`, and the same sum over absolute values (its scale).
fn tougaard_sum(t: &[f64], f: &[f64], i: usize) -> (f64, f64) {
    let g = |j: usize| {
        let s = t[i] - t[j];
        let q = TOUGAARD_C + s * s;
        f[j] * s / (q * q)
    };
    let (mut sum, mut size) = (0.0, 0.0);
    let mut before = g(0);
    for j in 1..=i {
        let here = g(j);
        let half = (t[j] - t[j - 1]) / 2.0;
        sum += half * (before + here);
        size += half * (before.abs() + here.abs());
        before = here;
    }
    (sum, size)
}

/// The scattering factor of Tougaard's Final Height option.
fn tougaard_factor(t: &[f64], f: &[f64], d: f64) -> Result<f64, &'static str> {
    if d == 0.0 {
        return Ok(0.0);
    }
    let (sum, size) = tougaard_sum(t, f, t.len() - 1);
    if sum.is_nan() || sum.abs() <= 1e-10 * size || size == 0.0 {
        return Err(
            "the Tougaard baseline needs data above the Final Height in its range (the integral in the scattering factor is 0)",
        );
    }
    Ok(d / sum)
}

/// The values the Auto boxes show for these settings.
pub fn xps_auto(x: &[f64], y: &[f64], o: &XpsOptions) -> Result<XpsAuto, &'static str> {
    let r = range_points(x, y, o)?;
    let (a, b) = (r.rows[0], r.rows[r.rows.len() - 1]);
    let (a, b) = (a.min(b), a.max(b));
    let parameter = match o.method {
        XpsMethod::Shirley { .. } => None,
        XpsMethod::TougaardHeight { .. } | XpsMethod::TougaardParameter { .. } => {
            let f: Vec<f64> = r.y.iter().map(|v| v - r.y[0]).collect();
            tougaard_factor(&r.t, &f, step(r.y[r.y.len() - 1], r.y[0])).ok()
        }
    };
    Ok(XpsAuto { rows: (a + 1, b + 1), energies: (x[a], x[b]), final_height: r.y[0], parameter })
}

/// The XPS baseline of `y(x)`; X must rise or fall. A refusal says why.
pub fn xps_baseline(x: &[f64], y: &[f64], o: &XpsOptions) -> Result<XpsBaseline, &'static str> {
    let r = range_points(x, y, o)?;
    let n = r.y.len();
    let height = match o.method {
        XpsMethod::Shirley { final_height } | XpsMethod::TougaardHeight { final_height } => {
            final_height.unwrap_or(r.y[0])
        }
        XpsMethod::TougaardParameter { .. } => r.y[0],
    };
    let f: Vec<f64> = r.y.iter().map(|v| v - height).collect();
    if f.iter().any(|v| !v.is_finite()) {
        return Err(NOT_NUMBERS);
    }
    let d = step(r.y[n - 1], height);
    let (b, factor, passes) = match o.method {
        XpsMethod::Shirley { .. } => shirley(&r.t, &f, d)?,
        XpsMethod::TougaardHeight { .. } | XpsMethod::TougaardParameter { .. } => {
            if n > TOUGAARD_MAX_ROWS {
                return Err(
                    "the Tougaard baseline takes at most 50000 rows; choose a smaller range or reduce the data",
                );
            }
            let k = match o.method {
                XpsMethod::TougaardParameter { parameter: Some(k) } => k,
                _ => tougaard_factor(&r.t, &f, d)?,
            };
            let b = if k == 0.0 { vec![0.0; n] } else { (0..n).map(|i| k * tougaard_sum(&r.t, &f, i).0).collect() };
            (b, k, 1)
        }
    };
    if b.iter().any(|v| !v.is_finite()) {
        return Err(NOT_NUMBERS);
    }
    // Outside the range Origin's baseline is 0; the snapped one goes on flat from each end.
    let len = x.len().min(y.len());
    let mut baseline = vec![f64::NAN; len];
    let (x0, x1) = (x[r.rows[0]], x[r.rows[n - 1]]);
    let far = height + b[n - 1];
    for (i, v) in baseline.iter_mut().enumerate() {
        if x[i].is_finite() && y[i].is_finite() {
            *v = match o.snap {
                false => 0.0,
                true if (x[i] - x0).abs() <= (x[i] - x1).abs() => height,
                true => far,
            };
        }
    }
    let base = if o.snap { height } else { 0.0 };
    for (&row, b) in r.rows.iter().zip(&b) {
        baseline[row] = base + b;
    }
    Ok(XpsBaseline { baseline, final_height: height, factor, passes, start_x: x0, end_x: x1 })
}

/// Shirley's iteration on `f = I - F` along `t`: the baseline (without `F`), `k` and the passes.
fn shirley(t: &[f64], f: &[f64], d: f64) -> Result<(Vec<f64>, f64, usize), &'static str> {
    let n = t.len();
    let mut b = vec![0.0; n];
    if d == 0.0 {
        return Ok((b, 0.0, 0));
    }
    let mut area = vec![0.0; n];
    for pass in 1..=SHIRLEY_MAX_PASSES {
        let mut size = 0.0;
        for i in 1..n {
            let half = (t[i] - t[i - 1]) / 2.0;
            let (p, q) = (f[i - 1] - b[i - 1], f[i] - b[i]);
            area[i] = area[i - 1] + half * (p + q);
            size += half * (p.abs() + q.abs());
        }
        let whole = area[n - 1];
        if whole.is_nan() || whole.abs() <= 1e-10 * size || size == 0.0 {
            return Err(
                "the Shirley baseline does not exist here: the area between the data and the baseline is 0 (choose another range)",
            );
        }
        let k = d / whole;
        let mut change = 0.0_f64;
        for i in 0..n {
            let new = k * area[i];
            change = change.max((new - b[i]).abs());
            b[i] = new;
        }
        if change <= 1e-11 * d.abs() {
            return Ok((b, k, pass));
        }
    }
    Err(
        "the Shirley baseline does not settle: the peaks are too small against the step between the two ends of the range (choose a range that ends on flat background)",
    )
}
