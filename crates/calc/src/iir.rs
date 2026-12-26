//! IIR filter design and application as Origin's Analysis > Signal Processing > IIR Filter
//! (`dfilter`, OriginPro; `docs/spec/analysis-tools.md` 17). The design chain follows Origin's
//! documentation (an analog low pass prototype, the frequency transform to the response type, the
//! bilinear transform). The filtered signals agree with Origin's for the four methods and responses,
//! one way and forward-backward (case file `dfilter`, order 4), and the designs with `scipy.signal`
//! (`crates/calc/tests/it/scipy_filters.rs`, made by `tools/iir-fir-ref.py`).
//!
//! Documented by Origin: the four methods (Butterworth, Chebyshev I, Chebyshev II, elliptic), the
//! four response types, the order (an integer, or the minimum that meets the pass and stop
//! frequencies), frequencies in Hz (with the sample frequency taken from the X column) or
//! normalized to the Nyquist frequency, a passband ripple (default 1 dB) and a stopband
//! attenuation (default 80 dB), forward-backward filtering (off by default), and the outputs
//! (SOS matrix, zeros, poles and gain, transfer function coefficients).
//!
//! Found from the case file (Origin's documentation does not say):
//!
//! * The bilinear transform pre-warps the frequencies (`tan(pi f / fs)`, as scipy does), and one-way
//!   filtering starts from a zero state (`sosfilt`).
//! * The order of a band pass or band stop filter is its number of poles, twice that of the prototype
//!   ([`IirSpec::order`]; [`iir_filter`] and [`iir_order`] count the prototype, as scipy does).
//! * Forward-backward filtering runs each second-order section forward and backward before the next one,
//!   each time with an odd extension of 6 points at both ends ([`sosfiltfilt_sections`]). The result
//!   depends on the sections: they are paired as scipy's `zpk2sos` does, the pole closest to the unit
//!   circle last.
//!
//! Not measured: orders other than 4 forward-backward and the pairing of more than two sections; the minimum order (scipy's `buttord`, `cheb1ord`, `cheb2ord`, `ellipord`; it gives the
//! orders 13 and 5 of OriginLab's pictures) and an odd order (one section of order 1).
//! Bessel is not offered: Origin's documentation lists four methods and no Bessel.

use std::f64::consts::PI;

use argos_fft::num_complex::Complex;
use serde::{Deserialize, Serialize};

type C = Complex<f64>;

/// Why a filter could not be designed or applied.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterError {
    /// A frequency is missing, out of range or out of order.
    BadFrequency(String),
    /// The order is not usable.
    BadOrder(String),
    /// The passband ripple or the stopband attenuation is not usable.
    BadMagnitude(String),
    /// Forward-backward filtering and the padding need more points.
    TooShort { need: usize, got: usize },
    /// The design produced numbers that are not finite.
    NotFinite,
}

impl std::fmt::Display for FilterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FilterError::BadFrequency(s) | FilterError::BadOrder(s) | FilterError::BadMagnitude(s) => f.write_str(s),
            FilterError::TooShort { need, got } => {
                write!(f, "the filter needs more than {need} points, the signal has {got}")
            }
            FilterError::NotFinite => f.write_str("the filter design gave values that are not finite"),
        }
    }
}

impl std::error::Error for FilterError {}

/// Origin's Response Type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FilterResponse {
    #[default]
    LowPass,
    HighPass,
    BandPass,
    BandStop,
}

impl FilterResponse {
    pub fn is_band(self) -> bool {
        matches!(self, FilterResponse::BandPass | FilterResponse::BandStop)
    }
    pub fn label(self) -> &'static str {
        match self {
            FilterResponse::LowPass => "low pass",
            FilterResponse::HighPass => "high pass",
            FilterResponse::BandPass => "band pass",
            FilterResponse::BandStop => "band stop",
        }
    }
}

/// Origin's Unit of the frequency specification: Hz, or normalized so that 1 is the Nyquist
/// frequency (`f / (fs / 2)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FreqUnit {
    #[default]
    Hz,
    Normalized,
}

/// Origin's Method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum IirMethod {
    #[default]
    Butterworth,
    Chebyshev1,
    Chebyshev2,
    Elliptic,
}

impl IirMethod {
    pub fn label(self) -> &'static str {
        match self {
            IirMethod::Butterworth => "Butterworth",
            IirMethod::Chebyshev1 => "Chebyshev I",
            IirMethod::Chebyshev2 => "Chebyshev II",
            IirMethod::Elliptic => "elliptic",
        }
    }
}

/// The largest order Argos designs (the order of the low pass prototype).
pub const MAX_ORDER: usize = 200;

/// The representations of the designed filter that are written to sheets of their own (the boxes of the
/// dialog's Output Results).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IirOutputs {
    /// SOS Matrix.
    pub sos: bool,
    /// Zeros Poles and Gain.
    pub zpk: bool,
    /// State-Space Form.
    pub state_space: bool,
    /// Coefficients (numerator and denominator of the transfer function).
    pub coefficients: bool,
}

/// The options of the IIR Filter dialog, with the defaults of Origin's `dfilter` (Butterworth, low
/// pass, order 10, ripple 1 dB, attenuation 80 dB, no forward-backward filtering).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IirSpec {
    pub response: FilterResponse,
    pub method: IirMethod,
    /// The filter order, the number of poles (even for the band responses); `None` is Origin's Minimum
    /// (from the pass and stop frequencies).
    pub order: Option<usize>,
    pub unit: FreqUnit,
    /// Sample frequency in Hz (Hz unit only); `None` takes it from the X column.
    pub sample_frequency: Option<f64>,
    /// Cutoff frequency (low and high pass) or the first cutoff (band pass and band stop); a
    /// fixed order only. `None` is a quarter of the Nyquist frequency.
    pub cutoff: Option<f64>,
    /// The second cutoff of the band responses; `None` is three quarters of the Nyquist.
    pub cutoff2: Option<f64>,
    /// Pass and stop frequencies, for the minimum order. `None`: see [`default_pass_stop`].
    pub pass: Option<f64>,
    pub pass2: Option<f64>,
    pub stop: Option<f64>,
    pub stop2: Option<f64>,
    /// Passband ripple in dB (Chebyshev I, elliptic; the passband edge of the minimum order).
    pub passband_ripple: f64,
    /// Stopband attenuation in dB (Chebyshev II, elliptic; the stop edge of the minimum order).
    pub stopband_attenuation: f64,
    /// Forward-Backward Filtering.
    pub forward_backward: bool,
    /// The sheets with the designed filter.
    pub outputs: IirOutputs,
    /// Origin's rules for the order of a band filter, the ends of forward-backward filtering and the automatic
    /// pass and stop frequencies. Files saved before those were known do not name this field; their runs keep the
    /// rules they were made with (the order of the prototype, `sosfiltfilt`, [`old_pass_stop`]).
    #[serde(default = "no")]
    pub origin_rules: bool,
}

fn no() -> bool {
    false
}

impl Default for IirSpec {
    fn default() -> Self {
        IirSpec {
            response: FilterResponse::LowPass,
            method: IirMethod::Butterworth,
            order: Some(10),
            unit: FreqUnit::Hz,
            sample_frequency: None,
            cutoff: None,
            cutoff2: None,
            pass: None,
            pass2: None,
            stop: None,
            stop2: None,
            passband_ripple: 1.0,
            stopband_attenuation: 80.0,
            forward_backward: false,
            outputs: IirOutputs::default(),
            origin_rules: true,
        }
    }
}

/// A designed digital IIR filter.
#[derive(Debug, Clone, PartialEq)]
pub struct IirFilter {
    /// The order of the analog prototype (the filter has this many poles, twice as many for the
    /// band responses).
    pub order: usize,
    /// The cutoff frequencies as used, normalized so that 1 is the Nyquist frequency.
    pub wn: Vec<f64>,
    pub zeros: Vec<C>,
    pub poles: Vec<C>,
    pub gain: f64,
    /// Second-order sections `[b0, b1, b2, 1, a1, a2]`, the gain in the first.
    pub sos: Vec<[f64; 6]>,
}

impl IirFilter {
    /// Numerator and denominator of the transfer function (polynomials in `z^-1`).
    pub fn coefficients(&self) -> (Vec<f64>, Vec<f64>) {
        let b: Vec<f64> = poly(&self.zeros).iter().map(|c| c.re * self.gain).collect();
        let a: Vec<f64> = poly(&self.poles).iter().map(|c| c.re).collect();
        (b, a)
    }

    /// Magnitude of the frequency response at `w` (normalized, 1 is Nyquist).
    pub fn magnitude(&self, w: f64) -> f64 {
        let zinv = C::from_polar(1.0, -PI * w);
        let zinv2 = zinv * zinv;
        let mut h = C::new(1.0, 0.0);
        for s in &self.sos {
            let num = C::new(s[0], 0.0) + zinv * s[1] + zinv2 * s[2];
            let den = C::new(s[3], 0.0) + zinv * s[4] + zinv2 * s[5];
            h = h * num / den;
        }
        h.norm()
    }

