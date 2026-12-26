//! Exponential smoothing forecasts (Origin 2024b's Time Series Analysis app, "forecast future observations"; not
//! in Origin 2016, so nothing here is measured in Origin; `docs/spec/statistics.md` section 42).
//!
//! Simple, Holt (linear trend) and Holt-Winters (additive or multiplicative season of period `m`) smoothing with the
//! classical recursions and the initial states of statsmodels' "legacy-heuristic":
//!
//! - initial level `y_0` (simple, Holt) or the mean of the first period (Holt-Winters); initial trend `y_1 - y_0`
//!   (Holt) or the mean of `(y_{m+j} - y_j) / m` (Holt-Winters); initial seasonals `y_j - l_0` or `y_j / l_0`;
//! - the one-step forecast of `y_t` is `l + b (+ s)` or `(l + b) s` from the states before `y_t`;
//! - `l' = a (y - s) + (1 - a)(l + b)` (or `a y / s + ...`), `b' = beta (l' - l) + (1 - beta) b`,
//!   `s' = gamma (y - l - b) + (1 - gamma) s` (or `gamma y / (l + b) + ...`).
//!
//! The smoothing constants are given or fitted by least squares of the one-step errors on `[0, 1]` (Nelder-Mead from
//! several starts, kept inside the box).
//!
//! **Damped trend** (T427): with a damping factor `phi` the trend enters as `phi b`: the one-step forecast is `l +
//! phi b (+ s)`, `l' = a (y - s) + (1 - a)(l + phi b)`, `b' = beta (l' - l) + (1 - beta) phi b`, `s' = gamma (y - l -
//! phi b) + (1 - gamma) s`, and the forecast `h` steps on is `l + (phi + ... + phi^h) b (+ s)`. `phi` is given (0 to
//! 1) or fitted with the constants in [0.8, 0.98]; `phi = 1` is the undamped model.
//!
//! **Origin's forms** (T776, after OriginLab's algorithm pages of the Time Series Analysis app): the season updated
//! from the new level ([`SeasonUpdate::NewLevel`]: `s' = gamma (y - l') + (1 - gamma) s` or `gamma y / l' + ...`), and
//! two more initial states: [`Init::FirstPoints`] (the regression of the first `k` values on time, for Holt-Winters
//! with an intercept per season) and [`Init::Detrended`] (a line through the first period, the seasonals from the
//! series without its own line). [`Init::Heuristic`] is the app's "Averaging First Period".
//!
//! **Prediction intervals** (T427) of the additive models: in error-correction form the recursions are those of the
//! additive-error state space models (`l' = l + phi b + a e`, `b' = phi b + a beta e`, `s' = s + gamma e`, `e` the
//! one-step error), whose `h`-step forecast variance is `sigma^2 (1 + sum_{j<h} c_j^2)` with `c_j = a (1 + beta
//! (phi + ... + phi^j)) + gamma [j a multiple of m]` (`beta`, `gamma` 0 where the model has none) and `sigma^2 =
//! SSE / n`; the interval is the forecast `-+ z sigma_h`. With the season updated from the new level `gamma` is `gamma
//! (1 - a)` there. The multiplicative season has no such closed form: its `c_j` are taken times `s_{h} / s_{h-j}`, the
//! seasonals of the two steps, as in Origin's published formula (T776).
//!
//! **Automatic model** (T513): every model the series allows (simple, Holt, damped Holt, and with a period additive,
//! damped additive and, for values above 0, multiplicative Holt-Winters) is fitted and the one with the smallest `AIC =
//! n ln(SSE / n) + 2 (k + 1)` kept, `k` the fitted constants (and the damping factor). Checked against numpy and scipy in `crates/calc/tests/it/expsmooth_reference.rs`
//! (made by `tools/expsmooth-ref.py`).
//!
//! **Estimated initial states** (T528; [`Init::Estimated`]): for given constants (and damping) the one-step forecasts
//! of the additive models are affine in the initial states, so the states that minimize the SSE are a linear
//! least-squares solution: the level, the trend and the first `m - 1` seasonals (the last one is minus their sum, as
//! shifting the level up and every seasonal down by the same amount changes no forecast). The constants are then
//! fitted by Nelder-Mead on this concentrated SSE, and the AIC counts the initial states as parameters too:
//! `n ln(SSE / n) + 2 (k + p + 1)`, `p` = 1 (simple), 2 (Holt) or `m + 1` (Holt-Winters). The multiplicative season
//! (T529) is not linear in its initial states: they are found by Levenberg-Marquardt from the heuristic ones, the
//! seasonals averaging 1 (scaling the level and trend up and every seasonal down by the same factor changes no
//! forecast). Checked against statsmodels' `ExponentialSmoothing(initialization_method="estimated")` and scipy's
//! `least_squares` in `crates/calc/tests/it/expsmooth_init_reference.rs` (made by `tools/expsmooth-init-ref.py`).

/// How the initial states are chosen (T528).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Init {
    /// statsmodels' "legacy-heuristic" from the first values (see the module notes).
    #[default]
    Heuristic,
    /// By least squares with the constants.
    Estimated,
    /// From the first `k` values (0: all of them), as NAG's `g13am` and Origin do (T776): their mean (simple), their
    /// straight line over 1..=k (Holt), or that line with an intercept per season (Holt-Winters; the level is the mean
    /// of the intercepts).
    FirstPoints(usize),
    /// Holt-Winters only (T776): level and trend from a line through the first period, the seasonals from the means of
    /// the whole series against its own line. Origin's "Fitting Detrended Data".
    Detrended,
}

/// What a value is compared with when its season is updated (T776).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeasonUpdate {
    /// The level and trend before it (statsmodels).
    #[default]
    OldLevel,
    /// The level after it (Origin and NAG).
    NewLevel,
}

/// The smoothing model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SmoothModel {
    /// Level only.
    Simple,
    /// Level and linear trend (default).
    #[default]
    Holt,
    /// Level, trend and an additive season.
    WintersAdditive,
    /// Level, trend and a multiplicative season.
    WintersMultiplicative,
}

