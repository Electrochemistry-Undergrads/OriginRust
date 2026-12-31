//! Trendline fits for on-graph trendlines (T43, graphing spec 18.11).
//!
//! Pure functions of `(x, y)` points. Points with a non-finite coordinate are skipped, and the
//! transformed fits skip the points that cannot be transformed (see [`TrendKind`]).
//!
//! * Linear and polynomial: ordinary least squares, solved by Householder QR on the centred, scaled
//!   powers of x (the normal equations would square the condition number); the coefficients are reported
//!   as powers of x, and [`TrendFit::prints_right`] tells whether they are right to the digits printed.
//! * Power `y = a x^b`, exponential `y = a e^(bx)`, logarithmic `y = a + b ln x`: least squares on
//!   the transformed data (`ln y` against `ln x`, `ln y` against `x`, `y` against `ln x`), the
//!   method of spreadsheet trendlines. It is not a nonlinear fit of `y`. Power and exponential curves
//!   are evaluated in log space from the centred fit (`exp(c0 + c1 (x - x0))`), so x on a large
//!   offset (years 2000 to 2030) neither under- nor overflows.
//! * R-squared is `1 - SSres / SStot` in the space that was fitted: on `y` for linear, polynomial
//!   and logarithmic, on `ln y` for power and exponential (Excel-style). It is `None` when the
//!   total sum of squares is zero or only rounding (`crate::util::flat`): a constant `y` has no R-squared,
//!   and its fit is snapped to the exact constant (`y = c`, a flat curve) instead of showing noise slopes.
//! * A polynomial of order `m` needs `m + 1` distinct x among the points that enter the fit.
//! * Moving average: the trailing mean of `window` consecutive points taken in increasing X order
//!   (stable for equal X), reported at the X of the last point of each window.

use crate::util::{flat, mean, spread};
use serde::{Deserialize, Serialize};

/// The kinds of trendline.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrendKind {
    Linear,
    /// Order 2 to 10 in the dialog (any order of 1 or more is computed).
    Polynomial {
        order: u8,
    },
    /// `y = a x^b`; uses the points with x > 0 and y > 0.
    Power,
    /// `y = a + b ln x`; uses the points with x > 0.
    Logarithmic,
    /// `y = a e^(bx)`; uses the points with y > 0.
    Exponential,
    /// Trailing mean of `window` points (2 to 10 in the dialog); no equation, no R-squared.
    MovingAverage {
        window: u8,
    },
}

impl TrendKind {
    /// The name shown in the dialog and the command line (`linear`, `poly:3`, `ma:5`, ...).
    pub fn name(self) -> String {
        match self {
            TrendKind::Linear => "linear".into(),
            TrendKind::Polynomial { order } => format!("poly:{order}"),
            TrendKind::Power => "power".into(),
            TrendKind::Logarithmic => "log".into(),
            TrendKind::Exponential => "exp".into(),
            TrendKind::MovingAverage { window } => format!("ma:{window}"),
        }
    }

    /// Parses [`TrendKind::name`] (also `polynomial`, `logarithmic`, `exponential`, `moving-average`;
    /// plain `poly` is order 2, `ma` window 2).
    pub fn parse(s: &str) -> Result<TrendKind, String> {
        let s = s.trim().to_ascii_lowercase();
        let (head, arg) = match s.split_once(':') {
            Some((h, a)) => (h, Some(a)),
            None => (s.as_str(), None),
        };
        let num = |lo: u8, hi: u8, what: &str, default: u8| -> Result<u8, String> {
            match arg {
                None => Ok(default),
                Some(a) => match a.trim().parse::<u8>() {
                    Ok(n) if (lo..=hi).contains(&n) => Ok(n),
                    _ => Err(format!("{what} must be a whole number from {lo} to {hi}, got '{a}'")),
                },
            }
        };
        match head {
            "linear" | "lin" if arg.is_none() => Ok(TrendKind::Linear),
            "poly" | "polynomial" => Ok(TrendKind::Polynomial { order: num(2, 10, "polynomial order", 2)? }),
            "power" if arg.is_none() => Ok(TrendKind::Power),
            "log" | "logarithmic" if arg.is_none() => Ok(TrendKind::Logarithmic),
            "exp" | "exponential" if arg.is_none() => Ok(TrendKind::Exponential),
            "ma" | "moving-average" | "movingaverage" => {
                Ok(TrendKind::MovingAverage { window: num(2, 10, "moving average window", 2)? })
            }
            _ => Err(format!("unknown trendline '{s}' (linear, poly:N, power, log, exp, ma:N)")),
        }
    }

    pub fn is_fit(self) -> bool {
        !matches!(self, TrendKind::MovingAverage { .. })
    }
}

