//! What a fitted peak is like: its maximum, widths, areas and moments, from its fitted parameters.
//!
//! The definitions are those of the Peaks Properties list on Origin's Fit Peaks page. Moments come from the
//! function itself (Origin's Accurate Mode): in closed form where there is one, by adaptive quadrature
//! otherwise. A moment or an area that does not exist (a Lorentz has no variance, a Doniach-Sunjic line no
//! area) is missing. Reference: `tools/peak-shapes-ref.py` (mpmath) in `tests/peak_shapes.rs`.

use std::cell::Cell;
use std::f64::consts::{LN_2, PI};

use statrs::function::gamma::ln_gamma;

use crate::multipeak::PeakShape;
use crate::peak_shapes::{Role, fwhm_per_sigma};

/// One peak with its parameters, ready to be measured. Lengths are kept relative to [`FittedPeak::origin`],
/// so that a narrow peak far from X = 0 loses no digits.
#[derive(Debug, Clone)]
pub struct FittedPeak {
    shape: PeakShape,
    /// Parameters with the centre moved to `X = 0` where the function allows it.
    p: Vec<f64>,
    origin: f64,
    /// A length of the size of the peak's width.
    scale: f64,
    /// Place of the maximum, relative to the origin.
    top: f64,
    height: f64,
}

/// The zeroth to fourth moment of a peak: its area, its centre of gravity and the central moments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moments {
    pub area: f64,
    pub mean: f64,
    pub m2: f64,
    pub m3: f64,
    pub m4: f64,
}

impl Moments {
    const NONE: Moments = Moments { area: f64::NAN, mean: f64::NAN, m2: f64::NAN, m3: f64::NAN, m4: f64::NAN };

    /// Fisher's skewness, `m3 / m2^1.5`.
    pub fn skew(&self) -> f64 {
        if self.m2 > 0.0 { self.m3 / self.m2.powf(1.5) } else { f64::NAN }
    }

    /// Fisher's kurtosis, `m4 / m2^2 - 3`.
    pub fn excess(&self) -> f64 {
        if self.m2.is_nan() || self.m2 <= 0.0 {
            return f64::NAN;
        }
        let v = self.m4 / (self.m2 * self.m2) - 3.0;
        // The rounding of 3 - 3.
        if v.abs() < 1e-14 { 0.0 } else { v }
    }
}

/// How a function falls off to both sides.
#[derive(Clone, Copy, PartialEq)]
enum Tail {
    /// Faster than any power.
    Fast,
    /// Like `|x|^-power`.
    Power(f64),
    /// It does not (or not to 0): there is no area.
    Never,
}

impl FittedPeak {
    /// The peak of `shape` with the parameters `p` (in the order of [`PeakShape::params`]). A peak of
    /// parameters that give no number has missing values everywhere.
    pub fn new(shape: PeakShape, p: &[f64]) -> FittedPeak {
        let mut p = p.to_vec();
        // The functions of X itself (not only of X less the centre) stay where they are.
        let fixed = matches!(
            shape,
            PeakShape::LogNormal
                | PeakShape::SchulzFlory
                | PeakShape::Hvl
                | PeakShape::ConsGaussian
                | PeakShape::SineDamp
        );
        let at = shape.params().iter().position(|q| q.1 == Role::Center).unwrap_or(0);
        let center = p[at];
        let origin = if fixed { 0.0 } else { center };
        for (v, (name, role)) in p.iter_mut().zip(shape.params()) {
            if *role == Role::Center || matches!((shape, *name), (PeakShape::Cce, "xc2" | "xc3")) {
                *v -= origin;
            }
        }
        let scale = match shape {
            PeakShape::Voigt => p[2].hypot(p[3]),
            PeakShape::PsdVoigt2 => p[2].max(p[3]),
            PeakShape::Asym2Sig => p[2] + p[3] + p[4],
            PeakShape::Bigaussian => p[2].max(p[3]),
            PeakShape::ConsGaussian => p[2] + p[3] * p[0],
            PeakShape::Cce => p[2].sqrt(),
            PeakShape::GaussMod => p[2] + p[3],
            PeakShape::LogNormal => p[0] * (p[1] * p[1]).min(2.0).exp() * p[1].min(2.0),
            PeakShape::SchulzFlory => (p[0] * p[1]).sqrt() + p[1],
            PeakShape::Pulse => p[2] + p[4],
            PeakShape::Weibull3 => p[2] * (1.0 + 1.0 / p[3]),
            _ => shape.params().iter().position(|q| q.1 == Role::Width).map_or(f64::NAN, |k| p[k]),
        }
        .abs();
        let mut peak = FittedPeak { shape, p, origin, scale, top: f64::NAN, height: f64::NAN };
        if peak.p.iter().all(|v| v.is_finite()) && scale > 0.0 && scale.is_finite() {
            peak.top = peak.find_top();
            peak.height = peak.f(peak.top);
        }
        peak
    }