    /// Filters `y`: one way (`sosfilt`, zero initial state), or forward and backward (zero phase) as Origin does.
    pub fn apply(&self, y: &[f64], forward_backward: bool) -> Result<Vec<f64>, FilterError> {
        if forward_backward { sosfiltfilt_sections(&self.sos, y) } else { Ok(sosfilt(&self.sos, y, None)) }
    }

    /// The sections with `b0 = 1` in each, and the gain that belongs in front of them.
    pub fn sections_and_gain(&self) -> (Vec<[f64; 6]>, f64) {
        let mut sos = self.sos.clone();
        if let Some(first) = sos.first_mut() {
            for v in first.iter_mut().take(3) {
                *v /= self.gain;
            }
        }
        (sos, self.gain)
    }

    /// The state-space form `[A, B; C, D]`, `m + 1` rows and columns for a filter with `m` poles:
    /// `x(n+1) = A x(n) + B u(n)`, `y(n) = C x(n) + D u(n)`. The form is not unique; this one chains the
    /// second-order sections, each in controller form, which keeps the digits of a high order.
    pub fn state_space(&self) -> Vec<Vec<f64>> {
        // A state is a row over the states before it and the input; `y` is the output of the sections so far.
        let two = |s: &[f64; 6]| !(s[2] == 0.0 && s[5] == 0.0);
        let m = self.sos.iter().map(|s| 1 + usize::from(two(s))).sum::<usize>();
        let mut rows: Vec<Vec<f64>> = Vec::with_capacity(m + 1);
        let mut y = vec![0.0; m + 1];
        y[m] = 1.0;
        for s in &self.sos {
            let (b0, b1, b2, a1, a2) = (s[0], s[1], s[2], s[4], s[5]);
            // An odd order has one section of order 1, with one state.
            let two = two(s);
            let k = rows.len();
            let mut next = y.clone();
            next[k] -= a1;
            if two {
                next[k + 1] -= a2;
            }
            rows.push(next);
            if two {
                let mut shift = vec![0.0; m + 1];
                shift[k] = 1.0;
                rows.push(shift);
            }
            for v in y.iter_mut() {
                *v *= b0;
            }
            y[k] += b1 - a1 * b0;
            if two {
                y[k + 1] += b2 - a2 * b0;
            }
        }
        rows.push(y);
        rows
    }
}

// ---------------------------------------------------------------------------------------------
// Elliptic functions (Landen / AGM, after Cephes), needed by the elliptic prototype and order.

fn agm(mut a: f64, mut b: f64) -> f64 {
    for _ in 0..64 {
        let next = (a + b) / 2.0;
        b = (a * b).sqrt();
        a = next;
        if (a - b).abs() <= 1e-16 * a.abs() {
            break;
        }
    }
    a
}

/// Complete elliptic integral of the first kind, parameter `m < 1`.
pub(crate) fn ellipk(m: f64) -> f64 {
    PI / (2.0 * agm(1.0, (1.0 - m).sqrt()))
}

/// `K(1 - p)`, accurate for small `p`.
fn ellipkm1(p: f64) -> f64 {
    PI / (2.0 * agm(1.0, p.sqrt()))
}

/// Jacobi elliptic functions `(sn, cn, dn)` of real `u`, parameter `0 <= m <= 1`.
fn ellipj(u: f64, m: f64) -> (f64, f64, f64) {
    if m < 1e-9 {
        let (t, b) = (u.sin(), u.cos());
        let ai = 0.25 * m * (u - t * b);
        return (t - ai * b, b + ai * t, 1.0 - 0.5 * m * t * t);
    }
    if m >= 1.0 - 1e-9 {
        let ai = 0.25 * (1.0 - m);
        let b = u.cosh();
        let t = u.tanh();
        let phi = 1.0 / b;
        let twon = b * u.sinh();
        let sn = t + ai * (twon - u) / (b * b);
        let ai2 = ai * t * phi;
        let cn = phi - ai2 * (twon - u);
        let dn = phi + ai2 * (twon + u);
        return (sn, cn, dn);
    }
    let mut a = [0.0f64; 9];
    let mut c = [0.0f64; 9];
    a[0] = 1.0;
    let mut b = (1.0 - m).sqrt();
    c[0] = m.sqrt();
    let mut twon = 1.0;
    let mut i = 0usize;
    while (c[i] / a[i]).abs() > f64::EPSILON && i < 8 {
        let ai = a[i];
        i += 1;
        c[i] = (ai - b) / 2.0;
        let t = (ai * b).sqrt();
        a[i] = (ai + b) / 2.0;
        b = t;
        twon *= 2.0;
    }
    let mut phi = twon * a[i] * u;
    let mut prev = phi;
    while i > 0 {
        let t = c[i] * phi.sin() / a[i];
        prev = phi;
        phi = (t.asin() + phi) / 2.0;
        i -= 1;
    }
    let sn = phi.sin();
    let cn = phi.cos();
    let dnfac = (phi - prev).cos();
    let dn = if dnfac.abs() < 0.1 { (1.0 - m * sn * sn).sqrt() } else { cn / dnfac };
    (sn, cn, dn)
}

/// The parameter `m` of the elliptic function of degree `n` with the complementary `m1`.
fn ellipdeg(n: usize, m1: f64) -> f64 {
    let k1 = ellipk(m1);
    let k1p = ellipkm1(m1);
    let q1 = (-PI * k1p / k1).exp();
    let q = q1.powf(1.0 / n as f64);
    let num: f64 = (0..=7).map(|m| q.powi(m * (m + 1))).sum();
    let den = 1.0 + 2.0 * (1..=8).map(|m| q.powi(m * m)).sum::<f64>();
    16.0 * q * (num / den).powi(4)
}

/// Inverse of the Jacobi `sn` for a complex argument (descending Landen transformation).
fn arc_jac_sn(w: C, m: f64) -> C {
    let k = m.sqrt();
    if k >= 1.0 {
        return w.atanh();
    }
    let mut ks = vec![k];
    for _ in 0..12 {
        let k_ = *ks.last().unwrap();
        if k_ == 0.0 {
            break;
        }
        let kp = (1.0 - k_ * k_).sqrt();
        ks.push((1.0 - kp) / (1.0 + kp));
    }
    let big_k: f64 = ks[1..].iter().map(|k| 1.0 + k).product::<f64>() * PI / 2.0;
    let mut wn = w;
    for pair in ks.windows(2) {
        let (kn, knext) = (pair[0], pair[1]);
        wn = wn * 2.0 / ((1.0 + knext) * (C::new(1.0, 0.0) + (C::new(1.0, 0.0) - wn * wn * (kn * kn)).sqrt()));
    }
    wn.asin() * (2.0 / PI) * big_k
}

// ---------------------------------------------------------------------------------------------
// Analog low pass prototypes (cutoff 1 rad/s), as zeros, poles and gain.

type Zpk = (Vec<C>, Vec<C>, f64);

/// The real part of `prod(num) / prod(den)` without forming either product on its own.
///
/// A running mantissa is kept near one and the powers of two are counted apart, so a high order
/// design (whose products pass 1e308 long before their ratio does) keeps a finite, exact gain. A
/// naive complex division would square the denominator and overflow around 1e154. The result is
/// `0` or infinite only when the true ratio is out of range.
fn ratio_re(num: impl Iterator<Item = C>, den: impl Iterator<Item = C>) -> f64 {
    let mut m = C::new(1.0, 0.0);
    let mut exp: i32 = 0;
    let settle = |m: &mut C, exp: &mut i32| {
        let mag = m.re.abs().max(m.im.abs());
        if mag > 1e100 || (mag < 1e-100 && mag > 0.0) {
            let e = mag.log2().floor() as i32;
            *m *= 2f64.powi(-e);
            *exp += e;
        }
    };
    let mut num = num.fuse();
    let mut den = den.fuse();
    loop {
        let (a, b) = (num.next(), den.next());
        if a.is_none() && b.is_none() {
            break;
        }
        if let Some(a) = a {
            m *= a;
            settle(&mut m, &mut exp);
        }
        if let Some(b) = b {
            m /= b;
            settle(&mut m, &mut exp);
        }
    }
    // 2^exp in two steps, so that an exponent past 1023 is infinite only if the value is.
    let half = exp / 2;
    m.re * 2f64.powi(half) * 2f64.powi(exp - half)
}

fn neg_prod(v: &[C]) -> C {
    v.iter().fold(C::new(1.0, 0.0), |a, b| a * (-b))
}

fn odd_range(n: usize) -> impl Iterator<Item = f64> {
    (0..n).map(move |i| -(n as f64) + 1.0 + 2.0 * i as f64)
}

fn buttap(n: usize) -> Zpk {
    // p = -exp(i pi m / 2n)
    let p = odd_range(n).map(|m| -C::from_polar(1.0, PI * m / (2.0 * n as f64))).collect::<Vec<_>>();
    (vec![], p, 1.0)
}