/// A fitted trend curve.
#[derive(Clone, Debug, PartialEq)]
pub struct TrendFit {
    pub kind: TrendKind,
    /// Linear and polynomial: coefficients of `1, x, x^2, ...`. Power, exponential, logarithmic:
    /// `[a, b]` of the equation in the [`TrendKind`] docs (`a` can under- or overflow to 0 or
    /// infinity for power and exponential fits far from the origin; the curve and the equation
    /// do not use it then).
    pub coeffs: Vec<f64>,
    /// R-squared in the fitted space, see the module docs.
    pub r2: Option<f64>,
    /// Points that entered the fit.
    pub n: usize,
    // Evaluation basis of the polynomial (accurate when x is far from 0).
    x0: f64,
    scale: f64,
    ucoeffs: Vec<f64>,
    /// The ratio of the largest to the smallest diagonal entry of R in the QR solve (a lower bound of its
    /// condition number; 1 for a constant). Large when the X are so far from their centre, relative to their
    /// spread, that the digits of the coefficients are lost.
    cond: f64,
}

impl TrendFit {
    /// The fitted curve at `x` (NaN where the curve is undefined: `ln x` for x <= 0).
    pub fn eval(&self, x: f64) -> f64 {
        match self.kind {
            TrendKind::Linear | TrendKind::Polynomial { .. } => self.eval_u(x),
            // In log space from the centred fit: exp(c0 + c1 (ln x - lx0)) and exp(c0 + c1 (x - x0)).
            TrendKind::Power => {
                if x > 0.0 {
                    self.eval_u(x.ln()).exp()
                } else {
                    f64::NAN
                }
            }
            TrendKind::Exponential => self.eval_u(x).exp(),
            TrendKind::Logarithmic => {
                if x > 0.0 {
                    self.eval_u(x.ln())
                } else {
                    f64::NAN
                }
            }
            TrendKind::MovingAverage { .. } => f64::NAN,
        }
    }

    /// The fitted polynomial at `t`, `t` being x or the transformed x of the fit.
    fn eval_u(&self, t: f64) -> f64 {
        let u = (t - self.x0) / self.scale;
        self.ucoeffs.iter().rev().fold(0.0, |acc, c| acc * u + c)
    }

    /// The error of the coefficients as they are printed (`sig` significant digits, as the Quick Fit label
    /// shows them): the largest difference, over `xs`, between the polynomial of the rounded coefficients and the
    /// fitted curve, relative to the range of the fitted curve (absolute when that range is 0). Infinite when the
    /// solve was ill-conditioned (see `cond`, above 1e8): the digits of the coefficients are then not there.
    /// NaN for the other kinds.
    pub fn printed_error(&self, xs: &[f64], sig: usize) -> f64 {
        let (worst, range) = self.printed_miss(xs, sig);
        if range > 0.0 { worst / range } else { worst }
    }

    /// Whether the coefficients printed to `sig` significant digits still give the fitted curve over the data
    /// `(xs, ys)` of the fit: they miss it by at most a thousandth of the spread of the data's Y, or by no more
    /// than the rounding of a number of the size of Y to `sig` digits. The second limit is for a (nearly) flat
    /// curve: 1234.5678 printed as 1234.57 is right, however small the spread is. False for the other kinds.
    pub fn prints_right(&self, xs: &[f64], ys: &[f64], sig: usize) -> bool {
        let (worst, range) = self.printed_miss(xs, sig);
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for &y in ys.iter().filter(|v| v.is_finite()) {
            lo = lo.min(y);
            hi = hi.max(y);
        }
        // Half a unit of the last digit printed, for the mantissa 1 where it is largest.
        let rounding = 0.5 * 10f64.powi(1 - sig.max(1) as i32) * lo.abs().max(hi.abs());
        worst <= (1e-3 * range.max(hi - lo)).max(rounding)
    }

    /// The largest difference, over `xs`, between the polynomial of the coefficients rounded to `sig` digits and
    /// the fitted curve, and the range of the fitted curve (see [`TrendFit::printed_error`]).
    fn printed_miss(&self, xs: &[f64], sig: usize) -> (f64, f64) {
        if !matches!(self.kind, TrendKind::Linear | TrendKind::Polynomial { .. }) {
            return (f64::NAN, 0.0);
        }
        if !self.cond.is_finite() || self.cond > 1e8 {
            return (f64::INFINITY, 0.0);
        }
        let digits = sig.saturating_sub(1);
        let printed: Vec<f64> =
            self.coeffs.iter().map(|c| format!("{c:.digits$e}").parse::<f64>().unwrap_or(*c)).collect();
        let (mut lo, mut hi, mut worst) = (f64::INFINITY, f64::NEG_INFINITY, 0.0_f64);
        for &x in xs.iter().filter(|v| v.is_finite()) {
            let fitted = self.eval(x);
            let p = printed.iter().rev().fold(0.0, |acc, c| acc * x + c);
            if !fitted.is_finite() || !p.is_finite() {
                return (f64::INFINITY, 0.0);
            }
            lo = lo.min(fitted);
            hi = hi.max(fitted);
            worst = worst.max((p - fitted).abs());
        }
        (worst, hi - lo)
    }

