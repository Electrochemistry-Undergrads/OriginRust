//! The 28 functions of Origin's Peak Analyzer as single peaks without a baseline: parameters, values,
//! bounds and starting values from a found peak (centre, width at half height, height).
//!
//! The formulas are Origin's published ones (the functions' help pages), written in Rust so that a sum of
//! many peaks is quick to fit; `tests/peak_shapes.rs` compares each with the library function of the same
//! name. Where a formula is undefined on one side (the logarithm of a negative number), the peak is 0
//! there.

use std::f64::consts::{LN_2, PI, SQRT_2, TAU};

use nalgebra::Complex;
use statrs::function::gamma::ln_gamma;

use crate::library::{faddeeva, gauss_mod, voigt};
use crate::multipeak::{PeakShape, PeakStart};
use crate::peak_properties::FittedPeak;

/// What a parameter of a peak does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Center,
    Width,
    /// Height or area, whichever the function has.
    Amplitude,
    Shape,
}

use Role::{Amplitude as A, Center as C, Shape as S, Width as W};

/// FWHM of a Gauss over its standard deviation: `sqrt(8 ln 2)`.
pub(crate) fn fwhm_per_sigma() -> f64 {
    (8.0 * LN_2).sqrt()
}

fn normal_cdf(z: f64) -> f64 {
    let t = z.abs() / SQRT_2;
    let q = 0.5 * (-t * t).exp() * faddeeva(Complex::new(0.0, t)).re;
    if z < 0.0 { q } else { 1.0 - q }
}

/// `ln(x / c)`, with all digits for `x` near `c`.
fn log_ratio(x: f64, c: f64) -> f64 {
    let t = (x - c) / c;
    if t.abs() < 0.5 { t.ln_1p() } else { (x / c).ln() }
}

/// `ln(x / c) - (x - c) / c`, with all digits for `x` near `c`: a narrow peak far from 0 multiplies it by a
/// very large number.
fn log_less_line(x: f64, c: f64) -> f64 {
    let t = (x - c) / c;
    if t.abs() > 0.05 {
        return log_ratio(x, c) - t;
    }
    // -t^2/2 + t^3/3 - ...
    let mut sum = 0.0;
    for k in (2..=14).rev() {
        sum = sum * t + if k % 2 == 0 { -1.0 } else { 1.0 } / f64::from(k);
    }
    sum * t * t
}

impl PeakShape {
    /// Every function, in alphabetical order after the three that stood here first.
    pub const ALL: [PeakShape; 28] = [
        PeakShape::Gauss,
        PeakShape::Lorentz,
        PeakShape::Voigt,
        PeakShape::Asym2Sig,
        PeakShape::Bigaussian,
        PeakShape::Bwf,
        PeakShape::Cce,
        PeakShape::ConsGaussian,
        PeakShape::DoniachSunjic,
        PeakShape::Ecs,
        PeakShape::FraserSuzuki,
        PeakShape::GaussAmp,
        PeakShape::Gaussian,
        PeakShape::GaussianLorenCross,
        PeakShape::GaussMod,
        PeakShape::Gcas,
        PeakShape::Hvl,
        PeakShape::InvsPoly,
        PeakShape::LogNormal,
        PeakShape::PearsonVII,
        PeakShape::PsdVoigt1,
        PeakShape::PsdVoigt2,
        PeakShape::Pulse,
        PeakShape::SchulzFlory,
        PeakShape::Sine,
        PeakShape::SineDamp,
        PeakShape::SineSqr,
        PeakShape::Weibull3,
    ];