fn cheb1ap(n: usize, rp: f64) -> Zpk {
    let eps = (10f64.powf(0.1 * rp) - 1.0).sqrt();
    let mu = (1.0 / eps).asinh() / n as f64;
    let p: Vec<C> = odd_range(n)
        .map(|m| {
            let theta = PI * m / (2.0 * n as f64);
            // -sinh(mu + i theta) = -(sinh mu cos theta + i cosh mu sin theta)
            C::new(-mu.sinh() * theta.cos(), -mu.cosh() * theta.sin())
        })
        .collect();
    let mut k = neg_prod(&p).re;
    if n.is_multiple_of(2) {
        k /= (1.0 + eps * eps).sqrt();
    }
    (vec![], p, k)
}

fn cheb2ap(n: usize, rs: f64) -> Zpk {
    let de = 1.0 / (10f64.powf(0.1 * rs) - 1.0).sqrt();
    let mu = (1.0 / de).asinh() / n as f64;
    let nf = n as f64;
    let m: Vec<f64> = if n % 2 == 1 {
        let mut v: Vec<f64> = (0..(n / 2)).map(|i| -nf + 1.0 + 2.0 * i as f64).collect();
        v.extend((0..).map(|i| 2.0 + 2.0 * i as f64).take_while(|&x| x < nf));
        v
    } else {
        odd_range(n).collect()
    };
    let z: Vec<C> = m
        .iter()
        .map(|&m| {
            let s = (m * PI / (2.0 * nf)).sin();
            // conj(i / s) = -i / s, negated: +i / s
            C::new(0.0, 1.0 / s)
        })
        .collect();
    let p: Vec<C> = odd_range(n)
        .map(|m| {
            let theta = PI * m / (2.0 * nf);
            // p = -exp(i theta), then sinh(mu) Re + i cosh(mu) Im, then 1 / p
            let p = C::new(-mu.sinh() * theta.cos(), -mu.cosh() * theta.sin());
            C::new(1.0, 0.0) / p
        })
        .collect();
    let k = ratio_re(p.iter().map(|c| -c), z.iter().map(|c| -c));
    (z, p, k)
}

fn ellipap(n: usize, rp: f64, rs: f64) -> Zpk {
    if n == 1 {
        let p = -(1.0 / (10f64.powf(0.1 * rp) - 1.0)).sqrt();
        return (vec![], vec![C::new(p, 0.0)], p.abs());
    }
    let eps_sq = 10f64.powf(0.1 * rp) - 1.0;
    let eps = eps_sq.sqrt();
    let ck1_sq = eps_sq / (10f64.powf(0.1 * rs) - 1.0);
    let val0 = ellipk(ck1_sq);
    let m = ellipdeg(n, ck1_sq);
    let capk = ellipk(m);
    let nf = n as f64;
    let js: Vec<f64> = (0..).map(|i| (1 - (n % 2) as i64) as f64 + 2.0 * i as f64).take_while(|&j| j < nf).collect();
    let sj: Vec<(f64, f64, f64)> = js.iter().map(|&j| ellipj(j * capk / nf, m)).collect();
    let mut z: Vec<C> =
        sj.iter().filter(|(s, _, _)| s.abs() > 2e-16).map(|&(s, _, _)| C::new(0.0, 1.0 / (m.sqrt() * s))).collect();
    let zc: Vec<C> = z.iter().map(|c| c.conj()).collect();
    z.extend(zc);
    let r = arc_jac_sn(C::new(0.0, 1.0 / eps), ck1_sq).im;
    let v0 = capk * r / (nf * val0);
    let (sv, cv, dv) = ellipj(v0, 1.0 - m);
    let mut p: Vec<C> = sj
        .iter()
        .map(|&(s, c, d)| {
            let den = 1.0 - (d * sv) * (d * sv);
            C::new(-(c * d * sv * cv) / den, -(s * dv) / den)
        })
        .collect();
    if n % 2 == 1 {
        let norm = p.iter().map(|c| c.norm_sqr()).sum::<f64>().sqrt();
        let newp: Vec<C> = p.iter().filter(|c| c.im.abs() > 2e-16 * norm).map(|c| c.conj()).collect();
        p.extend(newp);
    } else {
        let pc: Vec<C> = p.iter().map(|c| c.conj()).collect();
        p.extend(pc);
    }
    let mut k = ratio_re(p.iter().map(|c| -c), z.iter().map(|c| -c));
    if n.is_multiple_of(2) {
        k /= (1.0 + eps_sq).sqrt();
    }
    (z, p, k)
}

// ---------------------------------------------------------------------------------------------
// Frequency transforms (scipy's lp2lp_zpk and friends) and the bilinear transform.

fn lp2lp(z: &[C], p: &[C], k: f64, wo: f64) -> Zpk {
    let degree = p.len() - z.len();
    (z.iter().map(|c| c * wo).collect(), p.iter().map(|c| c * wo).collect(), k * wo.powi(degree as i32))
}

fn lp2hp(z: &[C], p: &[C], k: f64, wo: f64) -> Zpk {
    let degree = p.len() - z.len();
    let mut zh: Vec<C> = z.iter().map(|c| C::new(wo, 0.0) / c).collect();
    let ph: Vec<C> = p.iter().map(|c| C::new(wo, 0.0) / c).collect();
    zh.extend(std::iter::repeat_n(C::new(0.0, 0.0), degree));
    let kh = k * ratio_re(z.iter().map(|c| -c), p.iter().map(|c| -c));
    (zh, ph, kh)
}

fn lp2bp(z: &[C], p: &[C], k: f64, wo: f64, bw: f64) -> Zpk {
    let degree = p.len() - z.len();
    let split = |v: &[C]| -> Vec<C> {
        let lp: Vec<C> = v.iter().map(|c| c * (bw / 2.0)).collect();
        let mut out: Vec<C> = lp.iter().map(|c| *c + (c * c - wo * wo).sqrt()).collect();
        out.extend(lp.iter().map(|c| *c - (c * c - wo * wo).sqrt()));
        out
    };
    let mut zb = split(z);
    zb.extend(std::iter::repeat_n(C::new(0.0, 0.0), degree));
    (zb, split(p), k * bw.powi(degree as i32))
}

fn lp2bs(z: &[C], p: &[C], k: f64, wo: f64, bw: f64) -> Zpk {
    let degree = p.len() - z.len();
    let split = |v: &[C]| -> Vec<C> {
        let hp: Vec<C> = v.iter().map(|c| C::new(bw / 2.0, 0.0) / c).collect();
        let mut out: Vec<C> = hp.iter().map(|c| *c + (c * c - wo * wo).sqrt()).collect();
        out.extend(hp.iter().map(|c| *c - (c * c - wo * wo).sqrt()));
        out
    };
    let mut zb = split(z);
    for _ in 0..degree {
        zb.push(C::new(0.0, wo));
        zb.push(C::new(0.0, -wo));
    }
    let kb = k * ratio_re(z.iter().map(|c| -c), p.iter().map(|c| -c));
    (zb, split(p), kb)
}

/// Bilinear transform with sample frequency `fs` (`s = 2 fs (1 - z^-1) / (1 + z^-1)`).
fn bilinear(z: &[C], p: &[C], k: f64, fs: f64) -> Zpk {
    let degree = p.len() - z.len();
    let fs2 = 2.0 * fs;
    let map = |v: &[C]| -> Vec<C> { v.iter().map(|c| (fs2 + c) / (fs2 - c)).collect() };
    let mut zz = map(z);
    zz.extend(std::iter::repeat_n(C::new(-1.0, 0.0), degree));
    let ratio = ratio_re(z.iter().map(|c| fs2 - c), p.iter().map(|c| fs2 - c));
    (zz, map(p), k * ratio)
}

/// Coefficients (highest power first) of the polynomial with the given roots.
fn poly(roots: &[C]) -> Vec<C> {
    let mut a = vec![C::new(1.0, 0.0)];
    for r in roots {
        let mut next = vec![C::new(0.0, 0.0); a.len() + 1];
        for (i, c) in a.iter().enumerate() {
            next[i] += c;
            next[i + 1] -= c * r;
        }
        a = next;
    }
    a
}

// ---------------------------------------------------------------------------------------------
// Second-order sections.

/// Splits roots into one of each complex conjugate pair (positive imaginary part) and the real ones.
fn cplx_real(v: &[C]) -> (Vec<C>, Vec<f64>) {
    let mut cplx = Vec::new();
    let mut real = Vec::new();
    for c in v {
        if c.im.abs() <= 100.0 * f64::EPSILON * c.norm().max(1e-300) {
            real.push(c.re);
        } else if c.im > 0.0 {
            cplx.push(*c);
        }
    }
    (cplx, real)
}

/// A root of [`zpk2sos`]'s lists: a real one, or the one with positive imaginary part of a conjugate pair.
fn is_real(c: &C) -> bool {
    c.im == 0.0
}