    /// The equation in the label markup (`\+(..)` superscript), numbers to `sig` significant digits.
    pub fn equation(&self, sig: usize) -> String {
        let c = &self.coeffs;
        match self.kind {
            TrendKind::Linear | TrendKind::Polynomial { .. } => {
                let mut terms = Vec::new();
                for k in (0..c.len()).rev() {
                    let body = match k {
                        0 => String::new(),
                        1 => "x".to_string(),
                        _ => format!("x\\+({k})"),
                    };
                    terms.push((c[k], body));
                }
                format!("y = {}", join_terms(&terms, sig))
            }
            TrendKind::Power | TrendKind::Exponential => self.exp_equation(sig),
            TrendKind::Logarithmic => {
                format!("y = {}", join_terms(&[(c[1], "ln(x)".to_string()), (c[0], String::new())], sig))
            }
            TrendKind::MovingAverage { .. } => String::new(),
        }
    }
}

impl TrendFit {
    /// Power and exponential equations. `a = e^intercept` is printed when it is a usable number;
    /// when it under- or overflows (x far from 0) the centred form is printed instead, which
    /// is the same curve: `y = A e^(b(x - x0))` with `A` the curve at the mean x (exponential) and
    /// `y = A(x/G)^b` with `A` the curve at the geometric mean `G` (power). A zero exponent
    /// (a constant y) prints `y = a`.
    fn exp_equation(&self, sig: usize) -> String {
        let (a, b) = (self.coeffs[0], self.coeffs[1]);
        let power = self.kind == TrendKind::Power;
        let usable = a.is_finite() && (1e-290..=1e290).contains(&a);
        if b == 0.0 {
            return format!("y = {}", sig_str(self.ucoeffs[0].exp(), sig));
        }
        if usable {
            return if power {
                format!("y = {}x\\+({})", sig_str(a, sig), sig_str(b, sig))
            } else {
                format!("y = {}e\\+({}x)", sig_str(a, sig), sig_str(b, sig))
            };
        }
        let at_centre = sig_str(self.ucoeffs[0].exp(), sig);
        let digits = sig.max(8);
        if power {
            format!("y = {at_centre}(x/{})\\+({})", sig_str(self.x0.exp(), digits), sig_str(b, sig))
        } else {
            let shift = if self.x0 < 0.0 {
                format!("x + {}", sig_str(-self.x0, digits))
            } else {
                format!("x - {}", sig_str(self.x0, digits))
            };
            format!("y = {at_centre}e\\+({}({shift}))", sig_str(b, sig))
        }
    }
}

fn join_terms(terms: &[(f64, String)], sig: usize) -> String {
    let mut s = String::new();
    // Terms that are exactly zero (a snapped constant fit) are left out, but the constant stays.
    let last = terms.len() - 1;
    let terms: Vec<&(f64, String)> =
        terms.iter().enumerate().filter(|(i, t)| t.0 != 0.0 || *i == last).map(|(_, t)| t).collect();
    for (i, (v, body)) in terms.into_iter().enumerate() {
        let num = sig_str(v.abs(), sig);
        let neg = *v < 0.0 && num != "0";
        if i == 0 {
            if neg {
                s.push('-');
            }
        } else {
            s.push_str(if neg { " - " } else { " + " });
        }
        s.push_str(&num);
        s.push_str(body);
    }
    s
}

/// `v` to `sig` significant digits without trailing zeros; scientific (`1.234×10\+(-5)` in the
/// label markup) outside 1e-3 .. 1e6.
pub fn sig_str(v: f64, sig: usize) -> String {
    if !v.is_finite() {
        return "NaN".into();
    }
    if v == 0.0 {
        return "0".into();
    }
    let sig = sig.max(1);
    let e = format!("{:.*e}", sig - 1, v);
    let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if (-3..6).contains(&exp) {
        let decimals = (sig as i32 - 1 - exp).max(0) as usize;
        let s = format!("{v:.decimals$}");
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
    } else {
        let mant = if mant.contains('.') { mant.trim_end_matches('0').trim_end_matches('.') } else { mant };
        format!("{mant}\u{d7}10\\+({exp})")
    }
}

/// Sum of squares about the mean.
fn total_ss(y: &[f64]) -> f64 {
    spread(y)
}

fn r_squared(y: &[f64], pred: impl Fn(usize) -> f64) -> Option<f64> {
    let sstot = total_ss(y);
    if flat(y) || sstot.is_nan() {
        return None;
    }
    let ssres: f64 = y.iter().enumerate().map(|(i, v)| (v - pred(i)).powi(2)).sum();
    Some(1.0 - ssres / sstot)
}

