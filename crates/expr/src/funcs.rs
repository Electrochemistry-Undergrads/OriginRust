//! The built-in function table and the scalar maths behind it.
//!
//! Everything here works on single numbers; the vector evaluator maps these over columns and the
//! compiled evaluator calls them directly, so both modes give identical results.

use crate::date_fn::{self, DateFn};
use crate::decimal::{ceil_to, floor_to, round_digits};
use crate::stats_fn::ColumnFn;
use crate::text::StrFn;
use crate::{convert, density, dist, logic, match_fn, math_ext, moving, special, stats_fn};
use std::f64::consts::PI;

/// The missing value.
pub(crate) const NA: f64 = f64::NAN;

pub(crate) type F1 = fn(f64) -> f64;
pub(crate) type F2 = fn(f64, f64) -> f64;

/// Aggregates reduce a vector to one number, ignoring missing values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Agg {
    Sum,
    Mean,
    Median,
    Sd,
    Var,
    /// Origin's `count`: the number of rows in the range, missing cells included; the column ends
    /// at its last value.
    Rows,
    Min,
    Max,
    First,
    Last,
    /// Population standard deviation (divisor n).
    Sdp,
    /// Standard error of the mean, `sd / sqrt(n)`.
    Sem,
    /// Product of the values (Origin's `product`, T785).
    Product,
}

/// Functions that turn a whole column into a column of the same length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VecFn {
    Cumsum,
    Diff,
    Shift,
    Rank,
}

