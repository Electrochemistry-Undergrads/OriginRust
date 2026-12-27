//! Distribution functions under Origin's names (T786): cumulative probabilities, densities and their inverses.
//!
//! Names, argument order, tail codes and domains follow OriginLab's published function reference (one page per
//! function; the list with Argos's own choices is in `docs/spec/expression-language.md`, section 3.2). Whole-number
//! arguments are cut toward zero. An argument outside the range a page states gives a missing value; where the page
//! states no range, the probability outside the support is 0 or 1 and the density 0.

use crate::dist_integral::{
    bivariate_normal, landau, landau_point, landau_shift, noncentral_beta, noncentral_chi2, noncentral_t,
    studentized_range, studentized_range_point,
};
use crate::funcs::{Func, NA, lgamma};
use crate::numeric::{
    Tails, beta_point_logit, beta_tails, beta_weight, binomial_weight, exp_square, from_logit, gamma_density,
    gamma_point, gamma_tails, normal_central, normal_density, normal_interval, normal_point, normal_tails,
    normal_upper, poisson_weight, solve_tail,
};
use std::f64::consts::PI;

/// A function of a fixed number of numbers; a missing or infinite one gives a missing result.
macro_rules! with_numbers {
    (|$($a:ident),+| $body:expr) => {
        |v: &[f64]| {
            let &[$($a),+] = v else { return $crate::funcs::NA };
            if v.iter().any(|a| !a.is_finite()) { $crate::funcs::NA } else { $body }
        }
    };
}
pub(crate) use with_numbers;

/// The same with an optional last argument, the tail code.
macro_rules! with_tail {
    (|$($a:ident),+; $tail:ident| $body:expr) => {
        |v: &[f64]| {
            let &[$($a),+, ref rest @ ..] = v else { return NA };
            let $tail = rest.first().map(|c| c.trunc());
            if v.iter().any(|a| !a.is_finite()) { NA } else { $body }
        }
    };
}