/// The roots as scipy's `_cplxreal` lists them: one of each conjugate pair, then the real ones, each sorted.
fn root_list(v: &[C]) -> Vec<C> {
    let (mut cplx, mut real) = cplx_real(v);
    cplx.sort_by(|a, b| a.re.total_cmp(&b.re).then(a.im.total_cmp(&b.im)));
    real.sort_by(f64::total_cmp);
    cplx.extend(real.into_iter().map(|r| C::new(r, 0.0)));
    cplx
}

/// The first of the roots accepted by `which` with the smallest `cost`.
fn best(list: &[C], which: impl Fn(&C) -> bool, cost: impl Fn(&C) -> f64) -> Option<usize> {
    list.iter().enumerate().filter(|(_, c)| which(c)).min_by(|a, b| cost(a.1).total_cmp(&cost(b.1))).map(|(i, _)| i)
}

/// Pairs the zeros and poles into second-order sections `[b0 b1 b2 1 a1 a2]` as `scipy.signal.zpk2sos`
/// (pairing "nearest" for an even number of roots, "keep_odd" for an odd one): the pole closest to the unit
/// circle goes last, each with the nearest zeros; the gain goes into the first. An odd order leaves one section
/// with a single pole and zero (`b2 = a2 = 0`).
fn zpk2sos(z: &[C], p: &[C], k: f64) -> Vec<[f64; 6]> {
    let mut z = z.to_vec();
    let mut p = p.to_vec();
    while z.len() < p.len() {
        z.push(C::new(0.0, 0.0));
    }
    while p.len() < z.len() {
        p.push(C::new(0.0, 0.0));
    }
    if p.is_empty() {
        return vec![[k, 0.0, 0.0, 1.0, 0.0, 0.0]];
    }
    let mut p = root_list(&p);
    let mut z = root_list(&z);
    let worst = |c: &C| (1.0 - c.norm()).abs();
    let mut sections: Vec<[f64; 6]> = Vec::new();
    while let Some(i) = best(&p, |_| true, worst) {
        let p1 = p.remove(i);
        let near = |c: &C| (c - p1).norm();
        let reals = |list: &[C]| list.iter().filter(|c| is_real(c)).count();
        if is_real(&p1) && reals(&p) == 0 {
            // The last real pole: a section of order 1.
            let z1 = best(&z, is_real, near).map_or(0.0, |i| z.remove(i).re);
            sections.push([1.0, -z1, 0.0, 1.0, -p1.re, 0.0]);
            continue;
        }
        // With one real pole and one real zero left beside as many pairs, this pair must take complex zeros.
        let must_be_complex = !is_real(&p1) && p.len() + 1 == z.len() && reals(&p) == 1 && reals(&z) == 1;
        let (a1, a2) = if is_real(&p1) {
            let p2 = best(&p, is_real, worst).map_or(0.0, |i| p.remove(i).re);
            (-(p1.re + p2), p1.re * p2)
        } else {
            (-2.0 * p1.re, p1.norm_sqr())
        };
        let z1 = best(&z, |c| !(must_be_complex && is_real(c)), near).map(|i| z.remove(i));
        let (b1, b2) = match z1 {
            Some(c) if !is_real(&c) => (-2.0 * c.re, c.norm_sqr()),
            Some(c) => {
                let z2 = best(&z, is_real, near).map_or(0.0, |i| z.remove(i).re);
                (-(c.re + z2), c.re * z2)
            }
            None => (0.0, 0.0),
        };
        sections.push([1.0, b1, b2, 1.0, a1, a2]);
    }
    sections.reverse();
    for v in sections[0].iter_mut().take(3) {
        *v *= k;
    }
    sections
}

// ---------------------------------------------------------------------------------------------
// Design.

/// A digital filter from the order, the cutoffs (normalized, Nyquist = 1) and the method, as
/// `scipy.signal.iirfilter(..., output="zpk")` and `zpk2sos`.
pub fn iir_filter(
    order: usize,
    wn: &[f64],
    response: FilterResponse,
    method: IirMethod,
    rp: f64,
    rs: f64,
) -> Result<IirFilter, FilterError> {
    if order == 0 || order > MAX_ORDER {
        return Err(FilterError::BadOrder(format!("the filter order must be from 1 to {MAX_ORDER}, not {order}")));
    }
    let want = if response.is_band() { 2 } else { 1 };
    if wn.len() != want {
        return Err(FilterError::BadFrequency(format!("{} needs {want} cutoff frequencies", response.label())));
    }
    for &w in wn {
        if !(w.is_finite() && w > 0.0 && w < 1.0) {
            return Err(FilterError::BadFrequency(format!(
                "a cutoff frequency must be above 0 and below the Nyquist frequency (normalized {w})"
            )));
        }
    }
    if want == 2 && wn[0] >= wn[1] {
        return Err(FilterError::BadFrequency("the first cutoff frequency must be below the second".into()));
    }
    if matches!(method, IirMethod::Chebyshev1 | IirMethod::Elliptic) && !(rp.is_finite() && rp > 0.0) {
        return Err(FilterError::BadMagnitude(format!("the passband ripple must be above 0 dB, not {rp}")));
    }
    if matches!(method, IirMethod::Chebyshev2 | IirMethod::Elliptic) && !(rs.is_finite() && rs > 0.0) {
        return Err(FilterError::BadMagnitude(format!("the stopband attenuation must be above 0 dB, not {rs}")));
    }
    if method == IirMethod::Elliptic && rs <= rp {
        return Err(FilterError::BadMagnitude(format!(
            "the stopband attenuation ({rs} dB) must exceed the passband ripple ({rp} dB)"
        )));
    }
    let (z, p, k) = match method {
        IirMethod::Butterworth => buttap(order),
        IirMethod::Chebyshev1 => cheb1ap(order, rp),
        IirMethod::Chebyshev2 => cheb2ap(order, rs),
        IirMethod::Elliptic => ellipap(order, rp, rs),
    };
    let fs = 2.0;
    let warped: Vec<f64> = wn.iter().map(|w| 2.0 * fs * (PI * w / fs).tan()).collect();
    let (z, p, k) = match response {
        FilterResponse::LowPass => lp2lp(&z, &p, k, warped[0]),
        FilterResponse::HighPass => lp2hp(&z, &p, k, warped[0]),
        FilterResponse::BandPass => lp2bp(&z, &p, k, (warped[0] * warped[1]).sqrt(), warped[1] - warped[0]),
        FilterResponse::BandStop => lp2bs(&z, &p, k, (warped[0] * warped[1]).sqrt(), warped[1] - warped[0]),
    };
    let (z, p, k) = bilinear(&z, &p, k, fs);
    if !k.is_finite() || k == 0.0 || z.iter().chain(p.iter()).any(|c| !c.re.is_finite() || !c.im.is_finite()) {
        return Err(FilterError::NotFinite);
    }
    let sos = zpk2sos(&z, &p, k);
    if sos.iter().flatten().any(|v| !v.is_finite()) {
        return Err(FilterError::NotFinite);
    }
    Ok(IirFilter { order, wn: wn.to_vec(), zeros: z, poles: p, gain: k, sos })
}

fn warp(w: f64) -> f64 {
    (PI * w / 2.0).tan()
}

/// The ratio of stop to pass edges of the equivalent low pass (the "natural frequency" of
/// scipy's order functions; above 1).
fn natural(response: FilterResponse, passb: &[f64], stopb: &[f64]) -> f64 {
    match response {
        FilterResponse::LowPass => stopb[0] / passb[0],
        FilterResponse::HighPass => passb[0] / stopb[0],
        FilterResponse::BandStop => stopb
            .iter()
            .map(|s| (s * (passb[0] - passb[1]) / (s * s - passb[0] * passb[1])).abs())
            .fold(f64::INFINITY, f64::min),
        FilterResponse::BandPass => stopb
            .iter()
            .map(|s| ((s * s - passb[0] * passb[1]) / (s * (passb[0] - passb[1]))).abs())
            .fold(f64::INFINITY, f64::min),
    }
}

/// The order (a real number) for a given natural frequency.
fn order_for(method: IirMethod, nat: f64, gpass: f64, gstop: f64) -> f64 {
    let gs = 10f64.powf(0.1 * gstop.abs());
    let gp = 10f64.powf(0.1 * gpass.abs());
    match method {
        IirMethod::Butterworth => ((gs - 1.0) / (gp - 1.0)).log10() / (2.0 * nat.log10()),
        IirMethod::Chebyshev1 | IirMethod::Chebyshev2 => ((gs - 1.0) / (gp - 1.0)).sqrt().acosh() / nat.acosh(),
        IirMethod::Elliptic => {
            let arg1_sq = (gp - 1.0) / (gs - 1.0);
            let arg0 = 1.0 / nat;
            let d0 = (ellipk(arg0 * arg0), ellipk(1.0 - arg0 * arg0));
            let d1 = (ellipk(arg1_sq), ellipk(1.0 - arg1_sq));
            d0.0 * d1.1 / (d0.1 * d1.0)
        }
    }
}