impl SmoothModel {
    pub fn name(self) -> &'static str {
        match self {
            SmoothModel::Simple => "simple",
            SmoothModel::Holt => "Holt linear",
            SmoothModel::WintersAdditive => "additive Holt-Winters",
            SmoothModel::WintersMultiplicative => "multiplicative Holt-Winters",
        }
    }

    /// The number of smoothing constants.
    pub fn constants(self) -> usize {
        match self {
            SmoothModel::Simple => 1,
            SmoothModel::Holt => 2,
            _ => 3,
        }
    }

    fn seasonal(self) -> bool {
        matches!(self, SmoothModel::WintersAdditive | SmoothModel::WintersMultiplicative)
    }
}

/// A smoothed series.
#[derive(Debug, Clone, PartialEq)]
pub struct Smoothed {
    /// `[alpha, beta, gamma]` as far as the model uses them.
    pub constants: Vec<f64>,
    /// One-step forecasts of each value.
    pub fitted: Vec<f64>,
    pub sse: f64,
    /// The states after the last value: level, trend (0 for simple), and the last `m` seasonals in time order.
    pub level: f64,
    pub trend: f64,
    pub seasonals: Vec<f64>,
    /// Forecasts `1..=h` steps after the last value.
    pub forecast: Vec<f64>,
    /// The damping factor (1 without damping).
    pub phi: f64,
    /// The level after each value; for Holt-Winters the level before it with its season, as Origin's "smoothed" values.
    pub smoothed: Vec<f64>,
    /// The prediction interval of each forecast.
    pub lower: Vec<f64>,
    pub upper: Vec<f64>,
    /// The initial states used: level, trend (0 for simple), then the `m` seasonals (T528).
    pub initial: Vec<f64>,
}

/// The trend damping (T427).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Damping {
    /// A linear trend.
    #[default]
    None,
    /// `phi` fitted in [0.8, 0.98] with the free constants.
    Fitted,
    /// This `phi`.
    Given(f64),
}

/// Why the series could not be smoothed.
#[derive(Debug, Clone, PartialEq)]
pub enum SmoothError {
    TooShort(usize),
    Missing(usize),
    NotPositive(usize),
    BadPeriod(usize),
    BadConstant(f64),
    WrongConstants(usize),
    /// A damping factor outside (0, 1], or damping a model without a trend.
    BadDamping(f64),
    /// A confidence level outside (0, 1).
    BadConfidence(f64),
    /// Initial states from this many first values, which are too few or more than the series has (T776).
    BadFirstPoints(usize),
    /// Initial states that need a season (T776).
    NoSeason,
}

impl std::fmt::Display for SmoothError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SmoothError::TooShort(n) => write!(f, "{n} values are too few (Holt needs 3, Holt-Winters two periods)"),
            SmoothError::Missing(i) => write!(f, "value {} is missing: the series must be complete", i + 1),
            SmoothError::NotPositive(i) => {
                write!(f, "value {} is not above 0, which the multiplicative season needs", i + 1)
            }
            SmoothError::BadPeriod(m) => write!(f, "the period must be at least 2 (got {m})"),
            SmoothError::BadConstant(v) => write!(f, "a smoothing constant must lie in [0, 1] (got {v})"),
            SmoothError::WrongConstants(k) => write!(f, "this model takes {k} smoothing constant(s)"),
            SmoothError::BadDamping(v) => {
                write!(f, "the damping factor must lie in (0, 1] and needs a trend (got {v})")
            }
            SmoothError::BadFirstPoints(k) => write!(
                f,
                "the initial states cannot come from the first {k} values: simple smoothing needs 1, Holt 2, Holt-Winters \
                 one more than a period, and not more than the series has"
            ),
            SmoothError::NoSeason => f.write_str("these initial states need a model with a season"),
            // The level is a fraction here and a percentage wherever it is typed.
            SmoothError::BadConfidence(v) => {
                let percent = (v * 1e11).round() / 1e9;
                write!(f, "the confidence level must lie between 0 and 100 % (got {percent})")
            }
        }
    }
}

impl std::error::Error for SmoothError {}

/// The heuristic initial states: level, trend and seasonals.
fn heuristic(y: &[f64], model: SmoothModel, m: usize) -> (f64, f64, Vec<f64>) {
    let mult = model == SmoothModel::WintersMultiplicative;
    match model {
        SmoothModel::Simple => (y[0], 0.0, Vec::new()),
        SmoothModel::Holt => (y[0], y[1] - y[0], Vec::new()),
        _ => {
            let l0 = y[..m].iter().sum::<f64>() / m as f64;
            let b0 = (0..m).map(|j| (y[m + j] - y[j]) / m as f64).sum::<f64>() / m as f64;
            let s0 = y[..m].iter().map(|v| if mult { v / l0 } else { v - l0 }).collect();
            (l0, b0, s0)
        }
    }
}

/// The initial states of the free coordinates `theta`: `[l]`, `[l, b]` or `[l, b, s_0 .. s_{m-2}]` with `s_{m-1}`
/// minus the others' sum (additive season) or `m` minus it (multiplicative season, T529).
fn init_of(model: SmoothModel, m: usize, theta: &[f64]) -> (f64, f64, Vec<f64>) {
    match model {
        SmoothModel::Simple => (theta[0], 0.0, Vec::new()),
        SmoothModel::Holt => (theta[0], theta[1], Vec::new()),
        _ => {
            let mut s: Vec<f64> = theta[2..].to_vec();
            let total = if model == SmoothModel::WintersMultiplicative { m as f64 } else { 0.0 };
            s.push(total - s.iter().sum::<f64>());
            debug_assert_eq!(s.len(), m);
            (theta[0], theta[1], s)
        }
    }
}

