//! More mathematical functions under Origin's names (T785): remainders, combinations, the rest of the trigonometric
//! functions, angles and distances, and bit operations.
//!
//! The rules follow OriginLab's published function reference (one page per function; the list with what is not
//! stated there is in `docs/spec/expression-language.md`, section 3). Arguments the pages call whole numbers are cut
//! toward zero, as `fact(1.5) = 1` was measured; an argument outside a function's domain gives a missing value.

use crate::decimal::prec;
use crate::funcs::{Agg, Func, NA, finite, truthy};
use std::f64::consts::{LN_2, TAU};

/// Looked up after the table in `funcs.rs`.
pub(crate) static TABLE: &[(&str, Func)] = &[
    ("mod", Func::B(mod_whole)),
    ("mod2", Func::B(mod2)),
    ("rmod", Func::B(rmod)),
    ("rmod2", Func::B(rmod2)),
    ("prec", Func::B(prec)),
    ("frac", Func::U(frac)),
    ("factdouble", Func::U(fact_double)),
    ("combine", Func::B(combine)),
    ("combina", Func::B(combina)),
    ("permut", Func::B(permut)),
    ("permutationa", Func::B(permutationa)),
    ("gcd", Func::Span(gcd, 2, usize::MAX)),
    ("expm1", Func::U(f64::exp_m1)),
    ("ln1p", Func::U(f64::ln_1p)),
    ("product", Func::Agg(Agg::Product)),
    ("cot", Func::U(cot)),
    ("csc", Func::U(csc)),
    // `sec` is the second of a date in Origin, so the secant has its own name.
    ("secant", Func::U(secant)),
    ("acot", Func::U(acot)),
    ("acsc", Func::U(acsc)),
    ("asec", Func::U(asec)),
    ("coth", Func::U(coth)),
    ("csch", Func::U(csch)),
    ("sech", Func::U(sech)),
    ("acoth", Func::U(acoth)),
    ("acsch", Func::U(acsch)),
    ("asech", Func::U(asech)),
    ("angle", Func::B(angle)),
    ("angleint1", Func::Span(angle_to_axis, 4, 6)),
    ("angleint2", Func::Span(angle_of_lines, 8, 10)),
    ("distance3d", Func::N(distance_3d, 6)),
    ("haversinedistance", Func::Span(great_circle, 5, 6)),
    ("bitand", Func::B(|a, b| bits(a, b, |a, b| a & b))),
    ("bitor", Func::B(|a, b| bits(a, b, |a, b| a | b))),
    ("bitxor", Func::B(|a, b| bits(a, b, |a, b| a ^ b))),
    ("bitlshift", Func::B(shift_left)),
    ("bitrshift", Func::B(|num, shift| shift_left(num, -shift))),
    ("xor", Func::B(xor)),
];

// ---------------------------------------------------------------------------------------------
// Remainders
// ---------------------------------------------------------------------------------------------

/// `mod(n, m)`: the remainder of whole numbers with the sign of `n`.
fn mod_whole(n: f64, m: f64) -> f64 {
    rmod(n.trunc(), m.trunc())
}

/// `mod2(n, m)`: the remainder of whole numbers with the sign of `m`, as Excel's MOD.
fn mod2(n: f64, m: f64) -> f64 {
    rmod2(n.trunc(), m.trunc())
}

/// `rmod(x, y)`: `x - N y` with `N` the quotient cut toward zero, so the sign is that of `x`. The remainder of two
/// doubles is exact. A zero divisor gives missing; zero is never written `-0`.
fn rmod(x: f64, y: f64) -> f64 {
    if y == 0.0 { NA } else { x % y + 0.0 }
}

/// `rmod2(x, y)`: the same with the quotient rounded down, so the sign is that of `y`.
fn rmod2(x: f64, y: f64) -> f64 {
    let r = rmod(x, y);
    if r != 0.0 && ((r < 0.0) != (y < 0.0)) { r + y } else { r }
}

/// `frac(x)`: what `int(x)` cuts off, with the sign of `x`.
fn frac(x: f64) -> f64 {
    x.fract() + 0.0
}

// ---------------------------------------------------------------------------------------------
// Counting
// ---------------------------------------------------------------------------------------------