/// Least squares of `ys` on `1, u, u^2, ..` with `u = (x - x0) / scale` (scale: the largest `|x - x0|`), by
/// Householder QR: the normal equations would square the condition number. Returns the coefficients, the scale
/// and the ratio of the largest to the smallest diagonal entry of R. `None` for too few points or a column
/// that is zero.
fn qr_centred(xs: &[f64], ys: &[f64], x0: f64, deg: usize) -> Option<(Vec<f64>, f64, f64)> {
    let scale = xs.iter().map(|v| (v - x0).abs()).fold(0.0_f64, f64::max);
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let m = deg + 1;
    let n = xs.len();
    if n < m {
        return None;
    }
    // Row i: the m powers of u, then y; the reflections turn the powers into R and y into Q'y.
    let mut a: Vec<Vec<f64>> = xs
        .iter()
        .zip(ys)
        .map(|(x, y)| {
            let u = (x - x0) / scale;
            let mut row = Vec::with_capacity(m + 1);
            let mut p = 1.0;
            for _ in 0..m {
                row.push(p);
                p *= u;
            }
            row.push(*y);
            row
        })
        .collect();
    for k in 0..m {
        let norm = (k..n).map(|i| a[i][k] * a[i][k]).sum::<f64>().sqrt();
        if !norm.is_finite() || norm <= 0.0 {
            return None;
        }
        // The reflection that sends column k below its diagonal to alpha e1, with the sign that avoids
        // cancellation.
        let alpha = if a[k][k] > 0.0 { -norm } else { norm };
        let mut v: Vec<f64> = (k..n).map(|i| a[i][k]).collect();
        v[0] -= alpha;
        let vv: f64 = v.iter().map(|t| t * t).sum();
        if vv > 0.0 {
            for j in k..=m {
                let dot: f64 = (k..n).map(|i| v[i - k] * a[i][j]).sum();
                let f = 2.0 * dot / vv;
                for i in k..n {
                    a[i][j] -= f * v[i - k];
                }
            }
        }
        a[k][k] = alpha;
    }
    let diag: Vec<f64> = (0..m).map(|k| a[k][k].abs()).collect();
    let dmax = diag.iter().copied().fold(0.0_f64, f64::max);
    let dmin = diag.iter().copied().fold(f64::INFINITY, f64::min);
    if !dmin.is_finite() || dmin <= 0.0 || !dmax.is_finite() {
        return None;
    }
    let mut sol = vec![0.0; m];
    for r in (0..m).rev() {
        let mut s = a[r][m];
        for c in r + 1..m {
            s -= a[r][c] * sol[c];
        }
        sol[r] = s / a[r][r];
    }
    if sol.iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some((sol, scale, dmax / dmin))
}

/// Converts `sum c_k u^k` with `u = (x - x0) / scale` to powers of x.
fn to_powers(uc: &[f64], x0: f64, scale: f64) -> Vec<f64> {
    let n = uc.len();
    // (x - x0)^k / scale^k expanded by the binomial theorem.
    let mut out = vec![0.0; n];
    let mut binom = vec![1.0_f64];
    for (k, &uk) in uc.iter().enumerate() {
        if k > 0 {
            let mut next = vec![1.0; k + 1];
            for j in 1..k {
                next[j] = binom[j - 1] + binom[j];
            }
            binom = next;
        }
        let f = uk / scale.powi(k as i32);
        for j in 0..=k {
            out[j] += f * binom[j] * (-x0).powi((k - j) as i32);
        }
    }
    out
}

