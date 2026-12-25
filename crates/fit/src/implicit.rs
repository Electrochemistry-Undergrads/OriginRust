//! Nonlinear implicit curve fit: the points `(x_i, y_i)` are fitted by a curve `f(x, y, params) = 0` (a circle, an
//! ellipse) by **orthogonal distance regression**. The quantity minimised is the sum of the squared orthogonal
//! distances from the points to the curve, not the algebraic residual `f` itself (`docs/spec/fitting.md`, section 18:
//! Origin's circle fit equals the geometric fit to 6e-8 and not the algebraic one).
//!
//! The curve is solved for as a conic (submodule `conic`): there a circle of a huge radius is an ordinary point next to
//! the straight line, so points on a short arc or almost on a line reach the least-squares minimum, from several
//! starts. Where the sum of squares keeps falling as the curve grows without end there is no best circle or ellipse, and
//! the report says so. The distance to a circle is exact, that to an ellipse is the root of one equation. Origin uses
//! ODRPACK, whose residual sum of squares and errors differ from the exact distance sum by about 0.1 %; Argos reports
//! the exact distances (errors `sqrt(s^2 diag((J^T J)^-1))`, `s^2 = RSS / (n - p)`).
//!
//! R-square follows Origin's number: `1 - RSS / TSS` with `TSS` the sum of squares of the X and Y values together about
//! their common mean (`612.7385` for the measured circle, to 1e-9). The ANOVA table is not reported (Origin's rows hold
//! 0).

mod conic;

use self::conic::{End, Foot};
use crate::dist::{t_critical, t_two_sided_p};
use crate::report::{FitError, FitReport, FitStatus, Parameter, Statistics};
use crate::rounding::{above, coefficient, rounding_ss};

/// An implicit function of the Implicit category of Origin's fit window that Argos fits: Circle and Ellipse. PlaneMod
/// (three variables) is not supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImplicitFunction {
    /// `(x-xc)^2 + (y-yc)^2 - r^2 = 0`, parameters `xc`, `yc`, `r`.
    Circle,
    /// `((x-xc)/a)^2 + ((y-yc)/b)^2 - 1 = 0` (axes along X and Y), parameters `xc`, `yc`, `a`, `b`.
    Ellipse,
}

/// Names of the implicit functions in the order of Origin's list.
pub const NAMES: [&str; 2] = ["Circle", "Ellipse"];

impl ImplicitFunction {
    /// The function with this name (any case).
    pub fn by_name(name: &str) -> Option<ImplicitFunction> {
        match name.trim().to_ascii_lowercase().as_str() {
            "circle" => Some(ImplicitFunction::Circle),
            "ellipse" => Some(ImplicitFunction::Ellipse),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ImplicitFunction::Circle => "Circle",
            ImplicitFunction::Ellipse => "Ellipse",
        }
    }