/// Minimizes `f` on `[lo, hi]` (golden section; `scipy.optimize.fminbound` for the band stop).
fn minimize(f: impl Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    let g = (5f64.sqrt() - 1.0) / 2.0;
    let (mut x1, mut x2) = (hi - g * (hi - lo), lo + g * (hi - lo));
    let (mut f1, mut f2) = (f(x1), f(x2));
    for _ in 0..200 {
        if (hi - lo).abs() < 1e-13 * hi.abs().max(1.0) {
            break;
        }
        if f1 < f2 {
            hi = x2;
            x2 = x1;
            f2 = f1;
            x1 = hi - g * (hi - lo);
            f1 = f(x1);
        } else {
            lo = x1;
            x1 = x2;
            f1 = f2;
            x2 = lo + g * (hi - lo);
            f2 = f(x2);
        }
    }
    (lo + hi) / 2.0
}

/// The minimum order and the cutoff frequencies (normalized) that meet a specification: the
/// gain is within `gpass` dB in the passband and at least `gstop` dB down in the stopband
/// (`scipy.signal.buttord`, `cheb1ord`, `cheb2ord`, `ellipord`).
pub fn iir_order(
    method: IirMethod,
    response: FilterResponse,
    wp: &[f64],
    ws: &[f64],
    gpass: f64,
    gstop: f64,
) -> Result<(usize, Vec<f64>), FilterError> {
    let want = if response.is_band() { 2 } else { 1 };
    if wp.len() != want || ws.len() != want {
        return Err(FilterError::BadFrequency(format!(
            "{} needs {want} pass and {want} stop frequencies",
            response.label()
        )));
    }
    for &w in wp.iter().chain(ws) {
        if !(w.is_finite() && w > 0.0 && w < 1.0) {
            return Err(FilterError::BadFrequency(
                "pass and stop frequencies must be above 0 and below the Nyquist frequency".into(),
            ));
        }
    }
    let ok = match response {
        FilterResponse::LowPass => wp[0] < ws[0],
        FilterResponse::HighPass => ws[0] < wp[0],
        FilterResponse::BandPass => ws[0] < wp[0] && wp[0] < wp[1] && wp[1] < ws[1],
        FilterResponse::BandStop => wp[0] < ws[0] && ws[0] < ws[1] && ws[1] < wp[1],
    };
    if !ok {
        return Err(FilterError::BadFrequency(match response {
            FilterResponse::LowPass => {
                "for a low pass filter the pass frequency must be below the stop frequency".into()
            }
            FilterResponse::HighPass => {
                "for a high pass filter the stop frequency must be below the pass frequency".into()
            }
            FilterResponse::BandPass => "for a band pass filter the stop band must enclose the pass band".into(),
            FilterResponse::BandStop => "for a band stop filter the pass band must enclose the stop band".into(),
        }));
    }
    if !(gpass.is_finite() && gpass > 0.0 && gstop.is_finite() && gstop > gpass) {
        return Err(FilterError::BadMagnitude(format!(
            "the stopband attenuation ({gstop} dB) must exceed the passband ripple ({gpass} dB), both above 0"
        )));
    }
    let mut passb: Vec<f64> = wp.iter().map(|&w| warp(w)).collect();
    let stopb: Vec<f64> = ws.iter().map(|&w| warp(w)).collect();
    if response == FilterResponse::BandStop {
        // scipy moves the pass edges toward the stop band to the place of the smallest order.
        let obj = |w: f64, ind: usize, passb: &[f64]| {
            let mut pb = passb.to_vec();
            pb[ind] = w;
            order_for(method, natural(response, &pb, &stopb), gpass, gstop)
        };
        let base = passb.clone();
        let w0 = minimize(|w| obj(w, 0, &base), base[0], stopb[0] - 1e-12);
        passb[0] = w0;
        let base = passb.clone();
        let w1 = minimize(|w| obj(w, 1, &base), stopb[1] + 1e-12, base[1]);
        passb[1] = w1;
    }
    let nat = natural(response, &passb, &stopb);
    let ord_f = order_for(method, nat, gpass, gstop);
    if !ord_f.is_finite() {
        return Err(FilterError::BadOrder("the minimum order is not finite for these frequencies".into()));
    }
    let n = ord_f.ceil().max(1.0);
    if n > MAX_ORDER as f64 {
        return Err(FilterError::BadOrder(format!("the minimum order is {n}, above the largest ({MAX_ORDER})")));
    }
    let n = n as usize;
    let gs = 10f64.powf(0.1 * gstop.abs());
    let gp = 10f64.powf(0.1 * gpass.abs());
    let back = |v: &[f64]| -> Vec<f64> { v.iter().map(|x| 2.0 / PI * x.atan()).collect() };
    let wn: Vec<f64> = match method {
        IirMethod::Chebyshev1 | IirMethod::Elliptic => back(&passb),
        IirMethod::Butterworth => {
            let w0 = (gp - 1.0).powf(-1.0 / (2.0 * n as f64));
            match response {
                FilterResponse::LowPass => back(&[w0 * passb[0]]),
                FilterResponse::HighPass => back(&[passb[0] / w0]),
                FilterResponse::BandStop => {
                    let d = passb[1] - passb[0];
                    let discr = (d * d + 4.0 * w0 * w0 * passb[0] * passb[1]).sqrt();
                    let mut v = [((d + discr) / (2.0 * w0)).abs(), ((d - discr) / (2.0 * w0)).abs()];
                    v.sort_by(f64::total_cmp);
                    back(&v)
                }
                FilterResponse::BandPass => {
                    let d = passb[1] - passb[0];
                    let mut v =
                        [-w0, w0].map(|w| (-w * d / 2.0 + (w * w / 4.0 * d * d + passb[0] * passb[1]).sqrt()).abs());
                    v.sort_by(f64::total_cmp);
                    back(&v)
                }
            }
        }
        IirMethod::Chebyshev2 => {
            let new_freq = 1.0 / ((1.0 / n as f64) * ((gs - 1.0) / (gp - 1.0)).sqrt().acosh()).cosh();
            let nat: Vec<f64> = match response {
                FilterResponse::LowPass => vec![passb[0] / new_freq],
                FilterResponse::HighPass => vec![passb[0] * new_freq],
                FilterResponse::BandStop => {
                    let d = passb[1] - passb[0];
                    let a = new_freq / 2.0 * (passb[0] - passb[1])
                        + (new_freq * new_freq * d * d / 4.0 + passb[1] * passb[0]).sqrt();
                    let mut v = [a, passb[1] * passb[0] / a];
                    v.sort_by(f64::total_cmp);
                    v.to_vec()
                }
                FilterResponse::BandPass => {
                    let d = passb[1] - passb[0];
                    let a = 1.0 / (2.0 * new_freq) * (passb[0] - passb[1])
                        + (d * d / (4.0 * new_freq * new_freq) + passb[1] * passb[0]).sqrt();
                    let mut v = [a, passb[0] * passb[1] / a];
                    v.sort_by(f64::total_cmp);
                    v.to_vec()
                }
            };
            back(&nat)
        }
    };
    Ok((n, wn))
}

/// The frequencies of a design in normalized units, with Argos's defaults.
struct Edges {
    nyq: f64,
    unit: FreqUnit,
}

impl Edges {
    fn new(unit: FreqUnit, sample_frequency: Option<f64>, auto: Option<f64>) -> Result<Edges, FilterError> {
        match unit {
            FreqUnit::Normalized => Ok(Edges { nyq: 1.0, unit }),
            FreqUnit::Hz => {
                let fs = sample_frequency.or(auto);
                match fs {
                    Some(fs) if fs.is_finite() && fs > 0.0 => Ok(Edges { nyq: fs / 2.0, unit }),
                    Some(fs) => Err(FilterError::BadFrequency(format!("the sample frequency {fs} is not usable"))),
                    None => Err(FilterError::BadFrequency(
                        "the sample frequency is unknown: give Fs or use a signal with an X column".into(),
                    )),
                }
            }
        }
    }

    /// `value` (or the default, a fraction of the Nyquist frequency) as a normalized frequency.
    fn norm(&self, name: &str, value: Option<f64>, default: f64) -> Result<f64, FilterError> {
        let w = match value {
            Some(v) => v / self.nyq,
            None => default,
        };
        if w.is_finite() && w > 0.0 && w < 1.0 {
            Ok(w)
        } else {
            let unit = if self.unit == FreqUnit::Hz { " Hz" } else { "" };
            Err(FilterError::BadFrequency(format!(
                "{name} ({}{unit}) must be above 0 and below the Nyquist frequency ({}{unit})",
                value.unwrap_or(f64::NAN),
                self.nyq
            )))
        }
    }
}

/// The automatic cutoffs, as fractions of the Nyquist frequency (Argos's choice, not measured).
pub(crate) fn default_cutoffs(response: FilterResponse) -> (f64, f64) {
    let _ = response;
    (0.25, 0.75)
}