    /// The function at `u` from the origin.
    fn f(&self, u: f64) -> f64 {
        self.shape.eval(&self.p, u)
    }

    fn sign(&self) -> f64 {
        if self.height < 0.0 { -1.0 } else { 1.0 }
    }

    /// The X of the maximum (of the minimum of a negative peak).
    pub fn center(&self) -> f64 {
        self.origin + self.top
    }

    /// The value at the maximum above the baseline, negative for a negative peak.
    pub fn height(&self) -> f64 {
        self.height
    }

    fn find_top(&self) -> f64 {
        let (p, c) = (&self.p, self.p[0]);
        match self.shape {
            PeakShape::Gauss
            | PeakShape::Lorentz
            | PeakShape::Voigt
            | PeakShape::Gaussian
            | PeakShape::GaussAmp
            | PeakShape::ConsGaussian
            | PeakShape::Bigaussian
            | PeakShape::FraserSuzuki
            | PeakShape::PearsonVII
            | PeakShape::SchulzFlory
            | PeakShape::Weibull3 => c,
            PeakShape::GaussianLorenCross if p[3] <= 1.0 => c,
            PeakShape::PsdVoigt1 if (0.0..=1.0).contains(&p[3]) => c,
            PeakShape::PsdVoigt2 if (0.0..=1.0).contains(&p[4]) => c,
            PeakShape::InvsPoly if p[3] >= 0.0 && p[4] >= 0.0 && p[5] >= 0.0 => c,
            PeakShape::LogNormal => c * (-p[1] * p[1]).exp(),
            PeakShape::Bwf => c + p[2] / p[3],
            PeakShape::DoniachSunjic if p[3] > -1.0 => c - p[2] * (PI * p[3] / (2.0 * (2.0 - p[3]))).tan(),
            // The first hump above xc.
            PeakShape::Sine | PeakShape::SineSqr => c + p[1] / 2.0,
            PeakShape::SineDamp => c + p[1] / PI * (PI * p[2] / p[1]).atan(),
            PeakShape::Pulse => c + p[2] * (p[3] * p[4] / p[2]).ln_1p(),
            _ => self.search_top(),
        }
    }