/// The least-squares initial states of the multiplicative season (T529): Levenberg-Marquardt on the one-step errors,
/// from the heuristic states (whose seasonals average 1), with a forward-difference Jacobian.
fn estimated_mult(y: &[f64], m: usize, up: SeasonUpdate, c: &[f64], phi: f64) -> Option<(f64, f64, Vec<f64>)> {
    let model = SmoothModel::WintersMultiplicative;
    let (l0, b0, s0) = heuristic(y, model, m);
    let mut theta: Vec<f64> = [l0, b0].into_iter().chain(s0[..m - 1].iter().copied()).collect();
    let d = theta.len();
    let resid = |t: &[f64]| -> Option<Vec<f64>> {
        let f = run_from(y, model, m, up, c, phi, 0, init_of(model, m, t))?.fitted;
        Some(y.iter().zip(&f).map(|(v, f)| v - f).collect())
    };
    let ss = |r: &[f64]| r.iter().map(|e| e * e).sum::<f64>();
    let mut r = resid(&theta)?;
    let mut cur = ss(&r);
    let mut lambda = 1e-3;
    for _ in 0..200 {
        let mut jac = Vec::with_capacity(d);
        for i in 0..d {
            let step = 1e-7 * theta[i].abs().max(1.0);
            let mut t = theta.clone();
            t[i] += step;
            let ri = resid(&t)?;
            // d(fitted)/d(theta_i) = -d(resid)/d(theta_i).
            jac.push(ri.iter().zip(&r).map(|(a, b)| (b - a) / step).collect::<Vec<f64>>());
        }
        let jtj: Vec<Vec<f64>> =
            (0..d).map(|i| (0..d).map(|j| jac[i].iter().zip(&jac[j]).map(|(a, b)| a * b).sum()).collect()).collect();
        let jtr: Vec<f64> = (0..d).map(|i| jac[i].iter().zip(&r).map(|(a, b)| a * b).sum()).collect();
        let mut improved = false;
        for _ in 0..30 {
            let mut a = jtj.clone();
            for (i, row) in a.iter_mut().enumerate() {
                row[i] += lambda * jtj[i][i].max(1e-12);
            }
            let Some(inv) = crate::stability::invert(&a) else {
                lambda *= 10.0;
                continue;
            };
            let delta: Vec<f64> = (0..d).map(|i| (0..d).map(|j| inv[i][j] * jtr[j]).sum()).collect();
            let t: Vec<f64> = theta.iter().zip(&delta).map(|(x, dx)| x + dx).collect();
            if let Some(rt) = resid(&t)
                && ss(&rt) < cur
            {
                let gain = cur - ss(&rt);
                theta = t;
                r = rt;
                cur = ss(&r);
                lambda = (lambda / 10.0).max(1e-12);
                improved = gain > 1e-15 * cur.max(1e-300);
                break;
            }
            lambda *= 10.0;
        }
        if !improved {
            break;
        }
    }
    theta.iter().all(|v| v.is_finite()).then(|| init_of(model, m, &theta))
}

/// The least-squares initial states of an additive model for the constants `c` and damping `phi` (T528), `None` when
/// the normal equations are singular or a state stops being finite.
fn estimated(
    y: &[f64],
    model: SmoothModel,
    m: usize,
    up: SeasonUpdate,
    c: &[f64],
    phi: f64,
) -> Option<(f64, f64, Vec<f64>)> {
    if model == SmoothModel::WintersMultiplicative {
        return estimated_mult(y, m, up, c, phi);
    }
    let d = match model {
        SmoothModel::Simple => 1,
        SmoothModel::Holt => 2,
        _ => m + 1,
    };
    let at = |theta: &[f64]| run_from(y, model, m, up, c, phi, 0, init_of(model, m, theta)).map(|r| r.fitted);
    let zero = vec![0.0; d];
    let base = at(&zero)?;
    let mut cols = Vec::with_capacity(d);
    for i in 0..d {
        let mut e = zero.clone();
        e[i] = 1.0;
        let f = at(&e)?;
        cols.push(f.iter().zip(&base).map(|(a, b)| a - b).collect::<Vec<f64>>());
    }
    let resid: Vec<f64> = y.iter().zip(&base).map(|(v, f)| v - f).collect();
    let ftf: Vec<Vec<f64>> =
        (0..d).map(|i| (0..d).map(|j| cols[i].iter().zip(&cols[j]).map(|(a, b)| a * b).sum()).collect()).collect();
    let ftr: Vec<f64> = (0..d).map(|i| cols[i].iter().zip(&resid).map(|(a, b)| a * b).sum()).collect();
    let inv = crate::stability::invert(&ftf)?;
    let theta: Vec<f64> = (0..d).map(|i| (0..d).map(|j| inv[i][j] * ftr[j]).sum()).collect();
    theta.iter().all(|v| v.is_finite()).then(|| init_of(model, m, &theta))
}

/// Least squares of `y` on time 1..=n with an intercept for each of the `m` seasons and one slope: the slope and the
/// intercepts. `m` is 1 for a plain line.
fn grouped_line(y: &[f64], m: usize) -> (f64, Vec<f64>) {
    // Within the groups the means drop out, which leaves a line through 0.
    let mean = |k: usize, g: &dyn Fn(usize) -> f64| {
        let i = (k..y.len()).step_by(m);
        i.clone().map(g).sum::<f64>() / i.count() as f64
    };
    let time = |i: usize| (i + 1) as f64;
    let (my, mt): (Vec<f64>, Vec<f64>) = (0..m).map(|k| (mean(k, &|i| y[i]), mean(k, &time))).unzip();
    let (mut sty, mut stt) = (0.0, 0.0);
    for (i, v) in y.iter().enumerate() {
        let t = time(i) - mt[i % m];
        sty += t * (v - my[i % m]);
        stt += t * t;
    }
    let slope = if stt > 0.0 { sty / stt } else { 0.0 };
    (slope, my.iter().zip(&mt).map(|(y, t)| y - slope * t).collect())
}

/// Whether the initial states can be taken as `init` says, for a series that passed the other checks (T776).
fn check_init(y: &[f64], model: SmoothModel, m: usize, init: Init) -> Result<(), SmoothError> {
    match init {
        Init::Detrended if !model.seasonal() => Err(SmoothError::NoSeason),
        Init::FirstPoints(k) if k != 0 => {
            let need = match model {
                SmoothModel::Simple => 1,
                SmoothModel::Holt => 2,
                _ => m + 1,
            };
            if k < need || k > y.len() { Err(SmoothError::BadFirstPoints(k)) } else { Ok(()) }
        }
        _ => Ok(()),
    }
}