/// Looked up after the table in `funcs.rs`.
pub(crate) static TABLE: &[(&str, Func)] = &[
    // Cumulative probabilities.
    ("betacdf", Func::Span(with_tail!(|x, a, b; tail| one_side(beta_cdf(x, a, b), tail)), 3, 4)),
    ("binocdf", Func::N(with_numbers!(|k, n, p| binomial_cdf(k, n, p)), 3)),
    ("bivarnormcdf", Func::N(with_numbers!(|x, y, r| if r.abs() <= 1.0 { bivariate_normal(x, y, r) } else { NA }), 3)),
    ("chi2cdf", Func::Span(with_tail!(|x, df; tail| one_side(gamma_cdf(x, 0.5 * df, 2.0), tail)), 2, 3)),
    ("expcdf", Func::Span(with_tail!(|x, l; tail| any_side(positive(l).map(|l| decay(l * x)), tail)), 2, 3)),
    ("fcdf", Func::Span(with_tail!(|f, m, n; tail| one_side(f_tails(f, m, n), tail)), 3, 4)),
    ("foldnormcdf", Func::N(with_numbers!(|x, mu, s| positive(s).map_or(NA, |s| folded_normal(x, mu, s).lower)), 3)),
    ("gamcdf", Func::Span(with_tail!(|g, a, b; tail| one_side(gamma_cdf(g.max(0.0), a, b), tail)), 3, 4)),
    ("hygecdf", Func::N(with_numbers!(|k, m, n, l| hypergeometric_cdf(k, m, n, l)), 4)),
    ("landaucdf", Func::Span(with_tail!(|x, mu, s; tail| one_side(landau_at(x, mu, s).map(|v| v.0), tail)), 3, 4)),
    (
        "levcdf",
        Func::Span(
            with_tail!(|x, mu, s; tail| any_side(standard(x, mu, s).map(|z| extreme(-z).swapped()), tail)),
            3,
            4,
        ),
    ),
    ("logisticcdf", Func::Span(with_tail!(|x, mu, s; tail| any_side(standard(x, mu, s).map(logistic), tail)), 3, 4)),
    ("logncdf", Func::Span(with_tail!(|x, mu, s; tail| lognormal_cdf(x, mu, s, tail)), 3, 4)),
    ("ncbetacdf", Func::N(with_numbers!(|x, a, b, lambda| noncentral_beta_cdf(x, a, b, lambda)), 4)),
    ("ncchi2cdf", Func::N(with_numbers!(|x, f, lambda| noncentral_chi2_cdf(x, f, lambda)), 3)),
    ("ncfcdf", Func::N(with_numbers!(|f, m, n, lambda| noncentral_f_cdf(f, m, n, lambda)), 4)),
    // The fourth argument is the number of iterations Origin's algorithm may take; Argos needs none.
    ("nctcdf", Func::Span(with_tail!(|t, df, delta; _tail| noncentral_t_cdf(t, df, delta)), 3, 4)),
    ("normcdf", Func::Span(with_tail!(|x; tail| normal_side(x, tail)), 1, 2)),
    ("poisscdf", Func::B(poisson_cdf)),
    ("raylcdf", Func::Span(with_tail!(|x, b; tail| any_side(positive(b).map(|b| rayleigh(x / b)), tail)), 2, 3)),
    ("sevcdf", Func::Span(with_tail!(|x, mu, s; tail| any_side(standard(x, mu, s).map(extreme), tail)), 3, 4)),
    ("srangecdf", Func::N(with_numbers!(|q, v, group| studentized_range_cdf(q, v, group)), 3)),
    ("tcdf", Func::Span(with_tail!(|t, df; tail| t_side(t, df, tail)), 2, 3)),
    ("wblcdf", Func::N(with_numbers!(|x, a, b| weibull_cdf(x, a, b)), 3)),
    // Older names of the same: the lower tail of t and F, and their points.
    ("invt", Func::B(|t, n| t_side(t, n, None))),
    ("invf", Func::N(with_numbers!(|f, m, n| one_side(f_tails(f, m, n), None)), 3)),
    ("ttable", Func::B(t_point)),
    ("ftable", Func::N(with_numbers!(|p, m, n| f_point(p, m, n)), 3)),
    // Densities.
    ("betapdf", Func::N(with_numbers!(|x, a, b| beta_density(x, a, b)), 3)),
    ("binopdf", Func::N(with_numbers!(|x, n, p| binomial_density(x, n, p)), 3)),
    (
        "cauchypdf",
        Func::N(with_numbers!(|x, a, b| standard(x, a, b).map_or(NA, |z| 1.0 / (PI * b * (1.0 + z * z)))), 3),
    ),
    ("exppdf", Func::B(|x, l| if x >= 0.0 && l > 0.0 { l * (-l * x).exp() } else { NA })),
    ("foldnormpdf", Func::N(with_numbers!(|x, mu, s| folded_normal_density(x, mu, s)), 3)),
    ("gampdf", Func::N(with_numbers!(|x, a, b| gamma_pdf(x, a, b)), 3)),
    ("landaupdf", Func::N(with_numbers!(|x, mu, s| landau_at(x, mu, s).map_or(NA, |v| v.1)), 3)),
    ("lappdf", Func::N(with_numbers!(|x, mu, b| standard(x, mu, b).map_or(NA, |z| 0.5 * (-z.abs()).exp() / b)), 3)),
    ("levpdf", Func::N(with_numbers!(|x, mu, s| standard(x, mu, s).map_or(NA, |z| (-z - (-z).exp()).exp() / s)), 3)),
    ("logisticpdf", Func::N(with_numbers!(|x, mu, s| standard(x, mu, s).map_or(NA, |z| logistic_density(z) / s)), 3)),
    ("loglogisticpdf", Func::N(with_numbers!(|x, mu, s| log_logistic_density(x, mu, s)), 3)),
    ("lognpdf", Func::N(with_numbers!(|x, mu, s| lognormal_density(x, mu, s)), 3)),
    ("normpdf", Func::N(with_numbers!(|x, mu, s| standard(x, mu, s).map_or(NA, |z| normal_density(z) / s)), 3)),
    ("poisspdf", Func::B(poisson_density)),
    ("raylpdf", Func::B(rayleigh_density)),
    ("sevpdf", Func::N(with_numbers!(|x, mu, s| standard(x, mu, s).map_or(NA, |z| (z - z.exp()).exp() / s)), 3)),
    ("wblpdf", Func::N(with_numbers!(|x, a, b| weibull_density(x, a, b)), 3)),
    // Inverses: the point with the probability p below it.
    ("betainv", Func::N(with_numbers!(|p, a, b| beta_point(p, a, b)), 3)),
    ("chi2inv", Func::B(|p, df| gamma_inverse(p, 0.5 * df, 2.0))),
    ("expinv", Func::B(|p, l| if share(p) && l > 0.0 { less_exponential(p) / l } else { NA })),
    ("finv", Func::N(with_numbers!(|p, m, n| f_point(p, m, n)), 3)),
    ("foldnorminv", Func::N(with_numbers!(|p, mu, s| folded_normal_point(p, mu, s)), 3)),
    ("gaminv", Func::N(with_numbers!(|p, a, b| gamma_inverse(p, a, b)), 3)),
    ("landauinv", Func::N(with_numbers!(|p, mu, s| landau_inverse(p, mu, s)), 3)),
    ("levinv", Func::N(with_numbers!(|p, mu, s| located(p, mu, s, |p| -(-p.ln()).ln())), 3)),
    ("logisticinv", Func::N(with_numbers!(|p, mu, s| located(p, mu, s, logit)), 3)),
    ("logninv", Func::N(with_numbers!(|p, mu, s| located(p, mu, s, normal_point).exp()), 3)),
    ("norminv", Func::U(|p| if inside(p) { normal_point(p) } else { NA })),
    ("raylinv", Func::B(|p, b| if share(p) && b > 0.0 { b * (2.0 * less_exponential(p)).sqrt() } else { NA })),
    ("sevinv", Func::N(with_numbers!(|p, mu, s| located(p, mu, s, |p| less_exponential(p).ln())), 3)),
    ("srangeinv", Func::N(with_numbers!(|p, v, group| studentized_range_inverse(p, v, group)), 3)),
    ("tinv", Func::B(t_point)),
    ("wblinv", Func::N(with_numbers!(|p, a, b| weibull_point(p, a, b)), 3)),
];

