//! Numbers in other number systems (`base`, `decimal`, `bin2dec`, `dec2bin`, `dec2hex`, `hex2dec`) and in other
//! units (`convert`), T785.
//!
//! The names, the units and the printed examples are those of OriginLab's function reference. A unit is kept as an
//! exact fraction of the base unit of its kind, so that `convert(1, "ft", "in")` is 12 and not 12.000000000000002.

use crate::decimal::Decimal;
use crate::funcs::{Func, NA};
use crate::math_ext::int64;
use crate::text::{StrFn, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Conv {
    Base,
    Decimal,
    Bin2Dec,
    Dec2Bin,
    Dec2Hex,
    Hex2Dec,
    Convert,
}

pub(crate) static TABLE: &[(&str, Func)] = &[
    ("base", Func::Str(StrFn::Conv(Conv::Base))),
    ("decimal", Func::Str(StrFn::Conv(Conv::Decimal))),
    ("bin2dec", Func::Str(StrFn::Conv(Conv::Bin2Dec))),
    ("dec2bin", Func::Str(StrFn::Conv(Conv::Dec2Bin))),
    ("dec2hex", Func::Str(StrFn::Conv(Conv::Dec2Hex))),
    ("hex2dec", Func::Str(StrFn::Conv(Conv::Hex2Dec))),
    // Origin's older name of hex2dec.
    ("hex", Func::Str(StrFn::Conv(Conv::Hex2Dec))),
    ("convert", Func::Str(StrFn::Conv(Conv::Convert))),
];

impl Conv {
    /// `(fewest, most)` arguments.
    pub(crate) fn arity(self) -> (usize, usize) {
        match self {
            Conv::Base => (2, 3),
            Conv::Decimal => (2, 2),
            Conv::Bin2Dec | Conv::Dec2Bin | Conv::Hex2Dec => (1, 1),
            Conv::Dec2Hex => (1, 2),
            Conv::Convert => (3, 3),
        }
    }

    pub(crate) fn returns_text(self) -> bool {
        matches!(self, Conv::Base | Conv::Dec2Bin | Conv::Dec2Hex)
    }

    /// Whether argument `i` is read as text.
    pub(crate) fn text_arg(self, i: usize) -> bool {
        match self {
            Conv::Decimal | Conv::Bin2Dec | Conv::Hex2Dec => i == 0,
            Conv::Convert => i > 0,
            Conv::Base | Conv::Dec2Bin | Conv::Dec2Hex => false,
        }
    }
}

/// Applies a conversion to already evaluated arguments. What cannot be converted gives a missing value or an empty
/// text, except that `convert` gives -1 for units it cannot match, as Origin's page says.
pub(crate) fn apply(f: Conv, args: &[Value]) -> Value {
    let num = |i: usize| args.get(i).map_or(NA, Value::number);
    let text = |t: Option<String>| Value::Text(t.unwrap_or_default());
    match f {
        Conv::Base => text(base(num(0), num(1), args.get(2).map_or(0.0, Value::number))),
        Conv::Decimal => Value::Num(digits_of(&args[0]).and_then(|s| decimal(&s, num(1))).unwrap_or(NA)),
        Conv::Bin2Dec => Value::Num(digits_of(&args[0]).and_then(|s| bin2dec(&s)).unwrap_or(NA)),
        Conv::Dec2Bin => text(dec2bin(num(0))),
        Conv::Dec2Hex => text(dec2hex(num(0), args.get(1).map_or(0.0, Value::number))),
        Conv::Hex2Dec => Value::Num(digits_of(&args[0]).and_then(|s| hex2dec(&s)).unwrap_or(NA)),
        Conv::Convert => {
            let unit = |i: usize| args[i].clone().into_text();
            Value::Num(convert(num(0), unit(1).trim(), unit(2).trim()))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Number systems
// ---------------------------------------------------------------------------------------------

/// The digits of a text argument. A number stands for its own digits (`decimal(100, 2)` is 4), all of them, unlike
/// `text(x)`, which writes seven digits or more in the `E` form.
fn digits_of(v: &Value) -> Option<String> {
    match v {
        Value::Text(s) => Some(s.trim().to_string()),
        Value::Num(x) => (x.fract() == 0.0).then(|| int64(*x)).flatten().map(|n| n.to_string()),
    }
    .filter(|s| !s.is_empty())
}

/// `n` in base `radix`, in capital letters, with zeros in front up to `len` characters.
fn written(mut n: u64, radix: u32, len: usize) -> String {
    let mut digits = Vec::new();
    while n > 0 || digits.is_empty() {
        let d = (n % u64::from(radix)) as u32;
        digits.push(char::from_digit(d, radix).unwrap_or('0').to_ascii_uppercase());
        n /= u64::from(radix);
    }
    digits.resize(digits.len().max(len), '0');
    digits.iter().rev().collect()
}

/// The longest text asked for by a length argument, as in Excel.
const LONGEST: f64 = 255.0;

fn length(len: f64) -> Option<usize> {
    (0.0..=LONGEST).contains(&len.trunc()).then_some(len as usize)
}

fn radix(r: f64) -> Option<u32> {
    (2.0..=36.0).contains(&r.trunc()).then_some(r as u32)
}

/// `base(num, radix, len)`. A number above 2147483647 is written as that one: Origin's `num` is a 32-bit integer, and
/// its page prints `0000002147483647` for `base(5035996273705, 10, 16)`. Negative numbers have no text.
fn base(num: f64, r: f64, len: f64) -> Option<String> {
    let n = num.trunc();
    if n.is_nan() || n < 0.0 {
        return None;
    }
    Some(written(n.min(f64::from(i32::MAX)) as u64, radix(r)?, length(len)?))
}

/// The value of `digits` in base `r`; `None` for a sign or any other character that is no digit there.
fn value_of(digits: &str, r: u32) -> Option<f64> {
    if digits.is_empty() || digits.len() > LONGEST as usize {
        return None;
    }
    let mut exact = Some(0u128);
    let mut near = 0.0;
    for c in digits.chars() {
        let d = c.to_digit(r)?;
        exact = exact.and_then(|v| v.checked_mul(u128::from(r))?.checked_add(u128::from(d)));
        near = near * f64::from(r) + f64::from(d);
    }
    Some(exact.map_or(near, |v| v as f64)).filter(|v| v.is_finite())
}

fn decimal(digits: &str, r: f64) -> Option<f64> {
    value_of(digits, radix(r)?)
}

/// Up to ten binary digits; the first of ten is the sign (-512 to 511).
fn bin2dec(digits: &str) -> Option<f64> {
    let v = value_of(digits, 2).filter(|_| digits.len() <= 10)?;
    Some(if v >= 512.0 { v - 1024.0 } else { v })
}

fn dec2bin(x: f64) -> Option<String> {
    let n = int64(x).filter(|n| (-512..512).contains(n))?;
    Some(written((n & 1023) as u64, 2, 0))
}

/// A negative number as its two's complement in 32 bits (8 digits), or in 64 bits when it needs them.
fn dec2hex(x: f64, places: f64) -> Option<String> {
    let n = int64(x)?;
    let n = i32::try_from(n).map_or(n as u64, |n| if n < 0 { u64::from(n as u32) } else { n as u64 });
    Some(written(n, 16, length(places)?))
}

/// Up to 16 digits, with or without `0x`. All 16 digits are a signed 64-bit number, as Origin's `__int64`.
fn hex2dec(digits: &str) -> Option<f64> {
    let digits = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")).unwrap_or(digits);
    // from_str_radix would take a sign.
    value_of(digits, 16)?;
    u64::from_str_radix(digits, 16).ok().map(|n| n as i64 as f64)
}

// ---------------------------------------------------------------------------------------------
// Units
// ---------------------------------------------------------------------------------------------

/// An exact fraction; every step is checked, and `None` means that it left 128 bits.
#[derive(Clone, Copy, Debug)]
struct Ratio {
    n: i128,
    d: i128,
}

impl Ratio {
    fn reduced(n: i128, d: i128) -> Ratio {
        let (mut a, mut b) = (n.unsigned_abs(), d.unsigned_abs());
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let g = i128::try_from(a.max(1)).unwrap_or(1);
        Ratio { n: n / g, d: d / g }
    }

    fn times(self, o: Ratio) -> Option<Ratio> {
        let (a, b) = (Ratio::reduced(self.n, o.d), Ratio::reduced(o.n, self.d));
        Some(Ratio { n: a.n.checked_mul(b.n)?, d: a.d.checked_mul(b.d)? })
    }

    fn over(self, o: Ratio) -> Option<Ratio> {
        self.times(Ratio { n: o.d * o.n.signum(), d: o.n.abs() })
    }

    fn plus(self, o: Ratio) -> Option<Ratio> {
        let n = self.n.checked_mul(o.d)?.checked_add(o.n.checked_mul(self.d)?)?;
        Some(Ratio::reduced(n, self.d.checked_mul(o.d)?))
    }

    fn ten_to(k: i32) -> Option<Ratio> {
        let p = 10i128.checked_pow(k.unsigned_abs())?;
        Some(if k < 0 { Ratio { n: 1, d: p } } else { Ratio { n: p, d: 1 } })
    }

    /// The shortest decimal of `x`, exactly.
    fn of(x: f64) -> Option<Ratio> {
        let d = Decimal::of(x);
        let (n, p) = (i128::try_from(d.digits).ok()?, 10i128.checked_pow(d.exp.unsigned_abs())?);
        let n = if x < 0.0 { -n } else { n };
        Some(if d.exp < 0 { Ratio::reduced(n, p) } else { Ratio { n: n.checked_mul(p)?, d: 1 } })
    }

    fn value(self) -> f64 {
        self.n as f64 / self.d as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Mass,
    Distance,
    Time,
    Pressure,
    Force,
    Energy,
    Power,
    Magnetism,
    Temperature,
    Liquid,
    Area,
    Information,
    Speed,
}

/// Which prefixes a unit takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prefix {
    No,
    /// The metric ones; the prefix of a square is squared (`km2`).
    Metric(i32),
    /// The metric and the binary ones.
    Binary,
}

use Kind::{
    Area, Distance, Energy, Force, Information, Liquid, Magnetism, Mass, Power, Pressure, Speed, Temperature, Time,
};
use Prefix::{Binary, Metric, No};

/// The names of a unit, its kind, its size in the base unit of the kind as a fraction, and its prefixes. The base
/// units are g, m, s, Pa, N, J, W, T, K, l, m2, bit and m/s.
type Unit = (&'static [&'static str], Kind, i128, i128, Prefix);

/// Metres in a US survey foot, times 3937.
const SURVEY_FOOT: i128 = 1200;
const LIGHT_YEAR: i128 = 9_460_730_472_580_800;

/// Origin's units (OriginLab's `convert` page). The sizes are the legal or SI definitions, except the electronvolt:
/// 1.60217646e-19 J is the value behind the page's own example (10 kJ in EeV).
static UNITS: &[Unit] = &[
    (&["g"], Mass, 1, 1, Metric(1)),
    // 1 lbf s2/ft
    (&["sg"], Mass, 45_359_237 * 980_665, 100_000 * 30_480, No),
    (&["lbm"], Mass, 45_359_237, 100_000, No),
    // CODATA 2018
    (&["u"], Mass, 166_053_906_660, 10i128.pow(35), Metric(1)),
    (&["ozm"], Mass, 45_359_237, 1_600_000, No),
    (&["grain"], Mass, 6_479_891, 100_000_000, No),
    (&["cwt", "shweight"], Mass, 45_359_237, 1000, No),
    (&["uk_cwt", "lcwt", "hweight"], Mass, 45_359_237 * 112, 100_000, No),
    (&["stone"], Mass, 45_359_237 * 14, 100_000, No),
    (&["ton"], Mass, 45_359_237 * 2, 100, No),
    (&["uk_ton", "LTON", "brton"], Mass, 45_359_237 * 2240, 100_000, No),
    (&["m"], Distance, 1, 1, Metric(1)),
    (&["mi"], Distance, 1_609_344, 1000, No),
    (&["Nmi"], Distance, 1852, 1, No),
    (&["in"], Distance, 254, 10_000, No),
    (&["ft"], Distance, 3048, 10_000, No),
    (&["yd"], Distance, 9144, 10_000, No),
    (&["ang"], Distance, 1, 10_000_000_000, Metric(1)),
    (&["pica"], Distance, 254, 60_000, No),
    (&["Pica"], Distance, 254, 720_000, No),
    (&["ell"], Distance, 1143, 1000, No),
    (&["ly"], Distance, LIGHT_YEAR, 1, Metric(1)),
    (&["parsec", "pc"], Distance, 30_856_775_814_913_673, 1, Metric(1)),
    (&["survey_mi"], Distance, 5280 * SURVEY_FOOT, 3937, No),
    // 365.25 days
    (&["yr"], Time, 31_557_600, 1, No),
    (&["day"], Time, 86_400, 1, No),
    (&["hr"], Time, 3600, 1, No),
    (&["mn"], Time, 60, 1, No),
    (&["sec"], Time, 1, 1, Metric(1)),
    (&["Pa", "p"], Pressure, 1, 1, Metric(1)),
    (&["atm", "at"], Pressure, 101_325, 1, Metric(1)),
    (&["mmHg"], Pressure, 133_322_387_415, 1_000_000_000, Metric(1)),
    (&["psi"], Pressure, 44_482_216_152_605, 6_451_600_000, No),
    (&["Torr"], Pressure, 101_325, 760, Metric(1)),
    (&["N"], Force, 1, 1, Metric(1)),
    (&["dyn", "dy"], Force, 1, 100_000, Metric(1)),
    (&["lbf"], Force, 44_482_216_152_605, 10i128.pow(13), No),
    (&["pond"], Force, 980_665, 100_000_000, Metric(1)),
    (&["J"], Energy, 1, 1, Metric(1)),
    (&["e"], Energy, 1, 10_000_000, Metric(1)),
    (&["c"], Energy, 4184, 1000, Metric(1)),
    (&["cal"], Energy, 41_868, 10_000, Metric(1)),
    (&["eV", "ev"], Energy, 160_217_646, 10i128.pow(27), Metric(1)),
    // 550 ft lbf/s for an hour
    (&["HPh", "hh"], Energy, 44_482_216_152_605 * 3048 * 550 * 3600, 10i128.pow(17), No),
    (&["Wh", "wh"], Energy, 3600, 1, Metric(1)),
    (&["flb"], Energy, 44_482_216_152_605 * 3048, 10i128.pow(17), No),
    // International Table
    (&["BTU", "btu"], Energy, 105_505_585_262, 100_000_000, No),
    (&["HP", "h"], Power, 44_482_216_152_605 * 3048 * 550, 10i128.pow(17), No),
    (&["W", "w"], Power, 1, 1, Metric(1)),
    // 75 kgf m/s
    (&["PS"], Power, 73_549_875, 100_000, No),
    (&["T"], Magnetism, 1, 1, Metric(1)),
    (&["ga"], Magnetism, 1, 10_000, Metric(1)),
    (&["C", "Cel"], Temperature, 1, 1, No),
    (&["F", "fah"], Temperature, 5, 9, No),
    (&["K", "kel"], Temperature, 1, 1, Metric(1)),
    (&["Rank"], Temperature, 5, 9, No),
    (&["Reau"], Temperature, 5, 4, No),
    // The US gallon of 231 cubic inches
    (&["gal"], Liquid, GALLON, 10i128.pow(9), No),
    (&["qt"], Liquid, GALLON, 4 * 10i128.pow(9), No),
    (&["pt", "us_pt"], Liquid, GALLON, 8 * 10i128.pow(9), No),
    (&["cup"], Liquid, GALLON, 16 * 10i128.pow(9), No),
    (&["oz"], Liquid, GALLON, 128 * 10i128.pow(9), No),
    (&["tbs"], Liquid, GALLON, 256 * 10i128.pow(9), No),
    (&["tsp"], Liquid, GALLON, 768 * 10i128.pow(9), No),
    (&["uk_pt"], Liquid, 56_826_125, 100_000_000, No),
    (&["l", "lt"], Liquid, 1, 1, Metric(1)),
    (&["uk_acre"], Area, 40_468_564_224, 10_000_000, No),
    (&["us_acre"], Area, 43_560 * SURVEY_FOOT * SURVEY_FOOT, 3937 * 3937, No),
    (&["ang2", "ang^2"], Area, 1, 10i128.pow(20), Metric(2)),
    (&["ar"], Area, 100, 1, Metric(1)),
    (&["ft2", "ft^2"], Area, 3048 * 3048, 100_000_000, No),
    (&["ha"], Area, 10_000, 1, No),
    (&["in2", "in^2"], Area, 254 * 254, 100_000_000, No),
    (&["ly2", "ly^2"], Area, LIGHT_YEAR * LIGHT_YEAR, 1, Metric(2)),
    (&["m2", "m^2"], Area, 1, 1, Metric(2)),
    (&["Morgen"], Area, 2500, 1, No),
    (&["mi2", "mi^2"], Area, 1_609_344 * 1_609_344, 1_000_000, No),
    (&["Nmi2", "Nmi^2"], Area, 1852 * 1852, 1, No),
    (&["Picapt2", "Pica2", "Pica^2", "Picapt^2"], Area, 254 * 254, 720_000 * 720_000, No),
    (&["yd2", "yd^2"], Area, 9144 * 9144, 100_000_000, No),
    (&["bit"], Information, 1, 1, Binary),
    (&["byte"], Information, 8, 1, Binary),
    // 6080 ft/h
    (&["admkn"], Speed, 6080 * 3048, 36_000_000, No),
    (&["kn"], Speed, 1852, 3600, No),
    (&["m/h", "m/hr"], Speed, 1, 3600, Metric(1)),
    (&["m/s", "m/sec"], Speed, 1, 1, Metric(1)),
    (&["mph"], Speed, 1_609_344, 3_600_000, No),
];

/// Litres in a US gallon, times 1e9.
const GALLON: i128 = 3_785_411_784;

/// The metric prefixes and their powers of ten (`e` is deca, as in Excel).
const METRIC: [(&str, i32); 20] = [
    ("Y", 24),
    ("Z", 21),
    ("E", 18),
    ("P", 15),
    ("T", 12),
    ("G", 9),
    ("M", 6),
    ("k", 3),
    ("h", 2),
    ("e", 1),
    ("d", -1),
    ("c", -2),
    ("m", -3),
    ("u", -6),
    ("n", -9),
    ("p", -12),
    ("f", -15),
    ("a", -18),
    ("z", -21),
    ("y", -24),
];

/// The binary prefixes and their powers of two.
const BINARY: [(&str, u32); 8] =
    [("Yi", 80), ("Zi", 70), ("Ei", 60), ("Pi", 50), ("Ti", 40), ("Gi", 30), ("Mi", 20), ("ki", 10)];

/// A unit as a conversion uses it: `base = scale * 10^tens * x + zero`. The metric prefix stays a power of ten, as
/// the square of a yotta leaves 128 bits.
struct Found {
    kind: Kind,
    scale: Ratio,
    tens: i32,
    zero: Ratio,
}

/// A name as it stands in the table wins over a prefix and a shorter name (`ft`, `cal`, `mn`, `hh`).
fn unit(name: &str) -> Option<Found> {
    let named = |name: &str| UNITS.iter().find(|u| u.0.contains(&name));
    let found = |u: &Unit, times: i128, tens: i32| {
        let zero = match u.0[0] {
            "C" | "Reau" => Ratio { n: 27_315, d: 100 },
            // 459.67 of its own degrees
            "F" => Ratio { n: 45_967, d: 180 },
            _ => Ratio { n: 0, d: 1 },
        };
        Found { kind: u.1, scale: Ratio::reduced(u.2 * times, u.3), tens, zero }
    };
    if let Some(u) = named(name) {
        return Some(found(u, 1, 0));
    }
    for (p, twos) in BINARY {
        if let Some(u) = name.strip_prefix(p).and_then(named)
            && u.4 == Binary
        {
            return Some(found(u, 1 << twos, 0));
        }
    }
    for (p, tens) in METRIC {
        let Some(u) = name.strip_prefix(p).and_then(named) else { continue };
        let power = match u.4 {
            No => continue,
            Metric(power) => power,
            Binary => 1,
        };
        return Some(found(u, 1, tens * power));
    }
    None
}

/// `convert(x, from, to)`: -1 when a unit is unknown or the two measure different things.
fn convert(x: f64, from: &str, to: &str) -> f64 {
    let (Some(a), Some(b)) = (unit(from), unit(to)) else { return -1.0 };
    if a.kind != b.kind {
        return -1.0;
    }
    if !x.is_finite() {
        return NA;
    }
    let exact = || {
        let scale = a.scale.over(b.scale)?.times(Ratio::ten_to(a.tens - b.tens)?)?;
        let shift = a.zero.plus(Ratio { n: -b.zero.n, d: b.zero.d })?.over(b.scale)?.times(Ratio::ten_to(-b.tens)?)?;
        Some(Ratio::of(x)?.times(scale)?.plus(shift)?.value())
    };
    exact().unwrap_or_else(|| {
        // The nearest double; powi is off in the last digits for a large power.
        let ten = |k: i32| format!("1e{k}").parse().unwrap_or(NA);
        let shift = (a.zero.value() - b.zero.value()) / b.scale.value() * ten(-b.tens);
        x * (a.scale.value() / b.scale.value() * ten(a.tens - b.tens)) + shift
    })
}