pub(crate) type FnN = fn(&[f64]) -> f64;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Func {
    /// Elementwise function of one number.
    U(F1),
    /// Elementwise function of two numbers.
    B(F2),
    /// `min`/`max` with two or more arguments (elementwise); one argument is an aggregate.
    MinMax { max: bool },
    /// `ifelse(c, a, b)`; without `b` a missing value or an empty text.
    IfElse,
    /// `ifna(v, other)` and `iferror(v, other)` (T809): `v` unless it is missing.
    IfNa,
    /// `ifs(c1, v1, ...)`: the parser turns it into `ifelse` calls.
    Ifs,
    /// `switch(x, v1, r1, ...[, default])`: `x` is computed once a row.
    Switch,
    /// `na()`.
    Na,
    /// Statistic over a column or a row range of a column.
    Agg(Agg),
    /// Column in, column out (`cumsum`, `diff`, `shift`, `rank`).
    Vec(VecFn),
    /// Elementwise function of a fixed number of numbers (`date`, `time`, `distance`).
    N(FnN, usize),
    /// The same with the fewest and the most arguments (`gcd`, `angleint1`, T785).
    Span(FnN, usize, usize),
    /// `now()` and `today()`.
    Clock { date_only: bool },
    /// `rnd()` (uniform) and `grnd()` (normal).
    Rand { gauss: bool },
    /// `lookup(x, xcol, ycol[, option, case])`.
    Lookup,
    /// A function of whole columns (T808): see [`ColumnFn`].
    Column(&'static ColumnFn),
    /// `cell(row, col)`.
    Cell,
    /// A string function (`left`, `mid`, `text`, ...).
    Str(StrFn),
    /// A sum given to `date` or `time`: not a function that a formula can name.
    DateArg,
}

pub(crate) enum Resolved {
    Found(Func, &'static str),
    Unknown,
    BadArity { name: &'static str, expected: String },
}

/// Whether `name` is the name of a function of formulas, with any number of arguments (T434: a name of a
/// workbook cannot be one).
pub fn is_function_name(name: &str) -> bool {
    (0..=4).any(|argc| !matches!(resolve(name, argc), Resolved::Unknown))
}

/// Which argument of the function `name` (from 0) is a condition in quotes, as in `countif(col(A), "col(A)>5")`.
pub fn condition_argument(name: &str) -> Option<usize> {
    match resolve(name, 2) {
        Resolved::Found(Func::Column(f), _) => f.condition,
        _ => None,
    }
}

/// Looks up a function by (case-insensitive) name and checks the argument count.
pub(crate) fn resolve(name: &str, argc: usize) -> Resolved {
    for (n, one, two) in ONE_OR_TWO {
        if name.eq_ignore_ascii_case(n) {
            return match argc {
                1 => Resolved::Found(Func::U(*one), n),
                2 => Resolved::Found(Func::B(*two), n),
                _ => Resolved::BadArity { name: n, expected: "1 or 2 arguments".into() },
            };
        }
    }
    // `date` and `time` of one or two arguments read a text (T809).
    let parse = match argc {
        1 | 2 if name.eq_ignore_ascii_case("date") => Some(("date", DateFn::Parse)),
        1 | 2 if name.eq_ignore_ascii_case("time") => Some(("time", DateFn::ParseTime)),
        _ => None,
    };
    if let Some((n, f)) = parse {
        return Resolved::Found(Func::Str(StrFn::Date(f)), n);
    }
    for (n, f) in TABLE
        .iter()
        .chain(math_ext::TABLE)
        .chain(convert::TABLE)
        .chain(dist::TABLE)
        .chain(special::TABLE)
        .chain(stats_fn::TABLE)
        .chain(density::TABLE)
        .chain(moving::TABLE)
        .chain(date_fn::TABLE)
        .chain(match_fn::TABLE)
        .chain(logic::TABLE)
    {
        if name.eq_ignore_ascii_case(n) {
            let (lo, hi) = arity(*f);
            if argc < lo || argc > hi {
                let expected = if hi == usize::MAX {
                    format!("at least {lo} argument{}", if lo == 1 { "" } else { "s" })
                } else {
                    match (lo, hi - lo) {
                        (0, 0) => "no arguments".to_string(),
                        (1, 0) => "1 argument".to_string(),
                        (k, 0) => format!("{k} arguments"),
                        (k, 1) => format!("{k} or {hi} arguments"),
                        (k, _) => format!("{k} to {hi} arguments"),
                    }
                };
                return Resolved::BadArity { name: n, expected };
            }
            return Resolved::Found(*f, n);
        }
    }
    Resolved::Unknown
}

fn arity(f: Func) -> (usize, usize) {
    match f {
        // `count(vd[, n])` and `median(vd[, method])`.
        Func::Agg(Agg::Rows | Agg::Median) => (1, 2),
        Func::U(_) | Func::Agg(_) | Func::DateArg => (1, 1),
        Func::B(_) => (2, 2),
        Func::MinMax { .. } => (1, usize::MAX),
        Func::IfElse => (2, 3),
        Func::IfNa => (2, 2),
        Func::Ifs => (2, usize::MAX),
        Func::Switch => (3, usize::MAX),
        Func::Na | Func::Clock { .. } | Func::Rand { .. } => (0, 0),
        Func::Vec(VecFn::Shift) => (2, 2),
        Func::Vec(VecFn::Diff | VecFn::Rank) => (1, 2),
        Func::Vec(VecFn::Cumsum) => (1, 1),
        Func::Column(f) => (f.lo, f.hi),
        Func::N(_, k) => (k, k),
        Func::Span(_, lo, hi) => (lo, hi),
        Func::Lookup => (2, 5),
        Func::Cell => (2, 2),
        Func::Str(f) => f.arity(),
    }
}

/// Functions whose second argument changes what they compute.
static ONE_OR_TWO: &[(&str, F1, F2)] =
    &[("round", f64::round, round_digits), ("ceil", f64::ceil, ceil_to), ("floor", f64::floor, floor_to)];

static TABLE: &[(&str, Func)] = &[
    ("abs", Func::U(f64::abs)),
    ("fabs", Func::U(f64::abs)),
    ("sqrt", Func::U(sqrt)),
    ("exp", Func::U(f64::exp)),
    ("ln", Func::U(ln)),
    ("log", Func::U(log10)),
    ("log10", Func::U(log10)),
    ("log2", Func::U(log2)),
    ("sin", Func::U(f64::sin)),
    ("cos", Func::U(f64::cos)),
    ("tan", Func::U(f64::tan)),
    ("asin", Func::U(f64::asin)),
    ("acos", Func::U(f64::acos)),
    ("atan", Func::U(f64::atan)),
    ("atan2", Func::B(f64::atan2)),
    ("sinh", Func::U(f64::sinh)),
    ("cosh", Func::U(f64::cosh)),
    ("tanh", Func::U(f64::tanh)),
    ("asinh", Func::U(asinh)),
    ("acosh", Func::U(acosh)),
    ("atanh", Func::U(atanh)),
    ("degrees", Func::U(f64::to_degrees)),
    ("radians", Func::U(f64::to_radians)),
    ("int", Func::U(int)),
    ("nint", Func::U(nint)),
    ("sign", Func::U(sign)),
    ("min", Func::MinMax { max: false }),
    ("max", Func::MinMax { max: true }),
    ("pow", Func::B(pow)),
    ("sqr", Func::U(sqr)),
    ("erf", Func::U(erf)),
    ("erfc", Func::U(erfc)),
    ("gamma", Func::U(gamma)),
    ("lgamma", Func::U(lgamma)),
    ("beta", Func::B(beta)),
    ("j0", Func::U(bessel_j0)),
    ("j1", Func::U(bessel_j1)),
    ("heaviside", Func::U(heaviside)),
    ("isna", Func::U(isna)),
    ("na", Func::Na),
    ("ifelse", Func::IfElse),
    ("left", Func::Str(StrFn::Left)),
    ("right", Func::Str(StrFn::Right)),
    ("mid", Func::Str(StrFn::Mid)),
    ("len", Func::Str(StrFn::Len)),
    ("upper", Func::Str(StrFn::Upper)),
    ("lower", Func::Str(StrFn::Lower)),
    ("trim", Func::Str(StrFn::Trim)),
    ("find", Func::Str(StrFn::Find)),
    ("numextract", Func::Str(StrFn::NumExtract)),
    ("token", Func::Str(StrFn::Token)),
    ("numbreak", Func::Str(StrFn::NumBreak)),
    ("search", Func::Str(StrFn::Search)),
    ("replace", Func::Str(StrFn::Replace)),
    ("substitute", Func::Str(StrFn::Substitute)),
    ("char", Func::Str(StrFn::Char)),
    ("code", Func::Str(StrFn::Code)),
    ("compare", Func::Str(StrFn::Compare)),
    ("exact", Func::Str(StrFn::Exact)),
    ("text", Func::Str(StrFn::Text)),
    ("format", Func::Str(StrFn::Format)),
    ("value", Func::Str(StrFn::Value)),
    ("if", Func::IfElse),
    // Origin's `sum(col)` in a column formula is the running sum (measured), `total` the total.
    ("sum", Func::Vec(VecFn::Cumsum)),
    ("total", Func::Agg(Agg::Sum)),
    ("mean", Func::Agg(Agg::Mean)),
    ("average", Func::Agg(Agg::Mean)),
    ("stdev.s", Func::Agg(Agg::Sd)),
    ("stdev.p", Func::Agg(Agg::Sdp)),
    ("firstpoint", Func::Agg(Agg::First)),
    ("lastpoint", Func::Agg(Agg::Last)),
    ("median", Func::Agg(Agg::Median)),
    ("sd", Func::Agg(Agg::Sd)),
    ("stddev", Func::Agg(Agg::Sd)),
    ("var", Func::Agg(Agg::Var)),
    ("count", Func::Agg(Agg::Rows)),
    ("first", Func::Agg(Agg::First)),
    ("last", Func::Agg(Agg::Last)),
    ("stddevp", Func::Agg(Agg::Sdp)),
    ("sem", Func::Agg(Agg::Sem)),
    ("cumsum", Func::Vec(VecFn::Cumsum)),
    ("diff", Func::Vec(VecFn::Diff)),
    ("shift", Func::Vec(VecFn::Shift)),
    ("rank", Func::Vec(VecFn::Rank)),
    ("fact", Func::U(fact)),
    ("date", Func::N(date_fn, 3)),
    ("time", Func::N(time_fn, 3)),
    ("now", Func::Clock { date_only: false }),
    ("today", Func::Clock { date_only: true }),
    ("year", Func::U(year)),
    ("month", Func::U(month)),
    ("day", Func::U(day)),
    ("rnd", Func::Rand { gauss: false }),
    ("grnd", Func::Rand { gauss: true }),
    ("lookup", Func::Lookup),
    // `lookup(x, ref)` without a result column returns the matched ref value (measured).
    ("cell", Func::Cell),
    ("distance", Func::N(distance, 4)),
];

// ---------------------------------------------------------------------------------------------
// Operators
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

/// True for any number that is neither zero nor missing.
#[inline(always)]
pub(crate) fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

/// The number Origin 2016 stores for a missing value (`NANUM`). Ordered comparisons read a missing operand as this
/// number (measured, T685: with a missing cell `col(A)<0` and `col(A)>-5` are 1, `col(A)>=0` and `col(A)>0` are 0, and
/// `col(A)==-1.23456789e-300` is 1).
pub(crate) const ORIGIN_MISSING: f64 = -1.23456789e-300;

/// Origin 2016 keeps no infinite value: a result that overflows is missing (measured, T685: `exp(1000)`, `2^1024`,
/// `1e300*1e300` and `-exp(1000)` give missing cells).
#[inline(always)]
pub(crate) fn finite(x: f64) -> f64 {
    if x.is_infinite() { NA } else { x }
}

#[inline(always)]
fn ordered(x: f64) -> f64 {
    if x.is_nan() { ORIGIN_MISSING } else { x }
}

#[inline(always)]
pub(crate) fn apply_bin(op: BinOp, a: f64, b: f64) -> f64 {
    match op {
        BinOp::Add => finite(a + b),
        BinOp::Sub => finite(a - b),
        BinOp::Mul => finite(a * b),
        BinOp::Div => {
            if b == 0.0 {
                NA
            } else {
                finite(a / b)
            }
        }
        BinOp::Rem => rem(a, b),
        BinOp::Pow => finite(pow(a, b)),
        BinOp::Lt => f64::from(ordered(a) < ordered(b)),
        BinOp::Le => f64::from(ordered(a) <= ordered(b)),
        BinOp::Gt => f64::from(ordered(a) > ordered(b)),
        BinOp::Ge => f64::from(ordered(a) >= ordered(b)),
        // A missing value equals another missing value (so `col(A)==1/0` finds the gaps), and Origin's stored
        // missing number (T685: `col(A)==-1.23456789e-300` is 1 on a gap).
        BinOp::Eq => f64::from(nearly_equal(ordered(a), ordered(b))),
        BinOp::Ne => f64::from(!nearly_equal(ordered(a), ordered(b))),
        BinOp::And => f64::from(truthy(a) && truthy(b)),
        BinOp::Or => f64::from(truthy(a) || truthy(b)),
    }
}

/// Origin's `==`: equal within 2e-14 of the larger magnitude (measured: at 1, 90 ulps apart are equal
/// and 92 are not; at 1.9, 168 are and 176 are not). Zero equals only itself, and an infinity only the same
/// infinity. `<` and `>` are exact.
#[inline]
fn nearly_equal(a: f64, b: f64) -> bool {
    a == b || (a.is_finite() && b.is_finite() && (a - b).abs() <= 2.0e-14 * a.abs().max(b.abs()))
}

/// `min`/`max` of two numbers; a missing value on either side gives missing.
#[inline]
pub(crate) fn min2(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { NA } else { a.min(b) }
}

#[inline]
pub(crate) fn max2(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { NA } else { a.max(b) }
}

// ---------------------------------------------------------------------------------------------
// Elementary functions with Origin-style missing-value rules
// ---------------------------------------------------------------------------------------------

fn sqrt(x: f64) -> f64 {
    if x < 0.0 { NA } else { x.sqrt() }
}

fn ln(x: f64) -> f64 {
    if x <= 0.0 { NA } else { x.ln() }
}

fn log10(x: f64) -> f64 {
    if x <= 0.0 { NA } else { x.log10() }
}

fn log2(x: f64) -> f64 {
    if x <= 0.0 { NA } else { x.log2() }
}

/// Origin's `int` and `nint` work in 32 bits and stop at its ends (measured: `int(1e10)` is 2147483647).
fn to_i32_range(x: f64) -> f64 {
    if x.is_nan() { NA } else { x.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) }
}

fn int(x: f64) -> f64 {
    to_i32_range(x.trunc())
}

/// Origin's `nint` adds a half and truncates, so 0.49999999999999994 is 1 (measured).
fn nint(x: f64) -> f64 {
    if x.is_nan() {
        return NA;
    }
    to_i32_range((x.abs() + 0.5).floor().copysign(x))
}

/// Origin computes the inverse hyperbolic functions from the textbook logarithms, so `asinh(1e-20)`
/// is 0 and `atanh(1e-10)` is 1.000000082740371e-10 (measured).
fn asinh(x: f64) -> f64 {
    (x + (x * x + 1.0).sqrt()).ln()
}

/// The half-angle form reproduces Origin next to 1, where `ln(x + sqrt(x*x - 1))` does not.
fn acosh(x: f64) -> f64 {
    if x < 1.0 { NA } else { 2.0 * (((x + 1.0) / 2.0).sqrt() + ((x - 1.0) / 2.0).sqrt()).ln() }
}

fn atanh(x: f64) -> f64 {
    if x.abs() >= 1.0 { NA } else { 0.5 * ((1.0 + x).ln() - (1.0 - x).ln()) }
}

/// A missing value reads as Origin's stored (negative) missing number, so its sign is -1 (measured).
fn sign(x: f64) -> f64 {
    let x = ordered(x);
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// Remainder with the sign of the dividend; a zero divisor gives missing.
fn rem(a: f64, b: f64) -> f64 {
    if b == 0.0 { NA } else { a % b }
}

/// `a` to the power `b`; zero to a negative power is a division by zero, so it is missing.
/// A missing base or exponent gives missing, even where IEEE `pow` would give 1 (`x^0`, `1^x`).
#[inline]
pub(crate) fn pow(a: f64, b: f64) -> f64 {
    // `0^0` is missing in a worksheet formula too (T685); fitting functions use `fitting_pow`.
    if a.is_nan() || b.is_nan() || (a == 0.0 && b <= 0.0) { NA } else { a.powf(b) }
}

/// [`pow`] as a fitting function computes it: `0^0` is 1. Origin compiles its fitting functions, and there the
/// power of zero to zero is 1 (measured: `nlf_Weibull3(x, 0, 0, 1, 1, 1)` is `exp(-x)`, which needs
/// `0^0 = 1`), while a worksheet formula gives missing. Used when [`Host::fitting_power`](crate::Host::fitting_power)
/// is true.
#[inline]
pub(crate) fn fitting_pow(a: f64, b: f64) -> f64 {
    if a == 0.0 && b == 0.0 { 1.0 } else { pow(a, b) }
}

/// An ordered comparison as a worksheet query condition computes it: a missing operand makes it false (T687).
fn query_lt(a: f64, b: f64) -> f64 {
    f64::from(a < b)
}

fn query_le(a: f64, b: f64) -> f64 {
    f64::from(a <= b)
}

fn query_gt(a: f64, b: f64) -> f64 {
    f64::from(a > b)
}

fn query_ge(a: f64, b: f64) -> f64 {
    f64::from(a >= b)
}

/// The query form of an ordered comparison (IEEE: a NaN operand gives false), `None` for other operators. Used when
/// [`Host::query_comparisons`](crate::Host::query_comparisons) is true.
pub(crate) fn query_compare(op: BinOp) -> Option<F2> {
    match op {
        BinOp::Lt => Some(query_lt),
        BinOp::Le => Some(query_le),
        BinOp::Gt => Some(query_gt),
        BinOp::Ge => Some(query_ge),
        _ => None,
    }
}

/// The power function a host asks for in place of `f`: [`fitting_pow`] for [`pow`] when `fitting` is true, `f`
/// otherwise.
pub(crate) fn power_for(f: F2, fitting: bool) -> F2 {
    if fitting && std::ptr::fn_addr_eq(f, pow as F2) { fitting_pow } else { f }
}

fn sqr(x: f64) -> f64 {
    x * x
}

fn heaviside(x: f64) -> f64 {
    if x.is_nan() { NA } else { f64::from(x >= 0.0) }
}

fn isna(x: f64) -> f64 {
    f64::from(x.is_nan())
}

// ---------------------------------------------------------------------------------------------
// Special functions
// ---------------------------------------------------------------------------------------------

const FRAC_2_SQRT_PI: f64 = std::f64::consts::FRAC_2_SQRT_PI;

/// Error function. Series for small arguments, continued fraction for the tail.
/// Accuracy: relative error below 1e-14 everywhere.
pub(crate) fn erf(x: f64) -> f64 {
    if x.is_nan() {
        return NA;
    }
    let a = x.abs();
    let v = if a < 1.5 {
        erf_series(a)
    } else if a > 6.0 {
        1.0
    } else {
        1.0 - erfc_cf(a)
    };
    if x < 0.0 { -v } else { v }
}

/// Complementary error function `1 - erf(x)`, accurate in the tail (relative error below 1e-14).
pub(crate) fn erfc(x: f64) -> f64 {
    if x.is_nan() {
        return NA;
    }
    if x < 0.0 {
        return 2.0 - erfc(-x);
    }
    let v = if x < 1.5 { 1.0 - erf_series(x) } else { erfc_cf(x) };
    // Origin flushes a denormal to zero: erfc(27) is 0 (measured).
    if v < f64::MIN_POSITIVE { 0.0 } else { v }
}

/// `erf(x) = 2/sqrt(pi) * exp(-x^2) * sum 2^n x^(2n+1) / (2n+1)!!`, all terms positive.
fn erf_series(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut k = 0.0;
    while term > 1e-18 * sum && k < 200.0 {
        k += 1.0;
        term *= 2.0 * x2 / (2.0 * k + 1.0);
        sum += term;
    }
    FRAC_2_SQRT_PI * (-x2).exp() * sum
}

/// Continued fraction `erfc(x) = exp(-x^2)/sqrt(pi) / (x + (1/2)/(x + (2/2)/(x + ...)))`, x >= 1.5.
fn erfc_cf(x: f64) -> f64 {
    if x > 27.0 {
        return 0.0;
    }
    let depth = if x > 4.0 { 40 } else { 140 };
    let mut t = x;
    for k in (1..=depth).rev() {
        t = x + (f64::from(k) / 2.0) / t;
    }
    (-x * x).exp() / (PI.sqrt() * t)
}

const LANCZOS_G: f64 = 7.0;
const LANCZOS: [f64; 9] = [
    0.999_999_999_999_809_9,
    676.520_368_121_885_1,
    -1_259.139_216_722_402_8,
    771.323_428_777_653_1,
    -176.615_029_162_140_6,
    12.507_343_278_686_905,
    -0.138_571_095_265_720_12,
    9.984_369_578_019_572e-6,
    1.505_632_735_149_311_6e-7,
];

fn lanczos_sum(x: f64) -> f64 {
    // x here is (argument - 1).
    let mut a = LANCZOS[0];
    for (i, c) in LANCZOS.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    a
}

/// `sin(pi x)`, exact to rounding also next to whole numbers, where `(PI * x).sin()` loses digits.
pub(crate) fn sin_pi(x: f64) -> f64 {
    let r = x - 2.0 * (x / 2.0).round(); // -1 to 1, exact
    let r = if r.abs() > 0.5 { r.signum() - r } else { r };
    (PI * r).sin()
}

/// Gamma function. Whole numbers up to 171 are exact products; elsewhere a Lanczos approximation
/// with reflection for negative arguments (relative error about 1e-15 for moderate arguments).
/// Poles (zero and negative whole numbers) give missing; overflow gives infinity.
pub(crate) fn gamma(x: f64) -> f64 {
    if x.is_nan() {
        return NA;
    }
    if x == x.floor() {
        if x <= 0.0 {
            return NA;
        }
        if x > 171.0 {
            return f64::INFINITY;
        }
        let mut r = 1.0;
        let mut k = 2.0;
        while k < x {
            r *= k;
            k += 1.0;
        }
        return r;
    }
    if x < 0.5 {
        return PI / (sin_pi(x) * gamma(1.0 - x));
    }
    let z = x - 1.0;
    let t = z + LANCZOS_G + 0.5;
    // Split the power in two halves so that large arguments do not overflow early.
    let half = t.powf((z + 0.5) / 2.0);
    (2.0 * PI).sqrt() * lanczos_sum(z) * half * (-t).exp() * half
}

/// Natural log of the absolute value of the gamma function.
/// Poles give missing. Absolute error about 1e-15 near the zeros at 1 and 2.
pub(crate) fn lgamma(x: f64) -> f64 {
    if x.is_nan() {
        return NA;
    }
    if x == x.floor() && x <= 0.0 {
        return NA;
    }
    if x == 1.0 || x == 2.0 {
        return 0.0;
    }
    if x < 0.5 {
        return (PI / sin_pi(x).abs()).ln() - lgamma(1.0 - x);
    }
    let z = x - 1.0;
    let t = z + LANCZOS_G + 0.5;
    0.5 * (2.0 * PI).ln() + (z + 0.5) * t.ln() - t + lanczos_sum(z).ln()
}

/// Beta function `gamma(a) gamma(b) / gamma(a+b)` for positive `a`, `b`; otherwise missing.
fn beta(a: f64, b: f64) -> f64 {
    if !(a > 0.0 && b > 0.0) {
        return NA;
    }
    let (p, q) = (a.min(b), a.max(b));
    // The logarithms of the gamma functions of large arguments nearly cancel; Stirling's formula lets their large
    // parts cancel exactly and leaves `stirling_rest`.
    let ratio = p / (p + q);
    if p >= 10.0 {
        let rest = stirling_rest(p) + stirling_rest(q) - stirling_rest(p + q);
        (0.5 * (2.0 * PI / q).ln() + rest + (p - 0.5) * ratio.ln() + q * (-ratio).ln_1p()).exp()
    } else if q >= 10.0 {
        let rest = stirling_rest(q) - stirling_rest(p + q);
        gamma(p) * (rest + p - p * (p + q).ln() + (q - 0.5) * (-ratio).ln_1p()).exp()
    } else {
        gamma(p) * (gamma(q) / gamma(p + q))
    }
}

/// `ln gamma(x) - ((x - 1/2) ln x - x + ln(2 pi) / 2)` for `x >= 10` (Stirling's series, below 1e-15 off).
fn stirling_rest(x: f64) -> f64 {
    let y = 1.0 / (x * x);
    (1.0 / 12.0
        - y * (1.0 / 360.0
            - y * (1.0 / 1260.0 - y * (1.0 / 1680.0 - y * (1.0 / 1188.0 - y * (691.0 / 360_360.0 - y / 156.0))))))
        / x
}

/// Bessel function of the first kind of order 0 or 1.
///
/// Below |x| = 50 the periodic trapezoid rule on `J_n(x) = 1/(2 pi) * integral of
/// cos(n t - x sin t)`, which converges geometrically; above, the Hankel asymptotic series.
fn bessel(order: u32, x: f64) -> f64 {
    if x.is_nan() {
        return NA;
    }
    let a = x.abs();
    let v = if a < 1.0 {
        // The power series: exact 0 for J1(0), and no cancellation for tiny arguments.
        let q = -a * a / 4.0;
        let mut term = if order == 0 { 1.0 } else { a / 2.0 };
        let mut sum = term;
        for k in 1..=20u32 {
            term *= q / f64::from(k * (k + order));
            sum += term;
        }
        sum
    } else if a < 50.0 {
        let n = a as usize + 48;
        let step = 2.0 * PI / n as f64;
        let nu = f64::from(order);
        let mut s = 0.0;
        for k in 0..n {
            let t = step * k as f64;
            s += (nu * t - a * t.sin()).cos();
        }
        s / n as f64
    } else if a.is_infinite() {
        0.0
    } else {
        let mu = 4.0 * f64::from(order * order);
        let mut p = 1.0;
        let mut q = 0.0;
        let mut term = 1.0;
        for k in 1..=14u32 {
            let odd = f64::from(2 * k - 1);
            term *= (mu - odd * odd) / (f64::from(k) * 8.0 * a);
            // Terms alternate in the pattern: q +, p -, q -, p +, ...
            match k % 4 {
                1 => q += term,
                2 => p -= term,
                3 => q -= term,
                _ => p += term,
            }
        }
        // cos and sin of a - pi/4 (order 0) or a - 3 pi/4 (order 1), expanded: the difference itself would be
        // rounded to the spacing of `a`.
        let (sin, cos) = a.sin_cos();
        let (c, s) = if order == 0 { (cos + sin, sin - cos) } else { (sin - cos, -sin - cos) };
        (p * c - q * s) / (PI * a).sqrt()
    };
    if order == 1 && x < 0.0 { -v } else { v }
}

pub(crate) fn bessel_j0(x: f64) -> f64 {
    bessel(0, x)
}

pub(crate) fn bessel_j1(x: f64) -> f64 {
    if x.abs() < 0.1 {
        // The integral has an absolute error of 1e-16, which is much beside a small value.
        let q = 0.25 * x * x;
        return 0.5 * x * (1.0 - q * (0.5 - q * (1.0 / 12.0 - q * (1.0 / 144.0 - q / 2880.0))));
    }
    bessel(1, x)
}

// ---------------------------------------------------------------------------------------------
// Factorial, dates, distance
// ---------------------------------------------------------------------------------------------

/// Factorial of the whole part. A negative whole part or above 170 (overflow) gives missing; a missing
/// input reads as the stored missing number (-1.2e-300), whose whole part is 0, so it gives 1 (measured).
fn fact(x: f64) -> f64 {
    let n = ordered(x).trunc();
    if !(0.0..=170.0).contains(&n) {
        return NA;
    }
    let mut r = 1.0;
    let mut k = 2.0;
    while k <= n {
        r *= k;
        k += 1.0;
    }
    r
}

/// Date number of 1970-01-01 (the Julian day number; Origin's date numbers count days from it).
pub(crate) const UNIX_EPOCH_VALUE: f64 = 2_440_587.0;

pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub(crate) fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `date(y, m, d)`: the date number at midnight; an impossible date is missing. As Origin (measured):
/// each argument is rounded, a missing one reads 0, and a year from 0 to 99 is 2000 to 2049 below 50
/// and 1950 to 1999 from 50.
fn date_fn(a: &[f64]) -> f64 {
    let part = |v: f64| if v.is_nan() { 0.0 } else { v.round() };
    let (mut y, m, d) = (part(a[0]), part(a[1]), part(a[2]));
    if !(0.0..=9999.0).contains(&y) || !(1.0..=12.0).contains(&m) || !(1.0..=31.0).contains(&d) {
        return NA;
    }
    if y < 100.0 {
        // Origin's pivot (measured: 44 is 2044, 45 is 1945), after the rounding (44.5 is 1945).
        y += if y < 45.0 { 2000.0 } else { 1900.0 };
    }
    let (y, m, d) = (y as i64, m as i64, d as i64);
    if d > days_in_month(y, m) {
        return NA;
    }
    days_from_civil(y, m, d) as f64 + UNIX_EPOCH_VALUE
}

/// `time(h, m, s)`: the fraction of a day. Not wrapped: `time(25,0,0)` is above 1. As Origin
/// (measured): hours and minutes are rounded, seconds are not; a missing hour or minute reads 0.
fn time_fn(a: &[f64]) -> f64 {
    let part = |v: f64| if v.is_nan() { 0.0 } else { v.round() };
    let v = (part(a[0]) * 3600.0 + part(a[1]) * 60.0 + ordered(a[2])) / 86_400.0;
    finite(v)
}

/// What `year`, `month`, `day`, `weekday`, `hour`, `minute` and `second` return for a number with no
/// date (or time) and for a missing input: Origin 2016 writes -1 (measured 2026-11-20, T262).
const NO_DATE: f64 = -1.0;
/// The first and the last date number Origin's date parts accept: 0099-12-31 and 9999-12-31 at
/// midnight (measured, T262: 1757582 and 5373483.25 already give -1).
const FIRST_DATE: f64 = 1_757_583.0;
const LAST_DATE: f64 = 5_373_483.0;
/// 1899-12-30 (day 0 of Windows' date numbers): Origin reads the time of a day before it backwards,
/// so that 2299159.25 is 18:00 (measured, T262).
const DATE_ZERO: f64 = 2_415_018.0;

pub(crate) fn civil_of(v: f64) -> Option<(i64, i64, i64)> {
    if !(FIRST_DATE..=LAST_DATE).contains(&v) {
        return None;
    }
    Some(civil_from_days((v - UNIX_EPOCH_VALUE).floor() as i64))
}

fn year(v: f64) -> f64 {
    civil_of(v).map_or(NO_DATE, |c| c.0 as f64)
}

fn month(v: f64) -> f64 {
    civil_of(v).map_or(NO_DATE, |c| c.1 as f64)
}

fn day(v: f64) -> f64 {
    civil_of(v).map_or(NO_DATE, |c| c.2 as f64)
}

/// The time of day of a date-time number in milliseconds, rounded to the nearest one so that a
/// value such as `date(2020,1,1) + 0.75` is 18:00 and not 17:59:59.999... (T239, Argos's rule: Origin
/// was not available to measure). A time that rounds up to midnight is the start of the next day.
///
/// Which numbers have a time (measured in Origin 2016, T262): a date in the range of the date
/// parts, and a time alone (a number below 1, also negative), which Origin reads as that time
/// today; a number from 1 up to the first date, or past the last, has none. A day before
/// 1899-12-30 reads its fraction backwards. Because of "today", Origin's answer for a large
/// negative time (below about -46000 the fraction turns, below about -704000 it is -1, in 2026)
/// moves with the current date; Argos does the same with the system date.
pub(crate) fn day_millis(v: f64) -> Option<i64> {
    day_seconds(v).map(|s| (s * 1000.0).round() as i64 % 86_400_000)
}

/// The time of day in seconds, with all its digits (`second(d, 0)`).
pub(crate) fn day_seconds(v: f64) -> Option<f64> {
    let x = if v < 1.0 { v + system_now().floor() } else { v };
    civil_of(x)?;
    let mut frac = x - x.floor();
    if x < DATE_ZERO && frac > 0.0 {
        frac = 1.0 - frac;
    }
    Some(frac * 86_400.0)
}

/// A seed from the system clock.
pub(crate) fn system_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

/// The current date number from the system clock, in UTC.
pub(crate) fn system_now() -> f64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    secs / 86_400.0 + UNIX_EPOCH_VALUE
}

/// `distance(x1, y1, x2, y2)`: Euclidean distance.
fn distance(a: &[f64]) -> f64 {
    // The plain square root of the squares, as Origin (measured: points 1e200 apart give missing).
    let (dx, dy) = (a[2] - a[0], a[3] - a[1]);
    (dx * dx + dy * dy).sqrt()
}

// ---------------------------------------------------------------------------------------------
// Whole-column functions and random numbers
// ---------------------------------------------------------------------------------------------

/// A running sum. It skips missing values; a missing input row stays missing.
#[derive(Default)]
pub(crate) struct RunningSum(f64);

impl RunningSum {
    /// Adds the value of the next row and gives the sum there.
    pub(crate) fn add(&mut self, v: f64) -> f64 {
        if v.is_nan() {
            return NA;
        }
        self.0 += v;
        self.0
    }
}

/// Applies a column-in, column-out function. `n` is the shift for [`VecFn::Shift`].
/// [`vec_fn_raw`] with every infinite value missing (T685: Origin keeps no infinite value).
pub(crate) fn vec_fn(kind: VecFn, x: &[f64], n: f64) -> Vec<f64> {
    let mut v = vec_fn_raw(kind, x, n);
    v.iter_mut().for_each(|y| *y = finite(*y));
    v
}

fn vec_fn_raw(kind: VecFn, x: &[f64], n: f64) -> Vec<f64> {
    match kind {
        VecFn::Cumsum => {
            let mut sum = RunningSum::default();
            x.iter().map(|&v| sum.add(v)).collect()
        }
        // Forward difference: row i holds x[i+1] - x[i]; the last row is missing. `n` pads it (OriginLab's page):
        // 1 a 0 at the end, 2 a 0 at the start, 3 a 0 at the start and the total at the end, 4 missing at the start.
        VecFn::Diff => {
            let steps = || (1..x.len()).map(|i| x[i] - x[i - 1]);
            if x.is_empty() {
                Vec::new()
            } else if n == 0.0 {
                steps().chain([NA]).collect()
            } else if n == 1.0 {
                steps().chain([0.0]).collect()
            } else if n == 2.0 {
                std::iter::once(0.0).chain(steps()).collect()
            } else if n == 3.0 {
                let total = steps().filter(|d| !d.is_nan()).sum();
                std::iter::once(0.0).chain(steps()).chain([total]).collect()
            } else if n == 4.0 {
                std::iter::once(NA).chain(steps()).collect()
            } else {
                vec![NA; x.len()]
            }
        }
        VecFn::Shift => {
            if n.is_nan() {
                return vec![NA; x.len()];
            }
            let k = n.round().clamp(-4.0e15, 4.0e15) as i64;
            (0..x.len() as i64)
                .map(|i| {
                    let src = i - k;
                    if src >= 0 && (src as usize) < x.len() { x[src as usize] } else { NA }
                })
                .collect()
        }
        VecFn::Rank => {
            // `n` 1 is descending.
            if n != 0.0 && n != 1.0 {
                return vec![NA; x.len()];
            }
            // Ascending; tied values share the average of their ranks; missing stays missing.
            let mut idx: Vec<usize> = (0..x.len()).filter(|&i| !x[i].is_nan()).collect();
            idx.sort_by(|&a, &b| if n == 1.0 { x[b].total_cmp(&x[a]) } else { x[a].total_cmp(&x[b]) });
            let mut out = vec![NA; x.len()];
            let mut s = 0;
            while s < idx.len() {
                let mut e = s;
                while e + 1 < idx.len() && x[idx[e + 1]] == x[idx[s]] {
                    e += 1;
                }
                let r = (s + e) as f64 / 2.0 + 1.0;
                for &i in &idx[s..=e] {
                    out[i] = r;
                }
                s = e + 1;
            }
            out
        }
    }
}

/// Next value of a splitmix64 generator.
pub(crate) fn next_u64(state: &std::cell::Cell<u64>) -> u64 {
    let s = state.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
    state.set(s);
    let mut z = s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Uniform in [0, 1).
pub(crate) fn uniform(state: &std::cell::Cell<u64>) -> f64 {
    (next_u64(state) >> 11) as f64 / (1u64 << 53) as f64
}

/// Standard normal by the Box-Muller transform.
pub(crate) fn normal(state: &std::cell::Cell<u64>) -> f64 {
    let u1 = 1.0 - uniform(state);
    let u2 = uniform(state);
    (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos()
}

// ---------------------------------------------------------------------------------------------
// Aggregates and cumulative functions
// ---------------------------------------------------------------------------------------------

/// Sum of the non-missing values and their count, added one after another in row order: that is
/// Origin's sum, rounding and all (measured: `total` of 1e16, 1, 1, 1, -1e16 is 0).
fn sum_count(data: &[f64]) -> (f64, usize) {
    data.iter().filter(|x| !x.is_nan()).fold((0.0, 0), |(s, n), &x| (s + x, n + 1))
}

/// Sum of squared deviations from the mean by Welford's recurrence, in the order of operations that
/// reproduces Origin's `stddev` to the last bit (measured on random columns).
fn squared_deviations(data: &[f64]) -> (f64, usize) {
    let (mut mean, mut ss, mut n) = (0.0, 0.0, 0usize);
    for &x in data.iter().filter(|x| !x.is_nan()) {
        n += 1;
        let k = n as f64;
        let d = x - mean;
        ss += (d / k) * (k - 1.0) * d;
        mean += d / k;
    }
    (ss, n)
}

/// `count(vd, n)` and `median(vd, method)` (T808). `count`: 0 or missing all rows, 1 and 3 the values, 2 the missing
/// ones; Origin 2016 gave -1 for any other `n`, 4 (hidden rows in later help) among them (`count-arity2` of the
/// measured cases). `median`: the quantile methods 0 to 5, a missing method 0, any other missing.
pub(crate) fn aggregate_with(kind: Agg, data: &[f64], option: f64) -> f64 {
    match kind {
        Agg::Rows => {
            let missing = || data.iter().filter(|x| x.is_nan()).count();
            if option.is_nan() || option == 0.0 {
                data.len() as f64
            } else if option == 1.0 || option == 3.0 {
                (data.len() - missing()) as f64
            } else if option == 2.0 {
                missing() as f64
            } else {
                -1.0
            }
        }
        Agg::Median => {
            let method = if option.is_nan() { 0.0 } else { option };
            if !(0.0..=5.0).contains(&method) || method.fract() != 0.0 {
                return NA;
            }
            finite(stats_fn::quantile(&stats_fn::sorted(data), 0.5, method as u8))
        }
        _ => aggregate(kind, data),
    }
}

/// Reduces `data` to one number, ignoring missing values.
/// [`aggregate_raw`] with an infinite result missing (T685: Origin keeps no infinite value).
pub(crate) fn aggregate(kind: Agg, data: &[f64]) -> f64 {
    finite(aggregate_raw(kind, data))
}

fn aggregate_raw(kind: Agg, data: &[f64]) -> f64 {
    match kind {
        Agg::Sum => sum_count(data).0,
        Agg::Rows => data.len() as f64,
        Agg::Product => math_ext::product(data),
        Agg::Mean => {
            let (s, n) = sum_count(data);
            if n == 0 { NA } else { s / n as f64 }
        }
        Agg::Var | Agg::Sd | Agg::Sdp | Agg::Sem => {
            let (ss, n) = squared_deviations(data);
            if n < 2 && !(kind == Agg::Sdp && n == 1) {
                return NA;
            }
            match kind {
                Agg::Var => ss / (n - 1) as f64,
                Agg::Sd => (ss / (n - 1) as f64).sqrt(),
                Agg::Sdp => (ss / n as f64).sqrt(),
                _ => (ss / (n - 1) as f64).sqrt() / (n as f64).sqrt(),
            }
        }
        Agg::Median => {
            let mut v: Vec<f64> = data.iter().copied().filter(|x| !x.is_nan()).collect();
            if v.is_empty() {
                return NA;
            }
            v.sort_by(f64::total_cmp);
            let m = v.len() / 2;
            if v.len() % 2 == 1 { v[m] } else { 0.5 * (v[m - 1] + v[m]) }
        }
        Agg::Min => data.iter().copied().filter(|x| !x.is_nan()).reduce(f64::min).unwrap_or(NA),
        Agg::Max => data.iter().copied().filter(|x| !x.is_nan()).reduce(f64::max).unwrap_or(NA),
        Agg::First => data.iter().copied().find(|x| !x.is_nan()).unwrap_or(NA),
        Agg::Last => data.iter().rev().copied().find(|x| !x.is_nan()).unwrap_or(NA),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        let scale = b.abs().max(1e-300);
        assert!((a - b).abs() <= tol * scale.max(if b == 0.0 { 1.0 } else { 0.0 }), "{a} vs {b}");
    }

    #[test]
    fn erf_reference_values() {
        close(erf(0.5), 0.520_499_877_813_046_5, 1e-14);
        close(erf(1.0), 0.842_700_792_949_714_9, 1e-14);
        close(erf(2.0), 0.995_322_265_018_952_7, 1e-14);
        close(erfc(2.0), 0.004_677_734_981_047_266, 1e-13);
        close(erfc(3.0), 2.209_049_699_858_544e-5, 1e-13);
        close(erf(-1.0), -0.842_700_792_949_714_9, 1e-14);
        assert_eq!(erf(0.0), 0.0);
    }

    #[test]
    fn gamma_reference_values() {
        close(gamma(5.0), 24.0, 1e-15);
        close(gamma(0.5), PI.sqrt(), 1e-14);
        close(gamma(1.5), 0.886_226_925_452_758, 1e-14);
        close(gamma(-0.5), -2.0 * PI.sqrt(), 1e-13);
        close(lgamma(10.0), 12.801_827_480_081_469, 1e-14);
        close(lgamma(0.5), 0.572_364_942_924_700_1, 1e-14);
        assert!(gamma(0.0).is_nan());
    }

    #[test]
    fn bessel_reference_values() {
        close(bessel_j0(1.0), 0.765_197_686_557_966_6, 1e-13);
        close(bessel_j1(1.0), 0.440_050_585_744_933_5, 1e-13);
        close(bessel_j0(10.0), -0.245_935_764_451_348_3, 1e-13);
        close(bessel_j1(10.0), 0.043_472_746_168_861_44, 1e-12);
        close(bessel_j0(100.0), 0.019_985_850_304_223_12, 1e-11);
        close(bessel_j1(100.0), -0.077_145_352_014_112_16, 1e-11);
    }
}