/// The automatic pass and stop frequencies of the minimum order, as fractions of the Nyquist frequency. Low pass:
/// 0.2 and 0.4 give the order 13 that Origin's window shows when it opens, and band pass: the bands 50, 100, 200
/// and 300 Hz marked in OriginLab's picture of the Apply Filter preview at a Nyquist frequency of 500 Hz. The other two
/// responses mirror these (not measured).
pub fn default_pass_stop(response: FilterResponse) -> ([f64; 2], [f64; 2]) {
    match response {
        FilterResponse::LowPass => ([0.2, 0.0], [0.4, 0.0]),
        FilterResponse::HighPass => ([0.4, 0.0], [0.2, 0.0]),
        FilterResponse::BandPass => ([0.2, 0.4], [0.1, 0.6]),
        FilterResponse::BandStop => ([0.1, 0.6], [0.2, 0.4]),
    }
}

/// Argos's own automatic pass and stop frequencies: of the FIR filter, and of IIR runs saved before
/// [`default_pass_stop`] was known.
pub fn old_pass_stop(response: FilterResponse) -> ([f64; 2], [f64; 2]) {
    match response {
        FilterResponse::LowPass => ([0.2, 0.0], [0.3, 0.0]),
        FilterResponse::HighPass => ([0.3, 0.0], [0.2, 0.0]),
        FilterResponse::BandPass => ([0.3, 0.5], [0.2, 0.6]),
        FilterResponse::BandStop => ([0.2, 0.6], [0.3, 0.5]),
    }
}

/// The normalized pass and stop frequency lists of a specification (`pass`, `pass2`, `stop`,
/// `stop2`, with the defaults `(pass, stop)`), shared with the FIR design.
pub(crate) struct PassStop {
    pub wp: Vec<f64>,
    pub ws: Vec<f64>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn pass_stop(
    response: FilterResponse,
    unit: FreqUnit,
    sample_frequency: Option<f64>,
    auto_fs: Option<f64>,
    pass: [Option<f64>; 2],
    stop: [Option<f64>; 2],
    (dp, ds): ([f64; 2], [f64; 2]),
) -> Result<PassStop, FilterError> {
    let e = Edges::new(unit, sample_frequency, auto_fs)?;
    let two = response.is_band();
    let mut wp = vec![e.norm(if two { "Pass Frequency 1" } else { "Pass Frequency" }, pass[0], dp[0])?];
    let mut ws = vec![e.norm(if two { "Stop Frequency 1" } else { "Stop Frequency" }, stop[0], ds[0])?];
    if two {
        wp.push(e.norm("Pass Frequency 2", pass[1], dp[1])?);
        ws.push(e.norm("Stop Frequency 2", stop[1], ds[1])?);
    }
    Ok(PassStop { wp, ws })
}

/// The normalized cutoffs of a specification (`cutoff`, `cutoff2`, with the defaults).
pub(crate) fn cutoffs(
    response: FilterResponse,
    unit: FreqUnit,
    sample_frequency: Option<f64>,
    auto_fs: Option<f64>,
    cutoff: Option<f64>,
    cutoff2: Option<f64>,
) -> Result<Vec<f64>, FilterError> {
    let e = Edges::new(unit, sample_frequency, auto_fs)?;
    let (d1, d2) = default_cutoffs(response);
    if response.is_band() {
        Ok(vec![e.norm("Cutoff Frequency 1", cutoff, d1)?, e.norm("Cutoff Frequency 2", cutoff2, d2)?])
    } else {
        Ok(vec![e.norm("Cutoff Frequency", cutoff, d1)?])
    }
}

impl IirSpec {
    /// Designs the filter. `auto_fs` is the sample frequency taken from the X column, used when
    /// the unit is Hz and no sample frequency is given.
    pub fn design(&self, auto_fs: Option<f64>) -> Result<IirFilter, FilterError> {
        match self.order {
            Some(n) => {
                let n = if self.origin_rules && self.response.is_band() {
                    // The limit and the message are about the number that was given, not its half.
                    if n == 0 || n > MAX_ORDER {
                        return Err(FilterError::BadOrder(format!(
                            "the order of a {} filter (its number of poles) must be even, from 2 to {MAX_ORDER}, not {n}",
                            self.response.label()
                        )));
                    }
                    if !n.is_multiple_of(2) {
                        return Err(FilterError::BadOrder(format!(
                            "a {} filter has an even order (its number of poles), not {n}",
                            self.response.label()
                        )));
                    }
                    n / 2
                } else {
                    n
                };
                let wn = cutoffs(self.response, self.unit, self.sample_frequency, auto_fs, self.cutoff, self.cutoff2)?;
                iir_filter(n, &wn, self.response, self.method, self.passband_ripple, self.stopband_attenuation)
            }
            None => {
                let ps = pass_stop(
                    self.response,
                    self.unit,
                    self.sample_frequency,
                    auto_fs,
                    [self.pass, self.pass2],
                    [self.stop, self.stop2],
                    if self.origin_rules { default_pass_stop(self.response) } else { old_pass_stop(self.response) },
                )?;
                let (n, wn) = iir_order(
                    self.method,
                    self.response,
                    &ps.wp,
                    &ps.ws,
                    self.passband_ripple,
                    self.stopband_attenuation,
                )?;
                iir_filter(n, &wn, self.response, self.method, self.passband_ripple, self.stopband_attenuation)
            }
        }
    }
}

impl IirSpec {
    /// The order of a designed filter as this specification counts it: the number of poles.
    pub fn shown_order(&self, filter: &IirFilter) -> usize {
        if self.origin_rules { filter.poles.len() } else { filter.order }
    }

    /// Filters `y` with a filter of [`IirSpec::design`], one way or forward and backward as set here.
    pub fn apply(&self, filter: &IirFilter, y: &[f64]) -> Result<Vec<f64>, FilterError> {
        if self.forward_backward && !self.origin_rules {
            return sosfiltfilt(&filter.sos, y);
        }
        filter.apply(y, self.forward_backward)
    }
}

// ---------------------------------------------------------------------------------------------
// Application.

/// Cascade of second-order sections in transposed direct form II (`scipy.signal.sosfilt`).
/// `zi` is the state of each section (two values), zero if `None`.
pub fn sosfilt(sos: &[[f64; 6]], x: &[f64], zi: Option<&[[f64; 2]]>) -> Vec<f64> {
    let mut y = x.to_vec();
    for (i, s) in sos.iter().enumerate() {
        let (b0, b1, b2, a1, a2) = (s[0], s[1], s[2], s[4], s[5]);
        let [mut z0, mut z1] = zi.map(|z| z[i]).unwrap_or([0.0, 0.0]);
        for v in y.iter_mut() {
            let xv = *v;
            let out = b0 * xv + z0;
            z0 = b1 * xv - a1 * out + z1;
            z1 = b2 * xv - a2 * out;
            *v = out;
        }
    }
    y
}

/// Initial state of a section for a constant input of 1, scaled through the cascade
/// (`scipy.signal.sosfilt_zi`).
fn sosfilt_zi(sos: &[[f64; 6]]) -> Vec<[f64; 2]> {
    let mut scale = 1.0;
    let mut out = Vec::new();
    for s in sos {
        let (b0, b1, b2, a1, a2) = (s[0], s[1], s[2], s[4], s[5]);
        // (I - A) zi = B with A the transposed companion matrix of the denominator.
        let (m00, m01, m10, m11) = (1.0 + a1, -1.0, a2, 1.0);
        let (r0, r1) = (b1 - a1 * b0, b2 - a2 * b0);
        let det = m00 * m11 - m01 * m10;
        let zi = [(r0 * m11 - m01 * r1) / det, (m00 * r1 - m10 * r0) / det];
        out.push([scale * zi[0], scale * zi[1]]);
        scale *= (b0 + b1 + b2) / (1.0 + a1 + a2);
    }
    out
}

/// `2 * x[0] - x[n..=1]`, `x`, `2 * x[last] - x[last-1..]`: the odd extension of `filtfilt`.
pub(crate) fn odd_ext(x: &[f64], n: usize) -> Vec<f64> {
    let len = x.len();
    let mut out = Vec::with_capacity(len + 2 * n);
    for i in (1..=n).rev() {
        out.push(2.0 * x[0] - x[i]);
    }
    out.extend_from_slice(x);
    for i in 1..=n {
        out.push(2.0 * x[len - 1] - x[len - 1 - i]);
    }
    out
}

/// Zero-phase filtering with second-order sections (`scipy.signal.sosfiltfilt`, odd padding of
/// `3 * ntaps` points).
pub fn sosfiltfilt(sos: &[[f64; 6]], x: &[f64]) -> Result<Vec<f64>, FilterError> {
    let mut ntaps = 2 * sos.len() + 1;
    let b2_zero = sos.iter().filter(|s| s[2] == 0.0).count();
    let a2_zero = sos.iter().filter(|s| s[5] == 0.0).count();
    ntaps -= b2_zero.min(a2_zero);
    let edge = 3 * ntaps;
    if x.len() <= edge {
        return Err(FilterError::TooShort { need: edge, got: x.len() });
    }
    let ext = odd_ext(x, edge);
    let zi = sosfilt_zi(sos);
    let scaled = |v: f64| -> Vec<[f64; 2]> { zi.iter().map(|z| [z[0] * v, z[1] * v]).collect() };
    let y = sosfilt(sos, &ext, Some(&scaled(ext[0])));
    let y0 = *y.last().unwrap();
    let mut rev: Vec<f64> = y.into_iter().rev().collect();
    rev = sosfilt(sos, &rev, Some(&scaled(y0)));
    rev.reverse();
    Ok(rev[edge..rev.len() - edge].to_vec())
}

/// Whether the forward-backward output `out` of `x` is mostly the start of the single sections at the ends: each
/// section of [`sosfiltfilt_sections`] starts anew after 6 points, which many sections cannot bear. It is compared
/// with the whole cascade run forward and backward ([`sosfiltfilt`]), where the signal is long enough for that,
/// against the range of the input.
pub fn ends_dominate(sos: &[[f64; 6]], x: &[f64], out: &[f64]) -> bool {
    let largest = |v: &[f64]| v.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let (low, high) = x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(*v), h.max(*v)));
    // A constant input has no range; its rounding is not a difference.
    let range = (high - low).max(1e-6 * largest(x));
    match sosfiltfilt(sos, x) {
        Ok(cascade) => out.iter().zip(&cascade).any(|(a, b)| (a - b).abs() > range),
        Err(_) => largest(out) > 2.0 * largest(x),
    }
}