    /// The largest magnitude on a grid of 0.05 widths, refined.
    fn search_top(&self) -> f64 {
        let center = self.shape.params().iter().position(|q| q.1 == Role::Center).map_or(0.0, |k| self.p[k]);
        let h = 0.05 * self.scale;
        let amplitude = self.shape.params().iter().position(|q| q.1 == Role::Amplitude).map_or(1.0, |k| self.p[k]);
        let s = if amplitude < 0.0 { -1.0 } else { 1.0 };
        let g = |u: f64| {
            let v = s * self.f(u);
            if v.is_finite() { v } else { f64::NEG_INFINITY }
        };
        let best = (-400..=400)
            .map(|k| center + h * f64::from(k))
            .max_by(|&a, &b| g(a).total_cmp(&g(b)))
            .expect("the grid has points");
        let rough = golden(&g, best - h, best + h);
        // The search stops at half the digits of X; the zero of the slope has more.
        let d = 1e-3 * self.scale;
        let slope = |u: f64| 8.0 * (g(u + d) - g(u - d)) - (g(u + 2.0 * d) - g(u - 2.0 * d));
        let (mut a, mut b) = (rough - 0.1 * h, rough + 0.1 * h);
        if slope(a) > 0.0 && slope(b) < 0.0 {
            for _ in 0..60 {
                let m = 0.5 * (a + b);
                if slope(m) > 0.0 { a = m } else { b = m }
            }
            let fine = 0.5 * (a + b);
            if g(fine) >= g(rough) - 1e-14 * g(rough).abs() {
                return fine;
            }
        }
        rough
    }

    /// Where the peak falls to `fraction` of its height, below and above the maximum, from the origin.
    fn crossings(&self, fraction: f64) -> Option<(f64, f64)> {
        let s = self.sign();
        let level = fraction * s * self.height;
        if !(level.is_finite() && s * self.height > 0.0 && fraction > 0.0) {
            return None;
        }
        let below = |u: f64| s * self.f(u) <= level;
        let side = |dir: f64| {
            if fraction >= 1.0 {
                return Some(self.top);
            }
            let (mut inside, mut step) = (self.top, 1e-3 * self.scale);
            while step < 1e7 * self.scale {
                let u = self.top + dir * step;
                if below(u) {
                    let (mut a, mut b) = (inside, u);
                    for _ in 0..100 {
                        let m = 0.5 * (a + b);
                        if m == a || m == b {
                            break;
                        }
                        if below(m) { b = m } else { a = m }
                    }
                    return Some(0.5 * (a + b));
                }
                inside = u;
                step *= 1.03;
            }
            None
        };
        Some((side(-1.0)?, side(1.0)?))
    }

    /// The full width at `fraction` of the height (0.5: the FWHM); missing where the peak never falls so far.
    pub fn width_at(&self, fraction: f64) -> f64 {
        if fraction == 0.5 && self.height != 0.0 {
            match self.shape {
                PeakShape::Gauss => return self.p[1] * 4.0f64.ln().sqrt(),
                PeakShape::GaussAmp => return self.p[1] * fwhm_per_sigma(),
                PeakShape::Lorentz => return self.p[1],
                PeakShape::Gaussian | PeakShape::PearsonVII | PeakShape::PsdVoigt1 => return self.p[2],
                _ => {}
            }
        }
        self.crossings(fraction).map_or(f64::NAN, |(a, b)| b - a)
    }

    /// The width between the feet of the tangents at the steepest points of both sides (4 standard
    /// deviations for a Gauss): how Argos reads the "constructed base width" of Origin's Resolution.
    pub fn base_width(&self) -> f64 {
        let Some((lo, hi)) = self.crossings(0.05) else { return f64::NAN };
        let s = self.sign();
        let side = |end: f64| {
            let length = (end - self.top).abs();
            let dir = (end - self.top).signum();
            let at = |v: f64| s * self.f(self.top + dir * v);
            // The step stays small beside the way from the top, so that the slope behind a very sharp rise does
            // not take in the rise. A plain difference is never steeper than the curve, also at a corner.
            let step = |t: f64| (1e-4 * length).min(t / 25.0);
            let slope = |t: f64| (at(t - step(t)) - at(t + step(t))) / (2.0 * step(t));
            // Even steps, and below the first one steps of 10 % down to where the digits of X end.
            let first = length / 400.0;
            let digits = 1e5 * f64::EPSILON * self.top.abs();
            let least = (1e-7 * length).max(25.0 * digits);
            let near = std::iter::successors(Some(first / 1.1), |t| Some(t / 1.1)).take_while(|&t| t >= least);
            let best = (1..400)
                .map(|k| first * f64::from(k))
                .chain(near)
                .max_by(|&a, &b| slope(a).total_cmp(&slope(b)))
                .expect("the grid has points");
            let t = if best > first {
                golden(&slope, best - first, best + first)
            } else {
                golden(&slope, best / 1.1, if best == first { 2.0 * first } else { best * 1.1 })
            };
            // The slope there with all its digits.
            let d = (step(t) / 20.0).max(digits).min(step(t));
            let steepest = (8.0 * (at(t - d) - at(t + d)) - (at(t - 2.0 * d) - at(t + 2.0 * d))) / (12.0 * d);
            t + at(t) / steepest
        };
        let w = side(hi) + side(lo);
        if w > 0.0 && w.is_finite() { w } else { f64::NAN }
    }