    /// The equation as Origin's fit report prints it.
    pub fn equation(self) -> &'static str {
        match self {
            ImplicitFunction::Circle => "f = (x-xc)^2 + (y-yc)^2 - r^2",
            ImplicitFunction::Ellipse => "f = ((x-xc)/a)^2 + ((y-yc)/b)^2 - 1",
        }
    }

    pub fn params(self) -> &'static [&'static str] {
        match self {
            ImplicitFunction::Circle => &["xc", "yc", "r"],
            ImplicitFunction::Ellipse => &["xc", "yc", "a", "b"],
        }
    }

    /// `f(x, y)` for the parameters.
    pub fn eval(self, p: &[f64], x: f64, y: f64) -> f64 {
        match self {
            ImplicitFunction::Circle => (x - p[0]).powi(2) + (y - p[1]).powi(2) - p[2] * p[2],
            ImplicitFunction::Ellipse => ((x - p[0]) / p[2]).powi(2) + ((y - p[1]) / p[3]).powi(2) - 1.0,
        }
    }

    /// Starting values from the data: the algebraic (Kasa) circle for both; the ellipse takes half the ranges.
    /// Points with a missing X or Y do not count.
    pub fn initial(self, x: &[f64], y: &[f64]) -> Vec<f64> {
        let used = || x.iter().zip(y).filter(|(a, b)| a.is_finite() && b.is_finite());
        let (x, y): (Vec<f64>, Vec<f64>) = used().unzip();
        let frame = Frame::of(&x, &y);
        let (u, v): (Vec<f64>, Vec<f64>) = x.iter().zip(&y).map(|(&a, &b)| frame.near(a, b)).unzip();
        frame.outside(&self.initial_near(&u, &v))
    }

    /// [`ImplicitFunction::initial`] for points about 0 with an extent of 1.
    fn initial_near(self, x: &[f64], y: &[f64]) -> Vec<f64> {
        let n = x.len().max(1) as f64;
        let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
        let half = |v: &[f64]| {
            let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &t| (a.min(t), b.max(t)));
            ((hi - lo) / 2.0).max(1e-12)
        };
        let ellipse = vec![mx, my, half(x), half(y)];
        // Kasa: x^2 + y^2 = 2 xc x + 2 yc y + c  (least squares in xc, yc, c, on centred coordinates).
        let (mut sxx, mut sxy, mut syy, mut sxz, mut syz) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (&a, &b) in x.iter().zip(y) {
            let (u, v) = (a - mx, b - my);
            let z = u * u + v * v;
            sxx += u * u;
            sxy += u * v;
            syy += v * v;
            sxz += u * z;
            syz += v * z;
        }
        let det = sxx * syy - sxy * sxy;
        if self == ImplicitFunction::Ellipse || det.abs() < 1e-300 {
            return match self {
                ImplicitFunction::Circle => vec![mx, my, half(x).max(half(y))],
                ImplicitFunction::Ellipse => ellipse,
            };
        }
        let (cu, cv) = ((sxz * syy - syz * sxy) / (2.0 * det), (syz * sxx - sxz * sxy) / (2.0 * det));
        let r2 = (x.iter().zip(y).map(|(&a, &b)| (a - mx - cu).powi(2) + (b - my - cv).powi(2)).sum::<f64>()) / n;
        vec![mx + cu, my + cv, r2.sqrt().max(1e-12)]
    }

    /// The point of the curve nearest to `(px, py)`.
    pub fn foot(self, p: &[f64], px: f64, py: f64) -> (f64, f64) {
        let (a, b) = (p[2].abs(), p[p.len() - 1].abs());
        // About the centre and in units of the larger axis.
        let unit = a.max(b);
        let half = [a / unit, b / unit];
        let circle = conic::Conic { square: [1.0, 1.0], linear: [0.0, 0.0], constant: -1.0 };
        match circle.foot([(px - p[0]) / a, (py - p[1]) / b], half) {
            Some(f) => (p[0] + a * f.at[0], p[1] + b * f.at[1]),
            None => (f64::NAN, f64::NAN),
        }
    }

    /// The signed orthogonal distance of a point: positive outside the curve (where `f > 0`), negative inside.
    pub fn distance(self, p: &[f64], x: f64, y: f64) -> f64 {
        let (fx, fy) = self.foot(p, x, y);
        let d = (x - fx).hypot(y - fy);
        if self.eval(p, x, y) < 0.0 { -d } else { d }
    }

    /// Points of the curve `f = 0` for a plot, `n` of them with the first repeated at the end (a closed curve).
    pub fn curve(self, p: &[f64], n: usize) -> Vec<(f64, f64)> {
        let n = n.max(3);
        (0..=n)
            .map(|k| {
                let t = std::f64::consts::TAU * (k % n) as f64 / n as f64;
                match self {
                    ImplicitFunction::Circle => (p[0] + p[2].abs() * t.cos(), p[1] + p[2].abs() * t.sin()),
                    ImplicitFunction::Ellipse => (p[0] + p[2].abs() * t.cos(), p[1] + p[3].abs() * t.sin()),
                }
            })
            .collect()
    }
}

/// Settings of an implicit fit.
#[derive(Debug, Clone, PartialEq)]
pub struct ImplicitOptions {
    /// Starting values; empty takes [`ImplicitFunction::initial`].
    pub initial: Vec<f64>,
    pub max_iterations: usize,
    pub tolerance: f64,
    pub confidence_level: f64,
}

impl Default for ImplicitOptions {
    /// Origin's defaults: 400 iterations, tolerance 1e-9, 95 % limits.
    fn default() -> Self {
        ImplicitOptions { initial: Vec::new(), max_iterations: 400, tolerance: 1e-9, confidence_level: 0.95 }
    }
}

