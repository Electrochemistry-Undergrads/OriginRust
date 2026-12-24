//! Sum-of-peaks model for the multi-peak fit: several peaks, each one of the 28 functions of Origin's Peak
//! Analyzer ([`crate::peak_shapes`]), on a constant or sloped baseline, with starting values per peak.
//!
//! The peak shapes use Origin's `Gauss`, `Lorentz` and `Voigt` parameterisation, so a single peak
//! fitted here agrees with the library functions of the same name:
//!
//! - Gauss: `A / (w sqrt(pi/2)) * exp(-2 ((x - xc) / w)^2)`, FWHM `w sqrt(ln 4)`;
//! - Lorentz: `2 A / pi * w / (4 (x - xc)^2 + w^2)`, FWHM `w`;
//! - Voigt: the convolution of a Gauss of FWHM `wG` and a Lorentz of FWHM `wL` with area `A`
//!   ([`crate::library::voigt`]); FWHM `0.5346 wL + sqrt(0.2166 wL^2 + wG^2)`, the derived
//!   parameter of Origin's `Voigt` (Olivero and Longbothum's approximation).
//!
//! Parameters are named `y0`, (`m` for a sloped baseline), then per peak `xc1 w1 A1 xc2 w2 A2 ...`
//! for Gauss and Lorentz, and `xc1 A1 wG1 wL1 ...` (Origin's order) for Voigt. A name that ends in a digit
//! takes Origin's two underscores before the peak number: `w1__2` is `w1` of peak 2.

use std::f64::consts::PI;
use std::sync::Arc;

use crate::library::voigt;
use crate::nlsf::FitFunction;
use crate::peak_properties::FittedPeak;
use crate::peak_shapes::Role;

/// The shape of every peak of the sum. A theme file holds these names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PeakShape {
    Gauss,
    Lorentz,
    /// Origin's `Voigt`: four parameters per peak (`xc A wG wL`).
    Voigt,
    Asym2Sig,
    Bigaussian,
    #[serde(rename = "BWF")]
    Bwf,
    #[serde(rename = "CCE")]
    Cce,
    /// All ConsGaussian peaks of a fit share `w1` and `w2`: the width is a line in the centre.
    ConsGaussian,
    DoniachSunjic,
    #[serde(rename = "ECS")]
    Ecs,
    FraserSuzuki,
    GaussAmp,
    Gaussian,
    #[serde(rename = "Gaussian_LorenCross")]
    GaussianLorenCross,
    GaussMod,
    #[serde(rename = "GCAS")]
    Gcas,
    #[serde(rename = "HVL")]
    Hvl,
    InvsPoly,
    LogNormal,
    PearsonVII,
    PsdVoigt1,
    PsdVoigt2,
    Pulse,
    SchulzFlory,
    Sine,
    SineDamp,
    SineSqr,
    Weibull3,
}

/// One fitted peak, from its parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakSummary {
    pub center: f64,
    pub height: f64,
    pub fwhm: f64,
    pub area: f64,
}

/// FWHM of a Voigt peak from its Gaussian and Lorentzian FWHM, as Origin's `Voigt` derives it.
pub fn voigt_fwhm(wg: f64, wl: f64) -> f64 {
    0.5346 * wl + (0.2166 * wl * wl + wg * wg).sqrt()
}

/// FWHM of a Voigt peak with `wG = wL = 1` (1.637...).
fn voigt_unit_fwhm() -> f64 {
    voigt_fwhm(1.0, 1.0)
}

/// The baseline under the peaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FitBaseline {
    Constant,
    Linear,
}

/// Starting values of one peak.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakStart {
    pub center: f64,
    pub fwhm: f64,
    pub height: f64,
}

/// Origin's Preset Bounds By (Find Peaks page, Peak Fitting Bounds): how far the centre, the widths and the
/// height or area of every peak may move from their starting values, down and up.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct PeakBounds {
    /// By Percentage: the numbers are percentages of the starting value's size. Otherwise By Difference.
    #[serde(default)]
    pub percent: bool,
    #[serde(default)]
    pub center: Option<(f64, f64)>,
    #[serde(default)]
    pub width: Option<(f64, f64)>,
    /// Of the height or the area, whichever parameter the function has.
    #[serde(default)]
    pub amplitude: Option<(f64, f64)>,
}