    /// Origin's name of the function.
    pub fn name(self) -> &'static str {
        match self {
            PeakShape::Gauss => "Gauss",
            PeakShape::Lorentz => "Lorentz",
            PeakShape::Voigt => "Voigt",
            PeakShape::Asym2Sig => "Asym2Sig",
            PeakShape::Bigaussian => "Bigaussian",
            PeakShape::Bwf => "BWF",
            PeakShape::Cce => "CCE",
            PeakShape::ConsGaussian => "ConsGaussian",
            PeakShape::DoniachSunjic => "DoniachSunjic",
            PeakShape::Ecs => "ECS",
            PeakShape::FraserSuzuki => "FraserSuzuki",
            PeakShape::GaussAmp => "GaussAmp",
            PeakShape::Gaussian => "Gaussian",
            PeakShape::GaussianLorenCross => "Gaussian_LorenCross",
            PeakShape::GaussMod => "GaussMod",
            PeakShape::Gcas => "GCAS",
            PeakShape::Hvl => "HVL",
            PeakShape::InvsPoly => "InvsPoly",
            PeakShape::LogNormal => "LogNormal",
            PeakShape::PearsonVII => "PearsonVII",
            PeakShape::PsdVoigt1 => "PsdVoigt1",
            PeakShape::PsdVoigt2 => "PsdVoigt2",
            PeakShape::Pulse => "Pulse",
            PeakShape::SchulzFlory => "SchulzFlory",
            PeakShape::Sine => "Sine",
            PeakShape::SineDamp => "SineDamp",
            PeakShape::SineSqr => "SineSqr",
            PeakShape::Weibull3 => "Weibull3",
        }
    }

    /// The function of this name (letter case does not matter; `-` counts as `_`).
    pub fn from_name(name: &str) -> Option<PeakShape> {
        let name = name.trim().replace('-', "_");
        PeakShape::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(&name))
    }

    /// The parameters of one peak and what they do, in Origin's order without `y0`.
    pub fn params(self) -> &'static [(&'static str, Role)] {
        match self {
            PeakShape::Gauss | PeakShape::Lorentz => &[("xc", C), ("w", W), ("A", A)],
            PeakShape::Voigt => &[("xc", C), ("A", A), ("wG", W), ("wL", W)],
            PeakShape::Asym2Sig => &[("xc", C), ("A", A), ("w1", W), ("w2", W), ("w3", W)],
            PeakShape::Bigaussian => &[("xc", C), ("H", A), ("w1", W), ("w2", W)],
            PeakShape::Bwf => &[("xc", C), ("H", A), ("w", W), ("q", S)],
            PeakShape::Cce => &[("xc1", C), ("A", A), ("w", W), ("k2", S), ("xc2", S), ("B", S), ("k3", S), ("xc3", S)],
            PeakShape::ConsGaussian => &[("xc", C), ("A", A), ("w1", W), ("w2", W)],
            PeakShape::DoniachSunjic => &[("xc", C), ("H", A), ("w", W), ("a", S)],
            PeakShape::Ecs | PeakShape::Gcas => &[("xc", C), ("A", A), ("w", W), ("a3", S), ("a4", S)],
            PeakShape::FraserSuzuki => &[("xc", C), ("A", A), ("w", W), ("a3", S)],
            PeakShape::GaussAmp | PeakShape::LogNormal | PeakShape::SchulzFlory => &[("xc", C), ("w", W), ("A", A)],
            PeakShape::Sine | PeakShape::SineSqr => &[("xc", C), ("w", W), ("A", A)],
            PeakShape::Gaussian => &[("xc", C), ("A", A), ("w", W)],
            PeakShape::GaussianLorenCross => &[("xc", C), ("A", A), ("w", W), ("s", S)],
            PeakShape::GaussMod => &[("A", A), ("xc", C), ("w", W), ("t0", S)],
            PeakShape::Hvl => &[("xc", C), ("A", A), ("w", W), ("d", S)],
            PeakShape::InvsPoly => &[("xc", C), ("w", W), ("A", A), ("A1", S), ("A2", S), ("A3", S)],
            PeakShape::PearsonVII => &[("xc", C), ("A", A), ("w", W), ("m", S)],
            PeakShape::PsdVoigt1 => &[("xc", C), ("A", A), ("w", W), ("mu", S)],
            PeakShape::PsdVoigt2 => &[("xc", C), ("A", A), ("wG", W), ("wL", W), ("mu", S)],
            PeakShape::Pulse => &[("x0", C), ("A", A), ("t1", W), ("P", S), ("t2", W)],
            PeakShape::SineDamp => &[("xc", C), ("w", W), ("t0", S), ("A", A)],
            PeakShape::Weibull3 => &[("xc", C), ("A", A), ("w1", W), ("w2", S)],
        }
    }

    /// The published formula of one peak, without `y0`.
    pub fn formula(self) -> &'static str {
        match self {
            PeakShape::Gauss => "A/(w sqrt(pi/2)) exp(-2 ((x-xc)/w)^2)",
            PeakShape::Lorentz => "2 A/pi * w / (4 (x-xc)^2 + w^2)",
            PeakShape::Voigt => "a Gauss of FWHM wG convolved with a Lorentz of FWHM wL, area A",
            PeakShape::Asym2Sig => "A / (1+exp(-(x-xc+w1/2)/w2)) (1 - 1/(1+exp(-(x-xc-w1/2)/w3)))",
            PeakShape::Bigaussian => "H exp(-0.5 ((x-xc)/w1)^2) below xc, with w2 above",
            PeakShape::Bwf => "H (1+(x-xc)/(q w))^2 / (1+((x-xc)/w)^2)",
            PeakShape::Cce => {
                "A (exp(-(x-xc1)^2/(2 w)) + (1-0.5 (1-tanh(k2 (x-xc2)))) B exp(-0.5 k3 (|x-xc3|+(x-xc3))))"
            }
            PeakShape::ConsGaussian => "A/(s sqrt(2 pi)) exp(-0.5 ((x-xc)/s)^2), s = w1 + w2 xc",
            PeakShape::DoniachSunjic => "H cos(pi a/2 + (1-a) atan((x-xc)/w)) / (w^2+(x-xc)^2)^((1-a)/2)",
            PeakShape::Ecs => {
                "A/(w sqrt(2 pi)) exp(-z^2/2) (1 + a3/3! z (z^2-3) + a4/4! (z^4-6 z^3+3) + 10 a3^2/6! (z^6-15 z^4+45 z^2-15)), z = (x-xc)/w"
            }
            PeakShape::FraserSuzuki => "A exp(-ln2 (ln(1+2 a3 (x-xc)/w)/a3)^2)",
            PeakShape::GaussAmp => "A exp(-0.5 ((x-xc)/w)^2)",
            PeakShape::Gaussian => "A/(w sqrt(pi/(4 ln2))) exp(-4 ln2 ((x-xc)/w)^2)",
            PeakShape::GaussianLorenCross => "A / (1 + s ((x-xc)/w)^2 exp(0.5 (1-s) ((x-xc)/w)^2))",
            PeakShape::GaussMod => "A/t0 exp(0.5 (w/t0)^2 - (x-xc)/t0) (erf(((x-xc)/w - w/t0)/sqrt2)+1)/2",
            PeakShape::Gcas => {
                "A/(w sqrt(2 pi)) exp(-z^2/2) (1 + |a3/3! (z^3-3 z) + a4/4! (z^4-6 z^3+3)|), z = (x-xc)/w"
            }
            PeakShape::Hvl => {
                "A w/(d sqrt(2 pi) xc) exp(-0.5 ((x-xc)/w)^2) / (exp(1-d xc/w^2) + 0.5 (1+erf((x-xc)/(w sqrt2))))"
            }
            PeakShape::InvsPoly => "A / (1 + A1 u^2 + A2 u^4 + A3 u^6), u = 2 (x-xc)/w",
            PeakShape::LogNormal => "A/(sqrt(2 pi) w x) exp(-ln(x/xc)^2/(2 w^2))",
            PeakShape::PearsonVII => {
                "A 2 G(m) sqrt(2^(1/m)-1)/(sqrt(pi) w G(m-0.5)) (1 + 4 (2^(1/m)-1) ((x-xc)/w)^2)^(-m)"
            }
            PeakShape::PsdVoigt1 => {
                "A (mu 2/pi w/(4 (x-xc)^2+w^2) + (1-mu) sqrt(4 ln2)/(sqrt(pi) w) exp(-4 ln2 ((x-xc)/w)^2))"
            }
            PeakShape::PsdVoigt2 => {
                "A (mu 2/pi wL/(4 (x-xc)^2+wL^2) + (1-mu) sqrt(4 ln2)/(sqrt(pi) wG) exp(-4 ln2 ((x-xc)/wG)^2))"
            }
            PeakShape::Pulse => "A (1-exp(-(x-x0)/t1))^P exp(-(x-x0)/t2) from x0 on",
            PeakShape::SchulzFlory => "A exp((xc-x)/w) (x/xc)^(xc/w)",
            PeakShape::Sine => "A sin(pi (x-xc)/w)",
            PeakShape::SineDamp => "A exp(-x/t0) sin(pi (x-xc)/w)",
            PeakShape::SineSqr => "A sin(pi (x-xc)/w)^2",
            PeakShape::Weibull3 => {
                "A ((w2-1)/w2)^((1-w2)/w2) u^(w2-1) exp(-u^w2 + (w2-1)/w2), u = (x-xc)/w1 + ((w2-1)/w2)^(1/w2)"
            }
        }
    }

    /// Whether the function repeats for ever, so that it has no area, width or moments of its own.
    pub fn is_periodic(self) -> bool {
        matches!(self, PeakShape::Sine | PeakShape::SineDamp | PeakShape::SineSqr)
    }

    /// Whether Origin keeps the amplitude of this function at 0 or above.
    pub fn is_positive_only(self) -> bool {
        matches!(
            self,
            PeakShape::Ecs | PeakShape::PearsonVII | PeakShape::Sine | PeakShape::SineDamp | PeakShape::Pulse
        )
    }

    /// Value of one peak (without baseline) at `x`; `p` holds that peak's parameters in the order
    /// of [`PeakShape::params`].
    pub fn eval(self, p: &[f64], x: f64) -> f64 {
        let gauss = |z: f64| (-0.5 * z * z).exp();
        match self {
            PeakShape::Gauss | PeakShape::Lorentz => self.value(p[0], p[1], p[2], x),
            PeakShape::Voigt => voigt(x, 0.0, p[0], p[1], p[2], p[3]),
            PeakShape::Asym2Sig => {
                let rise = 1.0 / (1.0 + (-(x - p[0] + p[2] / 2.0) / p[3]).exp());
                let fall = 1.0 / (1.0 + ((x - p[0] - p[2] / 2.0) / p[4]).exp());
                p[1] * rise * fall
            }
            PeakShape::Bigaussian => p[1] * gauss((x - p[0]) / if x < p[0] { p[2] } else { p[3] }),
            PeakShape::Bwf => {
                let z = (x - p[0]) / p[2];
                p[1] * (1.0 + z / p[3]).powi(2) / (1.0 + z * z)
            }
            PeakShape::Cce => {
                let main = (-(x - p[0]).powi(2) / (2.0 * p[2])).exp();
                let step = 0.5 * (1.0 + (p[3] * (x - p[4])).tanh());
                let tail = p[5] * (-p[6] * (x - p[7]).max(0.0)).exp();
                p[1] * (main + if step == 0.0 { 0.0 } else { step * tail })
            }
            PeakShape::ConsGaussian => {
                let s = p[2] + p[3] * p[0];
                p[1] * gauss((x - p[0]) / s) / (s * TAU.sqrt())
            }
            PeakShape::DoniachSunjic => {
                let (d, a) = (x - p[0], p[3]);
                p[1] * (PI * a / 2.0 + (1.0 - a) * (d / p[2]).atan()).cos() / d.hypot(p[2]).powf(1.0 - a)
            }
            PeakShape::Ecs => {
                let z = (x - p[0]) / p[2];
                let z2 = z * z;
                let bracket = 1.0
                    + p[3] / 6.0 * z * (z2 - 3.0)
                    + p[4] / 24.0 * (z2 * z2 - 6.0 * z2 * z + 3.0)
                    + p[3] * p[3] / 72.0 * (((z2 - 15.0) * z2 + 45.0) * z2 - 15.0);
                p[1] / (p[2] * TAU.sqrt()) * gauss(z) * bracket
            }
            PeakShape::FraserSuzuki => {
                let u = 2.0 * (x - p[0]) / p[2];
                let v = p[3] * u;
                let t = if v <= -1.0 {
                    return 0.0;
                } else if p[3] == 0.0 {
                    u
                } else {
                    v.ln_1p() / p[3]
                };
                p[1] * (-LN_2 * t * t).exp()
            }
            PeakShape::GaussAmp => p[2] * gauss((x - p[0]) / p[1]),
            PeakShape::Gaussian => {
                p[1] / (p[2] * (PI / (4.0 * LN_2)).sqrt()) * (-4.0 * LN_2 * ((x - p[0]) / p[2]).powi(2)).exp()
            }
            PeakShape::GaussianLorenCross => {
                let z2 = ((x - p[0]) / p[2]).powi(2);
                let t = p[3] * z2;
                p[1] / (1.0 + if t == 0.0 { 0.0 } else { t * (0.5 * (1.0 - p[3]) * z2).exp() })
            }
            PeakShape::GaussMod => gauss_mod(x, 0.0, p[0], p[1], p[2], p[3]),
            PeakShape::Gcas => {
                let z = (x - p[0]) / p[2];
                let z2 = z * z;
                let more = p[3] / 6.0 * z * (z2 - 3.0) + p[4] / 24.0 * (z2 * z2 - 6.0 * z2 * z + 3.0);
                p[1] / (p[2] * TAU.sqrt()) * gauss(z) * (1.0 + more.abs())
            }
            PeakShape::Hvl => {
                let z = (x - p[0]) / p[2];
                let g = gauss(z);
                if g == 0.0 {
                    return 0.0;
                }
                let k = p[0] * p[3] / p[2];
                p[1] * g / (k * TAU.sqrt()) / ((1.0 - k / p[2]).exp() + normal_cdf(z))
            }
            PeakShape::InvsPoly => {
                let u2 = (2.0 * (x - p[0]) / p[1]).powi(2);
                p[2] / (1.0 + u2 * (p[3] + u2 * (p[4] + u2 * p[5])))
            }
            PeakShape::LogNormal => {
                if x <= 0.0 {
                    return 0.0;
                }
                p[2] / (TAU.sqrt() * p[1] * x) * gauss(log_ratio(x, p[0]) / p[1])
            }
            PeakShape::PearsonVII => {
                let m = p[3];
                let c = (LN_2 / m).exp_m1();
                let norm = 2.0 * (ln_gamma(m) - ln_gamma(m - 0.5)).exp() * c.sqrt() / (PI.sqrt() * p[2]);
                p[1] * norm * (-m * (4.0 * c * ((x - p[0]) / p[2]).powi(2)).ln_1p()).exp()
            }
            PeakShape::PsdVoigt1 => self.pseudo_voigt(p[0], p[1], p[2], p[2], p[3], x),
            PeakShape::PsdVoigt2 => self.pseudo_voigt(p[0], p[1], p[2], p[3], p[4], x),
            PeakShape::Pulse => {
                let u = x - p[0];
                if u < 0.0 { 0.0 } else { p[1] * (-(-u / p[2]).exp_m1()).powf(p[3]) * (-u / p[4]).exp() }
            }
            PeakShape::SchulzFlory => {
                if x <= 0.0 {
                    return 0.0;
                }
                p[2] * (p[0] / p[1] * log_less_line(x, p[0])).exp()
            }
            PeakShape::Sine => p[2] * (PI * (x - p[0]) / p[1]).sin(),
            PeakShape::SineDamp => p[3] * (-x / p[2]).exp() * (PI * (x - p[0]) / p[1]).sin(),
            PeakShape::SineSqr => p[2] * (PI * (x - p[0]) / p[1]).sin().powi(2),
            PeakShape::Weibull3 => {
                let (w2, e) = (p[3], (p[3] - 1.0) / p[3]);
                let u = (x - p[0]) / p[2] + e.powf(1.0 / w2);
                if u <= 0.0 { 0.0 } else { p[1] * e.powf(-e) * u.powf(w2 - 1.0) * (e - u.powf(w2)).exp() }
            }
        }
    }

    fn pseudo_voigt(self, xc: f64, area: f64, wg: f64, wl: f64, mu: f64, x: f64) -> f64 {
        let d2 = (x - xc).powi(2);
        let lorentz = 2.0 / PI * wl / (4.0 * d2 + wl * wl);
        let gauss = (4.0 * LN_2 / PI).sqrt() / wg * (-4.0 * LN_2 * d2 / (wg * wg)).exp();
        area * (mu * lorentz + (1.0 - mu) * gauss)
    }

    /// Bounds of the parameters for a fit that starts at `initial`: Origin's published ones, and where the
    /// function is not defined everywhere the edge of its definition. Widths stay above 1e-4 of their start.
    pub(crate) fn bounds(self, initial: &[f64]) -> Vec<(Option<f64>, Option<f64>)> {
        let width = |k: usize| (Some(initial[k] * 1e-4), None);
        self.params()
            .iter()
            .enumerate()
            .map(|(k, &(name, role))| match (self, name) {
                // A Lorentzian width of 0 is a pure Gauss; a negative one has no meaning.
                (PeakShape::Voigt, "wL") | (PeakShape::ConsGaussian, "w2") => (Some(0.0), None),
                (PeakShape::LogNormal | PeakShape::SchulzFlory, "xc") => (Some(initial[k] * 1e-4), None),
                (PeakShape::Weibull3, "w2") => (Some(1.0 + 1e-6), None),
                (PeakShape::GaussMod, "t0") | (PeakShape::SineDamp, "t0") => width(k),
                (PeakShape::Pulse, "P") => (Some(0.0), None),
                (PeakShape::PearsonVII, "m") => (Some(0.501), Some(170.0)),
                (PeakShape::GaussianLorenCross, "s") => (Some(1e-6), None),
                (PeakShape::DoniachSunjic, "a") => (None, Some(0.999)),
                // The function has a pole at d = 0.
                (PeakShape::Hvl, "d") if initial[k] > 0.0 => width(k),
                (PeakShape::Hvl, "d") => (None, Some(initial[k] * 1e-4)),
                _ if role == Role::Width => width(k),
                _ if role == Role::Amplitude && self.is_positive_only() => (Some(0.0), None),
                _ => (None, None),
            })
            .collect()
    }

    /// Starting parameters of one peak with the given centre, FWHM and height; `halves` are its widths at
    /// half height left and right of the centre, which tell which way a skewed peak leans.
    pub(crate) fn initial(self, start: &PeakStart, halves: Option<(f64, f64)>) -> Vec<f64> {
        let (c, h) = (start.center, start.height);
        let fwhm = start.fwhm.abs().max(f64::MIN_POSITIVE);
        let sigma = fwhm / fwhm_per_sigma();
        // Right over left width. Overlapping peaks cut each other's sides, so it is not trusted far from 1.
        let ratio = match halves {
            Some((l, r)) if l > 0.0 && r > 0.0 && (r / l).is_finite() => (r / l).clamp(0.25, 4.0),
            _ => 1.0,
        };
        let lean = ratio.ln();
        let sides = (fwhm / (1.0 + ratio), fwhm * ratio / (1.0 + ratio));
        match self {
            PeakShape::Gauss | PeakShape::Lorentz => {
                let w = self.width_from_fwhm(fwhm);
                vec![c, w, self.area_from_height(w, h)]
            }
            PeakShape::Voigt => {
                // Equal Gaussian and Lorentzian widths, as Origin's `Voigt` initialisation.
                let w = self.width_from_fwhm(fwhm);
                vec![c, self.area_from_height(w, h), w, w]
            }
            PeakShape::GaussAmp => vec![c, sigma, h],
            PeakShape::Gaussian => vec![c, h * sigma * TAU.sqrt(), fwhm],
            PeakShape::ConsGaussian => vec![c, h * sigma * TAU.sqrt(), sigma, 0.0],
            PeakShape::Bigaussian => {
                let s = fwhm_per_sigma() / 2.0;
                vec![c, h, sides.0 / s, sides.1 / s]
            }
            PeakShape::FraserSuzuki => {
                let a = if lean.abs() < 0.02 { 0.02 } else { lean };
                vec![c, h, fwhm * a / a.sinh(), a]
            }
            PeakShape::DoniachSunjic => vec![c, h * fwhm / 2.0, fwhm / 2.0, (-0.1 * lean).clamp(-0.1, 0.1) + 0.01],
            PeakShape::Cce => vec![c, h, sigma * sigma, 2.0 / fwhm, c + fwhm, 0.1, 1.0 / fwhm, c + fwhm],
            PeakShape::LogNormal => {
                // Half height at the maximum times exp(+-1.177 w).
                let w = (fwhm / (2.0 * c.abs())).asinh() / (fwhm_per_sigma() / 2.0);
                let xc = c * (w * w).exp();
                vec![xc, w, h * TAU.sqrt() * w * xc * (-w * w / 2.0).exp()]
            }
            PeakShape::SchulzFlory => vec![c, sigma * sigma / c, h],
            PeakShape::Sine => vec![c - 0.75 * fwhm, 1.5 * fwhm, h],
            PeakShape::SineSqr => vec![c - fwhm, 2.0 * fwhm, h],
            PeakShape::SineDamp => {
                let t0 = (10.0 * fwhm).max(c.abs());
                vec![c - 0.75 * fwhm, 1.5 * fwhm, t0, h * (c / t0).exp()]
            }
            PeakShape::Pulse => {
                // (1 - e^-u) e^-u: maximum 1/4 at ln 2, width at half height ln((1 + s) / (1 - s)), s = sqrt(1/2).
                let t = fwhm / ((1.0 + 0.5f64.sqrt()) / (1.0 - 0.5f64.sqrt())).ln();
                vec![c - t * LN_2, 4.0 * h, t, 1.0, t]
            }
            PeakShape::Hvl => {
                // The distortion d xc / w^2 = 1; the maximum lies beside xc.
                let mut p = vec![if c == 0.0 { 1e-3 * fwhm } else { c }, h, sigma, 0.0];
                for _ in 0..4 {
                    p[3] = p[2] * p[2] / p[0];
                    let peak = FittedPeak::new(self, &p);
                    let (at, width, height) = (peak.center(), peak.width_at(0.5), peak.height());
                    if !(at.is_finite() && width > 0.0 && height != 0.0) {
                        break;
                    }
                    p[0] += c - at;
                    p[2] *= fwhm / width;
                    p[1] *= h / height * fwhm / width;
                }
                p[3] = p[2] * p[2] / p[0];
                p
            }
            PeakShape::Asym2Sig => {
                let left = 1.0 / (1.0 + ratio);
                self.scaled(&[0.0, 1.0, 1.0, 0.4 * left, 0.4 * (1.0 - left)], start, false)
            }
            PeakShape::Bwf => {
                let q = if lean.abs() < 0.1 { 10.0 } else { 4.0 };
                self.scaled(&[0.0, 1.0, 1.0, if lean < 0.0 { -q } else { q }], start, false)
            }
            PeakShape::GaussMod => {
                let t = if ratio > 1.6 {
                    2.0
                } else if ratio > 1.1 {
                    1.0
                } else {
                    0.5
                };
                self.scaled(&[1.0, 0.0, 1.0, t], start, true)
            }
            PeakShape::Ecs => self.scaled(&[0.0, 1.0, 1.0, if lean < 0.0 { -0.3 } else { 0.3 }, 0.1], start, true),
            PeakShape::Gcas => self.scaled(&[0.0, 1.0, 1.0, if lean < 0.0 { -0.1 } else { 0.1 }, 0.1], start, true),
            PeakShape::GaussianLorenCross => self.scaled(&[0.0, 1.0, 1.0, 0.5], start, false),
            PeakShape::InvsPoly => self.scaled(&[0.0, 1.0, 1.0, 0.8, 0.1, 0.1], start, false),
            PeakShape::PearsonVII => self.scaled(&[0.0, 1.0, 1.0, 2.0], start, true),
            PeakShape::PsdVoigt1 => self.scaled(&[0.0, 1.0, 1.0, 0.5], start, true),
            PeakShape::PsdVoigt2 => self.scaled(&[0.0, 1.0, 1.0, 1.0, 0.5], start, true),
            PeakShape::Weibull3 => self.scaled(&[0.0, 1.0, 1.0, if ratio > 1.2 { 2.0 } else { 3.0 }], start, false),
        }
    }

    /// The parameters of `unit` (a peak near 0 of width about 1) moved and scaled to the maximum, FWHM and
    /// height of `start`. `area` says that the amplitude is an area. For functions of `(x - xc) / w` only.
    fn scaled(self, unit: &[f64], start: &PeakStart, area: bool) -> Vec<f64> {
        let peak = FittedPeak::new(self, unit);
        let k = start.fwhm.abs().max(f64::MIN_POSITIVE) / peak.width_at(0.5);
        let height = start.height / peak.height();
        unit.iter()
            .zip(self.params())
            .map(|(&v, &(name, role))| match role {
                Role::Center => start.center - k * peak.center(),
                Role::Width => v * k,
                Role::Amplitude => v * height * if area { k } else { 1.0 },
                // A time constant is a length.
                Role::Shape if name == "t0" => v * k,
                Role::Shape => v,
            })
            .collect()
    }
}