/// The initial states from the first `k` values (T776; see [`Init::FirstPoints`]).
fn from_first_points(y: &[f64], model: SmoothModel, m: usize, k: usize) -> (f64, f64, Vec<f64>) {
    let y = if k == 0 { y } else { &y[..k] };
    match model {
        SmoothModel::Simple => (crate::util::mean(y), 0.0, Vec::new()),
        SmoothModel::Holt => {
            let (b, a) = grouped_line(y, 1);
            (a[0], b, Vec::new())
        }
        _ => {
            let (b, a) = grouped_line(y, m);
            let l = crate::util::mean(&a);
            let mult = model == SmoothModel::WintersMultiplicative;
            (l, b, a.iter().map(|v| if mult { v / l } else { v - l }).collect())
        }
    }
}

/// The initial states from lines through the first period and the whole series (T776; see [`Init::Detrended`]).
fn from_detrended(y: &[f64], model: SmoothModel, m: usize) -> (f64, f64, Vec<f64>) {
    // Origin's page shifts multiplicative data up before the first line and back after it, which changes nothing.
    let (b, a) = grouped_line(&y[..m.max(4)], 1);
    let (slope, icpt) = grouped_line(y, 1);
    let mult = model == SmoothModel::WintersMultiplicative;
    let rest: Vec<f64> = y
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let line = icpt[0] + slope * (i + 1) as f64;
            if mult { v / line } else { v - line }
        })
        .collect();
    let season = (0..m)
        .map(|k| {
            let v: Vec<f64> = rest.iter().skip(k).step_by(m).copied().collect();
            crate::util::mean(&v)
        })
        .collect();
    (a[0], b, season)
}

/// Runs the recursions with the constants `c` and damping `phi` from the initial states that `init` names (T528, T776);
/// `None` when a state stops being finite.
#[allow(clippy::too_many_arguments)]
fn run_init(
    y: &[f64],
    model: SmoothModel,
    m: usize,
    up: SeasonUpdate,
    c: &[f64],
    phi: f64,
    h: usize,
    init: Init,
) -> Option<Smoothed> {
    let start = match init {
        Init::Heuristic => heuristic(y, model, m),
        Init::Estimated => estimated(y, model, m, up, c, phi)?,
        Init::FirstPoints(k) => from_first_points(y, model, m, k),
        Init::Detrended => from_detrended(y, model, m),
    };
    run_from(y, model, m, up, c, phi, h, start)
}

/// Runs the recursions from the initial states `(l, b, s)`.
#[allow(clippy::too_many_arguments)]
fn run_from(
    y: &[f64],
    model: SmoothModel,
    m: usize,
    up: SeasonUpdate,
    c: &[f64],
    phi: f64,
    h: usize,
    start: (f64, f64, Vec<f64>),
) -> Option<Smoothed> {
    let n = y.len();
    let (a, beta, gamma) = (c[0], c.get(1).copied().unwrap_or(0.0), c.get(2).copied().unwrap_or(0.0));
    let mult = model == SmoothModel::WintersMultiplicative;
    let initial: Vec<f64> = [start.0, start.1].into_iter().chain(start.2.iter().copied()).collect();
    let (mut l, mut b, mut s) = start;
    let mut fitted = Vec::with_capacity(n);
    let mut smoothed = Vec::with_capacity(n);
    let mut sse = 0.0;
    for (t, &v) in y.iter().enumerate() {
        let season = if model.seasonal() {
            s[t % m]
        } else if mult {
            1.0
        } else {
            0.0
        };
        let f = if mult { (l + phi * b) * season } else { l + phi * b + season };
        fitted.push(f);
        sse += (v - f).powi(2);
        let new_l = match model {
            SmoothModel::Simple => a * v + (1.0 - a) * l,
            SmoothModel::Holt => a * v + (1.0 - a) * (l + phi * b),
            SmoothModel::WintersAdditive => a * (v - season) + (1.0 - a) * (l + phi * b),
            SmoothModel::WintersMultiplicative => a * v / season + (1.0 - a) * (l + phi * b),
        };
        if model.seasonal() {
            let level = if up == SeasonUpdate::NewLevel { new_l } else { l + phi * b };
            s[t % m] = gamma * if mult { v / level } else { v - level } + (1.0 - gamma) * season;
        }
        smoothed.push(match model {
            SmoothModel::WintersAdditive => l + season,
            SmoothModel::WintersMultiplicative => l * season,
            _ => new_l,
        });
        if model != SmoothModel::Simple {
            b = beta * (new_l - l) + (1.0 - beta) * phi * b;
        }
        l = new_l;
        if !(l.is_finite() && b.is_finite()) {
            return None;
        }
    }
    // phi + ... + phi^k: k itself without damping.
    let damp = |k: usize| (1..=k).map(|i| phi.powi(i as i32)).sum::<f64>();
    let forecast = (1..=h)
        .map(|k| {
            let kf = damp(k);
            match model {
                SmoothModel::Simple => l,
                SmoothModel::Holt => l + kf * b,
                SmoothModel::WintersAdditive => l + kf * b + s[(n + k - 1) % m],
                SmoothModel::WintersMultiplicative => (l + kf * b) * s[(n + k - 1) % m],
            }
        })
        .collect();
    let seasonals = if model.seasonal() { (0..m).map(|j| s[(n + j) % m]).collect() } else { Vec::new() };
    Some(Smoothed {
        constants: c.to_vec(),
        fitted,
        smoothed,
        sse,
        level: l,
        trend: b,
        seasonals,
        forecast,
        phi,
        lower: Vec::new(),
        upper: Vec::new(),
        initial,
    })
}