// ---------------------------------------------------------------------------------------------
// Domains and tail codes
// ---------------------------------------------------------------------------------------------

/// Above this a shape, a number of degrees of freedom or a count gives a missing value: whole numbers and the tails
/// lose their digits there.
const LARGEST: f64 = 1e15;

/// The largest non-centrality; the sums need about twenty times its square root of terms.
const LARGEST_LAMBDA: f64 = 1e10;

/// A shape parameter or a number of degrees of freedom.
fn shape_ok(v: f64) -> bool {
    v > 0.0 && v <= LARGEST
}

fn positive(v: f64) -> Option<f64> {
    (v > 0.0).then_some(v)
}

/// A probability strictly between 0 and 1.
fn inside(p: f64) -> bool {
    p > 0.0 && p < 1.0
}

/// A probability with its ends; the point at an end may be infinite, which is a missing value.
fn share(p: f64) -> bool {
    (0.0..=1.0).contains(&p)
}

/// `(x - location) / scale` for a positive scale, never infinite.
fn standard(x: f64, location: f64, scale: f64) -> Option<f64> {
    positive(scale).map(|s| ((x - location) / s).clamp(-f64::MAX, f64::MAX))
}

/// Tail codes 1 (upper) and 2 (lower, the default).
fn one_side(tails: Option<Tails>, code: Option<f64>) -> f64 {
    match (tails, code.unwrap_or(2.0)) {
        (Some(t), 1.0) => t.upper,
        (Some(t), 2.0) => t.lower,
        _ => NA,
    }
}

/// The codes of the functions added in Origin 2026b: also 0 for both tails, twice the smaller one.
fn any_side(tails: Option<Tails>, code: Option<f64>) -> f64 {
    match (tails, code) {
        (Some(t), Some(0.0)) => 2.0 * t.lower.min(t.upper),
        _ => one_side(tails, code),
    }
}