    fn tail(&self) -> Tail {
        let p = &self.p;
        match self.shape {
            _ if self.height.is_nan() => Tail::Never,
            PeakShape::Lorentz => Tail::Power(2.0),
            PeakShape::Voigt if p[3] > 0.0 => Tail::Power(2.0),
            PeakShape::PsdVoigt1 if p[3] != 0.0 => Tail::Power(2.0),
            PeakShape::PsdVoigt2 if p[4] != 0.0 => Tail::Power(2.0),
            PeakShape::PearsonVII => Tail::Power(2.0 * p[3]),
            PeakShape::Bwf | PeakShape::Sine | PeakShape::SineDamp | PeakShape::SineSqr => Tail::Never,
            PeakShape::DoniachSunjic if p[3] == 0.0 => Tail::Power(2.0),
            PeakShape::DoniachSunjic => Tail::Never,
            PeakShape::GaussianLorenCross if p[3] == 1.0 => Tail::Power(2.0),
            PeakShape::GaussianLorenCross if p[3] > 1.0 || p[3] <= 0.0 => Tail::Never,
            PeakShape::Cce if p[3] <= 0.0 || p[6] <= 0.0 => Tail::Never,
            PeakShape::InvsPoly => {
                let power = p[3..6].iter().rposition(|a| *a != 0.0).map_or(0.0, |k| 2.0 * (k + 1) as f64);
                // A pole on the way: no area.
                let safe = (0..2000)
                    .map(|k| (f64::from(k) * 5e-3).sinh().powi(2))
                    .all(|v| 1.0 + v * (p[3] + v * (p[4] + v * p[5])) > 0.0);
                if power > 0.0 && safe { Tail::Power(power) } else { Tail::Never }
            }
            _ => Tail::Fast,
        }
    }

    /// Whether the function is the same on both sides of its maximum.
    fn is_even(&self) -> bool {
        matches!(
            self.shape,
            PeakShape::Gauss
                | PeakShape::Lorentz
                | PeakShape::Voigt
                | PeakShape::Gaussian
                | PeakShape::GaussAmp
                | PeakShape::ConsGaussian
                | PeakShape::PearsonVII
                | PeakShape::PsdVoigt1
                | PeakShape::PsdVoigt2
                | PeakShape::InvsPoly
                | PeakShape::GaussianLorenCross
                | PeakShape::Sine
                | PeakShape::SineSqr
        ) || self.shape == PeakShape::DoniachSunjic && self.p[3] == 0.0
    }

    /// Where a fast-falling function is 0 to the last digit, below and above the maximum.
    fn extent(&self) -> Option<(f64, f64)> {
        let small = 1e-18 * self.height.abs();
        let tail_from = if self.shape == PeakShape::Cce { self.p[4].max(self.p[7]) } else { self.top };
        let side = |dir: f64| {
            let must = (dir * (tail_from - self.top)).max(0.0);
            let (mut step, mut quiet, mut end) = (0.05 * self.scale, 0, 0.0);
            while step < 1e8 * self.scale {
                let v = self.f(self.top + dir * step);
                if step >= must && v.abs() <= small {
                    if quiet == 0 {
                        end = step;
                    }
                    quiet += 1;
                    if quiet == 10 {
                        return Some(self.top + dir * end);
                    }
                } else {
                    quiet = 0;
                }
                step *= 1.1;
            }
            None
        };
        Some((side(-1.0)?, side(1.0)?))
    }