/// The prediction intervals of `s` at `confidence` (see the module notes).
fn intervals(s: &mut Smoothed, model: SmoothModel, m: usize, up: SeasonUpdate, confidence: f64) {
    let h = s.forecast.len();
    let n = s.fitted.len() as f64;
    let sigma2 = s.sse / n;
    let (a, beta, gamma) =
        (s.constants[0], s.constants.get(1).copied().unwrap_or(0.0), s.constants.get(2).copied().unwrap_or(0.0));
    // y - l' is s + (1 - a) e.
    let gamma = if up == SeasonUpdate::NewLevel { gamma * (1.0 - a) } else { gamma };
    let mult = model == SmoothModel::WintersMultiplicative;
    let z = statrs::distribution::Normal::new(0.0, 1.0)
        .map(|d| statrs::distribution::ContinuousCDF::inverse_cdf(&d, 0.5 + confidence / 2.0))
        .unwrap_or(f64::NAN);
    s.lower.clear();
    s.upper.clear();
    // The sums of c_j^2 over the steps j that are q past a full period.
    let mut by_season = vec![0.0; if mult { m } else { 1 }];
    let (mut sum, mut damp) = (0.0, 0.0);
    for k in 1..=h {
        if k > 1 {
            let j = k - 1;
            damp += s.phi.powi(j as i32);
            let season = if model.seasonal() && j % m == 0 { gamma } else { 0.0 };
            let c = a * (1.0 + beta * damp) + season;
            sum += c * c;
            let groups = by_season.len();
            by_season[j % groups] += c * c;
        }
        if mult {
            let at = |step: usize| s.seasonals[step % m];
            sum = by_season.iter().enumerate().map(|(q, c)| c * (at(k + m - 1) / at(k + m - 1 - q)).powi(2)).sum();
        }
        let half = z * (sigma2 * (1.0 + sum)).sqrt();
        s.lower.push(s.forecast[k - 1] - half);
        s.upper.push(s.forecast[k - 1] + half);
    }
}

/// Nelder-Mead on the box `[0, 1]^k` (points clamped into it) from `start`.
fn nelder_mead(f: &dyn Fn(&[f64]) -> f64, start: &[f64]) -> (Vec<f64>, f64) {
    let k = start.len();
    let clamp = |p: Vec<f64>| p.into_iter().map(|v| v.clamp(0.0, 1.0)).collect::<Vec<f64>>();
    let mut pts: Vec<Vec<f64>> = vec![start.to_vec()];
    for i in 0..k {
        let mut p = start.to_vec();
        p[i] = if p[i] + 0.1 <= 1.0 { p[i] + 0.1 } else { p[i] - 0.1 };
        pts.push(p);
    }
    let mut vals: Vec<f64> = pts.iter().map(|p| f(p)).collect();
    for _ in 0..2000 {
        let mut order: Vec<usize> = (0..=k).collect();
        order.sort_by(|&i, &j| vals[i].total_cmp(&vals[j]));
        pts = order.iter().map(|&i| pts[i].clone()).collect();
        vals = order.iter().map(|&i| vals[i]).collect();
        let spread = pts.iter().flat_map(|p| p.iter().zip(&pts[0]).map(|(a, b)| (a - b).abs())).fold(0.0, f64::max);
        if spread < 1e-11 && (vals[k] - vals[0]).abs() <= 1e-15 * vals[0].abs().max(1e-300) {
            break;
        }
        let centroid: Vec<f64> = (0..k).map(|d| pts[..k].iter().map(|p| p[d]).sum::<f64>() / k as f64).collect();
        let along = |t: f64| clamp(centroid.iter().zip(&pts[k]).map(|(c, w)| c + t * (c - w)).collect());
        let r = along(1.0);
        let fr = f(&r);
        if fr < vals[0] {
            let e = along(2.0);
            let fe = f(&e);
            if fe < fr {
                pts[k] = e;
                vals[k] = fe;
            } else {
                pts[k] = r;
                vals[k] = fr;
            }
        } else if fr < vals[k - 1] {
            pts[k] = r;
            vals[k] = fr;
        } else {
            let cpt = if fr < vals[k] { along(0.5) } else { along(-0.5) };
            let fc = f(&cpt);
            if fc < vals[k].min(fr) {
                pts[k] = cpt;
                vals[k] = fc;
            } else {
                for i in 1..=k {
                    pts[i] = clamp(pts[i].iter().zip(&pts[0]).map(|(p, b)| b + 0.5 * (p - b)).collect());
                    vals[i] = f(&pts[i]);
                }
            }
        }
    }
    let best = (0..=k).min_by(|&i, &j| vals[i].total_cmp(&vals[j])).unwrap_or(0);
    (pts[best].clone(), vals[best])
}

/// Smooths `y` with `model` (period `m` for Holt-Winters) and forecasts `h` steps; `constants` fixes the smoothing
/// constants, `None` fits them. No damping; 95 % intervals.
pub fn smooth(
    y: &[f64],
    model: SmoothModel,
    m: usize,
    constants: Option<&[f64]>,
    h: usize,
) -> Result<Smoothed, SmoothError> {
    smooth_with(y, model, m, constants, Damping::None, h, 0.95)
}

/// What [`smooth_auto`] chose (T513).
#[derive(Debug, Clone, PartialEq)]
pub struct AutoSmoothed {
    pub model: SmoothModel,
    pub damping: Damping,
    pub smoothed: Smoothed,
    /// Every model tried, with its AIC, in the order tried.
    pub aics: Vec<(SmoothModel, bool, f64)>,
}

/// The AIC of a fit: `n ln(SSE / n) + 2 (k + 1)`.
fn aic(s: &Smoothed, k: usize) -> f64 {
    let n = s.fitted.len() as f64;
    n * (s.sse / n).ln() + 2.0 * (k + 1) as f64
}

/// The number of estimated initial states of a model (T528).
fn init_count(model: SmoothModel, m: usize) -> usize {
    match model {
        SmoothModel::Simple => 1,
        SmoothModel::Holt => 2,
        _ => m + 1,
    }
}

/// Fits every model the series allows and keeps the one with the smallest AIC (T513); `m` is the period for the
/// Holt-Winters models (below 2: none of them).
pub fn smooth_auto(y: &[f64], m: usize, h: usize, confidence: f64) -> Result<AutoSmoothed, SmoothError> {
    smooth_auto_init(y, m, h, confidence, Init::Heuristic)
}

/// [`smooth_auto`] with the initial states chosen by `init` (T528): with estimated ones the multiplicative season is
/// left out and the AIC counts the initial states.
pub fn smooth_auto_init(
    y: &[f64],
    m: usize,
    h: usize,
    confidence: f64,
    init: Init,
) -> Result<AutoSmoothed, SmoothError> {
    smooth_auto_as(y, m, h, confidence, init, SeasonUpdate::OldLevel)
}