/// The whole part of a count; `None` for a negative, missing or infinite one.
fn count(x: f64) -> Option<f64> {
    let n = x.trunc();
    (n.is_finite() && n >= 0.0).then_some(n + 0.0)
}

/// `n!! = n (n-2) (n-4) ...`; above 299 missing, as Origin's page says.
fn fact_double(x: f64) -> f64 {
    let Some(mut n) = count(x).filter(|n| *n <= 299.0) else { return NA };
    let mut r = 1.0;
    while n > 1.0 {
        r *= n;
        n -= 2.0;
    }
    r
}

/// A running product of whole factors: exact as long as it fits in 128 bits, then a double.
#[derive(Clone, Copy)]
enum Running {
    Exact(u128),
    Near(f64),
}

impl Running {
    /// Times `factor`, over `divisor`, which must divide the product.
    fn step(self, factor: f64, divisor: f64) -> Running {
        if let Running::Exact(r) = self
            && factor < 9.0e15
            && let Some(p) = r.checked_mul(factor as u128)
        {
            return Running::Exact(p / divisor as u128);
        }
        let r = self.value();
        let all = r * factor / divisor;
        // Only the step before the division may leave the doubles.
        Running::Near(if all.is_infinite() { r / divisor * factor } else { all })
    }

    fn value(self) -> f64 {
        match self {
            Running::Exact(r) => r as f64,
            Running::Near(r) => r,
        }
    }
}

/// `n` over `k`, for whole `0 <= k <= n`. A product that leaves the doubles ends the loop after at most about a
/// thousand steps, because every factor over its divisor is 2 or more.
fn binomial(n: f64, k: f64) -> f64 {
    let k = k.min(n - k);
    let mut r = Running::Exact(1);
    let mut i = 1.0;
    while i <= k {
        r = r.step(n - k + i, i);
        if r.value().is_infinite() {
            return NA;
        }
        i += 1.0;
    }
    r.value()
}

/// `combine(n, k)`: ways to choose `k` of `n`; more than there are is missing.
fn combine(n: f64, k: f64) -> f64 {
    match (count(n), count(k)) {
        (Some(n), Some(k)) if k <= n => binomial(n, k),
        _ => NA,
    }
}

/// `combina(n, k)`: the same with repetitions, `n + k - 1` over `k`.
fn combina(n: f64, k: f64) -> f64 {
    match (count(n), count(k)) {
        (Some(_), Some(0.0)) => 1.0,
        (Some(0.0), Some(_)) => 0.0,
        (Some(n), Some(k)) => binomial(n + k - 1.0, k),
        _ => NA,
    }
}

/// `permut(n, k)`: ordered choices, `n (n-1) ... (n-k+1)`.
fn permut(n: f64, k: f64) -> f64 {
    let (Some(n), Some(k)) = (count(n), count(k)) else { return NA };
    if k > n {
        return NA;
    }
    let mut r = Running::Exact(1);
    let mut i = 0.0;
    while i < k {
        r = r.step(n - i, 1.0);
        if r.value().is_infinite() {
            return NA;
        }
        i += 1.0;
    }
    r.value()
}

/// `permutationa(n, k)`: ordered choices with repetitions, `n^k`.
fn permutationa(n: f64, k: f64) -> f64 {
    match (count(n), count(k)) {
        (Some(n), Some(k)) => n.powf(k),
        _ => NA,
    }
}

/// The greatest common divisor of the whole parts, without sign. Euclid's steps are exact on doubles.
fn gcd(args: &[f64]) -> f64 {
    let mut g = 0.0;
    for x in args {
        let mut b = x.trunc().abs();
        if !b.is_finite() {
            return NA;
        }
        while b != 0.0 {
            (g, b) = (b, g % b);
        }
    }
    g
}

/// The product of the values. The size is kept apart as a power of two, so that large and small factors may come in
/// any order; missing values are left out, and no value at all gives missing.
pub(crate) fn product(data: &[f64]) -> f64 {
    let values = || data.iter().copied().filter(|x| !x.is_nan());
    if values().next().is_none() || values().any(f64::is_infinite) {
        return NA;
    }
    if values().any(|x| x == 0.0) {
        return 0.0;
    }
    let (mut r, mut twos) = (1.0f64, 0i64);
    // Exact steps of a power of two until the number is between 1e-100 and 1e100.
    let mut centred = |mut v: f64| {
        while v.abs() > 1e100 {
            v *= 2f64.powi(-300);
            twos += 300;
        }
        while v.abs() < 1e-100 {
            v *= 2f64.powi(300);
            twos -= 300;
        }
        v
    };
    for x in values() {
        let x = centred(x);
        r = centred(r * x);
    }
    while twos != 0 && r != 0.0 && r.is_finite() {
        let by = twos.clamp(-300, 300);
        r *= 2f64.powi(by as i32);
        twos -= by;
    }
    r
}