/// The codes of a symmetric distribution: also 3, both tails together, and 4, the middle between them.
fn normal_side(z: f64, code: Option<f64>) -> f64 {
    match code {
        Some(3.0) => 2.0 * normal_upper(z.abs()),
        Some(4.0) => normal_central(z.abs()),
        _ => one_side(Some(normal_tails(z)), code),
    }
}

// ---------------------------------------------------------------------------------------------
// Normal, lognormal, folded normal
// ---------------------------------------------------------------------------------------------

fn lognormal_cdf(x: f64, mu: f64, sigma: f64, code: Option<f64>) -> f64 {
    if x > 0.0 && sigma > 0.0 { normal_side((x.ln() - mu) / sigma, code) } else { NA }
}

fn lognormal_density(x: f64, mu: f64, sigma: f64) -> f64 {
    if x > 0.0 && sigma > 0.0 { normal_density((x.ln() - mu) / sigma) / (sigma * x) } else { NA }
}

fn folded_normal(x: f64, mu: f64, sigma: f64) -> Tails {
    if x <= 0.0 {
        return Tails { lower: 0.0, upper: 1.0 };
    }
    let (a, b) = ((-x - mu) / sigma, (x - mu) / sigma);
    Tails { lower: normal_interval(a, 2.0 * x / sigma), upper: normal_upper(-a) + normal_upper(b) }
}

fn folded_normal_density(x: f64, mu: f64, sigma: f64) -> f64 {
    if x >= 0.0 && sigma > 0.0 {
        (normal_density((x - mu) / sigma) + normal_density((x + mu) / sigma)) / sigma
    } else {
        NA
    }
}

fn folded_normal_point(p: f64, mu: f64, sigma: f64) -> f64 {
    if !inside(p) || sigma <= 0.0 {
        return NA;
    }
    let lower = p <= 0.5;
    let target = if lower { p } else { 1.0 - p };
    let u = solve_tail(target, mu.abs().max(sigma).ln(), lower, |u| {
        let x = u.exp();
        let t = folded_normal(x, mu, sigma);
        (if lower { t.lower } else { t.upper }, x * folded_normal_density(x, mu, sigma))
    });
    u.exp()
}

// ---------------------------------------------------------------------------------------------
// Gamma, chi-square, Poisson
// ---------------------------------------------------------------------------------------------

fn gamma_cdf(x: f64, shape: f64, scale: f64) -> Option<Tails> {
    (x >= 0.0 && shape_ok(shape) && scale > 0.0).then(|| gamma_tails(shape, x / scale))
}

fn gamma_pdf(x: f64, shape: f64, scale: f64) -> f64 {
    if x > 0.0 && shape_ok(shape) && scale > 0.0 { gamma_density(shape, x / scale) / scale } else { NA }
}

fn gamma_inverse(p: f64, shape: f64, scale: f64) -> f64 {
    if (0.0..1.0).contains(&p) && shape_ok(shape) && scale > 0.0 { gamma_point(shape, p) * scale } else { NA }
}

fn poisson_cdf(k: f64, lambda: f64) -> f64 {
    let k = k.trunc();
    if (0.0..=LARGEST).contains(&k) && lambda >= 0.0 { gamma_tails(k + 1.0, lambda).upper } else { NA }
}

fn poisson_density(k: f64, lambda: f64) -> f64 {
    let k = k.trunc();
    if (0.0..=LARGEST).contains(&k) && lambda > 0.0 { poisson_weight(k, lambda) } else { NA }
}

// ---------------------------------------------------------------------------------------------
// Beta, F, t, binomial, hypergeometric
// ---------------------------------------------------------------------------------------------

fn beta_cdf(x: f64, a: f64, b: f64) -> Option<Tails> {
    (share(x) && shape_ok(a) && shape_ok(b)).then(|| beta_tails(a, b, x, 1.0 - x))
}

