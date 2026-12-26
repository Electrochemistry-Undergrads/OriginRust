//! Fit functions added from OriginLab's published function reference (T780): dose response, binding, enzyme kinetics,
//! growth and the peak functions whose source needs more than an expression.
//!
//! The names, parameters, bounds and formulas are in `data/documented_functions.json`. Here are the ones computed by
//! code, because the written formula divides by a zero concentration, loses its digits or needs a special function, and
//! the starting values. Every function is compared with mpmath in `tests/documented_functions.rs`
//! (`tools/fit-functions-ref.py`); what was corrected in the published formulas is in
//! `docs/spec/fit-function-catalog.md`.

use std::f64::consts::{LN_2, PI};
use std::sync::Arc;

use nalgebra::Complex;

use super::{
    exponential_guess, hyperbola_guess, line_fit, logistic_k, min_max, peak_guess, poly_fit, quartile_width,
    sigmoid_levels, sorted, x_at_fraction, x_at_half, x_at_level,
};
use crate::nlsf::{InitFn, ModelFn};

/// The code of a function, with its equation where the table has no formula.
pub(super) fn closure_for(name: &str) -> Option<(ModelFn, &'static str)> {
    let (f, equation): (ModelFn, &'static str) = match name {
        // Dose response on a concentration axis: the formula divides by x, which may be 0.
        "AbsoluteIC50" => {
            let f = |p: &[f64], x: f64| {
                let half = 0.5 * (p[2] + p[0]);
                p[1] + (p[2] - p[1]) / (1.0 + ((p[2] - p[1]) / (half - p[1]) - 1.0) * (p[3] / x).powf(p[4]))
            };
            (Arc::new(f), "")
        }
        "AllostericShift" => {
            let f = |p: &[f64], x: f64| {
                let shift = (p[0] + p[1]) / (p[2] * p[0] + p[1]);
                p[3] + (p[4] - p[3]) * occupancy(p[5] * shift, x, p[6])
            };
            (Arc::new(f), "")
        }
        "BiphasicConcentration" => {
            let f = |p: &[f64], x: f64| {
                let part = p[6] * occupancy(p[2], x, p[4]) + (1.0 - p[6]) * occupancy(p[3], x, p[5]);
                p[0] + (p[1] - p[0]) * part
            };
            (Arc::new(f), "")
        }
        "EC50Shift" => (Arc::new(|p: &[f64], x: f64| p[0] + (p[1] - p[0]) * occupancy(p[2] * p[3], x, p[4])), ""),
        "ECanything" => {
            let f = |p: &[f64], x: f64| {
                let ec50 = p[0] / (p[1] / (100.0 - p[1])).powf(1.0 / p[4]);
                p[2] + (p[3] - p[2]) * occupancy(ec50, x, p[4])
            };
            (Arc::new(f), "")
        }
        "GaddumSchildShift" => {
            let f = |p: &[f64], x: f64| {
                let shift = (p[5] / 10f64.powf(-p[6])).powf(p[4]) + 1.0;
                p[0] + (p[1] - p[0]) * occupancy(p[2] * shift, x, p[3])
            };
            (Arc::new(f), "")
        }
        "LogisticRichard5" => {
            let f = |p: &[f64], x: f64| {
                let c = (LN_2 / p[4]).exp_m1();
                p[0] + (p[1] - p[0]) / (1.0 + c * (p[2] / x).powf(p[3])).powf(p[4])
            };
            (Arc::new(f), "")
        }
        "OperationalDepletion" => {
            let f = |p: &[f64], x: f64| p[1] + (p[0] - p[1]) / (1.0 + ((p[2] + x) / (p[3] * x)).powf(p[4]));
            (Arc::new(f), "")
        }
        // Tight binding: the velocity of the enzyme that is not bound to the inhibitor.
        "CompetitiveInhibition" => (
            Arc::new(|p: &[f64], x: f64| free_enzyme(p[0] * p[4] / (p[1] + p[4]), p[3], x, p[2] * (p[4] / p[1] + 1.0))),
            "y = V0/(2*E)*(E - x - Kap + sqrt((E - x - Kap)^2 + 4*E*Kap)), V0 = Vmax*S/(Km + S), Kap = Ki*(S/Km + 1)",
        ),
        "CompetitiveInhibition2" => (
            Arc::new(|p: &[f64], x: f64| free_enzyme(p[0] * x / (p[1] + x), p[3], p[4], p[2] * (x / p[1] + 1.0))),
            "y = V0/(2*E)*(E - I - Kap + sqrt((E - I - Kap)^2 + 4*E*Kap)), V0 = Vmax*x/(Km + x), Kap = Ki*(x/Km + 1)",
        ),
        "MixedInhibition" => (
            Arc::new(|p: &[f64], x: f64| {
                let kap = p[2] * (p[5] + p[1]) / (p[1] + p[5] / p[3]);
                free_enzyme(p[0] * p[5] / (p[1] + p[5]), p[4], x, kap)
            }),
            "y = V0/(2*E)*(E - x - Kap + sqrt((E - x - Kap)^2 + 4*E*Kap)), V0 = Vmax*S/(Km + S), Kap = Ki*(S/Km + 1)/(1 + S/(alpha*Km))",
        ),
        "MixedInhibition2" => (
            Arc::new(|p: &[f64], x: f64| {
                let kap = p[2] * (x + p[1]) / (p[1] + x / p[3]);
                free_enzyme(p[0] * x / (p[1] + x), p[4], p[5], kap)
            }),
            "y = V0/(2*E)*(E - I - Kap + sqrt((E - I - Kap)^2 + 4*E*Kap)), V0 = Vmax*x/(Km + x), Kap = Ki*(x/Km + 1)/(1 + x/(alpha*Km))",
        ),
        "NoncompetitiveInhibition" => (
            Arc::new(|p: &[f64], x: f64| free_enzyme(p[0] * p[4] / (p[1] + p[4]), p[3], x, p[2])),
            "y = V0/(2*E)*(E - x - Ki + sqrt((E - x - Ki)^2 + 4*E*Ki)), V0 = Vmax*S/(Km + S)",
        ),
        "NoncompetitiveInhibition2" => (
            Arc::new(|p: &[f64], x: f64| free_enzyme(p[0] * x / (p[1] + x), p[3], p[4], p[2])),
            "y = V0/(2*E)*(E - I - Ki + sqrt((E - I - Ki)^2 + 4*E*Ki)), V0 = Vmax*x/(Km + x)",
        ),
        "UncompetitiveInhibition" => (
            Arc::new(|p: &[f64], x: f64| free_enzyme(p[0] * p[4] / (p[1] + p[4]), p[3], x, p[2] * (p[1] / p[4] + 1.0))),
            "y = V0/(2*E)*(E - x - Kap + sqrt((E - x - Kap)^2 + 4*E*Kap)), V0 = Vmax*S/(Km + S), Kap = Ki*(Km/S + 1)",
        ),
        "UncompetitiveInhibition2" => (
            Arc::new(|p: &[f64], x: f64| free_enzyme(p[0] * x / (p[1] + x), p[3], p[4], p[2] * (p[1] / x + 1.0))),
            "y = V0/(2*E)*(E - I - Kap + sqrt((E - I - Kap)^2 + 4*E*Kap)), V0 = Vmax*x/(Km + x), Kap = Ki*(Km/x + 1)",
        ),
        "TightInhib" => (
            Arc::new(|p: &[f64], x: f64| free_enzyme(p[0], p[1], x, p[2] * (p[3] / p[4] + 1.0))),
            "y = V*(1 - (Et + Kap + x - sqrt((Et + Kap + x)^2 - 4*Et*x))/(2*Et)), Kap = Ki*(S/Km + 1)",
        ),
        // Binding with the ligand used up by the receptor, and the kinetics of two ligands.
        "OneSiteLigandDepletion" => (
            Arc::new(|p: &[f64], x: f64| {
                let kd = 1000.0 * p[5] * p[6] * p[4];
                depleted(p[1], p[2], p[3], kd * (10f64.powf(x - p[0]) + 1.0))
            }),
            "y = (b - sqrt(b^2 - 4*(NS + 1)*Hot*(Bmax + S*NS)))/(2*(NS + 1)), b = Bmax + NS*Hot + (NS + 1)*S, S = Hot + 1000*SpAct*Vol*KdNM*(10^(x - logKi) + 1)",
        ),
        "OneSiteTotalDepletion" => (
            Arc::new(|p: &[f64], x: f64| depleted(p[4], p[3], x, 1000.0 * p[0] * p[2] * p[1])),
            "y = (b - sqrt(b^2 - 4*(NS + 1)*x*(Bmax + NS*K + NS*x)))/(2*(NS + 1)), b = K + Bmax + NS*K + x + 2*NS*x, K = 1000*V*KdnM*SA",
        ),
        "CompetitiveBinding" => (
            Arc::new(competitive_binding),
            "y = 1e-9*K1*L*Bmax/(KF - KS)*(K4*(KF - KS)/(KF*KS) + (K4 - KF)/KF*exp(-KF*x) - (K4 - KS)/KS*exp(-KS*x)), KF and KS = (KA + KB +- sqrt((KA - KB)^2 + 4e-18*K1*K3*L*I))/2, KA = K2 + 1e-9*K1*L, KB = K4 + 1e-9*K3*I",
        ),
        "ThermDena" => (
            Arc::new(|p: &[f64], x: f64| {
                let (t, tm) = (x + 273.0, p[4] + 273.0);
                let dg = p[5] * (p[4] - x) / tm - p[6] * (p[4] - x) + t * p[6] * (tm / t).ln();
                let low = p[2] + p[3] * x;
                low + (p[0] + p[1] * x - low) / (1.0 + (dg / (1.98 * t)).exp())
            }),
            "y = (ri + rs*x - li - ls*x)/(1 + exp(dG/(1.98*(x + 273)))) + li + ls*x, dG = dh*(Tm - x)/(Tm + 273) - dcp*(Tm - x) + (x + 273)*dcp*ln((Tm + 273)/(x + 273))",
        ),
        "PWL2Hinge" => {
            let f = |p: &[f64], x: f64| {
                let u = (x - p[2]) / p[4];
                let bend = if p[4] == 0.0 {
                    (x - p[2]).max(0.0)
                } else if u > 0.0 {
                    p[4] * (u + (-u).exp().ln_1p())
                } else {
                    p[4] * u.exp().ln_1p()
                };
                p[0] + p[1] * (x - p[2]) + (p[3] - p[1]) * bend
            };
            (Arc::new(f), "")
        }
        // Peak functions.
        "FraserSuzuki" => (Arc::new(|p: &[f64], x: f64| p[0] + p[2] * fraser_suzuki((x - p[1]) / p[3], p[4])), ""),
        "Giddings" => (
            Arc::new(|p: &[f64], x: f64| p[0] + p[3] * giddings(x, p[1], p[2])),
            "y = y0 + A/w*sqrt(xc/x)*I1(2*sqrt(xc*x)/w)*exp(-(x + xc)/w), I1 = modified Bessel function; y0 for x < 0",
        ),
        "PearsonIV" => (
            Arc::new(|p: &[f64], x: f64| p[0] + p[1] * pearson_iv((x - p[5]) / p[4], p[2], p[3]) / p[4]),
            "y = y0 + A*k*(1 + ((x - lam)/alpha)^2)^(-m)*exp(-v*atan((x - lam)/alpha)), k = 2^(2m-2)*|Gamma(m + i*v/2)|^2/(pi*alpha*Gamma(2m-1))",
        ),
        _ => return None,
    };
    Some((f, equation))
}