/// The result of an implicit fit.
#[derive(Debug, Clone, PartialEq)]
pub struct ImplicitFit {
    /// Parameters, statistics and status as for any fit. `fitted` holds the Y of the nearest curve point of every
    /// input row and `residuals` the Y difference; the distances are in `distances`. NaN for rows left out.
    pub report: FitReport,
    /// The nearest point of the curve of every input row (NaN for rows left out).
    pub feet: Vec<(f64, f64)>,
    /// The signed orthogonal distance of every input row (NaN for rows left out).
    pub distances: Vec<f64>,
}

/// The middle of the points and their extent. Every parameter is a position or a length.
struct Frame {
    mx: f64,
    my: f64,
    unit: f64,
}

impl Frame {
    fn of(x: &[f64], y: &[f64]) -> Frame {
        let n = x.len().max(1) as f64;
        let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
        let far = |v: &[f64], m: f64| v.iter().map(|a| (a - m).abs()).fold(0.0, f64::max);
        let unit = far(x, mx).max(far(y, my));
        Frame { mx, my, unit: if unit > 0.0 && unit.is_finite() { unit } else { 1.0 } }
    }

    /// Whether the points lie on one line (or are all the same) up to the rounding of their numbers.
    fn flat(&self, x: &[f64], y: &[f64]) -> bool {
        let at: Vec<(f64, f64)> = x.iter().zip(y).map(|(&a, &b)| self.near(a, b)).collect();
        let from = |o: (f64, f64)| {
            let far = |a: &&(f64, f64)| (a.0 - o.0).hypot(a.1 - o.1);
            *at.iter().max_by(|a, b| far(a).total_cmp(&far(b))).expect("there are points")
        };
        let (a, b) = (from(at[0]), from(from(at[0])));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        // The numbers hold a position far from zero to a part of it only.
        let size = |v: &[f64]| v.iter().map(|v| v.abs()).fold(0.0, f64::max) / self.unit;
        let (ex, ey) = (f64::EPSILON * size(x), f64::EPSILON * size(y));
        let rounding = 2.0 * (dy.abs() * ex + dx.abs() * ey) + 8.0 * f64::EPSILON * dx.abs() * dy.abs();
        at.iter().all(|p| (dx * (p.1 - a.1) - dy * (p.0 - a.0)).abs() <= rounding)
    }

    fn near(&self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.mx) / self.unit, (y - self.my) / self.unit)
    }

    /// The parameters of this frame in the units of the data.
    fn outside(&self, q: &[f64]) -> Vec<f64> {
        let mut p: Vec<f64> = q.iter().map(|v| v * self.unit).collect();
        p[0] += self.mx;
        p[1] += self.my;
        p
    }
}