    /// The places where the function or its slope jumps, and panel ends that follow the peak.
    fn panels(&self, a: f64, b: f64) -> Vec<f64> {
        let mut cuts = vec![a, b, self.top, 0.0];
        match self.shape {
            PeakShape::Cce => cuts.extend([self.p[4], self.p[7], self.p[7] + 1.0 / self.p[6].abs()]),
            PeakShape::FraserSuzuki => cuts.push(-self.p[2] / (2.0 * self.p[3])),
            PeakShape::Weibull3 => {
                let e = (self.p[3] - 1.0) / self.p[3];
                cuts.push(-self.p[2] * e.powf(1.0 / self.p[3]));
            }
            PeakShape::Asym2Sig => cuts.extend([-self.p[2] / 2.0, self.p[2] / 2.0]),
            PeakShape::Gcas => {
                // Where the bracket changes sign the function has a corner.
                let g = |z: f64| {
                    self.p[3] / 6.0 * z * (z * z - 3.0) + self.p[4] / 24.0 * (z.powi(4) - 6.0 * z.powi(3) + 3.0)
                };
                let z = |k: i32| f64::from(k) * 0.05;
                for k in -240..240 {
                    let (mut l, mut r) = (z(k), z(k + 1));
                    if g(l) * g(r) < 0.0 {
                        for _ in 0..60 {
                            let m = 0.5 * (l + r);
                            if g(l) * g(m) <= 0.0 { r = m } else { l = m }
                        }
                        cuts.push(0.5 * (l + r) * self.p[2]);
                    }
                }
            }
            PeakShape::Sine | PeakShape::SineDamp | PeakShape::SineSqr => {
                let n = (((b - a) / self.p[1]).ceil() as usize).min(2000);
                cuts.extend((1..n).map(|k| a + (b - a) * k as f64 / n as f64));
            }
            _ => {}
        }
        let mut d = 0.5 * self.scale;
        while d < (b - self.top).max(self.top - a) {
            cuts.extend([self.top - d, self.top + d]);
            d *= 2.0;
        }
        cuts.retain(|c| *c >= a && *c <= b);
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        cuts
    }

    /// `int g(u) f(u) du` from `a` to `b` (from the origin).
    fn integral(&self, a: f64, b: f64, g: &dyn Fn(f64) -> f64) -> f64 {
        if a.is_nan() || b.is_nan() || a >= b {
            return if a >= b { 0.0 } else { f64::NAN };
        }
        let cuts = self.panels(a, b);
        let h = |u: f64| g(u) * self.f(u);
        let rough: f64 = cuts.windows(2).map(|w| kronrod(&h, w[0], w[1]).2).sum();
        let tolerance = 1e-14 * rough;
        let left = Cell::new(MAX_PARTS);
        cuts.windows(2).map(|w| adaptive(&h, w[0], w[1], tolerance, 40, &left)).sum()
    }