/// `1 / (1 + (k/x)^s)`: 0 or 1 at x = 0, by the sign of the slope `s`.
fn occupancy(k: f64, x: f64, s: f64) -> f64 {
    1.0 / (1.0 + (k / x).powf(s))
}

/// Velocity of an enzyme (total concentration `e`) with a tightly bound inhibitor (`i`, apparent constant `k`):
/// `v0 (e - i - k + sqrt((e - i - k)^2 + 4 e k)) / (2 e)`, without the difference that loses all digits when there is
/// much inhibitor.
fn free_enzyme(v0: f64, e: f64, i: f64, k: f64) -> f64 {
    if v0 == 0.0 {
        return 0.0;
    }
    let b = e - i - k;
    let root = (b * b + 4.0 * e * k).sqrt();
    if b < 0.0 { v0 * 2.0 * k / (root - b) } else { v0 * (b + root) / (2.0 * e) }
}

/// Total binding (specific plus the fraction `ns` of the free ligand) when `total` ligand is shared between `bmax`
/// sites of apparent constant `k` and the solution. The published quadratic, written for the specific part `z`:
/// `z^2 - (total + (1 + ns) k + bmax) z + bmax total = 0`.
fn depleted(bmax: f64, ns: f64, total: f64, k: f64) -> f64 {
    let r = 1.0 + ns;
    let b = total + r * k + bmax;
    let root = ((total + r * k - bmax).powi(2) + 4.0 * bmax * r * k).sqrt();
    let z = if b > 0.0 { 2.0 * bmax * total / (b + root) } else { 0.5 * (b - root) };
    (z + ns * total) / r
}

/// Binding of a labelled ligand (parameters K1, L, K2) in the presence of a competitor (K3, I, K4) over time, after
/// Motulsky and Mahan. Concentrations are in nM, rate constants per M.
fn competitive_binding(p: &[f64], x: f64) -> f64 {
    let (on, off, on2, off2, bmax) = (p[0] * p[1] * 1e-9, p[2], p[3] * p[4] * 1e-9, p[5], p[6]);
    let (ka, kb) = (on + off, on2 + off2);
    let s = ((ka - kb).powi(2) + 4.0 * on * on2).sqrt();
    let fast = 0.5 * (ka + kb + s);
    // The product of the two rates, from which the slow one follows without a difference.
    let product = off * off2 + off * on2 + on * off2;
    let slow = product / fast;
    let shape = if s <= 1e-7 * fast.abs() {
        // Equal rates: the limit of the difference quotient.
        let k = 0.5 * (ka + kb);
        let decay = (-k * x).exp();
        off2 / (k * k) - off2 / (k * k) * decay - x * (off2 / k - 1.0) * decay
    } else {
        off2 / product + ((off2 - fast) / fast * (-fast * x).exp() - (off2 - slow) / slow * (-slow * x).exp()) / s
    };
    on * bmax * shape
}