// ---------------------------------------------------------------------------------------------
// Trigonometry
// ---------------------------------------------------------------------------------------------

/// `1/x`; the caller turns the infinity of `1/0` into a missing value.
fn inverse(x: f64) -> f64 {
    finite(1.0 / x)
}

fn cot(x: f64) -> f64 {
    inverse(x.tan())
}

fn csc(x: f64) -> f64 {
    inverse(x.sin())
}

fn secant(x: f64) -> f64 {
    inverse(x.cos())
}

/// Between 0 and pi, as Origin's page prints it (`acot(-1)` is 3 pi / 4).
fn acot(x: f64) -> f64 {
    1f64.atan2(x)
}

/// `sqrt(x^2 - 1)` for `x >= 1`, exact next to 1 and without overflow.
fn leg(x: f64) -> f64 {
    (x - 1.0).sqrt() * (x + 1.0).sqrt()
}

/// Between -pi/2 and pi/2; missing for `|x| < 1` (the leg is then not a number).
fn acsc(x: f64) -> f64 {
    1f64.atan2(leg(x.abs())).copysign(x)
}

/// Between 0 and pi; missing for `|x| < 1`.
fn asec(x: f64) -> f64 {
    leg(x.abs()).atan2(1f64.copysign(x))
}

/// Missing at 0; 1 or -1 far out.
fn coth(x: f64) -> f64 {
    inverse(x.tanh())
}

/// Missing at 0, and past about 710, where `sinh` leaves the doubles (Origin's page).
fn csch(x: f64) -> f64 {
    if x.sinh().is_infinite() { NA } else { inverse(x.sinh()) }
}

/// Missing past about 710, where `cosh` leaves the doubles (Origin's page).
fn sech(x: f64) -> f64 {
    if x.cosh().is_infinite() { NA } else { inverse(x.cosh()) }
}

/// For `|x| > 1`, else missing.
fn acoth(x: f64) -> f64 {
    let a = x.abs();
    if a > 1.0 { (0.5 * (2.0 / (a - 1.0)).ln_1p()).copysign(x) } else { NA }
}

/// Missing at 0 and past about 3E153 (Origin's page).
fn acsch(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() || x.abs() > 3e153 {
        return NA;
    }
    let y = 1.0 / x;
    if y.is_finite() { y.asinh() } else { (LN_2 - x.abs().ln()).copysign(x) }
}

/// For `0 < x <= 1`, else missing.
fn asech(x: f64) -> f64 {
    if !(x > 0.0 && x <= 1.0) {
        NA
    } else if x < 1e-9 {
        LN_2 - x.ln()
    } else {
        // acosh(1 + t) with t = 1/x - 1, which keeps the digits next to x = 1.
        let t = (1.0 - x) / x;
        (t + (t * (t + 2.0)).sqrt()).ln_1p()
    }
}

// ---------------------------------------------------------------------------------------------
// Angles and distances
// ---------------------------------------------------------------------------------------------

/// `angle(x, y)`: from the positive X axis to the point, 0 to 2 pi; missing at the origin.
fn angle(x: f64, y: f64) -> f64 {
    if x == 0.0 && y == 0.0 { NA } else { full_turn(y.atan2(x)) }
}

/// An angle between -2 pi and 2 pi as one between 0 and 2 pi.
fn full_turn(a: f64) -> f64 {
    if a < 0.0 { a + TAU } else { a + 0.0 }
}

/// The angle in the unit asked for: argument `at`, 1 for degrees, else radians.
fn in_unit(radians: f64, args: &[f64], at: usize) -> f64 {
    if args.get(at) == Some(&1.0) { radians.to_degrees() } else { radians }
}