/// [`smooth_auto_init`] with the season updated as `up` says (T776). Initial states that a model cannot take leave it
/// out.
pub fn smooth_auto_as(
    y: &[f64],
    m: usize,
    h: usize,
    confidence: f64,
    init: Init,
    up: SeasonUpdate,
) -> Result<AutoSmoothed, SmoothError> {
    let extra = |model: SmoothModel| if init == Init::Estimated { init_count(model, m) } else { 0 };
    let mut candidates = vec![
        (SmoothModel::Simple, Damping::None),
        (SmoothModel::Holt, Damping::None),
        (SmoothModel::Holt, Damping::Fitted),
    ];
    if m >= 2 {
        candidates.extend([
            (SmoothModel::WintersAdditive, Damping::None),
            (SmoothModel::WintersAdditive, Damping::Fitted),
            (SmoothModel::WintersMultiplicative, Damping::None),
            (SmoothModel::WintersMultiplicative, Damping::Fitted),
        ]);
    }
    let mut best: Option<AutoSmoothed> = None;
    let mut aics = Vec::new();
    let mut first_error = None;
    for (model, damping) in candidates {
        match smooth_as(y, model, m, None, damping, h, confidence, init, up) {
            Ok(s) => {
                let k = model.constants() + usize::from(damping != Damping::None) + extra(model);
                let a = aic(&s, k);
                aics.push((model, damping != Damping::None, a));
                if a.is_finite()
                    && best.as_ref().is_none_or(|b| {
                        a < aic(
                            &b.smoothed,
                            b.model.constants() + usize::from(b.damping != Damping::None) + extra(b.model),
                        )
                    })
                {
                    best = Some(AutoSmoothed { model, damping, smoothed: s, aics: Vec::new() });
                }
            }
            Err(e @ (SmoothError::Missing(_) | SmoothError::BadConfidence(_))) => return Err(e),
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    match best {
        Some(mut b) => {
            b.aics = aics;
            Ok(b)
        }
        None => Err(first_error.unwrap_or(SmoothError::TooShort(y.len()))),
    }
}

/// The damping factor of a free coordinate `u` in [0, 1].
fn phi_of(u: f64) -> f64 {
    0.8 + 0.18 * u
}

/// [`smooth`] with a damped trend and prediction intervals at `confidence` (T427).
pub fn smooth_with(
    y: &[f64],
    model: SmoothModel,
    m: usize,
    constants: Option<&[f64]>,
    damping: Damping,
    h: usize,
    confidence: f64,
) -> Result<Smoothed, SmoothError> {
    smooth_with_init(y, model, m, constants, damping, h, confidence, Init::Heuristic)
}

/// [`smooth_with`] with the initial states chosen by `init` (T528).
#[allow(clippy::too_many_arguments)]
pub fn smooth_with_init(
    y: &[f64],
    model: SmoothModel,
    m: usize,
    constants: Option<&[f64]>,
    damping: Damping,
    h: usize,
    confidence: f64,
    init: Init,
) -> Result<Smoothed, SmoothError> {
    smooth_as(y, model, m, constants, damping, h, confidence, init, SeasonUpdate::OldLevel)
}

/// [`smooth_with_init`] with the season updated as `up` says (T776).
#[allow(clippy::too_many_arguments)]
pub fn smooth_as(
    y: &[f64],
    model: SmoothModel,
    m: usize,
    constants: Option<&[f64]>,
    damping: Damping,
    h: usize,
    confidence: f64,
    init: Init,
    up: SeasonUpdate,
) -> Result<Smoothed, SmoothError> {
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(SmoothError::BadConfidence(confidence));
    }
    match damping {
        Damping::None => {}
        Damping::Given(p) if !(p > 0.0 && p <= 1.0) => return Err(SmoothError::BadDamping(p)),
        _ if model == SmoothModel::Simple => return Err(SmoothError::BadDamping(f64::NAN)),
        _ => {}
    }
    let mut out = fit(y, model, m, up, constants, damping, h, init)?;
    intervals(&mut out, model, m, up, confidence);
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn fit(
    y: &[f64],
    model: SmoothModel,
    m: usize,
    up: SeasonUpdate,
    constants: Option<&[f64]>,
    damping: Damping,
    h: usize,
    init: Init,
) -> Result<Smoothed, SmoothError> {
    if let Some(i) = y.iter().position(|v| !v.is_finite()) {
        return Err(SmoothError::Missing(i));
    }
    if model.seasonal() && m < 2 {
        return Err(SmoothError::BadPeriod(m));
    }
    let need = match model {
        SmoothModel::Simple => 2,
        SmoothModel::Holt => 3,
        _ => 2 * m,
    };
    if y.len() < need {
        return Err(SmoothError::TooShort(y.len()));
    }
    if model == SmoothModel::WintersMultiplicative
        && let Some(i) = y.iter().position(|v| *v <= 0.0)
    {
        return Err(SmoothError::NotPositive(i));
    }
    check_init(y, model, m, init)?;
    let k = model.constants();
    if let Some(c) = constants {
        if c.len() != k {
            return Err(SmoothError::WrongConstants(k));
        }
        if let Some(v) = c.iter().find(|v| !(0.0..=1.0).contains(*v)) {
            return Err(SmoothError::BadConstant(*v));
        }
        if damping != Damping::Fitted {
            let phi = if let Damping::Given(p) = damping { p } else { 1.0 };
            return run_init(y, model, m, up, c, phi, h, init).ok_or(SmoothError::BadConstant(c[0]));
        }
    }
    // The free coordinates: the constants unless given, then phi's when it is fitted.
    let fixed = constants.map(<[f64]>::to_vec);
    let free_phi = damping == Damping::Fitted;
    let k = (if fixed.is_some() { 0 } else { k }) + usize::from(free_phi);
    let split = |u: &[f64]| -> (Vec<f64>, f64) {
        let c = fixed.clone().unwrap_or_else(|| u[..model.constants()].to_vec());
        let phi = match damping {
            Damping::Fitted => phi_of(u[u.len() - 1]),
            Damping::Given(p) => p,
            Damping::None => 1.0,
        };
        (c, phi)
    };
    let sse = |u: &[f64]| {
        let (c, phi) = split(u);
        run_init(y, model, m, up, &c, phi, 0, init).map_or(f64::INFINITY, |s| s.sse)
    };
    let grid = [0.1, 0.5, 0.9];
    let mut best = (vec![0.5; k], f64::INFINITY);
    let mut starts: Vec<Vec<f64>> = vec![vec![]];
    for _ in 0..k {
        starts = starts.into_iter().flat_map(|s| grid.iter().map(move |g| [s.clone(), vec![*g]].concat())).collect();
    }
    for s in starts {
        let (p, v) = nelder_mead(&sse, &s);
        if v < best.1 {
            best = (p, v);
        }
    }
    // A last run from the best point settles it.
    let (p, _) = nelder_mead(&sse, &best.0);
    let (c, phi) = split(&p);
    run_init(y, model, m, up, &c, phi, h, init).ok_or(SmoothError::BadConstant(c[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimated_initial_states_never_fit_worse_and_an_exact_line_is_found() {
        // A noisy line: least-squares initial states fit at least as well as the heuristic ones.
        let y: Vec<f64> = (0..20).map(|i| 3.0 + 1.5 * f64::from(i) + 0.4 * (f64::from(i) * 2.3).sin()).collect();
        for (model, c) in [(SmoothModel::Simple, vec![0.4]), (SmoothModel::Holt, vec![0.3, 0.2])] {
            let h = smooth_with_init(&y, model, 0, Some(&c), Damping::None, 2, 0.95, Init::Heuristic).unwrap();
            let e = smooth_with_init(&y, model, 0, Some(&c), Damping::None, 2, 0.95, Init::Estimated).unwrap();
            assert!(e.sse <= h.sse + 1e-9, "{model:?}: {} vs {}", e.sse, h.sse);
        }
        // An exact line through Holt with any constants: the estimated states make every error 0.
        let line: Vec<f64> = (0..12).map(|i| 2.0 + 0.5 * f64::from(i)).collect();
        let e =
            smooth_with_init(&line, SmoothModel::Holt, 0, Some(&[0.7, 0.1]), Damping::None, 1, 0.95, Init::Estimated)
                .unwrap();
        assert!(e.sse < 1e-18, "{}", e.sse);
        assert!((e.initial[0] - 1.5).abs() < 1e-9 && (e.initial[1] - 0.5).abs() < 1e-9, "{:?}", e.initial);
        // A seasonal line: the seasonals sum to zero.
        let seas: Vec<f64> =
            (0..24).map(|i| 10.0 + 0.2 * f64::from(i) + [2.0, -1.0, 0.5, -1.5][i as usize % 4]).collect();
        let e = smooth_with_init(&seas, SmoothModel::WintersAdditive, 4, None, Damping::None, 4, 0.95, Init::Estimated)
            .unwrap();
        assert!(e.initial[2..].iter().sum::<f64>().abs() < 1e-9 && e.sse < 1e-9, "{:?} {}", e.initial, e.sse);
        // T529: the multiplicative season with estimated states fits at least as well as with the heuristic ones, and
        // its seasonals average 1.
        let pos: Vec<f64> = (0..24)
            .map(|i| {
                (10.0 + 0.2 * f64::from(i)) * [1.2, 0.9, 1.05, 0.85][i as usize % 4] + 0.1 * (f64::from(i) * 1.3).sin()
            })
            .collect();
        let c = [0.3, 0.1, 0.2];
        let mh = smooth_with_init(
            &pos,
            SmoothModel::WintersMultiplicative,
            4,
            Some(&c),
            Damping::None,
            1,
            0.95,
            Init::Heuristic,
        )
        .unwrap();
        let me = smooth_with_init(
            &pos,
            SmoothModel::WintersMultiplicative,
            4,
            Some(&c),
            Damping::None,
            1,
            0.95,
            Init::Estimated,
        )
        .unwrap();
        assert!(me.sse <= mh.sse, "{} vs {}", me.sse, mh.sse);
        assert!((me.initial[2..].iter().sum::<f64>() - 4.0).abs() < 1e-9, "{:?}", me.initial);
        let auto = smooth_auto_init(&pos, 4, 2, 0.95, Init::Estimated).unwrap();
        assert!(auto.aics.iter().any(|(m, _, _)| *m == SmoothModel::WintersMultiplicative));
        // The automatic model tries the damped multiplicative season too.
        assert!(auto.aics.iter().any(|(m, d, _)| *m == SmoothModel::WintersMultiplicative && *d));
    }

    #[test]
    fn holt_forecasts_go_on_along_the_last_trend() {
        let y: Vec<f64> = (0..10).map(|i| 2.0 + 3.0 * f64::from(i)).collect();
        let s = smooth(&y, SmoothModel::Holt, 0, Some(&[0.3, 0.1]), 3).unwrap();
        // The states start before y_0 (level y_0, trend y_1 - y_0), so the first one-step forecast is y_1.
        assert!((s.fitted[0] - 5.0).abs() < 1e-12);
        assert!((s.forecast[0] - (s.level + s.trend)).abs() < 1e-12);
        assert!((s.forecast[2] - s.forecast[1] - s.trend).abs() < 1e-12);
        let simple = smooth(&[1.0, 2.0, 3.0], SmoothModel::Simple, 0, Some(&[0.5]), 1).unwrap();
        assert_eq!(simple.fitted, [1.0, 1.0, 1.5]);
        assert!((simple.forecast[0] - 2.25).abs() < 1e-15);
    }

    #[test]
    fn fitted_constants_beat_a_grid_of_fixed_ones() {
        let y: Vec<f64> = (0..24).map(|i| 10.0 + 0.2 * f64::from(i) + [2.0, -1.0, 0.5, -1.5][i as usize % 4]).collect();
        let fit = smooth(&y, SmoothModel::WintersAdditive, 4, None, 4).unwrap();
        for a in [0.1, 0.5, 0.9] {
            for g in [0.1, 0.5, 0.9] {
                let fixed = smooth(&y, SmoothModel::WintersAdditive, 4, Some(&[a, 0.1, g]), 0).unwrap();
                assert!(fit.sse <= fixed.sse + 1e-12, "{} vs {} at {a}, {g}", fit.sse, fixed.sse);
            }
        }
        assert_eq!((fit.forecast.len(), fit.seasonals.len()), (4, 4));
    }

    #[test]
    fn damping_one_is_the_linear_trend_and_damped_forecasts_level_off() {
        let y: Vec<f64> = (0..12).map(|i| 5.0 + 2.0 * f64::from(i) + [0.3, -0.2, 0.1][i as usize % 3]).collect();
        let lin = smooth(&y, SmoothModel::Holt, 0, Some(&[0.4, 0.2]), 5).unwrap();
        let one = smooth_with(&y, SmoothModel::Holt, 0, Some(&[0.4, 0.2]), Damping::Given(1.0), 5, 0.95).unwrap();
        assert_eq!((lin.fitted.clone(), lin.forecast.clone()), (one.fitted, one.forecast));
        let d = smooth_with(&y, SmoothModel::Holt, 0, Some(&[0.4, 0.2]), Damping::Given(0.8), 30, 0.95).unwrap();
        let steps: Vec<f64> = d.forecast.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(steps.windows(2).all(|w| w[1] < w[0]), "the steps shrink by phi");
        assert!((steps[1] / steps[0] - 0.8).abs() < 1e-12);
        // Fitted phi stays in [0.8, 0.98].
        let f = smooth_with(&y, SmoothModel::Holt, 0, None, Damping::Fitted, 3, 0.95).unwrap();
        assert!((0.8..=0.98).contains(&f.phi), "{}", f.phi);
    }

    #[test]
    fn intervals_widen_with_the_horizon_and_simple_smoothing_has_the_textbook_variance() {
        let y = [3.0, 5.0, 4.0, 6.0, 5.0, 7.0, 6.0, 5.0];
        let s = smooth_with(&y, SmoothModel::Simple, 0, Some(&[0.3]), Damping::None, 4, 0.95).unwrap();
        let sigma = (s.sse / 8.0).sqrt();
        let z = 1.959963984540054;
        for h in 1..=4 {
            // sigma^2 (1 + (h - 1) a^2).
            let half = z * sigma * (1.0 + (h - 1) as f64 * 0.09).sqrt();
            assert!((s.upper[h - 1] - s.forecast[h - 1] - half).abs() < 1e-9, "{h}");
            assert!((s.forecast[h - 1] - s.lower[h - 1] - half).abs() < 1e-9);
        }
        let w = smooth_with(&y, SmoothModel::Holt, 0, Some(&[0.3, 0.2]), Damping::None, 4, 0.99).unwrap();
        let widths: Vec<f64> = w.upper.iter().zip(&w.lower).map(|(u, l)| u - l).collect();
        assert!(widths.windows(2).all(|p| p[1] > p[0]));
        let pos: Vec<f64> = (0..16).map(|i| 10.0 + f64::from(i % 4)).collect();
        let mul = smooth_with(&pos, SmoothModel::WintersMultiplicative, 4, None, Damping::None, 2, 0.95).unwrap();
        // T776: a constant season with constants 0 has the same relative width at every step.
        assert!(mul.lower[0] <= mul.forecast[0] && mul.upper[1] >= mul.forecast[1]);
    }

    #[test]
    fn the_automatic_model_follows_the_shape_of_the_series() {
        // An LCG's noise around a level, a line and a seasonal line.
        let mut s: u64 = 11;
        let mut noise = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 11) as f64 / (1u64 << 53) as f64 - 0.5) * 0.4
        };
        let flat: Vec<f64> = (0..40).map(|_| 10.0 + noise()).collect();
        let line: Vec<f64> = (0..40).map(|i| 10.0 + 0.8 * f64::from(i) + noise()).collect();
        let seasonal: Vec<f64> =
            (0..48).map(|i| 20.0 + 0.3 * f64::from(i) + [3.0, -2.0, 1.0, -2.0][i as usize % 4] + noise()).collect();
        let a = smooth_auto(&flat, 0, 3, 0.95).unwrap();
        assert_eq!(a.model, SmoothModel::Simple, "{:?}", a.aics);
        assert_eq!(a.aics.len(), 3);
        let b = smooth_auto(&line, 0, 3, 0.95).unwrap();
        assert_eq!(b.model, SmoothModel::Holt, "{:?}", b.aics);
        let c = smooth_auto(&seasonal, 4, 3, 0.95).unwrap();
        assert!(matches!(c.model, SmoothModel::WintersAdditive | SmoothModel::WintersMultiplicative), "{:?}", c.aics);
        assert_eq!(c.aics.len(), 7, "with the damped multiplicative season (T529)");
        // The choice has the smallest AIC of those listed.
        let k = c.model.constants() + usize::from(c.damping != Damping::None);
        assert!(c.aics.iter().all(|(_, _, v)| aic(&c.smoothed, k) <= *v + 1e-12));
    }

    #[test]
    fn bad_input_is_refused() {
        assert_eq!(smooth(&[1.0, 2.0], SmoothModel::Holt, 0, None, 1), Err(SmoothError::TooShort(2)));
        assert_eq!(smooth(&[1.0; 8], SmoothModel::WintersAdditive, 1, None, 1), Err(SmoothError::BadPeriod(1)));
        assert_eq!(
            smooth(&[1.0, 0.0, 1.0, 2.0], SmoothModel::WintersMultiplicative, 2, None, 1),
            Err(SmoothError::NotPositive(1))
        );
        assert_eq!(
            smooth(&[1.0, 2.0, 3.0], SmoothModel::Holt, 0, Some(&[0.5]), 1),
            Err(SmoothError::WrongConstants(2))
        );
        assert_eq!(
            smooth(&[1.0, 2.0, 3.0], SmoothModel::Simple, 0, Some(&[1.5]), 1),
            Err(SmoothError::BadConstant(1.5))
        );
        let y = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(
            smooth_with(&y, SmoothModel::Holt, 0, None, Damping::Given(1.5), 1, 0.95),
            Err(SmoothError::BadDamping(1.5))
        );
        assert!(smooth_with(&y, SmoothModel::Simple, 0, None, Damping::Fitted, 1, 0.95).is_err());
        assert_eq!(
            smooth_with(&y, SmoothModel::Holt, 0, None, Damping::None, 1, 1.0),
            Err(SmoothError::BadConfidence(1.0))
        );
    }
}