/// Fraser-Suzuki peak of height 1 at `d = (x - xc)/w = 0`; `a3 = 0` is a Gaussian of full width 1 at half height.
fn fraser_suzuki(d: f64, a3: f64) -> f64 {
    let u = 2.0 * a3 * d;
    if u <= -1.0 {
        return 0.0;
    }
    let t = if a3.abs() < 1e-300 { 2.0 * d } else { u.ln_1p() / a3 };
    (-LN_2 * t * t).exp()
}

/// Giddings' chromatographic peak for `xc >= 0`, `w > 0`; 0 for a negative `x`. Its area over `x >= 0` is
/// `1 - exp(-xc/w)`.
fn giddings(x: f64, xc: f64, w: f64) -> f64 {
    if w.is_nan() || w <= 0.0 || xc.is_nan() || xc < 0.0 || x.is_nan() {
        return f64::NAN;
    }
    if x < 0.0 || xc == 0.0 {
        return 0.0;
    }
    let z = 2.0 * (xc * x).sqrt() / w;
    // sqrt(xc/x) I1(z) = 2 xc/w I1(z)/z, and z - (x + xc)/w = -(sqrt(x) - sqrt(xc))^2/w.
    let roots = x.sqrt() + xc.sqrt();
    let gap = (x - xc) / roots;
    2.0 * xc / (w * w) * scaled_i1_over_z(z) * (-gap * gap / w).exp()
}

/// `exp(-z) I1(z) / z` for `z >= 0`: the power series, whose terms are all positive, or the large-argument series.
fn scaled_i1_over_z(z: f64) -> f64 {
    if z < 30.0 {
        let q = 0.25 * z * z;
        let (mut term, mut sum, mut k) = (0.5, 0.5, 1.0);
        while term > 1e-18 * sum {
            term *= q / (k * (k + 1.0));
            sum += term;
            k += 1.0;
        }
        sum * (-z).exp()
    } else {
        let (mut term, mut sum) = (1.0, 1.0);
        for k in 1..=30 {
            let odd = f64::from(2 * k - 1);
            term *= -(4.0 - odd * odd) / (f64::from(k) * 8.0 * z);
            sum += term;
            if f64::abs(term) < 1e-18 {
                break;
            }
        }
        sum / (2.0 * PI * z).sqrt() / z
    }
}

/// Pearson type IV density of the reduced variable `t`, for `m > 1/2`.
fn pearson_iv(t: f64, m: f64, v: f64) -> f64 {
    if m.is_nan() || m <= 0.5 {
        return f64::NAN;
    }
    let ln_k = (2.0 * m - 2.0) * LN_2 + 2.0 * ln_abs_gamma(m, 0.5 * v) - PI.ln() - ln_abs_gamma(2.0 * m - 1.0, 0.0);
    // ln(1 + t^2) without the square of a large t.
    let ln_t = if t.abs() > 1e8 { 2.0 * t.abs().ln() } else { (t * t).ln_1p() };
    (ln_k - m * ln_t - v * t.atan()).exp()
}

/// `ln |Gamma(a + i b)|` for `a > 0`: the recurrence up to a real part of 15, then Stirling's series.
fn ln_abs_gamma(a: f64, b: f64) -> f64 {
    let mut re = a;
    let mut shift = 0.0;
    while re < 15.0 {
        shift += re.hypot(b).ln();
        re += 1.0;
    }
    let z = Complex::new(re, b);
    let inv = z.inv();
    let i2 = inv * inv;
    let c = |v: f64| Complex::new(v, 0.0);
    let series = inv
        * (c(1.0 / 12.0)
            + i2 * (c(-1.0 / 360.0)
                + i2 * (c(1.0 / 1260.0) + i2 * (c(-1.0 / 1680.0) + i2 * (c(1.0 / 1188.0) + i2 * -691.0 / 360_360.0)))));
    ((z - 0.5) * z.ln() - z + series).re + 0.5 * (2.0 * PI).ln() - shift
}

// ---------------------------------------------------------------------------------------------
// Starting values
// ---------------------------------------------------------------------------------------------

/// Hill slope of a rising or falling step on a concentration axis, from the ratio of its 75 % and 25 % levels.
fn hill_slope(x: &[f64], y: &[f64]) -> f64 {
    let (a, b) = (x_at_fraction(x, y, 0.25), x_at_fraction(x, y, 0.75));
    let (lo, hi) = (a.min(b), a.max(b));
    if lo > 0.0 && hi > lo { (9f64.ln() / (hi / lo).ln()).clamp(0.2, 20.0) } else { 1.0 }
}

/// Hill slope of a step on a log10 axis.
fn log_slope(x: &[f64], y: &[f64]) -> f64 {
    let w = quartile_width(x, y);
    if w > 0.0 { 2.0 * 3f64.log10() / w } else { 1.0 }
}

/// `ln y = c0 + c1 x + ...` by least squares over the points above `floor`; `None` with too few points.
fn log_poly(x: &[f64], y: &[f64], floor: f64, degree: usize) -> Option<Vec<f64>> {
    let (xs, ls): (Vec<f64>, Vec<f64>) =
        x.iter().zip(y).filter(|(_, b)| **b > floor).map(|(a, b)| (*a, b.ln())).unzip();
    if xs.len() <= degree {
        return None;
    }
    let c = poly_fit(&xs, &ls, degree);
    c.iter().all(|v| v.is_finite()).then_some(c)
}

/// The two terms of a sum of two decays toward 0, `(a1, k1, a2, k2)` with the fast one first: the slow one from the
/// later half of the points, the fast one from what is left of the earlier half.
fn two_decays(x: &[f64], y: &[f64]) -> (f64, f64, f64, f64) {
    let (x, y) = sorted(x, y);
    let (_, hi) = min_max(&y);
    let half = x.len() / 2;
    let slow = log_poly(&x[half..], &y[half..], 0.0, 1).map(|c| (c[0].exp(), -c[1]));
    if let Some((a2, k2)) = slow.filter(|s| s.1 > 0.0) {
        let rest: Vec<f64> = x[..half].iter().zip(&y).map(|(u, v)| v - a2 * (-k2 * u).exp()).collect();
        if let Some(c) = log_poly(&x[..half], &rest, 0.02 * hi, 1).filter(|c| -c[1] > k2) {
            return (c[0].exp(), -c[1], a2, k2);
        }
    }
    let k = log_poly(&x, &y, 0.0, 1).map_or(1.0, |c| -c[1]).max(1e-300);
    (0.5 * hi, 2.0 * k, 0.5 * hi, 0.5 * k)
}