/// The slope angle of the line through two points, above -pi/2 and up to pi/2; missing for one point twice.
fn slope_angle(p: &[f64]) -> f64 {
    let (dx, dy) = (p[2] - p[0], p[3] - p[1]);
    if dx == 0.0 && dy == 0.0 {
        NA
    } else if dx == 0.0 {
        dy.abs().atan2(0.0)
    } else {
        (dy / dx.signum()).atan2(dx.abs())
    }
}

/// `angleint1(x1, y1, x2, y2[, unit, direction])`: the slope angle of the line; with direction 1 the angle of the
/// way from the first point to the second, 0 to 2 pi.
fn angle_to_axis(a: &[f64]) -> f64 {
    if a.iter().any(|v| v.is_nan()) {
        return NA;
    }
    let turn = a.get(5).is_some_and(|d| *d != 0.0);
    in_unit(if turn { angle(a[2] - a[0], a[3] - a[1]) } else { slope_angle(a) }, a, 4)
}

/// `angleint2(x1, ..., y4[, unit, direction])`: the slope angle of the second line less that of the first, above
/// -pi/2 and up to pi/2; with direction 1 the same difference as an angle from 0 to 2 pi. This reading gives both
/// examples that Origin's pages print.
fn angle_of_lines(a: &[f64]) -> f64 {
    if a.iter().any(|v| v.is_nan()) {
        return NA;
    }
    let d = slope_angle(&a[4..8]) - slope_angle(&a[..4]);
    let half = TAU / 4.0;
    let turn = a.get(9).is_some_and(|d| *d != 0.0);
    let d = match d {
        d if turn => full_turn(d),
        d if d > half => d - 2.0 * half,
        d if d <= -half => d + 2.0 * half,
        d => d,
    };
    in_unit(d, a, 8)
}

/// `distance3d(x1, y1, z1, x2, y2, z2)`.
fn distance_3d(a: &[f64]) -> f64 {
    (a[3] - a[0]).hypot(a[4] - a[1]).hypot(a[5] - a[2])
}

/// `haversinedistance(lon1, lat1, lon2, lat2, r[, degree])`: along the great circle. The arctangent form keeps its
/// digits for points next to each other and for points on opposite sides, where the haversine formula loses them.
fn great_circle(a: &[f64]) -> f64 {
    let r = a[4];
    if a.iter().any(|v| !v.is_finite()) || r < 0.0 {
        return NA;
    }
    let to = |x: f64| if a.get(5).is_none_or(|d| *d != 0.0) { x.to_radians() } else { x };
    let (east, north) = (to(a[2] - a[0]), to(a[3] - a[1]));
    let (lat1, lat2) = (to(a[1]), to(a[3]));
    let half = (east / 2.0).sin();
    let across = lat2.cos() * east.sin();
    let along = north.sin() + 2.0 * lat1.sin() * lat2.cos() * half * half;
    let cos = lat1.sin() * lat2.sin() + lat1.cos() * lat2.cos() * east.cos();
    r * across.hypot(along).atan2(cos)
}

// ---------------------------------------------------------------------------------------------
// Bits and logic
// ---------------------------------------------------------------------------------------------

/// The whole part as a 64-bit integer (Origin's `__int64`), `None` outside its range.
pub(crate) fn int64(x: f64) -> Option<i64> {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    let n = x.trunc();
    (-LIMIT..LIMIT).contains(&n).then_some(n as i64)
}

fn bits(a: f64, b: f64, f: fn(i64, i64) -> i64) -> f64 {
    match (int64(a), int64(b)) {
        (Some(a), Some(b)) => f(a, b) as f64,
        _ => NA,
    }
}

/// `bitlshift(num, shift)`, and with a negative shift `bitrshift`. A negative number, or one that leaves 63 bits,
/// gives missing.
fn shift_left(num: f64, shift: f64) -> f64 {
    let (Some(n), Some(by)) = (int64(num).filter(|n| *n >= 0), int64(shift)) else { return NA };
    if n == 0 {
        0.0
    } else if by < 0 {
        by.checked_neg().and_then(|s| u32::try_from(s).ok()).and_then(|s| n.checked_shr(s)).unwrap_or(0) as f64
    } else if by < i64::from(n.leading_zeros()) {
        (n << by) as f64
    } else {
        NA
    }
}

/// 1 when exactly one of the two is true.
fn xor(a: f64, b: f64) -> f64 {
    f64::from(truthy(a) != truthy(b))
}