/// Fits `function` to the points; rows with a missing X or Y are left out.
pub fn fit_implicit(
    function: ImplicitFunction,
    x: &[f64],
    y: &[f64],
    opts: &ImplicitOptions,
) -> Result<ImplicitFit, FitError> {
    if x.len() != y.len() {
        return Err(FitError::LengthMismatch { x: x.len(), y: y.len() });
    }
    let used: Vec<usize> = (0..x.len()).filter(|&i| x[i].is_finite() && y[i].is_finite()).collect();
    let (xs, ys): (Vec<f64>, Vec<f64>) = used.iter().map(|&i| (x[i], y[i])).unzip();
    let names = function.params();
    let np = names.len();
    let n = xs.len();
    if n < np + 1 {
        return Err(FitError::TooFewPoints { have: n, need: np + 1 });
    }
    if !opts.initial.is_empty() && opts.initial.len() != np {
        return Err(FitError::BadFunction(format!(
            "{} has {np} parameters ({}), not {} starting values",
            function.name(),
            names.join(", "),
            opts.initial.len()
        )));
    }
    if !(opts.tolerance > 0.0 && opts.tolerance.is_finite()) {
        return Err(FitError::BadFunction(format!("the tolerance must be a positive number, not {}", opts.tolerance)));
    }
    let circle = function == ImplicitFunction::Circle;
    // Solved about the middle of the points and in units of their extent (an ellipse: of each direction): a curve far
    // from zero loses no digits, and nothing depends on the units.
    let frame = Frame::of(&xs, &ys);
    let far = |v: &[f64], m: f64| v.iter().map(|a| (a - m).abs()).fold(0.0, f64::max) / frame.unit;
    let spans = [far(&xs, frame.mx), far(&ys, frame.my)];
    let size = if circle { [1.0, 1.0] } else { spans };
    let points = conic::Points {
        at: xs.iter().zip(&ys).map(|(&a, &b)| frame.near(a, b)).map(|(a, b)| [a / size[0], b / size[1]]).collect(),
        unit: size,
        circle,
    };
    let start = |p: &[f64]| {
        let (u, v) = frame.near(p[0], p[1]);
        let half = [p[2] / frame.unit / size[0], p[np - 1] / frame.unit / size[1]];
        points.start([u / size[0], v / size[1]], half)
    };
    let given = (!opts.initial.is_empty()).then(|| start(&opts.initial));
    if given.as_ref().is_some_and(Option::is_none) {
        return Err(FitError::Failed("the starting values give no distances".into()));
    }
    let given = given.flatten();
    let automatic = || points.solve(None, start(&function.initial(&xs, &ys)), opts.max_iterations, opts.tolerance);
    let mut warnings = Vec::new();
    let found = if frame.flat(&xs, &ys) {
        None
    } else if given.is_some() {
        // Starting values that lead to no curve do not show that there is none.
        let own = points.solve(given, None, opts.max_iterations, opts.tolerance).filter(|s| s.end == End::Finite);
        let best = automatic();
        if let (Some(own), Some(best)) = (&own, &best)
            && best.rss < own.rss * (1.0 - 1e-6)
            && own.rss > 1e-24 * n as f64
        {
            warnings.push(
                "the automatic starting values reach a smaller sum of squares than these starting values".to_string(),
            );
        }
        own.or(best)
    } else {
        automatic()
    };
    let dof = n - np;
    let u = frame.unit;
    // The middle of the points and the parameters in the units of the data.
    let (p, scale) = match &found {
        Some(s) if s.end == End::Finite => {
            let (centre, half) = s.conic.shape();
            let scale = [u * size[0], u * size[1], u * size[0], u * size[1]];
            let all = [
                frame.mx + scale[0] * centre[0],
                frame.my + scale[1] * centre[1],
                scale[2] * half[0],
                scale[3] * half[1],
            ];
            (all[..np].to_vec(), scale)
        }
        _ => (vec![f64::NAN; np], [u; 4]),
    };
    let rss = found.as_ref().map_or(0.0, |s| s.rss) * u * u;
    // Points on the curve but for rounding have no error, and a centre that is only rounding is 0.
    let noise = rounding_ss(&vec![1.0; n], |i| xs[i].hypot(ys[i]), n as f64 * u * u);
    let rss = above(rss, noise);
    let reduced = rss / dof as f64;
    let spread = found.as_ref().and_then(|s| s.spread.as_ref());
    let tcrit = t_critical(opts.confidence_level, dof);
    let mut covariance = vec![f64::NAN; np * np];
    let mut params = Vec::with_capacity(np);
    for (j, name) in names.iter().enumerate() {
        let (se, dep) = match (spread, &found) {
            (Some(l), Some(s)) => {
                for k in 0..np {
                    covariance[j * np + k] = rss / dof as f64 * scale[j] * scale[k] / (u * u) * l.row(j).dot(&l.row(k));
                }
                // The change of the distances by the parameter, in the frame of the search.
                let (centre, half) = s.conic.shape();
                let own: f64 = s.feet.iter().map(|f| f.by_parameter(j, circle, &centre, &half)).map(|v| v * v).sum();
                let part = l.row(j).norm_squared();
                (covariance[j * np + j].sqrt(), 1.0 - 1.0 / (part * own * (size[j % 2] * size[j % 2])))
            }
            _ => (f64::NAN, f64::NAN),
        };
        let value = match spread {
            Some(l) if rss == 0.0 => coefficient(p[j], noise, (scale[j] / u).powi(2) * l.row(j).norm_squared()),
            _ => p[j],
        };
        let t = value / se;
        params.push(Parameter {
            name: (*name).to_string(),
            value,
            std_error: se,
            fixed: false,
            t_value: t,
            prob_t: t_two_sided_p(t, dof),
            lcl: value - tcrit * se,
            ucl: value + tcrit * se,
            dependency: dep,
        });
    }
    // Origin's R-square: the total sum of squares is that of the X and Y values together about their common mean.
    let all: Vec<f64> = xs.iter().chain(&ys).copied().collect();
    let mean = all.iter().sum::<f64>() / all.len() as f64;
    let tss: f64 = all.iter().map(|v| (v - mean).powi(2)).sum();
    let r2 = if tss > 0.0 { 1.0 - rss / tss } else { f64::NAN };
    let adj = if tss > 0.0 && dof > 0 { 1.0 - reduced / (tss / (n - 1) as f64) } else { f64::NAN };
    let kind = if circle { "circle" } else { "ellipse" };
    let status = match &found {
        // Argos's own check (Origin's behaviour on such data was not measured).
        None => {
            warnings.push("the points are collinear or identical, so no curve is fitted".to_string());
            FitStatus::Other("degenerate data: the points do not define a closed curve".to_string())
        }
        Some(s) if !s.one => {
            warnings.push(format!("more than one {kind} fits these points equally well"));
            FitStatus::Other(format!("the points do not determine one {kind}"))
        }
        Some(s) if s.end != End::Finite => {
            let what = match s.end {
                End::Parabola => "a parabola",
                End::ParallelLines => "a pair of parallel lines",
                _ => "a straight line",
            };
            warnings.push(format!(
                "the sum of squares keeps falling as the {kind} grows without end: {what} fits these points at least as \
                 well as any {kind}. The distances and the sum of squares are those of {what}"
            ));
            FitStatus::Other(format!("no best {kind}: {what} fits at least as well"))
        }
        Some(s) if !s.converged => FitStatus::MaxIterations,
        Some(s) => {
            // Sizes that an F-test does not tell from infinite ones.
            let open: Vec<&str> = (0..np - 2)
                .filter(|&k| s.ends[k].is_some_and(|end| end <= s.rss * (1.0 + tcrit * tcrit / dof as f64)))
                .map(|k| names[k + 2])
                .collect();
            if circle && !open.is_empty() {
                warnings.push(
                    "the points show no significant curvature: a straight line fits them within their scatter, so the \
                     radius and the centre are uncertain"
                        .into(),
                );
            } else if !open.is_empty() {
                warnings.push(format!(
                    "the points do not determine {}: an endlessly long curve fits them within their scatter",
                    open.join(" and ")
                ));
            }
            FitStatus::Converged
        }
    };
    if status == FitStatus::MaxIterations {
        warnings.push("the fit stopped at the iteration limit before converging".to_string());
    }
    if params.iter().any(|q| q.dependency.is_finite() && q.dependency > 0.9999) {
        warnings.push("some parameters are strongly dependent on each other (dependency above 0.9999)".into());
    }
    let mut feet = vec![(f64::NAN, f64::NAN); x.len()];
    let mut distances = vec![f64::NAN; x.len()];
    let mut fitted = vec![f64::NAN; x.len()];
    let mut res = vec![f64::NAN; x.len()];
    for (row, &i) in used.iter().enumerate() {
        // Points without a curve lie on their own line.
        (feet[i], distances[i]) = found.as_ref().map_or(((x[i], y[i]), 0.0), |s| {
            let Foot { at, distance, .. } = s.feet[row];
            ((frame.mx + at[0] * size[0] * u, frame.my + at[1] * size[1] * u), distance * u)
        });
        fitted[i] = feet[i].1;
        res[i] = y[i] - feet[i].1;
    }
    let report = FitReport {
        model: function.name().to_string(),
        equation: function.equation().to_string(),
        params,
        stats: Statistics {
            n_points: n,
            dof,
            rss,
            reduced_chi_sqr: reduced,
            r_squared: r2,
            adj_r_squared: adj,
            pearson_r: None,
            iterations: Some(found.as_ref().map_or(0, |s| s.iterations)),
        },
        anova: None,
        covariance,
        confidence_level: opts.confidence_level,
        fitted,
        residuals: res,
        status,
        warnings,
        damping: None,
    };
    Ok(ImplicitFit { report, feet, distances })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle_points(xc: f64, yc: f64, r: f64, n: usize, noise: f64) -> (Vec<f64>, Vec<f64>) {
        let mut s = 12345u64;
        let mut rnd = move || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 33) as f64 / (1u64 << 31) as f64) - 0.5
        };
        (0..n)
            .map(|k| {
                let t = std::f64::consts::TAU * k as f64 / n as f64;
                (xc + r * t.cos() + noise * rnd(), yc + r * t.sin() + noise * rnd())
            })
            .unzip()
    }

    #[test]
    fn collinear_or_identical_points_are_not_reported_as_converged() {
        let x: Vec<f64> = (0..6).map(|v| v as f64).collect();
        for f in [ImplicitFunction::Circle, ImplicitFunction::Ellipse] {
            if let Ok(fit) = fit_implicit(f, &x, &x, &ImplicitOptions::default()) {
                assert!(
                    matches!(fit.report.status, FitStatus::Other(_)),
                    "{f:?} {:?} {:?}",
                    fit.report.status,
                    fit.report.params
                );
                assert!(!fit.report.warnings.is_empty());
            }
            let same = vec![2.0; 6];
            if let Ok(fit) = fit_implicit(f, &same, &same, &ImplicitOptions::default()) {
                assert!(matches!(fit.report.status, FitStatus::Other(_)), "{f:?} {:?}", fit.report.status);
            }
        }
    }

    #[test]
    fn exact_circle_points_are_recovered() {
        let (x, y) = circle_points(2.0, -1.0, 3.0, 12, 0.0);
        let fit = fit_implicit(ImplicitFunction::Circle, &x, &y, &ImplicitOptions::default()).unwrap();
        let v: Vec<f64> = fit.report.params.iter().map(|p| p.value).collect();
        assert!((v[0] - 2.0).abs() < 1e-8 && (v[1] + 1.0).abs() < 1e-8 && (v[2] - 3.0).abs() < 1e-8, "{v:?}");
        assert!(fit.report.stats.rss < 1e-12);
        assert_eq!(fit.report.stats.dof, 9);
    }

    #[test]
    fn exact_ellipse_points_are_recovered() {
        let pts: Vec<(f64, f64)> = ImplicitFunction::Ellipse.curve(&[1.0, 2.0, 4.0, 2.0], 30);
        let (x, y): (Vec<f64>, Vec<f64>) = pts[..30].iter().copied().unzip();
        let fit = fit_implicit(ImplicitFunction::Ellipse, &x, &y, &ImplicitOptions::default()).unwrap();
        let v: Vec<f64> = fit.report.params.iter().map(|p| p.value).collect();
        for (got, want) in v.iter().zip([1.0, 2.0, 4.0, 2.0]) {
            assert!((got - want).abs() < 1e-6, "{v:?}");
        }
    }

    #[test]
    fn the_distance_to_an_ellipse_is_the_nearest_point() {
        let p = [0.0, 0.0, 4.0, 1.0];
        // On the major axis the nearest point of the curve to (6, 0) is (4, 0).
        let (fx, fy) = ImplicitFunction::Ellipse.foot(&p, 6.0, 0.0);
        assert!((fx - 4.0).abs() < 1e-9 && fy.abs() < 1e-9);
        assert!((ImplicitFunction::Ellipse.distance(&p, 6.0, 0.0) - 2.0).abs() < 1e-9);
        assert!((ImplicitFunction::Ellipse.distance(&p, 0.0, 0.5) + 0.5).abs() < 1e-9, "inside is negative");
        // Brute force on a point off the axes.
        let (px, py) = (3.0, 2.0);
        let brute = (0..200000)
            .map(|k| {
                let t = std::f64::consts::TAU * k as f64 / 200000.0;
                (4.0 * t.cos() - px).hypot(t.sin() - py)
            })
            .fold(f64::INFINITY, f64::min);
        assert!((ImplicitFunction::Ellipse.distance(&p, px, py) - brute).abs() < 1e-8);
    }

    #[test]
    fn missing_values_are_left_out_and_too_few_points_are_refused() {
        let (mut x, y) = circle_points(0.0, 0.0, 1.0, 10, 0.01);
        x[3] = f64::NAN;
        let fit = fit_implicit(ImplicitFunction::Circle, &x, &y, &ImplicitOptions::default()).unwrap();
        assert_eq!(fit.report.stats.n_points, 9);
        assert!(fit.distances[3].is_nan());
        let e = fit_implicit(ImplicitFunction::Circle, &x[..3], &y[..3], &ImplicitOptions::default()).unwrap_err();
        assert!(matches!(e, FitError::TooFewPoints { .. }));
    }

    #[test]
    fn the_names_resolve() {
        assert_eq!(ImplicitFunction::by_name(" ellipse "), Some(ImplicitFunction::Ellipse));
        assert_eq!(ImplicitFunction::by_name("PlaneMod"), None);
        assert_eq!(NAMES.len(), 2);
    }
}