/// Total binding `Bg + NS x + Bmax x / (K + x)`: the line through the last third of the points gives the slope and
/// `Bg + Bmax`, the first point gives `Bg`.
fn total_binding(x: &[f64], y: &[f64]) -> (f64, f64, f64, f64) {
    let (x, y) = sorted(x, y);
    let n = x.len();
    let from = 2 * n / 3;
    let (c, ns) = if n - from >= 2 { line_fit(&x[from..], &y[from..]) } else { (y[n - 1], 0.0) };
    let bg = y[0] - ns * x[0];
    let bmax = c - bg;
    let above: Vec<f64> = x.iter().zip(&y).map(|(u, v)| v - ns * u).collect();
    (bg, ns, bmax, x_at_level(&x, &above, bg + 0.5 * bmax).abs().max(1e-300))
}

/// A constant start followed by an exponential approach to another level: `(start of the change, first level, last
/// level, time constant)`.
fn delayed(x: &[f64], y: &[f64]) -> (f64, f64, f64, f64) {
    let (x, y) = sorted(x, y);
    let n = x.len();
    let (first, last) = sigmoid_levels(&x, &y);
    let td = x_at_level(&x, &y, first + 0.08 * (last - first));
    let half = x_at_level(&x, &y, 0.5 * (first + last));
    let tau = (half - td) / LN_2;
    (td, first, last, if tau > 0.0 { tau } else { (x[n - 1] - x[0]) / 5.0 })
}

/// Rate constant of `lmt (1 - exp(-k x))` and its plateau.
fn rise(x: &[f64], y: &[f64]) -> (f64, f64) {
    let (y0, _, m) = exponential_guess(x, y, true);
    (y0, -m)
}

/// Sum of squared residuals of `model` on the data.
fn sum_squares(x: &[f64], y: &[f64], model: impl Fn(f64) -> f64) -> f64 {
    x.iter().zip(y).map(|(x, y)| (model(*x) - y).powi(2)).sum()
}

/// The two Vmax of `x / (Km1 + x)` plus `x / (Km2 + x)` by least squares, for two given Km; `None` when they cannot be
/// solved or one is negative.
fn two_michaelis_vmax(x: &[f64], y: &[f64], ka: f64, kb: f64) -> Option<(f64, f64)> {
    let (mut aa, mut ab, mut bb, mut ay, mut by) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (x, y) in x.iter().zip(y) {
        let (c1, c2) = (x / (ka + x), x / (kb + x));
        aa += c1 * c1;
        ab += c1 * c2;
        bb += c2 * c2;
        ay += c1 * y;
        by += c2 * y;
    }
    let det = aa * bb - ab * ab;
    if !(det.abs() > 1e-12 * aa * bb) {
        return None;
    }
    let v1 = (ay * bb - by * ab) / det;
    let v2 = (aa * by - ab * ay) / det;
    (v1 >= 0.0 && v2 >= 0.0).then_some((v1, v2))
}

/// Least squares of `y` on the columns `cols` (each as long as `y`); `None` when a column is empty or a value is not finite.
/// The columns are scaled first, so that a column of tiny numbers counts as much as one of large ones.
fn columns_fit(cols: &[Vec<f64>], y: &[f64]) -> Option<Vec<f64>> {
    use nalgebra::{DMatrix, DVector};
    let norms: Vec<f64> = cols.iter().map(|c| c.iter().map(|v| v * v).sum::<f64>().sqrt()).collect();
    if norms.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
        return None;
    }
    let a = DMatrix::from_fn(y.len(), cols.len(), |i, j| cols[j][i] / norms[j]);
    let sol = a.svd(true, true).solve(&DVector::from_column_slice(y), 1e-12).ok()?;
    let c: Vec<f64> = sol.iter().zip(&norms).map(|(s, n)| s / n).collect();
    c.iter().all(|v| v.is_finite()).then_some(c)
}

/// The best nonlinear values `p` on a grid (every combination of the `axes`), with the linear coefficients by least
/// squares for each. `columns(p, x)` gives, at one x, the values of the terms the coefficients multiply; `accept(c)`
/// says whether the coefficients are a start (a coefficient of 0 would take the gradient of its own `p` away);
/// `once(p)` skips a `p` that stands for a curve another grid point already gives, such as the same two terms in the
/// other order: the two would tie, and rounding would pick one of them by the unit of Y. Returns `(p, c)`. A pattern
/// search on `p` from here was tried and did not help the fits (T780B).
fn grid_fit(
    x: &[f64],
    y: &[f64],
    axes: &[Vec<f64>],
    columns: impl Fn(&[f64], f64) -> Vec<f64>,
    accept: impl Fn(&[f64]) -> bool,
    once: impl Fn(&[f64]) -> bool,
) -> Option<(Vec<f64>, Vec<f64>)> {
    if axes.iter().any(|a| a.is_empty()) {
        return None;
    }
    // The window computes starts after every change: a grid looks at no more than POINTS points of the data.
    let (x, y) = &thinned(x, y);
    let fit_at = |p: &[f64]| -> Option<(f64, Vec<f64>)> {
        if !once(p) {
            return None;
        }
        let rows: Vec<Vec<f64>> = x.iter().map(|x| columns(p, *x)).collect();
        let m = rows.first().map_or(0, |r| r.len());
        let cols: Vec<Vec<f64>> = (0..m).map(|j| rows.iter().map(|r| r[j]).collect()).collect();
        let c = columns_fit(&cols, y).filter(|c| accept(c))?;
        let q: f64 =
            rows.iter().zip(y).map(|(r, yi)| (r.iter().zip(&c).map(|(a, b)| a * b).sum::<f64>() - yi).powi(2)).sum();
        q.is_finite().then_some((q, c))
    };
    let mut best: Option<(f64, Vec<f64>, Vec<f64>)> = None;
    let mut idx = vec![0usize; axes.len()];
    'grid: loop {
        let p: Vec<f64> = idx.iter().zip(axes).map(|(i, a)| a[*i]).collect();
        if let Some((q, c)) = fit_at(&p) {
            if best.as_ref().is_none_or(|b| q < b.0) {
                best = Some((q, p, c));
            }
        }
        let mut k = 0;
        loop {
            if k == axes.len() {
                break 'grid;
            }
            idx[k] += 1;
            if idx[k] < axes[k].len() {
                break;
            }
            idx[k] = 0;
            k += 1;
        }
    }
    best.map(|b| (b.1, b.2))
}

/// At most `POINTS` of the data, evenly thinned in the order of X (`start.rs` thins the same way).
fn thinned(x: &[f64], y: &[f64]) -> (Vec<f64>, Vec<f64>) {
    if x.len() <= crate::start::POINTS {
        return (x.to_vec(), y.to_vec());
    }
    let (x, y) = sorted(x, y);
    let idx = crate::start::evenly(x.len(), crate::start::POINTS);
    (idx.iter().map(|&i| x[i]).collect(), idx.iter().map(|&i| y[i]).collect())
}

/// `n` evenly spaced values from `lo` to `hi`.
fn spaced(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    (0..n).map(|k| lo + (hi - lo) * k as f64 / (n - 1).max(1) as f64).collect()
}