/// Fits `kind` to the finite points of `(x, y)`. `None` when the kind is a moving average, when
/// too few usable points remain (a polynomial of order `m` needs `m + 1` distinct x; the others
/// need 2) or the system is singular.
pub fn fit(kind: TrendKind, x: &[f64], y: &[f64]) -> Option<TrendFit> {
    let pts: Vec<(f64, f64)> =
        x.iter().zip(y).filter(|(a, b)| a.is_finite() && b.is_finite()).map(|(a, b)| (*a, *b)).collect();
    let order = match kind {
        TrendKind::Linear | TrendKind::Power | TrendKind::Logarithmic | TrendKind::Exponential => 1,
        TrendKind::Polynomial { order } => usize::from(order.max(1)),
        TrendKind::MovingAverage { .. } => return None,
    };
    // The transformed points the least squares runs on.
    let t: Vec<(f64, f64)> = match kind {
        TrendKind::Power => pts.iter().filter(|p| p.0 > 0.0 && p.1 > 0.0).map(|p| (p.0.ln(), p.1.ln())).collect(),
        TrendKind::Exponential => pts.iter().filter(|p| p.1 > 0.0).map(|p| (p.0, p.1.ln())).collect(),
        TrendKind::Logarithmic => pts.iter().filter(|p| p.0 > 0.0).map(|p| (p.0.ln(), p.1)).collect(),
        _ => pts,
    };
    if t.len() <= order {
        return None;
    }
    let xs: Vec<f64> = t.iter().map(|p| p.0).collect();
    let ys: Vec<f64> = t.iter().map(|p| p.1).collect();
    let mut distinct = xs.clone();
    distinct.sort_by(f64::total_cmp);
    distinct.dedup();
    if distinct.len() <= order {
        return None;
    }
    let x0 = xs.iter().sum::<f64>() / xs.len() as f64;
    // About the mean of y, or a y far from 0 would lose the digits of its spread.
    let middle = mean(&ys);
    let above: Vec<f64> = ys.iter().map(|v| v - middle).collect();
    let (mut uc, scale, mut cond) = qr_centred(&xs, &above, x0, order)?;
    uc[0] += middle;
    if uc.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let constant = flat(&ys);
    if constant {
        // A constant (up to noise): the exact constant line, not noise coefficients.
        uc = vec![0.0; order + 1];
        uc[0] = middle;
        cond = 1.0;
    }
    let eval_u = |x: f64| uc.iter().rev().fold(0.0, |acc, c| acc * ((x - x0) / scale) + c);
    let r2 = r_squared(&ys, |i| eval_u(xs[i]));
    let mut pw = to_powers(&uc, x0, scale);
    if constant {
        pw = uc.clone();
    }
    let coeffs = match kind {
        TrendKind::Linear | TrendKind::Polynomial { .. } => pw,
        TrendKind::Power | TrendKind::Exponential => vec![pw[0].exp(), pw[1]],
        _ => pw,
    };
    Some(TrendFit { kind, coeffs, r2, n: t.len(), x0, scale, ucoeffs: uc, cond })
}