/// The points of the odd extension of [`sosfiltfilt_sections`]: `3 * (3 - 1)` for the three coefficients of a section.
pub const SECTION_PAD: usize = 6;

/// Zero-phase filtering as Origin's `dfilter` does it (found from the case file `dfilter`, which it reproduces for
/// all four methods and responses): every section runs forward and backward over the signal before the next one, each
/// time with an odd extension of 6 points at both ends and the state of the step response scaled by the first value.
pub fn sosfiltfilt_sections(sos: &[[f64; 6]], x: &[f64]) -> Result<Vec<f64>, FilterError> {
    if x.len() <= SECTION_PAD {
        return Err(FilterError::TooShort { need: SECTION_PAD, got: x.len() });
    }
    let mut y = x.to_vec();
    for s in sos {
        let section = std::slice::from_ref(s);
        let zi = sosfilt_zi(section)[0];
        let run = |v: &[f64]| sosfilt(section, v, Some(&[[zi[0] * v[0], zi[1] * v[0]]]));
        let mut there = run(&odd_ext(&y, SECTION_PAD));
        there.reverse();
        let mut back = run(&there);
        back.reverse();
        y.copy_from_slice(&back[SECTION_PAD..SECTION_PAD + x.len()]);
    }
    Ok(y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(got: f64, want: f64) {
        assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{got} vs {want}");
    }

    #[test]
    fn butterworth_low_pass_has_half_power_at_the_cutoff() {
        let f = iir_filter(4, &[0.3], FilterResponse::LowPass, IirMethod::Butterworth, 1.0, 40.0).unwrap();
        close(f.magnitude(0.3), 0.5f64.sqrt());
        close(f.magnitude(1e-9), 1.0);
        assert!(f.magnitude(0.9) < 1e-4);
    }

    #[test]
    fn the_four_responses_pass_and_stop_the_right_places() {
        for method in [IirMethod::Butterworth, IirMethod::Chebyshev1, IirMethod::Chebyshev2, IirMethod::Elliptic] {
            let lp = iir_filter(5, &[0.3], FilterResponse::LowPass, method, 1.0, 50.0).unwrap();
            assert!(lp.magnitude(0.01) > 0.85 && lp.magnitude(0.9) < 0.05, "{method:?} low pass");
            let hp = iir_filter(5, &[0.3], FilterResponse::HighPass, method, 1.0, 50.0).unwrap();
            assert!(hp.magnitude(0.99) > 0.85 && hp.magnitude(0.05) < 0.05, "{method:?} high pass");
            let bp = iir_filter(4, &[0.3, 0.5], FilterResponse::BandPass, method, 1.0, 50.0).unwrap();
            assert!(
                bp.magnitude(0.4) > 0.8 && bp.magnitude(0.05) < 0.05 && bp.magnitude(0.95) < 0.05,
                "{method:?} band pass"
            );
            let bs = iir_filter(4, &[0.3, 0.5], FilterResponse::BandStop, method, 1.0, 50.0).unwrap();
            assert!(
                bs.magnitude(0.4) < 0.2 && bs.magnitude(0.05) > 0.85 && bs.magnitude(0.95) > 0.85,
                "{method:?} band stop"
            );
        }
    }

    #[test]
    fn minimum_order_meets_the_specification() {
        for method in [IirMethod::Butterworth, IirMethod::Chebyshev1, IirMethod::Chebyshev2, IirMethod::Elliptic] {
            for (resp, wp, ws) in [
                (FilterResponse::LowPass, vec![0.2], vec![0.3]),
                (FilterResponse::HighPass, vec![0.3], vec![0.2]),
                (FilterResponse::BandPass, vec![0.3, 0.5], vec![0.2, 0.6]),
                (FilterResponse::BandStop, vec![0.2, 0.6], vec![0.3, 0.5]),
            ] {
                let (n, wn) = iir_order(method, resp, &wp, &ws, 1.0, 40.0).unwrap();
                let f = iir_filter(n, &wn, resp, method, 1.0, 40.0).unwrap();
                let pass_floor = 10f64.powf(-1.0 / 20.0) - 1e-6;
                let stop_ceiling = 10f64.powf(-40.0 / 20.0) + 1e-6;
                for w in &wp {
                    assert!(f.magnitude(*w) >= pass_floor, "{method:?} {resp:?} pass edge {w}: {}", f.magnitude(*w));
                }
                for w in &ws {
                    assert!(f.magnitude(*w) <= stop_ceiling, "{method:?} {resp:?} stop edge {w}: {}", f.magnitude(*w));
                }
            }
        }
    }

    #[test]
    fn forward_backward_has_no_phase_shift_and_one_way_has() {
        let f = iir_filter(2, &[0.1], FilterResponse::LowPass, IirMethod::Butterworth, 1.0, 40.0).unwrap();
        let x: Vec<f64> = (0..400).map(|i| (2.0 * PI * 0.004 * i as f64).sin()).collect();
        let zero = f.apply(&x, true).unwrap();
        let one = f.apply(&x, false).unwrap();
        let err = |y: &[f64]| (100..300).map(|i| (y[i] - x[i]).abs()).fold(0.0, f64::max);
        assert!(err(&zero) < 0.02, "{}", err(&zero));
        assert!(err(&one) > 0.05, "{}", err(&one));
    }

    #[test]
    fn short_signals_and_bad_frequencies_are_errors() {
        let f = iir_filter(4, &[0.3], FilterResponse::LowPass, IirMethod::Butterworth, 1.0, 40.0).unwrap();
        assert!(matches!(f.apply(&[1.0; 6], true), Err(FilterError::TooShort { need: 6, got: 6 })));
        assert!(f.apply(&[1.0; 7], true).is_ok());
        assert!(matches!(sosfiltfilt(&f.sos, &[1.0; 10]), Err(FilterError::TooShort { .. })));
        assert!(f.apply(&[1.0; 10], false).is_ok());
        assert!(iir_filter(4, &[1.0], FilterResponse::LowPass, IirMethod::Butterworth, 1.0, 40.0).is_err());
        assert!(iir_filter(4, &[0.5, 0.4], FilterResponse::BandPass, IirMethod::Butterworth, 1.0, 40.0).is_err());
        assert!(iir_filter(0, &[0.5], FilterResponse::LowPass, IirMethod::Butterworth, 1.0, 40.0).is_err());
        assert!(iir_order(IirMethod::Butterworth, FilterResponse::LowPass, &[0.4], &[0.3], 1.0, 40.0).is_err());
        let spec = IirSpec { cutoff: Some(600.0), sample_frequency: Some(1000.0), ..IirSpec::default() };
        assert!(spec.design(None).is_err());
        assert!(IirSpec::default().design(None).is_err(), "Hz without a sample frequency");
    }

    #[test]
    fn the_spec_designs_in_hz() {
        let spec = IirSpec { cutoff: Some(50.0), sample_frequency: Some(1000.0), order: Some(4), ..IirSpec::default() };
        let f = spec.design(None).unwrap();
        close(f.wn[0], 0.1);
        let auto = IirSpec { cutoff: Some(50.0), order: Some(4), ..IirSpec::default() }.design(Some(1000.0)).unwrap();
        assert_eq!(f, auto);
    }

    #[test]
    fn the_automatic_edges_give_the_orders_of_originlabs_pictures() {
        let spec = |response, method| IirSpec { response, method, order: None, ..IirSpec::default() };
        // The window opens with "Butterworth, Low Pass, Minimum" and the order 13; the help's script with the pass
        // and stop frequencies 200 and 400 at Fs = 2000 writes a state-space form of 14 columns.
        let low = spec(FilterResponse::LowPass, IirMethod::Butterworth);
        let f = low.design(Some(250.0)).unwrap();
        assert_eq!((low.shown_order(&f), f.state_space().len()), (13, 14));
        // The band pass of the pictures (Fs = 1000) has its zeros at 0, 42, 60, 284, 337 and 500 Hz: an elliptic filter
        // of 10 poles (scipy.signal.ellipord gives 5 for the prototype).
        let band = spec(FilterResponse::BandPass, IirMethod::Elliptic);
        let f = band.design(Some(1000.0)).unwrap();
        assert_eq!(band.shown_order(&f), 10);
        let mut at: Vec<f64> = f.zeros.iter().filter(|z| z.im >= -1e-12).map(|z| z.arg().abs() * 500.0 / PI).collect();
        at.sort_by(f64::total_cmp);
        for (got, want) in at.iter().zip([0.0, 41.9, 60.0, 283.6, 337.4, 500.0]) {
            assert!((got - want).abs() < 0.06, "{at:?}");
        }
    }

    #[test]
    fn the_order_of_a_band_filter_is_its_number_of_poles() {
        let spec = IirSpec { response: FilterResponse::BandStop, order: Some(6), ..IirSpec::default() };
        let f = spec.design(Some(100.0)).unwrap();
        assert_eq!((f.order, f.poles.len(), spec.shown_order(&f)), (3, 6, 6));
        let odd = IirSpec { order: Some(5), ..spec };
        assert!(odd.design(Some(100.0)).unwrap_err().to_string().contains("even order"));
    }

    #[test]
    fn a_run_saved_before_the_rules_were_known_keeps_its_filter() {
        // The text of a file saved by an earlier version: the order counts the prototype, the ends are scipy's.
        let old: IirSpec = serde_json::from_str(
            r#"{"response":"BandPass","method":"Butterworth","order":3,"unit":"Hz","sample_frequency":null,
                "cutoff":10.0,"cutoff2":20.0,"pass":null,"pass2":null,"stop":null,"stop2":null,
                "passband_ripple":1.0,"stopband_attenuation":80.0,"forward_backward":true}"#,
        )
        .unwrap();
        assert!(!old.origin_rules);
        let f = old.design(Some(100.0)).unwrap();
        assert_eq!((f.poles.len(), old.shown_order(&f)), (6, 3));
        let x: Vec<f64> = (0..60).map(|i| (0.9 * i as f64).sin()).collect();
        assert_eq!(old.apply(&f, &x).unwrap(), sosfiltfilt(&f.sos, &x).unwrap());
        assert_eq!(IirSpec { order: None, ..old }.design(Some(100.0)).unwrap().order, {
            let (p, s) = old_pass_stop(FilterResponse::BandPass);
            iir_order(old.method, old.response, &p, &s, 1.0, 80.0).unwrap().0
        });
        // A new one says so in its text and reads back the same.
        let new = IirSpec::default();
        let back: IirSpec = serde_json::from_str(&serde_json::to_string(&new).unwrap()).unwrap();
        assert!(back.origin_rules && back == new);
    }

    #[test]
    fn an_odd_order_has_one_section_of_order_one() {
        for method in [IirMethod::Butterworth, IirMethod::Chebyshev2, IirMethod::Elliptic] {
            for response in [FilterResponse::LowPass, FilterResponse::HighPass] {
                let f = iir_filter(5, &[0.3], response, method, 1.0, 40.0).unwrap();
                assert_eq!(f.sos.len(), 3);
                let single: Vec<_> = f.sos.iter().filter(|s| s[2] == 0.0 || s[5] == 0.0).collect();
                assert!(single.len() == 1 && single[0][2] == 0.0 && single[0][5] == 0.0, "{method:?} {:?}", f.sos);
            }
        }
    }

    #[test]
    fn a_band_with_an_odd_prototype_is_paired_as_scipy_does() {
        // scipy 1.18.1: ellip(N, 1, 80, [9, 22], 'bandpass', fs=100, output='sos') and cheby2(N, 80, ...), then
        // sosfiltfilt(section, y, padlen=6) section by section, y = sin(0.3 i), i < 60: rows 0 to 4, 30 and 59.
        let y: Vec<f64> = (0..60).map(|i| (0.3 * i as f64).sin()).collect();
        let cases: [(IirMethod, usize, [f64; 7]); 4] = [
            (
                IirMethod::Elliptic,
                3,
                [
                    -0.0075301057513807255,
                    0.026314984468702212,
                    0.04331646823435704,
                    0.02948519587868872,
                    0.006793057905301658,
                    0.005831608863698317,
                    -0.02685436112789475,
                ],
            ),
            (
                IirMethod::Elliptic,
                5,
                [
                    -0.020799366654114103,
                    -0.009515526311301335,
                    -0.008094215147155017,
                    -0.014741548445071494,
                    -0.009524535836120323,
                    -0.0035792896726838377,
                    -0.018016447133506128,
                ],
            ),
            (
                IirMethod::Chebyshev2,
                3,
                [
                    0.0003448403386565293,
                    -0.00044772571910644534,
                    -0.0009428181817006526,
                    -0.0007573763627358181,
                    -2.768012599543487e-07,
                    -0.0009867400046960995,
                    -0.00013572990745033294,
                ],
            ),
            (
                IirMethod::Chebyshev2,
                9,
                [
                    0.004427684130061126,
                    0.007012749055563274,
                    0.005431162330665011,
                    0.00034700446867800395,
                    -0.0049471143637196124,
                    0.0035993814121311543,
                    -0.008090537842389311,
                ],
            ),
        ];
        for (method, order, want) in cases {
            let f = iir_filter(order, &[0.18, 0.44], FilterResponse::BandPass, method, 1.0, 80.0).unwrap();
            let got = f.apply(&y, true).unwrap();
            for (i, w) in [0, 1, 2, 3, 4, 30, 59].into_iter().zip(want) {
                assert!((got[i] - w).abs() < 1e-11, "{method:?} {order} row {i}: {} vs {w}", got[i]);
            }
        }
        // The middle section of the elliptic filter of order 6 takes the pair of real zeros.
        let f = iir_filter(3, &[0.18, 0.44], FilterResponse::BandPass, IirMethod::Elliptic, 1.0, 80.0).unwrap();
        close(f.sos[1][1], 0.0);
        close(f.sos[1][2], -1.0);
    }

    #[test]
    fn the_order_of_a_band_is_refused_as_it_was_typed() {
        let spec = |order| IirSpec { response: FilterResponse::BandPass, order: Some(order), ..IirSpec::default() };
        for order in [0, 202, 400, 500, 501] {
            let e = spec(order).design(Some(100.0)).unwrap_err().to_string();
            assert!(e.contains(&format!("from 2 to 200, not {order}")), "{e}");
        }
        assert!(spec(200).design(Some(100.0)).is_ok());
    }

    #[test]
    fn ends_that_dominate_are_found() {
        let x: Vec<f64> = (0..500).map(|i| (0.3 * i as f64).sin()).collect();
        let dominate = |order, wn: &[f64], response| {
            let f = iir_filter(order, wn, response, IirMethod::Butterworth, 1.0, 80.0).unwrap();
            ends_dominate(&f.sos, &x, &f.apply(&x, true).unwrap())
        };
        assert!(dominate(20, &[0.18, 0.44], FilterResponse::BandPass));
        assert!(dominate(40, &[0.24], FilterResponse::LowPass));
        assert!(!dominate(2, &[0.18, 0.44], FilterResponse::BandPass));
        assert!(!dominate(4, &[0.24], FilterResponse::LowPass));
    }

    #[test]
    fn the_state_space_form_is_the_filter() {
        for method in [IirMethod::Butterworth, IirMethod::Chebyshev1, IirMethod::Chebyshev2, IirMethod::Elliptic] {
            for (order, wn, response) in [
                (1, vec![0.3], FilterResponse::LowPass),
                (13, vec![0.21], FilterResponse::LowPass),
                (6, vec![0.4], FilterResponse::HighPass),
                (3, vec![0.2, 0.5], FilterResponse::BandPass),
                (4, vec![0.2, 0.5], FilterResponse::BandStop),
            ] {
                let f = iir_filter(order, &wn, response, method, 1.0, 40.0).unwrap();
                let abcd = f.state_space();
                let m = f.poles.len();
                assert!(abcd.len() == m + 1 && abcd.iter().all(|r| r.len() == m + 1));
                // x(n+1) = A x + B u, y = C x + D u, for an impulse
                let mut x = vec![0.0; m];
                let mut got = Vec::new();
                for n in 0..200 {
                    let u = if n == 0 { 1.0 } else { 0.0 };
                    let mut out: Vec<f64> = abcd
                        .iter()
                        .map(|r| r[..m].iter().zip(&x).map(|(a, b)| a * b).sum::<f64>() + r[m] * u)
                        .collect();
                    got.push(out.pop().unwrap());
                    x = out;
                }
                let mut u = vec![0.0; 200];
                u[0] = 1.0;
                for (g, w) in got.iter().zip(f.apply(&u, false).unwrap()) {
                    assert!((g - w).abs() < 1e-12, "{method:?} {response:?} {order}: {g} vs {w}");
                }
            }
        }
    }
}