/// Multiples of `base` by `10^(k/4)`, k from -8 to 8: a grid on a concentration or a time constant, a factor of 1.8 apart.
fn decades(base: f64) -> Vec<f64> {
    (-8..=8).map(|k| base * 10f64.powf(0.25 * k as f64)).collect()
}

/// `2^(k/2)` for k from `from` to `to`: a grid for a slope.
fn powers_of_two(from: i32, to: i32) -> Vec<f64> {
    (from..=to).map(|k| 2f64.powf(0.5 * k as f64)).collect()
}

/// A concentration scale for the half-way point: the half-way X when it is a positive number, else the largest X.
fn ec_base(x: &[f64], y: &[f64]) -> f64 {
    // Any finite half-way X but 0 is a base: with X negative the grid is negative too, and the terms are the same.
    let h = x_at_half(x, y);
    if h.is_finite() && h != 0.0 { h } else { min_max(x).1.abs().max(1e-300) }
}

/// Two exponential steps for the two-phase association (`delayed` false) and the delayed one (`delayed` true): the two
/// times and the two time constants are on grids over the X range, and the level and the two amplitudes are by least
/// squares for each. `[TD1, TD2, Yb, A1, A2, Tau1, Tau2]`.
fn two_steps(x: &[f64], y: &[f64], delayed: bool) -> Vec<f64> {
    let (lo, hi) = min_max(x);
    let span = (hi - lo).max(1e-300);
    let (ylo, yhi) = min_max(y);
    let times = spaced(lo, hi, 10);
    let taus: Vec<f64> = [0.02, 0.05, 0.1, 0.2, 0.4, 0.8].iter().map(|f| f * span).collect();
    let fit = grid_fit(
        x,
        y,
        &[times.clone(), times, taus.clone(), taus],
        |p, x| {
            let (t1, t2) = (p[0], p[1]);
            let s1 = 1.0 - (-(x - t1) / p[2]).exp();
            let s2 = 1.0 - (-(x - t2) / p[3]).exp();
            let c1 = if delayed && x < t1 { 0.0 } else { s1 };
            let c2 = if x < t2 { 0.0 } else { s2 };
            vec![1.0, c1, c2]
        },
        |_| true,
        // A delayed step (`x < t1` gives the level alone) is only the function when t1 <= t2: the other order is not a
        // curve of the function (the second step would start at t1), and when the two orders tie, rounding picks one.
        |p| !delayed || p[0] <= p[1],
    );
    match fit {
        Some((p, c)) => vec![p[0], p[1], c[0], c[1], c[2], p[2], p[3]],
        None => vec![lo, 0.5 * (lo + hi), ylo, 0.5 * (yhi - ylo), 0.5 * (yhi - ylo), 0.1 * span, 0.1 * span],
    }
}

/// The crossings of the level `mid` by the curve, interpolated between the points: `(x, rising)`.
fn crossings(x: &[f64], y: &[f64], mid: f64) -> Vec<(f64, bool)> {
    let (x, y) = sorted(x, y);
    let mut out = Vec::new();
    for i in 1..x.len() {
        let (a, b) = (y[i - 1] - mid, y[i] - mid);
        if (a < 0.0) != (b < 0.0) {
            out.push((x[i - 1] + a / (a - b) * (x[i] - x[i - 1]), b > a));
        }
    }
    out
}

/// A square wave with its high level `a` (the higher level, from the rising edge `x0` for the first `duty` of each
/// period `T`) and low level `b`. Returns `(a, b, x0, duty, T)`. The rising edges give the period and the phase, the
/// time from a rising edge to the next falling one the duty; with `a` the higher level, the wave is the same curve
/// whichever way round its levels are.
fn square_wave(x: &[f64], y: &[f64]) -> (f64, f64, f64, f64, f64) {
    let (lo, hi) = min_max(y);
    let mid = 0.5 * (lo + hi);
    let (above, below): (Vec<f64>, Vec<f64>) = y.iter().copied().partition(|v| *v > mid);
    let mean = |v: &[f64]| if v.is_empty() { mid } else { v.iter().sum::<f64>() / v.len() as f64 };
    let (a, b) = (mean(&above), mean(&below));
    let cs = crossings(x, y, mid);
    let rises: Vec<f64> = cs.iter().filter(|c| c.1).map(|c| c.0).collect();
    let falls: Vec<f64> = cs.iter().filter(|c| !c.1).map(|c| c.0).collect();
    let (lx, hx) = min_max(x);
    let period = if rises.len() >= 2 {
        (rises[rises.len() - 1] - rises[0]) / (rises.len() - 1) as f64
    } else {
        // Fewer than two rising edges: the strongest whole number of periods over the data.
        (hx - lx) / super::strongest_frequency(y) as f64
    };
    let period = if period > 0.0 { period } else { (hx - lx).max(1e-300) };
    let (x0, duty) = match rises.first() {
        Some(&r0) => {
            let duty = falls.iter().find(|f| **f > r0).map_or(0.5, |f| (f - r0) / period);
            (r0.rem_euclid(period), duty.clamp(0.01, 0.99))
        }
        None => (lx, 0.5),
    };
    (a, b, x0, duty, period)
}

/// The phase, period and duty of a square wave, searched by grids that are zoomed in on the best point: an edge moves by
/// a whole point when x0 moves by a point, or when the period moves by a point over the periods of the data, and the fit
/// has no gradient in these. The levels are by least squares for each grid point (the means of the two phases when the
/// phases are exact). A square wave has duty 1/2 unless `free_duty`.
fn refine_wave(x: &[f64], y: &[f64], start: (f64, f64, f64, f64, f64), free_duty: bool) -> (f64, f64, f64, f64, f64) {
    let (_, _, x0, duty, period) = start;
    let (lx, hx) = min_max(x);
    let span = (hx - lx).max(1e-300);
    let spacing = span / x.len().saturating_sub(1).max(1) as f64;
    let periods = (span / period).max(2.0);
    let mut center = [x0, period, if free_duty { duty } else { 0.5 }];
    let mut width = [spacing, 6.0 * spacing / periods, if free_duty { 0.2 } else { 0.0 }];
    let mut best = start;
    for _ in 0..4 {
        let axis = |j: usize| -> Vec<f64> {
            if width[j] == 0.0 {
                vec![center[j]]
            } else {
                (-8..=8).map(|k| center[j] + width[j] * k as f64 / 8.0).collect()
            }
        };
        let fit = grid_fit(
            x,
            y,
            &[axis(0), axis(1), axis(2).into_iter().map(|d| d.clamp(0.02, 0.98)).collect()],
            |p, x| {
                let frac = (x - p[0]) / p[1];
                let high = if frac - frac.floor() <= p[2] { 1.0 } else { 0.0 };
                vec![high, 1.0 - high]
            },
            |_| true,
            |_| true,
        );
        let Some((p, c)) = fit else { break };
        center = [p[0], p[1], p[2]];
        best = (c[0], c[1], p[0].rem_euclid(p[1]), p[2], p[1]);
        width = width.map(|w| 0.5 * w);
    }
    best
}