fn beta_density(x: f64, a: f64, b: f64) -> f64 {
    if !share(x) || !(shape_ok(a) && shape_ok(b)) {
        return NA;
    }
    // At an end the density is 0, the other parameter, or infinite.
    let end = |a: f64, b: f64| {
        if a > 1.0 {
            0.0
        } else if a < 1.0 {
            NA
        } else {
            b
        }
    };
    if x == 0.0 {
        end(a, b)
    } else if x == 1.0 {
        end(b, a)
    } else {
        beta_weight(a, b, x, 1.0 - x) / x / (1.0 - x)
    }
}

fn beta_point(p: f64, a: f64, b: f64) -> f64 {
    if !share(p) || !(shape_ok(a) && shape_ok(b)) {
        NA
    } else if p == 0.0 || p == 1.0 {
        p
    } else {
        from_logit(beta_point_logit(a, b, p)).0
    }
}

/// `m f / (m f + n)` and `n / (m f + n)`, the argument of the beta distribution that belongs to an F ratio.
fn f_shares(f: f64, m: f64, n: f64) -> (f64, f64) {
    let r = f * m / n;
    (1.0 / (1.0 + 1.0 / r), 1.0 / (1.0 + r))
}

/// The tails of the F distribution at `f >= 0`.
pub(crate) fn f_tails(f: f64, m: f64, n: f64) -> Option<Tails> {
    (f >= 0.0 && shape_ok(m) && shape_ok(n)).then(|| {
        let (x, y) = f_shares(f, m, n);
        beta_tails(0.5 * m, 0.5 * n, x, y)
    })
}

fn f_point(p: f64, m: f64, n: f64) -> f64 {
    if !(0.0..1.0).contains(&p) || !(shape_ok(m) && shape_ok(n)) {
        NA
    } else if p == 0.0 {
        0.0
    } else {
        n / m * beta_point_logit(0.5 * m, 0.5 * n, p).exp()
    }
}

/// The share of the t distribution outside `-t` to `t`, and inside. The page states `df >= 1`.
fn t_both(t: f64, df: f64) -> Tails {
    let r = t / df.sqrt();
    let square = r * r;
    if square.is_infinite() {
        // The tail is a power of x = 1 / r^2, which itself is below the smallest number.
        let ln_weight = lgamma(0.5 * df + 1.0) + lgamma(0.5) - lgamma(0.5 * df + 0.5);
        return Tails::from_lower((-df * r.abs().ln() - ln_weight).exp());
    }
    beta_tails(0.5 * df, 0.5, 1.0 / (1.0 + square), square / (1.0 + square))
}

fn t_side(t: f64, df: f64, code: Option<f64>) -> f64 {
    if t.is_nan() || !(1.0..=LARGEST).contains(&df) {
        return NA;
    }
    let both = t_both(t, df);
    let small = 0.5 * both.lower;
    let tails = Tails { lower: small, upper: 0.5 + 0.5 * both.upper };
    match code {
        Some(3.0) => both.lower,
        Some(4.0) => both.upper,
        _ => one_side(Some(if t > 0.0 { tails.swapped() } else { tails }), code),
    }
}

pub(crate) fn t_point(p: f64, df: f64) -> f64 {
    if !inside(p) || !(1.0..=LARGEST).contains(&df) {
        return NA;
    }
    if p == 0.5 {
        return 0.0;
    }
    let side = p.min(1.0 - p);
    // x = df / (df + t^2), so t^2 = df (1 - x) / x.
    let t = df.sqrt() * (-0.5 * beta_point_logit(0.5 * df, 0.5, 2.0 * side)).exp();
    if p < 0.5 { -t } else { t }
}

fn binomial_cdf(k: f64, n: f64, p: f64) -> f64 {
    let (k, n) = (k.trunc(), n.trunc());
    if k < 0.0 || k > n || n > LARGEST || !inside(p) {
        NA
    } else if k == n {
        1.0
    } else {
        beta_tails(k + 1.0, n - k, p, 1.0 - p).upper
    }
}

