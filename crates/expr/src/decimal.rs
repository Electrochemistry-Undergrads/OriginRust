//! Rounding in decimal: `round(x, digits)`, `prec(x, digits)`, `ceil(x, sig)` and `floor(x, sig)` (T785).
//!
//! `x * 100` rounds before anything else happens, so `round(1.005, 2)` computed that way is 1. Everything here works
//! on the shortest decimal number that gives the same double back, which is the number a person typed or reads, and
//! gives halves away from zero, as Origin's `round` with its default `@RNA = 1` and Excel do.

use crate::funcs::NA;

/// `digits * 10^exp`, the shortest decimal of a finite number without its sign; at most 17 digits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Decimal {
    pub digits: u128,
    pub exp: i32,
}

/// A double has at most 17 digits, so a number this many powers of ten smaller changes none of them.
const FAR: i32 = 18;

impl Decimal {
    /// The decimal of `|x|`; `x` must be finite.
    pub(crate) fn of(x: f64) -> Decimal {
        let text = format!("{:e}", x.abs());
        let (mantissa, exp) = text.split_once('e').unwrap_or((&text, "0"));
        let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len() as i32);
        let digits = mantissa.bytes().filter(u8::is_ascii_digit).fold(0, |v, b| v * 10 + u128::from(b - b'0'));
        Decimal { digits, exp: exp.parse::<i32>().unwrap_or(0) - decimals }
    }

    /// The double nearest to the decimal.
    fn value(self) -> f64 {
        format!("{}e{}", self.digits, self.exp).parse().unwrap_or(NA)
    }

    /// The power of ten above the first digit: 3 for 960.
    fn top(self) -> i32 {
        self.exp + self.digits.checked_ilog10().map_or(0, |k| k as i32 + 1)
    }

    /// Without its last `drop` digits, halves up.
    fn without(self, drop: i32) -> Decimal {
        if drop > FAR {
            return Decimal { digits: 0, exp: 0 };
        }
        let p = 10u128.pow(drop.max(0) as u32);
        let up = u128::from(self.digits % p * 2 >= p && p > 1);
        Decimal { digits: self.digits / p + up, exp: self.exp + drop.max(0) }
    }
}

/// `size` with the sign of `x`; zero has none.
fn signed(size: f64, x: f64) -> f64 {
    if size == 0.0 { 0.0 } else { size.copysign(x) }
}

/// `x` with `digits` decimals (negative: tens, hundreds, ...), halves away from zero, decided on the shortest decimal
/// number of `x`: 1.005 with 2 digits is 1.01.
pub fn round_decimals(x: f64, digits: i32) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let d = Decimal::of(x);
    let drop = i64::from(-d.exp) - i64::from(digits);
    if drop <= 0 { x } else { signed(d.without(drop.min(1000) as i32).value(), x) }
}

/// `round(x, n)`; a fractional `n` is cut.
pub(crate) fn round_digits(x: f64, n: f64) -> f64 {
    // Below the smallest power of ten Origin gives a missing value (measured at -1000).
    if n.is_nan() || n <= -324.0 { NA } else { round_decimals(x, n.trunc().clamp(-400.0, 400.0) as i32) }
}

/// `prec(x, n)`: `x` with `n` significant digits, halves away from zero; missing for `n` below 1.
pub(crate) fn prec(x: f64, n: f64) -> f64 {
    let n = n.trunc();
    if !x.is_finite() || n.is_nan() || n < 1.0 {
        return NA;
    }
    let d = Decimal::of(x);
    let drop = d.top() - d.exp - n.min(400.0) as i32;
    if drop <= 0 { x } else { signed(d.without(drop).value(), x) }
}

/// The multiple of `step` next to `|x|`: the larger one with `up`, else the smaller one. Whether `x` is a multiple
/// is decided in decimal, so 1.1 is 11 times 0.1.
fn multiple(x: f64, step: f64, up: bool) -> f64 {
    let (a, b) = (Decimal::of(x), Decimal::of(step));
    if a.top() > b.top() + FAR {
        return x.abs();
    }
    if a.top() < b.top() - 1 {
        return if up { step.abs() } else { 0.0 };
    }
    // x = num / den steps. Both have at most 17 + FAR digits here, which fit in 128 bits.
    let (num, den) = if a.exp >= b.exp {
        (a.digits * 10u128.pow((a.exp - b.exp) as u32), b.digits)
    } else {
        (a.digits, b.digits * 10u128.pow((b.exp - a.exp) as u32))
    };
    if num.is_multiple_of(den) {
        return x.abs();
    }
    Decimal { digits: (num / den + u128::from(up)) * b.digits, exp: b.exp }.value()
}

/// `ceil(x, sig)` with `up`, else `floor(x, sig)`, by the cases of Origin's pages: a step of 0 gives 0, a positive
/// number with a negative step is missing, and a negative step for a negative number turns the direction round.
fn to_multiple(x: f64, sig: f64, up: bool) -> f64 {
    if !x.is_finite() || !sig.is_finite() {
        return NA;
    }
    if x == 0.0 || sig == 0.0 {
        return 0.0;
    }
    if x > 0.0 && sig < 0.0 {
        return NA;
    }
    let away = if x > 0.0 || sig < 0.0 { up } else { !up };
    signed(multiple(x, sig, away), x)
}

/// `ceil(x, sig)`: the next multiple of `sig`, up; away from zero when both are negative.
pub(crate) fn ceil_to(x: f64, sig: f64) -> f64 {
    to_multiple(x, sig, true)
}

/// `floor(x, sig)`: the next multiple of `sig`, down; toward zero when both are negative.
pub(crate) fn floor_to(x: f64, sig: f64) -> f64 {
    to_multiple(x, sig, false)
}