/// Michaelis-type activation `Vmax x^2 / (alpha Ks^2 + alpha Ks x + x^2)` (ordered) or `... + (alpha + 1) Ks x ...`
/// (random): Vmax is linear, Ks and alpha are on a grid.
fn substrate_activation(x: &[f64], y: &[f64], random: bool) -> Vec<f64> {
    let base = ec_base(x, y);
    let fit = grid_fit(
        x,
        y,
        &[decades(base), powers_of_two(-4, 4)],
        |p, x| {
            let (ks, alpha) = (p[0], p[1]);
            let mid = if random { alpha + 1.0 } else { alpha };
            vec![x * x / (alpha * ks * ks + mid * ks * x + x * x)]
        },
        |c| c[0] > 0.0,
        |_| true,
    );
    match fit {
        Some((p, c)) => vec![c[0], p[0], p[1]],
        None => vec![min_max(y).1, base, 1.0],
    }
}

/// Starting values from the data. Values for quantities the user knows and holds (concentrations, a ratio, the percent
/// `F`) are only there so that the others start in the right place.
pub(super) fn init_for(name: &str) -> Option<InitFn> {
    let f: InitFn = match name {
        "DoseResp5P" => Arc::new(|x, y| {
            let (a1, a2) = sigmoid_levels(x, y);
            vec![a1, a2, x_at_half(x, y), log_slope(x, y), 1.0]
        }),
        "DoseRespEC" => Arc::new(|x, y| {
            let (a1, a2) = sigmoid_levels(x, y);
            vec![x_at_half(x, y), 50.0, a1, a2, log_slope(x, y)]
        }),
        "DoseRespShift" => Arc::new(|x, y| {
            let (a1, a2) = sigmoid_levels(x, y);
            vec![x_at_half(x, y), 1.0, a1, a2, log_slope(x, y)]
        }),
        "DoseRespAbsIC50" => Arc::new(|x, y| {
            // A1 is the lower level here, so a falling curve has a negative slope.
            let (first, last) = sigmoid_levels(x, y);
            let sign = if first > last { -1.0 } else { 1.0 };
            let low = first.min(last);
            vec![low, first.max(last), x_at_half(x, y), sign * log_slope(x, y), low]
        }),
        "AbsoluteIC50" => Arc::new(|x, y| {
            // The same on a concentration axis. The lower level as the baseline makes it the usual half-way point.
            let (first, last) = sigmoid_levels(x, y);
            let sign = if first > last { -1.0 } else { 1.0 };
            let low = first.min(last);
            vec![low, low, first.max(last), x_at_half(x, y), sign * hill_slope(x, y)]
        }),
        "EC50Shift" => Arc::new(|x, y| {
            let (a1, a2) = sigmoid_levels(x, y);
            vec![a1, a2, x_at_half(x, y), 1.0, hill_slope(x, y)]
        }),
        "ECanything" => Arc::new(|x, y| {
            let (a1, a2) = sigmoid_levels(x, y);
            vec![x_at_half(x, y), 50.0, a1, a2, hill_slope(x, y)]
        }),
        "LogisticRichard5" => Arc::new(|x, y| {
            // The levels enter linearly: y = Bt (1 - g) + Tp g for each EC50, HS and s on a grid.
            let base = ec_base(x, y);
            let fit = grid_fit(
                x,
                y,
                &[decades(base), powers_of_two(-4, 6), powers_of_two(-4, 10)],
                |p, x| {
                    let g = (1.0 + (2f64.powf(1.0 / p[2]) - 1.0) * (p[0] / x).powf(p[1])).powf(-p[2]);
                    vec![1.0 - g, g]
                },
                |_| true,
                |_| true,
            );
            match fit {
                Some((p, c)) => vec![c[0], c[1], p[0], p[1], p[2]],
                None => {
                    let (a1, a2) = sigmoid_levels(x, y);
                    vec![a1, a2, x_at_half(x, y), hill_slope(x, y), 1.0]
                }
            }
        }),
        "BellPlateau" => Arc::new(|x, y| {
            // Over the denominator the curve is Vmaxlim alpha / D + Vmaxlim 10^(pKb - x) / D: the three pKs are on a grid.
            let (lo, hi) = min_max(x);
            let axis = spaced(lo.max(0.0), hi, 13);
            let fit = grid_fit(
                x,
                y,
                &[axis.clone(), axis.clone(), axis],
                |p, x| {
                    let t = 10f64.powf(p[1] - x);
                    let d = 1.0 + 10f64.powf(p[0] + p[1] - 2.0 * x) + t + 10f64.powf(x - p[2]);
                    vec![1.0 / d, t / d]
                },
                |c| c[1] > 0.0 && c[0] >= 0.0,
                |_| true,
            );
            match fit {
                Some((p, c)) => vec![c[1], p[0], p[1], p[2], c[0] / c[1]],
                _ => {
                    let m = 0.5 * (lo + hi).max(0.0);
                    vec![min_max(y).1, m, m, m, 1.0]
                }
            }
        }),
        "PlateauShaped" => Arc::new(|x, y| {
            // (Vmaxpla + Vmaxlim 10^(x - pKb)) / D: linear in the two Vmax for each pKa and pKb on a grid.
            let (lo, hi) = min_max(x);
            let axis = spaced(lo, hi, 13);
            let fit = grid_fit(
                x,
                y,
                &[axis.clone(), axis],
                |p, x| {
                    let t = 10f64.powf(x - p[1]);
                    let d = 1.0 + 10f64.powf(p[0] - x) + t;
                    vec![1.0 / d, t / d]
                },
                |c| c[0] >= 0.0 && c[1] > 0.0,
                |_| true,
            );
            match fit {
                Some((p, c)) => vec![c[0], c[1], p[0], p[1]],
                _ => {
                    let (ylo, yhi) = min_max(y);
                    let m = 0.5 * (lo + hi);
                    vec![ylo, yhi, m, m]
                }
            }
        }),
        "BiphasicConcentration" => Arc::new(|x, y| {
            // Bt + A f1 + B f2 with f = 1 / (1 + (EC / x)^s): linear in Bt, A = (Tp - Bt) p and B = (Tp - Bt)(1 - p).
            let base = ec_base(x, y);
            let s = vec![0.5, 1.0, 2.0, 4.0];
            // Both phases must show: an amplitude near 0 leaves its EC50 without a gradient.
            let (ylo, yhi) = min_max(y);
            let level = 0.02 * (yhi - ylo);
            let fit = grid_fit(
                x,
                y,
                &[decades(base), decades(base), s.clone(), s],
                |p, x| {
                    let f1 = 1.0 / (1.0 + (p[0] / x).powf(p[2]));
                    let f2 = 1.0 / (1.0 + (p[1] / x).powf(p[3]));
                    vec![1.0, f1, f2]
                },
                |c| c[1] * c[2] > 0.0 && c[1].abs() > level && c[2].abs() > level,
                // The two phases may come in either order: (EC, s) of one is the other's, with the amplitudes swapped.
                |p| (p[0], p[2]) <= (p[1], p[3]),
            );
            match fit {
                Some((p, c)) => {
                    let (bt, tp) = (c[0], c[0] + c[1] + c[2]);
                    let share = if c[1] + c[2] != 0.0 { c[1] / (c[1] + c[2]) } else { 0.5 };
                    vec![bt, tp, p[0], p[1], p[2], p[3], share.clamp(0.0, 1.0)]
                }
                None => {
                    let (a1, a2) = sigmoid_levels(x, y);
                    vec![a1, a2, base, base, 1.0, 1.0, 0.5]
                }
            }
        }),
        "TwoSiteTotal" => Arc::new(|x, y| {
            // Bg + NS x + B1 x / (K1 + x) + B2 x / (K2 + x): linear in the four, K1 and K2 on a grid.
            let (bg, ns, bmax, k) = total_binding(x, y);
            let base = k.max(1e-3 * (min_max(x).1 - min_max(x).0)).max(1e-300);
            let (ylo, yhi) = min_max(y);
            let level = 0.02 * (yhi - ylo);
            let fit = grid_fit(
                x,
                y,
                &[decades(base), decades(base)],
                |p, x| vec![1.0, x, x / (p[0] + x), x / (p[1] + x)],
                |c| c[2] > level && c[3] > level,
                // K1 and K2 may come in either order, with Bmax1 and Bmax2 swapped: the same curve.
                |p| p[0] <= p[1],
            );
            match fit {
                Some((p, c)) => vec![c[0], c[1], c[2], c[3], p[0], p[1]],
                None => vec![bg, ns, 0.5 * bmax, 0.5 * bmax, 0.5 * k, 2.0 * k],
            }
        }),
        "ExpAssoc2" => Arc::new(|x, y| two_steps(x, y, false)),
        "ExpAssocDelay2" => Arc::new(|x, y| two_steps(x, y, true)),
        "SquareWave" => Arc::new(|x, y| {
            let (a, b, x0, _, period) = refine_wave(x, y, square_wave(x, y), false);
            vec![a, b, x0, period]
        }),
        "SquareWaveMod" => Arc::new(|x, y| {
            let (a, b, x0, duty, period) = refine_wave(x, y, square_wave(x, y), true);
            vec![a, b, x0, duty, period]
        }),
        "SubstrateActivationOrdered" => Arc::new(|x, y| substrate_activation(x, y, false)),
        "SubstrateActivationRandom" => Arc::new(|x, y| substrate_activation(x, y, true)),
        "OneSiteTotal" => Arc::new(|x, y| {
            let (bg, ns, bmax, k) = total_binding(x, y);
            vec![bg, ns, bmax, k]
        }),
        "OneSiteBindHS" => Arc::new(|x, y| vec![min_max(y).1, x_at_half(x, y), hill_slope(x, y)]),
        "OneSiteCompFitKi" => Arc::new(|x, y| {
            let (a1, a2) = sigmoid_levels(x, y);
            vec![a1, a2, x_at_half(x, y) - 2f64.log10(), 1.0, 1.0]
        }),
        "OneSiteHomologous" => Arc::new(|x, y| {
            // The half-way concentration is HotnM + Kd.
            let (lo, hi) = min_max(y);
            let half = x_at_half(x, y);
            vec![half, (hi - lo) * (1.0 + 10f64.powf(half + 9.0)), lo, 1.0]
        }),
        "FirstOrder" => Arc::new(|x, y| {
            let (lmt, k) = rise(x, y);
            vec![lmt, k]
        }),
        "FirstOrderOffset" => Arc::new(|x, y| {
            let (p, a, m) = exponential_guess(x, y, true);
            vec![-a, -m, p + a]
        }),
        "SingleExp" => Arc::new(|x, y| {
            let c = log_poly(x, y, 0.02 * min_max(y).1, 1).unwrap_or_else(|| vec![0.0, -1.0]);
            vec![c[0].exp(), -c[1]]
        }),
        "SingleExpOffset" => Arc::new(|x, y| {
            let (y0, a, m) = exponential_guess(x, y, true);
            vec![a, y0, -m]
        }),
        "DoubleExp" => Arc::new(|x, y| {
            let (a1, k1, a2, k2) = two_decays(x, y);
            vec![a1, k1, a2, k2]
        }),
        "DoubleExpOffset" => Arc::new(|x, y| {
            let (y0, _, _) = exponential_guess(x, y, true);
            let above: Vec<f64> = y.iter().map(|v| v - y0).collect();
            let (a1, k1, a2, k2) = two_decays(x, &above);
            vec![y0, a1, a2, k1, k2]
        }),
        "PIPlatt" | "PIWebb" => Arc::new(|x, y| {
            let (p, k) = rise(x, y);
            vec![p, p * k]
        }),
        "PIPlatt2" => Arc::new(|x, y| {
            let (_, hi) = min_max(y);
            let half = x_at_half(x, y).abs().max(1e-300);
            vec![1.5 * hi, hi / half, 0.1 * hi / half]
        }),
        "LogisticGrowth" => Arc::new(|x, y| {
            let ym = 1.02 * min_max(y).1;
            let k = logistic_k(x, y);
            vec![ym, ym / (1.0 + (k * x_at_half(x, y)).exp()), k]
        }),
        "GompertzGrowth" => Arc::new(|x, y| {
            // y = ym exp(-c exp(-k x)): a straight line through ln(-ln(y / ym)) against x.
            let ym = 1.02 * min_max(y).1;
            let (px, pz): (Vec<f64>, Vec<f64>) = x
                .iter()
                .zip(y)
                .filter(|(_, v)| **v > 0.05 * ym && **v < 0.95 * ym)
                .map(|(u, v)| (*u, (-(v / ym).ln()).ln()))
                .unzip();
            let (c, m) = if px.len() >= 2 { line_fit(&px, &pz) } else { (1.0, -1.0) };
            vec![ym, ym * (-c.exp()).exp(), if m < 0.0 { -m } else { 1.0 }]
        }),
        "BetaGrowthDecay" => Arc::new(|x, y| {
            // The curve starts at 0. Its steepest point Tm lies close to where the rise is half done.
            let (x, y) = sorted(x, y);
            let top = (0..y.len()).max_by(|a, b| y[*a].total_cmp(&y[*b])).unwrap_or(0);
            let half = (0..top).rev().find(|k| y[*k] < 0.5 * y[top]).map_or(0.5 * x[top], |k| 0.5 * (x[k] + x[k + 1]));
            vec![y[top], x[top], half.clamp(0.1 * x[top].abs(), 0.9 * x[top].abs())]
        }),
        "ExpAssoc1" => Arc::new(|x, y| {
            // TD, Yb and A trade off against each other: TD is the first x, to be held.
            // The amplitude at TD: the fit on X - TD keeps the numbers in range, whatever TD is.
            let td = min_max(x).0;
            let shifted: Vec<f64> = x.iter().map(|v| v - td).collect();
            let (p, a, m) = exponential_guess(&shifted, y, true);
            vec![td, p + a, -a, -1.0 / m]
        }),
        "ExpAssocDelay1" => Arc::new(|x, y| {
            let (td, first, last, tau) = delayed(x, y);
            vec![td, first, last - first, tau]
        }),
        "ExpDecayDelay1" => Arc::new(|x, y| {
            let (td, first, last, tau) = delayed(x, y);
            vec![td, first, last, tau]
        }),
        "LinearQuadSurv" => Arc::new(|x, y| {
            let c = log_poly(x, y, 0.02 * min_max(y).1, 2).unwrap_or_else(|| vec![0.0, -1.0, 0.0]);
            vec![c[0].exp(), -c[1], -c[2]]
        }),
        "LinearQuadDeath" => Arc::new(|x, y| {
            let y0 = 1.02 * min_max(y).1;
            let alive: Vec<f64> = y.iter().map(|v| 1.0 - v / y0).collect();
            let c = log_poly(x, &alive, 0.05, 2).unwrap_or_else(|| vec![0.0, -1.0, 0.0]);
            vec![y0, -c[1], -c[2]]
        }),
        "LineCross" => Arc::new(|x, y| {
            // Any point of the line fits: the middle of the data, to be held.
            let (a, b) = line_fit(x, y);
            let xc = x.iter().sum::<f64>() / x.len().max(1) as f64;
            vec![xc, a + b * xc, b]
        }),
        "NormalCDF" => Arc::new(|x, y| {
            let (lo, hi) = min_max(y);
            let w = quartile_width(x, y) / 1.348_979_5;
            let (xl, xh) = min_max(x);
            vec![lo, hi - lo, x_at_half(x, y), if w > 0.0 { w } else { (xh - xl) / 6.0 }]
        }),
        "SinglepKaRising" | "SinglepKaFalling" => Arc::new(|x, y| vec![min_max(y).1, x_at_half(x, y)]),
        "SinglepKaOffset" => Arc::new(|x, y| {
            let (v1, v2) = sigmoid_levels(x, y);
            vec![v1, v2, x_at_half(x, y)]
        }),
        "BellShaped" => Arc::new(|x, y| {
            let g = peak_guess(x, y);
            vec![g.baseline + g.height, g.xc - 0.5 * g.fwhm, g.xc + 0.5 * g.fwhm]
        }),
        "Sinc" => Arc::new(|x, y| {
            // The first sign change on either side of 0 is at half a wavelength.
            let mut points: Vec<(f64, f64)> = x.iter().zip(y).map(|(a, b)| (a.abs(), *b)).collect();
            points.sort_by(|a, b| a.0.total_cmp(&b.0));
            let zero = points.windows(2).find(|w| w[0].1 * w[1].1 <= 0.0).map(|w| w[0].0 + w[1].0);
            let reach = points.last().map_or(1.0, |p| 2.0 * p.0);
            vec![points.first().map_or(1.0, |p| p.1), zero.unwrap_or(reach)]
        }),
        "PWL2Hinge" => Arc::new(|x, y| {
            let (x, y) = sorted(x, y);
            let n = x.len();
            let third = (n / 3).max(2).min(n);
            let (a1, k1) = line_fit(&x[..third], &y[..third]);
            let (a2, k2) = line_fit(&x[n - third..], &y[n - third..]);
            let cross = (a1 - a2) / (k2 - k1);
            let x0 = if cross > x[0] && cross < x[n - 1] { cross } else { 0.5 * (x[0] + x[n - 1]) };
            vec![a1 + k1 * x0, k1, x0, k2, (x[n - 1] - x[0]) / 20.0]
        }),
        "Isoenzyme" => Arc::new(|x, y| {
            // Two Michaelis terms: for each pair of Km on a grid the two Vmax are solved by least squares, the best pair wins.
            let (v, k) = hyperbola_guess(x, y);
            let mut best = (f64::INFINITY, vec![0.5 * v, 0.5 * v, 0.4 * k, 2.5 * k]);
            for a in [0.1, 0.25, 0.5, 1.0, 2.5, 4.0, 10.0] {
                for b in [0.1, 0.25, 0.5, 1.0, 2.5, 4.0, 10.0] {
                    let (ka, kb) = (a * k, b * k);
                    if let Some((v1, v2)) = two_michaelis_vmax(x, y, ka, kb) {
                        let p = [v1, v2, ka, kb];
                        let q = sum_squares(x, y, |x| p[0] * x / (p[2] + x) + p[1] * x / (p[3] + x));
                        if q < best.0 {
                            best = (q, p.to_vec());
                        }
                    }
                }
            }
            best.1
        }),
        // One curve gives Vmax and Km only with Ki and the inhibitor concentration held; both start at 1.
        "CompetitiveFull" => Arc::new(|x, y| {
            let (v, k) = hyperbola_guess(x, y);
            vec![v, 0.5 * k, 1.0, 1.0]
        }),
        "NoncompetitiveFull" => Arc::new(|x, y| {
            let (v, k) = hyperbola_guess(x, y);
            vec![2.0 * v, 1.0, k, 1.0]
        }),
        "UncompetitiveFull" => Arc::new(|x, y| {
            let (v, k) = hyperbola_guess(x, y);
            vec![2.0 * v, 2.0 * k, 1.0, 1.0]
        }),
        "FraserSuzuki" => Arc::new(|x, y| {
            let g = peak_guess(x, y);
            vec![g.baseline, g.xc, g.height, g.fwhm, 0.1]
        }),
        "Giddings" => Arc::new(|x, y| {
            // The variance of the peak is 2 xc w.
            let g = peak_guess(x, y);
            let sd = g.fwhm / 2.354_820_045;
            vec![g.baseline, g.xc, sd * sd / (2.0 * g.xc.abs()).max(1e-300), g.area]
        }),
        "PearsonIV" => Arc::new(|x, y| {
            // With m = 2 and v = 0 the full width at half height is 1.2872 alpha.
            let g = peak_guess(x, y);
            vec![g.baseline, g.area, 2.0, 0.0, g.fwhm / 1.287_188, g.xc]
        }),
        _ => return None,
    };
    Some(f)
}

#[cfg(test)]
mod grid_tests {
    use super::*;

    /// A grid of 6 points looks at the data through `columns` once per point and grid point: with 100 000 rows that
    /// is at most POINTS times the grid, not all the rows times it.
    #[test]
    fn a_grid_looks_at_no_more_than_the_thinned_points() {
        let n = 100_000;
        let x: Vec<f64> = (0..n).map(|i| i as f64 * 1e-3).collect();
        let y: Vec<f64> = x.iter().map(|v| v.sin() + 2.0).collect();
        let calls = std::cell::Cell::new(0usize);
        let axes = vec![vec![1.0, 2.0, 3.0], vec![0.5, 1.0]];
        let fit = grid_fit(
            &x,
            &y,
            &axes,
            |p, x| {
                calls.set(calls.get() + 1);
                vec![1.0, x * p[0] + p[1]]
            },
            |_| true,
            |_| true,
        );
        assert!(fit.is_some());
        assert!(calls.get() <= crate::start::POINTS * 6, "{} calls", calls.get());
    }
}