    /// The area from minus to plus infinity (Origin's Area Fit); missing when it does not exist.
    pub fn area(&self) -> f64 {
        let p = &self.p;
        match (self.tail(), self.shape) {
            (Tail::Never, _) => f64::NAN,
            (Tail::Power(q), _) if q <= 1.0 => f64::NAN,
            (_, PeakShape::Gauss | PeakShape::Lorentz | PeakShape::LogNormal) => p[2],
            (
                _,
                PeakShape::Voigt
                | PeakShape::Gaussian
                | PeakShape::ConsGaussian
                | PeakShape::PearsonVII
                | PeakShape::PsdVoigt1
                | PeakShape::PsdVoigt2,
            ) => p[1],
            (_, PeakShape::GaussMod) => p[0],
            (_, PeakShape::GaussAmp) => p[2] * p[1] * (2.0 * PI).sqrt(),
            (_, PeakShape::Bigaussian) => p[1] * (p[2] + p[3]) * (PI / 2.0).sqrt(),
            (_, PeakShape::DoniachSunjic) => PI * p[1],
            (Tail::Power(_), PeakShape::GaussianLorenCross) => PI * p[1] * p[2],
            (_, PeakShape::SchulzFlory) => {
                let k = p[0] / p[1];
                // For a large k the terms cancel: Stirling's series of their sum.
                let log = if k > 30.0 {
                    let i = 1.0 / (k * k);
                    0.5 * (2.0 * PI * k).ln() + (1.0 / 12.0 - i * (1.0 / 360.0 - i / 1260.0)) / k
                } else {
                    k - k * k.ln() + ln_gamma(k + 1.0)
                };
                p[2] * p[1] * log.exp()
            }
            (Tail::Power(_), _) => self.over_all(&|_| 1.0),
            (Tail::Fast, _) => self.extent().map_or(f64::NAN, |(a, b)| self.integral(a, b, &|_| 1.0)),
        }
    }

    /// `int g(u) f(u) du` over all X of a rational function, with `u = scale tan(t)`.
    fn over_all(&self, g: &dyn Fn(f64) -> f64) -> f64 {
        let h = |t: f64| {
            let u = self.scale * t.tan();
            g(u) * self.f(u) * self.scale / t.cos().powi(2)
        };
        let n = 16;
        let at = |k: i32| PI * (f64::from(k) / f64::from(n) - 0.5);
        let rough: f64 = (0..n).map(|k| kronrod(&h, at(k), at(k + 1)).2).sum();
        let left = Cell::new(MAX_PARTS);
        (0..n).map(|k| adaptive(&h, at(k), at(k + 1), 1e-14 * rough, 40, &left)).sum()
    }

    /// The area between two X (Origin's Area FitT with the ends of the data).
    pub fn area_between(&self, from: f64, to: f64) -> f64 {
        if self.height.is_nan() {
            return f64::NAN;
        }
        self.integral(from - self.origin, to - self.origin, &|_| 1.0)
    }

    /// The area from minus infinity to `distance` above the maximum.
    pub fn area_to(&self, distance: f64) -> f64 {
        let end = self.top + distance;
        match self.tail() {
            Tail::Never => f64::NAN,
            Tail::Power(q) if q <= 1.0 => f64::NAN,
            Tail::Power(_) if distance >= 0.0 => 0.5 * self.area() + self.integral(self.top, end, &|_| 1.0),
            Tail::Power(_) => 0.5 * self.area() - self.integral(end, self.top, &|_| 1.0),
            Tail::Fast => match self.extent() {
                Some((a, b)) => self.integral(a, end.min(b), &|_| 1.0),
                None => f64::NAN,
            },
        }
    }

    /// The area between the peak and the level at `fraction` of its height.
    pub fn area_above(&self, fraction: f64) -> f64 {
        if fraction <= 0.0 {
            return self.area();
        }
        match self.crossings(fraction) {
            Some((a, b)) => self.integral(a, b, &|_| 1.0) - fraction * self.height * (b - a),
            None => f64::NAN,
        }
    }