fn binomial_density(k: f64, n: f64, p: f64) -> f64 {
    let (k, n) = (k.trunc(), n.trunc());
    if k < 0.0 || k > n || !(1.0..=LARGEST).contains(&n) || !share(p) { NA } else { binomial_weight(k, n, p, 1.0 - p) }
}

/// The probability of at most `k` marked ones among `l` drawn from `n`, of which `m` are marked.
fn hypergeometric_cdf(k: f64, m: f64, n: f64, l: f64) -> f64 {
    let (k, m, n, l) = (k.trunc(), m.trunc(), n.trunc(), l.trunc());
    if !(0.0..=LARGEST).contains(&n) || m < 0.0 || l < 0.0 || m > n || l > n {
        return NA;
    }
    let (first, last) = ((m + l - n).max(0.0), m.min(l));
    if k < first {
        return 0.0;
    }
    if k >= last {
        return 1.0;
    }
    // Here 0 < l < n: the probability of one count as a quotient of three binomial ones.
    let at = |i: f64| {
        let (p, q) = (l / n, (n - l) / n);
        binomial_weight(i, m, p, q) * binomial_weight(l - i, n - m, p, q) / binomial_weight(l, n, p, q)
    };
    // From the side of the smaller tail, away from the peak.
    let down = k * n < m * l;
    let mut i = if down { k } else { k + 1.0 };
    let (mut term, mut sum) = (at(i), 0.0);
    while term > 1e-18 * sum && i >= first && i <= last {
        sum += term;
        if down {
            term *= i / (m - i + 1.0) * ((n - m - l + i) / (l - i + 1.0));
            i -= 1.0;
        } else {
            term *= (m - i) / (i + 1.0) * ((l - i) / (n - m - l + i + 1.0));
            i += 1.0;
        }
    }
    if down { sum.min(1.0) } else { (1.0 - sum).max(0.0) }
}

// ---------------------------------------------------------------------------------------------
// Exponential, Rayleigh, Weibull, logistic, extreme values
// ---------------------------------------------------------------------------------------------

/// `-ln(1 - p)`: the point of the exponential distribution.
fn less_exponential(p: f64) -> f64 {
    // The sum turns the -0 of p = 0 into 0.
    -(-p).ln_1p() + 0.0
}

/// The tails `1 - exp(-h)` and `exp(-h)`; nothing lies below 0.
fn decay(h: f64) -> Tails {
    let h = h.max(0.0);
    Tails { lower: -(-h).exp_m1() + 0.0, upper: (-h).exp() }
}

fn rayleigh(z: f64) -> Tails {
    if z <= 0.0 { decay(0.0) } else { Tails { lower: -(-0.5 * z * z).exp_m1(), upper: exp_square(-0.5, z) } }
}

fn rayleigh_density(x: f64, b: f64) -> f64 {
    if x.is_nan() || b.is_nan() || b <= 0.0 {
        NA
    } else if x <= 0.0 {
        0.0
    } else {
        let z = (x / b).min(f64::MAX);
        z * exp_square(-0.5, z) / b
    }
}

fn weibull_cdf(x: f64, scale: f64, shape: f64) -> f64 {
    if x >= 0.0 && scale > 0.0 && shape > 0.0 { decay((x / scale).powf(shape)).lower } else { NA }
}

fn weibull_density(x: f64, scale: f64, shape: f64) -> f64 {
    if !(x >= 0.0 && scale > 0.0 && shape > 0.0) {
        return NA;
    }
    let z = x / scale;
    let h = z.powf(shape);
    if h > 700.0 {
        // Here the power in the density can be too large for a number although the density is close to 0.
        return if h.is_infinite() { 0.0 } else { shape / x * (h.ln() - h).exp() };
    }
    // Infinite, so missing, at 0 for a shape below 1.
    shape / scale * z.powf(shape - 1.0) * (-h).exp()
}

fn weibull_point(p: f64, scale: f64, shape: f64) -> f64 {
    if inside(p) && scale > 0.0 && shape > 0.0 { scale * less_exponential(p).powf(1.0 / shape) } else { NA }
}

fn logistic(z: f64) -> Tails {
    Tails { lower: 1.0 / (1.0 + (-z).exp()), upper: 1.0 / (1.0 + z.exp()) }
}