impl PeakBounds {
    fn check(&self) -> Result<(), String> {
        for (name, b) in [("centre", self.center), ("width", self.width), ("height (area)", self.amplitude)] {
            if let Some((lo, hi)) = b
                && !(lo >= 0.0 && hi >= 0.0 && lo.is_finite() && hi.is_finite())
            {
                return Err(format!("the preset bounds of the {name} must be distances of 0 or more"));
            }
        }
        Ok(())
    }

    /// The lower and upper bound of a parameter that starts at `v` and does `role`.
    fn around(&self, role: Role, v: f64) -> Option<(f64, f64)> {
        let (lo, hi) = match role {
            Role::Center => self.center,
            Role::Width => self.width,
            Role::Amplitude => self.amplitude,
            Role::Shape => None,
        }?;
        let unit = if self.percent { v.abs() / 100.0 } else { 1.0 };
        Some((v - lo * unit, v + hi * unit))
    }
}

impl PeakShape {
    /// Number of parameters of one peak.
    pub fn params_per_peak(self) -> usize {
        self.params().len()
    }

    /// Names of the parameters of peak `i` (1-based), in the order of the parameter vector.
    pub fn param_names(self, i: usize) -> Vec<String> {
        let own = |name: &str| {
            let sep = if name.ends_with(|c: char| c.is_ascii_digit()) { "__" } else { "" };
            format!("{name}{sep}{i}")
        };
        self.params().iter().map(|(name, _)| own(name)).collect()
    }

    /// Centre, height, FWHM and area of one peak from its parameters. The centre is where the maximum is,
    /// and a value that does not exist (the area of a sine) is missing.
    pub fn summary(self, p: &[f64]) -> PeakSummary {
        match self {
            PeakShape::Gauss | PeakShape::Lorentz => {
                PeakSummary { center: p[0], height: self.height(p[1], p[2]), fwhm: self.fwhm(p[1]), area: p[2] }
            }
            PeakShape::Voigt => {
                PeakSummary { center: p[0], height: self.eval(p, p[0]), fwhm: voigt_fwhm(p[2], p[3]), area: p[1] }
            }
            _ => {
                let peak = FittedPeak::new(self, p);
                PeakSummary {
                    center: peak.center(),
                    height: peak.height(),
                    fwhm: peak.width_at(0.5),
                    area: peak.area(),
                }
            }
        }
    }

    /// Value of a Gauss or Lorentz peak (without baseline) at `x`, from its centre, width
    /// parameter and area. A Voigt has two widths: use [`PeakShape::eval`]. This and the four functions
    /// below are for Gauss, Lorentz and Voigt; the other shapes give a missing value.
    pub fn value(self, xc: f64, w: f64, area: f64, x: f64) -> f64 {
        match self {
            PeakShape::Gauss => area / (w * (PI / 2.0).sqrt()) * (-2.0 * ((x - xc) / w).powi(2)).exp(),
            PeakShape::Lorentz => 2.0 * area / PI * w / (4.0 * (x - xc).powi(2) + w * w),
            PeakShape::Voigt => voigt(x, 0.0, xc, area, w, w),
            _ => f64::NAN,
        }
    }

    /// FWHM of a Gauss or Lorentz peak from its width parameter (a Voigt with `wG = wL = w`).
    pub fn fwhm(self, w: f64) -> f64 {
        match self {
            PeakShape::Gauss => w * 4.0_f64.ln().sqrt(),
            PeakShape::Lorentz => w,
            PeakShape::Voigt => voigt_fwhm(w, w),
            _ => f64::NAN,
        }
    }

    pub fn height(self, w: f64, area: f64) -> f64 {
        self.value(0.0, w, area, 0.0)
    }

    /// The width parameter `w` that gives the FWHM `fwhm` (a Voigt with `wG = wL = w`).
    pub fn width_from_fwhm(self, fwhm: f64) -> f64 {
        match self {
            PeakShape::Gauss => fwhm / 4.0_f64.ln().sqrt(),
            PeakShape::Lorentz => fwhm,
            PeakShape::Voigt => fwhm / voigt_unit_fwhm(),
            _ => f64::NAN,
        }
    }