    /// Area, centre of gravity and central moments; each missing where it does not exist.
    pub fn moments(&self) -> Moments {
        let p = &self.p;
        let area = self.area();
        let normal = |mean: f64, sigma: f64| {
            let v = sigma * sigma;
            Moments { area, mean: self.origin + mean, m2: v, m3: 0.0, m4: 3.0 * v * v }
        };
        let gamma_like = |mean: f64, m2: f64, skew: f64, excess: f64| Moments {
            area,
            mean: self.origin + mean,
            m2,
            m3: skew * m2.powf(1.5),
            m4: (excess + 3.0) * m2 * m2,
        };
        if area.is_nan() {
            return Moments::NONE;
        }
        match (self.tail(), self.shape) {
            (Tail::Never, _) => Moments::NONE,
            (_, PeakShape::Gauss) => normal(p[0], p[1] / 2.0),
            (_, PeakShape::Gaussian) => normal(p[0], p[2] / fwhm_per_sigma()),
            (_, PeakShape::GaussAmp) => normal(p[0], p[1]),
            (_, PeakShape::ConsGaussian) => normal(p[0], p[2] + p[3] * p[0]),
            (Tail::Fast, PeakShape::Voigt | PeakShape::PsdVoigt1 | PeakShape::PsdVoigt2) => {
                normal(p[0], p[2] / fwhm_per_sigma())
            }
            (_, PeakShape::GaussMod) => {
                let (w2, t) = (p[2] * p[2], p[3]);
                let m2 = w2 + t * t;
                Moments {
                    area,
                    mean: self.origin + p[1] + t,
                    m2,
                    m3: 2.0 * t.powi(3),
                    m4: 3.0 * m2 * m2 + 6.0 * t.powi(4),
                }
            }
            (_, PeakShape::LogNormal) => {
                let q = (p[1] * p[1]).exp_m1();
                let mean = p[0] * (p[1] * p[1] / 2.0).exp();
                gamma_like(mean, mean * mean * q, (q + 3.0) * q.sqrt(), q * (16.0 + q * (15.0 + q * (6.0 + q))))
            }
            (_, PeakShape::SchulzFlory) => {
                let k = p[0] / p[1] + 1.0;
                gamma_like(p[0] + p[1], k * p[1] * p[1], 2.0 / k.sqrt(), 6.0 / k)
            }
            (Tail::Power(_), PeakShape::PearsonVII) => {
                let m = p[3];
                let a2 = p[2] * p[2] / (4.0 * (LN_2 / m).exp_m1());
                let ok = |limit: f64, v: f64| if m > limit { v } else { f64::NAN };
                Moments {
                    area,
                    mean: ok(1.0, self.origin + p[0]),
                    m2: ok(1.5, a2 / (2.0 * m - 3.0)),
                    m3: ok(2.0, 0.0),
                    m4: ok(2.5, 3.0 * a2 * a2 / ((2.0 * m - 3.0) * (2.0 * m - 5.0))),
                }
            }
            (Tail::Power(q), _) => {
                // The k-th moment exists when the tails fall faster than |x|^-(k+1).
                let central = |k: i32| {
                    if q > f64::from(k) + 1.0 { self.over_all(&|u| u.powi(k)) / area } else { f64::NAN }
                };
                let ok = |k: f64, v: f64| if q > k + 1.0 { v } else { f64::NAN };
                Moments { area, mean: ok(1.0, self.origin + p[0]), m2: central(2), m3: ok(3.0, 0.0), m4: central(4) }
            }
            (Tail::Fast, _) => {
                let Some((a, b)) = self.extent() else { return Moments::NONE };
                let size = self.integral_size(a, b);
                if area.abs() <= 1e-10 * size {
                    return Moments { area, ..Moments::NONE };
                }
                let mean =
                    if self.is_even() { self.top } else { self.integral(a, b, &|u| u - self.top) / area + self.top };
                let central = |k: i32| self.integral(a, b, &|u| (u - mean).powi(k)) / area;
                let (m2, m3, m4) = (central(2), central(3), central(4));
                let even = self.is_even() || m3.abs() <= 1e-12 * m2.abs().powf(1.5);
                Moments { area, mean: self.origin + mean, m2, m3: if even { 0.0 } else { m3 }, m4 }
            }
        }
    }

    /// `int |f|`, roughly: tells an area from the rounding of parts that cancel.
    fn integral_size(&self, a: f64, b: f64) -> f64 {
        let h = |u: f64| self.f(u);
        self.panels(a, b).windows(2).map(|w| kronrod(&h, w[0], w[1]).2).sum()
    }
}