fn logistic_density(z: f64) -> f64 {
    let t = logistic(z);
    t.lower * t.upper
}

/// `ln(p / (1 - p))`, exact also next to a half.
fn logit(p: f64) -> f64 {
    if p < 0.25 { (p / (1.0 - p)).ln() } else { ((2.0 * p - 1.0) / (1.0 - p)).ln_1p() }
}

/// The logarithm of x has the logistic distribution with the location `mu` and the scale `sigma`.
fn log_logistic_density(x: f64, mu: f64, sigma: f64) -> f64 {
    if sigma <= 0.0 {
        NA
    } else if x <= 0.0 {
        0.0
    } else {
        logistic_density((x.ln() - mu) / sigma) / (sigma * x)
    }
}

/// The smallest extreme value distribution; the largest is its mirror image.
fn extreme(z: f64) -> Tails {
    decay(z.exp())
}

/// `location + scale * z(p)`, for `p` between 0 and 1.
fn located(p: f64, location: f64, scale: f64, z: impl Fn(f64) -> f64) -> f64 {
    if inside(p) && scale > 0.0 { location + scale * z(p) } else { NA }
}

// ---------------------------------------------------------------------------------------------
// Landau, studentized range, non-central
// ---------------------------------------------------------------------------------------------

/// The tails and the density of the Landau distribution of Origin's page, whose formula moves the curve by
/// `2 sigma ln(sigma) / pi` beside the plain scaling.
fn landau_at(x: f64, mu: f64, sigma: f64) -> Option<(Tails, f64)> {
    let (tails, density) = landau(standard(x, mu, sigma)? - landau_shift(sigma));
    Some((tails, density / sigma))
}

fn landau_inverse(p: f64, mu: f64, sigma: f64) -> f64 {
    located(p, mu, sigma, |p| landau_point(p) + landau_shift(sigma))
}

/// 200 groups is Argos's own limit; the integral takes longer the more there are.
fn range_ok(df: f64, group: f64) -> bool {
    (1.0..=LARGEST).contains(&df) && (2.0..=200.0).contains(&group)
}

fn studentized_range_cdf(q: f64, df: f64, group: f64) -> f64 {
    let group = group.trunc();
    if q > 0.0 && range_ok(df, group) { studentized_range(q, df, group) } else { NA }
}

fn studentized_range_inverse(p: f64, df: f64, group: f64) -> f64 {
    let group = group.trunc();
    if inside(p) && range_ok(df, group) { studentized_range_point(p, df, group) } else { NA }
}

fn lambda_ok(lambda: f64) -> bool {
    (0.0..=LARGEST_LAMBDA).contains(&lambda)
}

/// The integral reaches further out the fewer degrees of freedom there are, so it stops at 0.01 of them. A large
/// `delta` needs small steps.
fn noncentral_t_cdf(t: f64, df: f64, delta: f64) -> f64 {
    if (0.01..=LARGEST).contains(&df) && delta.abs() <= 1e5 { noncentral_t(t, df, delta) } else { NA }
}

fn noncentral_chi2_cdf(x: f64, df: f64, lambda: f64) -> f64 {
    let valid = x >= 0.0 && (0.0..=LARGEST).contains(&df) && lambda_ok(lambda) && df + lambda > 0.0;
    if valid { noncentral_chi2(x, df, lambda) } else { NA }
}

fn noncentral_beta_cdf(x: f64, a: f64, b: f64, lambda: f64) -> f64 {
    if share(x) && shape_ok(a) && shape_ok(b) && lambda_ok(lambda) {
        noncentral_beta(x, 1.0 - x, a, b, lambda)
    } else {
        NA
    }
}

fn noncentral_f_cdf(f: f64, m: f64, n: f64, lambda: f64) -> f64 {
    if f > 0.0 && shape_ok(m) && shape_ok(n) && lambda_ok(lambda) {
        let (x, y) = f_shares(f, m, n);
        noncentral_beta(x, y, 0.5 * m, 0.5 * n, lambda)
    } else {
        NA
    }
}