    /// The area parameter of a peak with the given height and width parameter.
    pub fn area_from_height(self, w: f64, height: f64) -> f64 {
        match self {
            PeakShape::Gauss => height * w * (PI / 2.0).sqrt(),
            PeakShape::Lorentz => height * PI * w / 2.0,
            PeakShape::Voigt => height / voigt(0.0, 0.0, 0.0, 1.0, w, w),
            _ => f64::NAN,
        }
    }
}

/// Builds the fit function for `starts.len()` peaks of one shape. Widths are bounded to be positive.
pub fn multi_peak_function(shape: PeakShape, baseline: FitBaseline, starts: &[PeakStart]) -> FitFunction {
    multi_peak_function_of(&vec![shape; starts.len()], baseline, starts)
}

/// Builds the fit function for `starts.len()` peaks, peak `k` of shape `shapes[k]` (a shorter list
/// repeats its last shape; an empty one means Gauss). Parameters are named per peak by its shape,
/// so `xc1 w1 A1 xc2 A2 wG2 wL2` for a Gauss and a Voigt.
pub fn multi_peak_function_of(shapes: &[PeakShape], baseline: FitBaseline, starts: &[PeakStart]) -> FitFunction {
    build(&shapes_for(shapes, starts.len()), baseline, starts, &[]).func
}

/// A multi-peak fit function and where the parameters of each peak are.
#[derive(Debug, Clone)]
pub struct MultiPeak {
    pub func: FitFunction,
    peaks: Vec<(PeakShape, Vec<usize>)>,
}

impl MultiPeak {
    /// The model of `starts.len()` peaks as [`multi_peak_function_of`], with the widths at half height left
    /// and right of each centre (`halves`, may be empty) for the start of a skewed function, and `bounds` for
    /// every peak. Refused where a function cannot have such a peak.
    pub fn new(
        shapes: &[PeakShape],
        baseline: FitBaseline,
        starts: &[PeakStart],
        halves: &[(f64, f64)],
        bounds: Option<&PeakBounds>,
    ) -> Result<MultiPeak, String> {
        let shapes = shapes_for(shapes, starts.len());
        for (k, (shape, s)) in shapes.iter().zip(starts).enumerate() {
            let what = format!("{} cannot describe peak {} at X = {}", shape.name(), k + 1, s.center);
            if shape.is_positive_only() && s.height < 0.0 {
                return Err(format!("{what}: its amplitude cannot be negative"));
            }
            if matches!(shape, PeakShape::LogNormal | PeakShape::SchulzFlory) && s.center <= 0.0 {
                return Err(format!("{what}: it is defined for X above 0 only"));
            }
        }
        let mut m = build(&shapes, baseline, starts, halves);
        if let Some(b) = bounds {
            b.check()?;
            if b.width.is_some() && shapes.contains(&PeakShape::ConsGaussian) {
                return Err(
                    "bounds of the width cannot be preset for ConsGaussian, whose peaks share their widths".into()
                );
            }
            for (shape, at) in &m.peaks {
                for (&(_, role), &i) in shape.params().iter().zip(at) {
                    let q = &mut m.func.params[i];
                    if let Some((lo, hi)) = b.around(role, q.initial) {
                        q.lower = Some(q.lower.map_or(lo, |v| v.max(lo)));
                        q.upper = Some(q.upper.map_or(hi, |v| v.min(hi)));
                    }
                }
            }
        }
        Ok(m)
    }

    /// Number of peaks.
    pub fn len(&self) -> usize {
        self.peaks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.peaks.is_empty()
    }

    /// The function of peak `k` (from 0).
    pub fn shape(&self, k: usize) -> PeakShape {
        self.peaks[k].0
    }

    /// Where the parameters of peak `k` stand in the parameter vector.
    pub fn indices(&self, k: usize) -> &[usize] {
        &self.peaks[k].1
    }

    /// The parameters of peak `k` taken from the whole vector.
    pub fn params_of(&self, k: usize, all: &[f64]) -> Vec<f64> {
        self.peaks[k].1.iter().map(|&i| all[i]).collect()
    }
}