/// Origin's Resolution with the next adjacent peak, `(xc2 - xc1) / (0.5 (w1 + w2))`, for each peak in the
/// given order; `(centre, base width)` per peak. The neighbour is the next one in X; the last has none.
pub fn resolutions(peaks: &[(f64, f64)]) -> Vec<f64> {
    peaks
        .iter()
        .enumerate()
        .map(|(k, &(c, w))| {
            let next = (0..peaks.len())
                .filter(|&j| j != k && (peaks[j].0 > c || peaks[j].0 == c && j > k))
                .min_by(|&a, &b| peaks[a].0.total_cmp(&peaks[b].0));
            next.map_or(f64::NAN, |j| (peaks[j].0 - c) / (0.5 * (w + peaks[j].1)))
        })
        .collect()
}

/// The place of the maximum of `f` between `a` and `b` (golden section).
fn golden(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let r = (5f64.sqrt() - 1.0) / 2.0;
    let (mut c, mut d) = (b - r * (b - a), a + r * (b - a));
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..80 {
        if fc >= fd {
            (b, d, fd) = (d, c, fc);
            c = b - r * (b - a);
            fc = f(c);
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + r * (b - a);
            fd = f(d);
        }
        if (b - a).abs() <= 1e-15 * (a.abs() + b.abs()) {
            break;
        }
    }
    0.5 * (a + b)
}

/// Nodes and weights of the 15-point Kronrod rule and its 7-point Gauss rule.
const NODES: [f64; 8] = [
    0.991_455_371_120_812_6,
    0.949_107_912_342_758_5,
    0.864_864_423_359_769_1,
    0.741_531_185_599_394_4,
    0.586_087_235_467_691_1,
    0.405_845_151_377_397_2,
    0.207_784_955_007_898_47,
    0.0,
];
const KRONROD: [f64; 8] = [
    0.022_935_322_010_529_224,
    0.063_092_092_629_978_55,
    0.104_790_010_322_250_18,
    0.140_653_259_715_525_92,
    0.169_004_726_639_267_9,
    0.190_350_578_064_785_4,
    0.204_432_940_075_298_9,
    0.209_482_141_084_727_82,
];
const GAUSS: [f64; 4] =
    [0.129_484_966_168_869_7, 0.279_705_391_489_276_7, 0.381_830_050_505_118_9, 0.417_959_183_673_469_4];

/// The integral of `f` from `a` to `b`, the difference to the lower rule, and the integral of `|f|`.
fn kronrod(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> (f64, f64, f64) {
    let (m, h) = (0.5 * (a + b), 0.5 * (b - a));
    let (mut k, mut g, mut size) = (0.0, 0.0, 0.0);
    for i in 0..8 {
        let ends = if i == 7 { [Some(m), None] } else { [Some(m - h * NODES[i]), Some(m + h * NODES[i])] };
        for u in ends.into_iter().flatten() {
            let v = f(u);
            k += KRONROD[i] * v;
            size += KRONROD[i] * v.abs();
            if i % 2 == 1 {
                g += GAUSS[i / 2] * v;
            }
        }
    }
    (k * h, ((k - g) * h).abs(), size * h)
}

/// The most intervals of one integral. A function that is mostly rounding noise never meets the tolerance.
const MAX_PARTS: u32 = 20_000;

/// [`kronrod`] on halves until the difference is below `tolerance` or below the rounding of the values, or until
/// `left` runs out.
fn adaptive(f: &dyn Fn(f64) -> f64, a: f64, b: f64, tolerance: f64, depth: u32, left: &Cell<u32>) -> f64 {
    let (v, error, size) = kronrod(f, a, b);
    let m = 0.5 * (a + b);
    let done = depth == 0 || left.get() == 0 || error <= tolerance || error <= 1e-13 * size;
    if done || m <= a || m >= b || !v.is_finite() {
        return v;
    }
    left.set(left.get() - 1);
    adaptive(f, a, m, 0.7 * tolerance, depth - 1, left) + adaptive(f, m, b, 0.7 * tolerance, depth - 1, left)
}