/// The trailing moving average: points sorted by X (stable), one output per full window, at the
/// X of the window's last point. Empty when fewer than `window` finite points exist.
pub fn moving_average(x: &[f64], y: &[f64], window: usize) -> Vec<(f64, f64)> {
    let window = window.max(1);
    let mut pts: Vec<(f64, f64)> =
        x.iter().zip(y).filter(|(a, b)| a.is_finite() && b.is_finite()).map(|(a, b)| (*a, *b)).collect();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    if pts.len() < window {
        return Vec::new();
    }
    (window - 1..pts.len())
        .map(|i| {
            let s: f64 = pts[i + 1 - window..=i].iter().map(|p| p.1).sum();
            (pts[i].0, s / window as f64)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Reference values: numpy 2.5.4 (`np.polyfit` on the raw or log-transformed data; R-squared
    // as 1 - SSres/SStot in the fitted space), computed with python3 -I.
    const X: [f64; 12] = [0.5, 1.0, 1.7, 2.2, 3.0, 3.9, 4.5, 5.2, 6.0, 7.1, 8.0, 9.3];
    const Y: [f64; 12] = [1.9, 2.4, 3.9, 4.1, 6.8, 8.2, 10.5, 12.0, 16.1, 19.5, 24.7, 31.0];

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 2e-8 * b.abs().max(1.0), "{a} vs {b}");
    }

    #[test]
    fn linear_matches_numpy() {
        let f = fit(TrendKind::Linear, &X, &Y).unwrap();
        close(f.coeffs[1], 3.22743696);
        close(f.coeffs[0], -2.33480805);
        close(f.r2.unwrap(), 0.9604111504831553);
        close(f.eval(4.0), 3.22743696 * 4.0 - 2.33480805);
    }

    #[test]
    fn polynomial_matches_numpy() {
        let f = fit(TrendKind::Polynomial { order: 3 }, &X, &Y).unwrap();
        for (c, r) in f.coeffs.iter().zip([1.36883131, 0.92782796, 0.22570534, 0.00198718]) {
            assert!((c - r).abs() < 1e-7, "{c} {r}");
        }
        close(f.r2.unwrap(), 0.9979527919743844);
    }

    #[test]
    fn power_exponential_logarithmic_match_numpy() {
        let p = fit(TrendKind::Power, &X, &Y).unwrap();
        close(p.coeffs[0], 2.5657769862461954);
        close(p.coeffs[1], 0.9951005044212502);
        close(p.r2.unwrap(), 0.9497529287785794); // on ln y
        let e = fit(TrendKind::Exponential, &X, &Y).unwrap();
        close(e.coeffs[0], 2.1204629460955036);
        close(e.coeffs[1], 0.31521060652145116);
        close(e.r2.unwrap(), 0.9664837362703195); // on ln y
        let l = fit(TrendKind::Logarithmic, &X, &Y).unwrap();
        close(l.coeffs[0], 1.1674064272099731);
        close(l.coeffs[1], 8.887756195038989);
        close(l.r2.unwrap(), 0.7181410738734294); // on y
        close(l.eval(2.0), 1.1674064272099731 + 8.887756195038989 * 2.0_f64.ln());
        assert!(l.eval(-1.0).is_nan());
    }

    #[test]
    fn far_from_zero_x_stays_accurate() {
        let x: Vec<f64> = (0..11).map(|i| 100000.0 + f64::from(i)).collect();
        let d = [0.1, -0.2, 0.15, 0.0, 0.05, -0.1, 0.2, -0.15, 0.1, 0.0, -0.05];
        let y: Vec<f64> = x.iter().zip(d).map(|(x, d)| 3.5 + 0.25 * (x - 100000.0) + d).collect();
        let f = fit(TrendKind::Linear, &x, &y).unwrap();
        assert!((f.coeffs[1] - 0.24772727272727).abs() < 1e-7);
        close(f.r2.unwrap(), 0.9770559210526315);
        assert!((f.eval(100005.0) - (3.52045455 + 0.24772727 * 5.0)).abs() < 1e-6);
    }

    #[test]
    fn transformed_fits_skip_unusable_points() {
        let x = [-1.0, 0.0, 1.0, 2.0, 4.0, f64::NAN];
        let y = [5.0, 3.0, 2.0, 4.0, 8.0, 1.0];
        // power needs x > 0 and y > 0: x = 1, 2, 4
        assert_eq!(fit(TrendKind::Power, &x, &y).unwrap().n, 3);
        assert_eq!(fit(TrendKind::Logarithmic, &x, &y).unwrap().n, 3);
        assert_eq!(fit(TrendKind::Exponential, &x, &y).unwrap().n, 5);
        assert_eq!(fit(TrendKind::Linear, &x, &y).unwrap().n, 5);
        // too few points, equal x, a moving average
        assert!(fit(TrendKind::Linear, &[1.0], &[1.0]).is_none());
        assert!(fit(TrendKind::Linear, &[2.0, 2.0, 2.0], &[1.0, 2.0, 3.0]).is_none());
        assert!(fit(TrendKind::Polynomial { order: 3 }, &[1.0, 2.0, 3.0], &[1.0, 2.0, 3.0]).is_none());
        assert!(fit(TrendKind::MovingAverage { window: 2 }, &x, &y).is_none());
    }

    #[test]
    fn moving_average_is_trailing_over_sorted_x() {
        let ma = moving_average(&X, &Y, 3);
        let want = [
            2.7333333333333,
            3.4666666666667,
            4.9333333333333,
            6.3666666666667,
            8.5,
            10.2333333333333,
            12.8666666666667,
            15.8666666666667,
            20.1,
            25.0666666666667,
        ];
        assert_eq!(ma.len(), 10);
        for (p, w) in ma.iter().zip(want) {
            assert!((p.1 - w).abs() < 1e-9);
        }
        assert_eq!(ma[0].0, 1.7);
        // unsorted input gives the same result; NaN is dropped
        let xs = [3.0, 1.0, f64::NAN, 2.0];
        let ys = [30.0, 10.0, 99.0, 20.0];
        assert_eq!(moving_average(&xs, &ys, 2), vec![(2.0, 15.0), (3.0, 25.0)]);
        assert!(moving_average(&xs, &ys, 4).is_empty());
    }

    #[test]
    fn equations_and_numbers() {
        assert_eq!(sig_str(1.23456, 4), "1.235");
        assert_eq!(sig_str(0.56, 4), "0.56");
        assert_eq!(sig_str(1234567.0, 4), "1.235\u{d7}10\\+(6)");
        assert_eq!(sig_str(0.0000123456, 4), "1.235\u{d7}10\\+(-5)");
        assert_eq!(sig_str(100.0, 4), "100");
        assert_eq!(fit(TrendKind::Linear, &X, &Y).unwrap().equation(4), "y = 3.227x - 2.335");
        assert_eq!(
            fit(TrendKind::Polynomial { order: 3 }, &X, &Y).unwrap().equation(4),
            "y = 0.001987x\\+(3) + 0.2257x\\+(2) + 0.9278x + 1.369"
        );
        assert_eq!(fit(TrendKind::Power, &X, &Y).unwrap().equation(4), "y = 2.566x\\+(0.9951)");
        assert_eq!(fit(TrendKind::Exponential, &X, &Y).unwrap().equation(4), "y = 2.12e\\+(0.3152x)");
        assert_eq!(fit(TrendKind::Logarithmic, &X, &Y).unwrap().equation(4), "y = 8.888ln(x) + 1.167");
    }

    #[test]
    fn kind_names_round_trip() {
        for k in [
            TrendKind::Linear,
            TrendKind::Polynomial { order: 4 },
            TrendKind::Power,
            TrendKind::Logarithmic,
            TrendKind::Exponential,
            TrendKind::MovingAverage { window: 7 },
        ] {
            assert_eq!(TrendKind::parse(&k.name()), Ok(k));
        }
        assert_eq!(TrendKind::parse("poly"), Ok(TrendKind::Polynomial { order: 2 }));
        assert!(TrendKind::parse("poly:11").is_err());
        assert!(TrendKind::parse("ma:1").is_err());
        assert!(TrendKind::parse("cubic").is_err());
    }

    #[test]
    fn constant_y_has_no_r2_and_a_flat_exact_line() {
        let x: Vec<f64> = (1..=10).map(f64::from).collect();
        for kind in [TrendKind::Linear, TrendKind::Polynomial { order: 3 }, TrendKind::Logarithmic] {
            let f = fit(kind, &x, &[0.3; 10]).unwrap();
            assert_eq!(f.r2, None, "{kind:?}");
            assert_eq!(f.equation(4), "y = 0.3", "{kind:?}");
            for xv in [1.0, 4.5, 10.0] {
                assert!((f.eval(xv) - 0.3).abs() < 1e-15);
            }
        }
        let x7: Vec<f64> = (1..=7).map(|i| f64::from(i) * 0.37).collect();
        let f = fit(TrendKind::Linear, &x7, &[0.7; 7]).unwrap();
        assert_eq!((f.r2, f.equation(4).as_str()), (None, "y = 0.7"));
        let e = fit(TrendKind::Exponential, &x, &[0.3; 10]).unwrap();
        assert_eq!((e.r2, e.equation(4).as_str()), (None, "y = 0.3"));
        let p = fit(TrendKind::Power, &x, &[0.3; 10]).unwrap();
        assert_eq!((p.r2, p.equation(4).as_str()), (None, "y = 0.3"));
        // all zero
        assert_eq!(fit(TrendKind::Linear, &x, &[0.0; 10]).unwrap().equation(4), "y = 0");
        // a real trend keeps its R-squared and slope
        assert!(fit(TrendKind::Linear, &X, &Y).unwrap().r2.is_some());
    }

    #[test]
    fn polynomial_needs_enough_distinct_x() {
        let y = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert!(fit(TrendKind::Polynomial { order: 2 }, &[1.0, 1.0, 1.0, 2.0, 2.0], &y).is_none());
        assert!(fit(TrendKind::Polynomial { order: 2 }, &[1.0, 1.0, 3.0, 2.0, 2.0], &y).is_some());
        assert!(fit(TrendKind::Linear, &[4.0; 5], &y).is_none());
    }

    #[test]
    fn exponential_and_power_are_stable_far_from_the_origin() {
        let x: Vec<f64> = (2000..=2030).map(f64::from).collect();
        let y: Vec<f64> = x.iter().map(|x| (0.5_f64 * (x - 2015.0)).exp()).collect();
        let f = fit(TrendKind::Exponential, &x, &y).unwrap();
        for &xv in &[2000.0, 2010.0, 2015.0, 2030.0] {
            let want = (0.5_f64 * (xv - 2015.0)).exp();
            let got = f.eval(xv);
            assert!(got.is_finite() && (got - want).abs() <= 1e-6 * want, "{xv}: {got} vs {want}");
        }
        let eq = f.equation(4);
        assert_eq!(eq, "y = 1e\\+(0.5(x - 2015))");
        assert!(!eq.contains("NaN") && !eq.contains("inf"));
        // power on a large offset: y = (x / 2015)^40 spans many decades without a finite a
        let yp: Vec<f64> = x.iter().map(|x| (x / 2015.0).powf(300.0)).collect();
        let p = fit(TrendKind::Power, &x, &yp).unwrap();
        let want = (2030.0_f64 / 2015.0).powf(300.0);
        assert!((p.eval(2030.0) - want).abs() <= 1e-6 * want);
        assert!(p.equation(4).starts_with("y = "));
        assert!(!p.equation(4).contains("NaN"));
        // an ordinary fit keeps the plain form
        assert_eq!(fit(TrendKind::Exponential, &X, &Y).unwrap().equation(4), "y = 2.12e\\+(0.3152x)");
    }
}

#[cfg(test)]
mod printed_accuracy_tests {
    use super::*;

    fn years() -> Vec<f64> {
        (1990..=2020).map(f64::from).collect()
    }

    /// y = 1 + 0.5 t + 0.2 t^2 with t = (year - 2005) / 15: an exact quadratic on years far from 0.
    fn quadratic_years() -> Vec<f64> {
        years()
            .iter()
            .map(|x| {
                let t = (x - 2005.0) / 15.0;
                1.0 + 0.5 * t + 0.2 * t * t
            })
            .collect()
    }

    #[test]
    fn years_at_second_order_print_right_and_at_seventh_order_are_refused() {
        let (x, y) = (years(), quadratic_years());
        let f2 = fit(TrendKind::Polynomial { order: 2 }, &x, &y).unwrap();
        assert!(f2.printed_error(&x, 6) <= 1e-3, "{}", f2.printed_error(&x, 6));
        // The intercept at the origin, -3.53111 and 0.000888889 (the exact values 3507.522, ...).
        assert!((f2.coeffs[0] - 3507.522).abs() < 0.01, "{:?}", f2.coeffs);
        assert!((f2.coeffs[1] + 3.531111).abs() < 1e-5, "{:?}", f2.coeffs);
        // Seventh order: the powers of x cancel in the printed coefficients (the Python check: a curve 1.0 off).
        let f7 = fit(TrendKind::Polynomial { order: 7 }, &x, &y).unwrap();
        assert!(f7.printed_error(&x, 6) > 1e-3, "{}", f7.printed_error(&x, 6));
    }

    #[test]
    fn sine_on_years_at_seventh_order_is_refused() {
        let x = years();
        let y: Vec<f64> = x.iter().map(|v| ((v - 2005.0) / 15.0 * 3.0).sin()).collect();
        let f7 = fit(TrendKind::Polynomial { order: 7 }, &x, &y).unwrap();
        assert!(f7.printed_error(&x, 6) > 1e-3);
    }

    #[test]
    fn x_clustered_far_from_its_spread_is_refused_by_the_solve() {
        // Seven points at 1..7 and one at 1e6: the scaled columns nearly coincide, so no digits survive.
        let x: Vec<f64> = (1..=7).map(f64::from).chain([1e6]).collect();
        let y = vec![1.0, 3.0, 2.0, 5.0, 4.0, 7.0, 6.0, 8.0];
        let f = fit(TrendKind::Polynomial { order: 3 }, &x, &y).unwrap();
        assert!(f.printed_error(&x, 6).is_infinite(), "cond {}", f.cond);
    }

    #[test]
    fn flat_data_prints_right_and_cancelling_powers_do_not() {
        let quadratic = TrendKind::Polynomial { order: 2 };
        let x: Vec<f64> = (1..=10).map(f64::from).collect();
        let noise = [0.12, 0.15, 0.11, 0.14, 0.13, 0.12, 0.16, 0.11, 0.14, 0.13];
        let nearly: Vec<f64> = noise.iter().map(|v| 1000.0 + v).collect();
        for y in [vec![1234.5678; 10], vec![1234567.0; 10], vec![0.0; 10], nearly] {
            let f = fit(quadratic, &x, &y).unwrap();
            assert!(f.prints_right(&x, &y, 6), "{:?}", f.coeffs);
        }
        // The same small spread on years: the printed powers cancel and miss by far more than the rounding of Y.
        let far: Vec<f64> = (2011..=2020).map(f64::from).collect();
        let y: Vec<f64> = noise.iter().map(|v| 1.0 + v).collect();
        assert!(!fit(quadratic, &far, &y).unwrap().prints_right(&far, &y, 6));
        // Years at seventh order stay refused, at second order accepted; ill-conditioned X and other kinds never.
        let (x, y) = (years(), quadratic_years());
        assert!(fit(quadratic, &x, &y).unwrap().prints_right(&x, &y, 6));
        assert!(!fit(TrendKind::Polynomial { order: 7 }, &x, &y).unwrap().prints_right(&x, &y, 6));
        assert!(!fit(TrendKind::Exponential, &x, &y).unwrap().prints_right(&x, &y, 6));
        let x: Vec<f64> = (1..=7).map(f64::from).chain([1e6]).collect();
        let y = [1.0, 3.0, 2.0, 5.0, 4.0, 7.0, 6.0, 8.0];
        assert!(!fit(TrendKind::Polynomial { order: 3 }, &x, &y).unwrap().prints_right(&x, &y, 6));
    }

    #[test]
    fn a_well_scaled_seventh_order_is_printed_right() {
        let x: Vec<f64> = (0..=40).map(|i| f64::from(i) * 0.25).collect();
        let y: Vec<f64> = x.iter().map(|v| 1.0 - 2.0 * v + 0.5 * v.powi(3) - 0.01 * v.powi(5)).collect();
        let f = fit(TrendKind::Polynomial { order: 7 }, &x, &y).unwrap();
        assert!(f.printed_error(&x, 6) <= 1e-6, "{}", f.printed_error(&x, 6));
        for (c, want) in f.coeffs.iter().zip([1.0, -2.0, 0.0, 0.5, 0.0, -0.01, 0.0, 0.0]) {
            assert!((c - want).abs() < 1e-6, "{:?}", f.coeffs);
        }
        assert!(fit(TrendKind::Linear, &x, &y).unwrap().printed_error(&x, 6).is_finite());
    }
}