fn build(shapes: &[PeakShape], baseline: FitBaseline, starts: &[PeakStart], halves: &[(f64, f64)]) -> MultiPeak {
    let sloped = baseline == FitBaseline::Linear;
    let mut names: Vec<String> = vec!["y0".to_string()];
    if sloped {
        names.push("m".to_string());
    }
    let mut values = vec![f64::NAN; names.len()];
    let mut limits = vec![(None, None); names.len()];
    let mut peaks: Vec<(PeakShape, Vec<usize>)> = Vec::with_capacity(shapes.len());
    for (k, (&shape, start)) in shapes.iter().zip(starts).enumerate() {
        let initial = shape.initial(start, halves.get(k).copied());
        let bounds = shape.bounds(&initial);
        // The widths of the first ConsGaussian peak serve all of them.
        let shared = peaks.iter().find(|p| shape == PeakShape::ConsGaussian && p.0 == shape).map(|p| p.1.clone());
        let mut at = Vec::with_capacity(initial.len());
        for (j, name) in shape.param_names(k + 1).into_iter().enumerate() {
            if let Some(first) = shared.as_ref().filter(|_| shape.params()[j].1 == Role::Width) {
                at.push(first[j]);
                continue;
            }
            at.push(names.len());
            names.push(name);
            values.push(initial[j]);
            limits.push(bounds[j]);
        }
        peaks.push((shape, at));
    }
    // The line through the widths found: w1 + w2 xc.
    let cons: Vec<(f64, f64, usize, usize)> = peaks
        .iter()
        .zip(starts)
        .enumerate()
        .filter(|(_, (p, _))| p.0 == PeakShape::ConsGaussian)
        .map(|(k, (p, s))| (s.center, shapes[k].initial(s, None)[2], p.1[2], p.1[3]))
        .collect();
    if cons.len() >= 2 {
        let n = cons.len() as f64;
        let (mx, my) = (cons.iter().map(|c| c.0).sum::<f64>() / n, cons.iter().map(|c| c.1).sum::<f64>() / n);
        let xx: f64 = cons.iter().map(|c| (c.0 - mx).powi(2)).sum();
        let xy: f64 = cons.iter().map(|c| (c.0 - mx) * (c.1 - my)).sum();
        // w1 must stay above 0 and w2 at 0 or above.
        let steepest = if mx > 0.0 { 0.9 * my / mx } else { f64::INFINITY };
        let slope = if xx > 0.0 { (xy / xx).clamp(0.0, steepest) } else { 0.0 };
        values[cons[0].2] = my - slope * mx;
        values[cons[0].3] = slope;
        limits[cons[0].2] = (Some(values[cons[0].2] * 1e-4), None);
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let n = starts.len();
    let slope = if sloped { " + m*x" } else { "" };
    let same = shapes.windows(2).all(|w| w[0] == w[1]);
    let equation = match shapes.first() {
        Some(shape) if same => format!("y = y0{slope} + sum of {n} {} peak(s), each {}", shape.name(), shape.formula()),
        _ => format!("y = y0{slope} + sum of {n} peaks: {}", shapes_name(shapes, ", ")),
    };
    let f = {
        let peaks = peaks.clone();
        Arc::new(move |p: &[f64], x: f64| {
            let mut y = p[0] + if sloped { p[1] * x } else { 0.0 };
            let mut own = [0.0; 8];
            for (shape, at) in &peaks {
                for (o, &i) in own.iter_mut().zip(at) {
                    *o = p[i];
                }
                y += shape.eval(&own[..at.len()], x);
            }
            y
        })
    };
    let model = if same { shapes.first().map_or("Gauss", |s| s.name()).to_string() } else { "Mixed".to_string() };
    let mut func = FitFunction::from_closure(&format!("{model} multi-peak"), &equation, &refs, f);
    for ((q, value), (lower, upper)) in func.params.iter_mut().zip(values).zip(limits) {
        q.initial = value;
        q.lower = lower;
        q.upper = upper;
    }
    if let [one] = cons.as_slice() {
        // One peak cannot tell w1 from w2.
        let q = &mut func.params[one.3];
        (q.initial, q.fixed) = (0.0, true);
    }
    MultiPeak { func, peaks }
}

/// The shape of each of `n` peaks: `shapes` with its last entry repeated (Gauss when empty).
pub fn shapes_for(shapes: &[PeakShape], n: usize) -> Vec<PeakShape> {
    let last = shapes.last().copied().unwrap_or(PeakShape::Gauss);
    (0..n).map(|k| shapes.get(k).copied().unwrap_or(last)).collect()
}

/// The shapes' names joined by `sep`, each once when they are all the same ("Voigt"), otherwise
/// one per peak ("Gauss+Voigt").
pub fn shapes_name(shapes: &[PeakShape], sep: &str) -> String {
    if shapes.windows(2).all(|w| w[0] == w[1]) {
        shapes.first().map_or("Gauss", |s| s.name()).to_string()
    } else {
        shapes.iter().map(|s| s.name()).collect::<Vec<_>>().join(sep)
    }
}

/// The centre, height, FWHM and area of every peak of a fitted multi-peak function, from its
/// parameter vector (`params` in the order of [`multi_peak_function`]'s names; not for ConsGaussian,
/// whose peaks share parameters: use [`MultiPeak`]).
pub fn peak_summaries(shape: PeakShape, baseline: FitBaseline, params: &[f64]) -> Vec<PeakSummary> {
    let head = if baseline == FitBaseline::Linear { 2 } else { 1 };
    params.get(head..).unwrap_or(&[]).chunks_exact(shape.params_per_peak()).map(|p| shape.summary(p)).collect()
}

/// [`peak_summaries`] for peaks of the given shapes, one per peak (as [`multi_peak_function_of`]).
pub fn peak_summaries_of(shapes: &[PeakShape], baseline: FitBaseline, params: &[f64]) -> Vec<PeakSummary> {
    let mut o = if baseline == FitBaseline::Linear { 2 } else { 1 };
    let mut out = Vec::with_capacity(shapes.len());
    for shape in shapes {
        let Some(p) = params.get(o..o + shape.params_per_peak()) else { break };
        out.push(shape.summary(p));
        o += shape.params_per_peak();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nlsf::{FitOptions, fit};

    #[test]
    fn height_and_fwhm_follow_the_shape() {
        let w = 2.0;
        let a = PeakShape::Gauss.area_from_height(w, 3.0);
        assert!((PeakShape::Gauss.height(w, a) - 3.0).abs() < 1e-12);
        let half = PeakShape::Gauss.value(PeakShape::Gauss.fwhm(w) / 2.0, w, a, 0.0);
        assert!((half - 1.5).abs() < 1e-12);
        let a = PeakShape::Lorentz.area_from_height(w, 3.0);
        let half = PeakShape::Lorentz.value(PeakShape::Lorentz.fwhm(w) / 2.0, w, a, 0.0);
        assert!((half - 1.5).abs() < 1e-12);
    }

    #[test]
    fn recovers_two_overlapping_gauss_peaks_on_a_slope() {
        let x: Vec<f64> = (0..400).map(|i| i as f64 * 0.05).collect();
        let starts =
            [PeakStart { center: 8.0, fwhm: 1.5, height: 1.0 }, PeakStart { center: 9.4, fwhm: 1.2, height: 0.7 }];
        let truth = multi_peak_function(PeakShape::Gauss, FitBaseline::Linear, &starts);
        let w1 = PeakShape::Gauss.width_from_fwhm(1.5);
        let w2 = PeakShape::Gauss.width_from_fwhm(1.2);
        let p = [
            0.1,
            0.01,
            8.0,
            w1,
            PeakShape::Gauss.area_from_height(w1, 1.0),
            9.4,
            w2,
            PeakShape::Gauss.area_from_height(w2, 0.7),
        ];
        let y: Vec<f64> = x.iter().map(|&x| truth.eval(&p, x)).collect();
        let guess = multi_peak_function(
            PeakShape::Gauss,
            FitBaseline::Linear,
            &[PeakStart { center: 7.8, fwhm: 1.0, height: 0.9 }, PeakStart { center: 9.6, fwhm: 1.0, height: 0.6 }],
        )
        .with_initial("y0", 0.0)
        .with_initial("m", 0.0);
        let r = fit(&guess, &x, &y, &FitOptions::default()).unwrap();
        assert!((r.param("xc1").unwrap().value - 8.0).abs() < 1e-5);
        assert!((r.param("xc2").unwrap().value - 9.4).abs() < 1e-5);
        assert!((r.param("m").unwrap().value - 0.01).abs() < 1e-6);
    }
}
