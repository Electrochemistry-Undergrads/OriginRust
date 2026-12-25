//! Origin's custom numeric formats: one reader of the format string and one writer of the number,
//! used by `text()`, by a column's Custom Display and by the tick labels of an axis.
//!
//! The forms and their worked results are those of OriginLab's published page "Custom Numeric
//! Formats"; `##`, `#.##`, `S.n`, `E.n` and the behaviour of `text()` with other strings also follow
//! Origin's measured numbers (suite `expr_text`). The list is in
//! `docs/spec/expression-language.md`, section "Custom numeric formats".

use crate::digits::{self, EngineeringDigits};
use std::f64::consts::PI;

/// The longest format string that is read.
pub const MAX_LEN: usize = 64;

/// Whose rules the digits of `*n` and `.n` follow: a worksheet column (and tick labels) or `text()`.
/// The two differ in Origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rules {
    Display,
    Text,
}

/// A custom format that could be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomFormat {
    /// Quoted text before the number (`"$"`).
    prefix: String,
    /// Quoted text after it, with the blanks that stood before the quote (` "km"`).
    suffix: String,
    /// A leading `-`: negative numbers get the long minus sign.
    long_minus: bool,
    /// A leading `+`: positive numbers get a plus sign.
    plus: bool,
    kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Denominator {
    /// The closest fraction whose denominator has at most this many digits.
    Digits(u32),
    Fixed(u32),
}

/// The letters of a geographic coordinate: E/W or N/S, after the number or (`B`) before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hemisphere {
    positive: char,
    negative: char,
    before: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    General,
    Significant {
        digits: usize,
        trim: bool,
    },
    Decimal {
        places: usize,
        trim: bool,
        group: bool,
    },
    Scientific {
        places: usize,
        coefficient: bool,
    },
    ScientificSignificant(usize),
    Power10(usize),
    Engineering(EngineeringDigits),
    Power2(usize),
    PowerE(usize),
    Integer(usize),
    Split {
        before: usize,
        after: u32,
        separator: char,
        tail: String,
    },
    Percent {
        places: usize,
        trim: bool,
    },
    Fraction {
        mixed: bool,
        denominator: Denominator,
    },
    PiDecimal,
    PiFraction(Denominator),
    Dms {
        marks: bool,
    },
    DegreeMinutes {
        places: u32,
        hemisphere: Option<Hemisphere>,
    },
    DecimalDegrees {
        places: usize,
        hemisphere: Hemisphere,
    },
    /// `D<format>` and `T<format>`, and `Dn` and `Tn` spelled out.
    DateTime(String),
    /// A date format of which only the first letter is shown (the weekday and month letters).
    DateLetter(&'static str),
    Month(usize),
    Weekday(usize),
    Hex {
        upper: bool,
        alternate: bool,
        zeros: bool,
        width: usize,
        wide: bool,
    },
}

/// Origin's built-in date displays `D0`, `D1`, ... (the Date subformats in their order); 6 and 17 are
/// single letters.
const DATE_LIST: [&str; 20] = [
    "M/d/yyyy",
    "dddd, MMMM d, yyyy",
    "MMM d",
    "M/d",
    "d",
    "ddd",
    "dddd",
    "yyyy",
    "yy",
    "M/d/yyyy HH:mm",
    "M/d/yyyy HH:mm:ss",
    "yyMMdd",
    "yyMMdd HH:mm",
    "yyMMdd HH:mm:ss",
    "yyMMdd HHmm",
    "yyMMdd HHmmss",
    "MMM",
    "MMMM",
    "'Q'q",
    "M-d-yyyy",
];

/// The time displays `T0`, `T1`, ...
const TIME_LIST: [&str; 17] = [
    "HH:mm",
    "HH",
    "HH:mm:ss",
    "HH:mm:ss.##",
    "hh tt",
    "hh:mm tt",
    "mm:ss",
    "mm:ss.##",
    "HHmm",
    "HHmmss",
    "HH:mm:ss.###",
    "DDD",
    "DDD:HH",
    "DDD:HH:mm",
    "DDD:HH:mm:ss",
    "DDD:HH:mm:ss.##",
    "DDD:HH:mm:ss.######",
];

const NOT_KNOWN: &str = "this is not a custom format Argos knows";

/// A count of digits: only digits, at most `max`.
fn count(s: &str, max: usize) -> Option<usize> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten().filter(|n| *n <= max)
}

fn all(s: &str, c: char) -> bool {
    !s.is_empty() && s.chars().all(|x| x == c)
}

/// Reads a format string. The error says why it cannot be read.
pub fn parse(code: &str) -> Result<CustomFormat, String> {
    let code = code.trim();
    if code.is_empty() {
        return Err("type a format, for example .2 or *3 \"km\"".into());
    }
    if code.chars().count() > MAX_LEN {
        return Err(format!("a format has at most {MAX_LEN} characters"));
    }
    if code.matches('"').count() % 2 == 1 {
        return Err("a quote is not closed".into());
    }
    let mut rest = code;
    let (mut prefix, mut suffix, mut pi) = (String::new(), String::new(), false);
    if let Some(after) = rest.strip_prefix('"') {
        let (text, tail) = after.split_once('"').ok_or("a quote is not closed")?;
        prefix = text.to_string();
        rest = tail.trim_start();
    }
    if let Some(before) = rest.strip_suffix('"') {
        let (head, text) = before.rsplit_once('"').ok_or("a quote is not closed")?;
        let number = head.trim_end();
        if text == "pi" {
            pi = true;
        } else {
            suffix = format!("{}{text}", &head[number.len()..]);
        }
        rest = number;
    }
    if rest.contains('"') {
        return Err("quoted text goes before or after the number".into());
    }
    let mut long_minus = false;
    let mut plus = false;
    while let Some(c @ ('-' | '+')) = rest.chars().next() {
        long_minus |= c == '-';
        plus |= c == '+';
        rest = rest[1..].trim_start();
    }
    let kind = if pi {
        pi_kind(rest)?
    } else if rest.is_empty() {
        return Err("there is no format for the number".into());
    } else {
        kind_of(rest)?
    };
    Ok(CustomFormat { prefix, suffix, long_minus, plus, kind })
}

fn pi_kind(s: &str) -> Result<Kind, String> {
    if s == "*" || s.is_empty() {
        return Ok(Kind::PiDecimal);
    }
    let (num, den) = s.split_once('/').ok_or("\"pi\" follows *, #/n or #/#")?;
    if !all(num, '#') {
        return Err("\"pi\" follows *, #/n or #/#".into());
    }
    denominator(den).map(Kind::PiFraction)
}

fn denominator(s: &str) -> Result<Denominator, String> {
    if all(s, '#') {
        return u32::try_from(s.len())
            .ok()
            .filter(|k| *k <= 6)
            .map(Denominator::Digits)
            .ok_or_else(|| "a denominator has at most 6 digits".into());
    }
    count(s, 1_000_000)
        .filter(|n| *n > 0)
        .map(|n| Denominator::Fixed(n as u32))
        .ok_or_else(|| "a denominator is # signs or a number from 1 to 1000000".into())
}

fn kind_of(s: &str) -> Result<Kind, String> {
    let bad = || NOT_KNOWN.to_string();
    if s.contains('?') {
        return Err("the column alignment sign ? is not supported".into());
    }
    if let Some(hex) = s.strip_prefix('%') {
        return hex_kind(hex).ok_or_else(|| "a hexadecimal format is %x, %X, %#x or %#08x".into());
    }
    if let Some(kind) = geographic(s) {
        return Ok(kind);
    }
    for (head, make) in [("CM", Kind::Month as fn(usize) -> Kind), ("CD", Kind::Weekday)] {
        if let Some(n) = s.strip_prefix(head) {
            return count(n, 2).map(make).ok_or_else(|| format!("{head} is followed by 0, 1 or 2"));
        }
    }
    if let Some(rest) = s.strip_prefix('D') {
        return date_kind(rest, &DATE_LIST, "D");
    }
    if let Some(rest) = s.strip_prefix('T') {
        return date_kind(rest, &TIME_LIST, "T");
    }
    if s.starts_with('#') {
        return hash_kind(s);
    }
    if s == "*" {
        return Ok(Kind::General);
    }
    let digits_from = |n: &str| count(n, 15).filter(|n| *n >= 1);
    if let Some(n) = s.strip_prefix("P*") {
        return digits_from(n).map(Kind::Power10).ok_or_else(bad);
    }
    if let Some(n) = s.strip_prefix("S*") {
        return digits_from(n).map(Kind::ScientificSignificant).ok_or_else(bad);
    }
    if let Some(n) = s.strip_prefix("S.") {
        let (n, coefficient) = n.strip_suffix('#').map_or((n, false), |n| (n, true));
        return count(n, 15).map(|places| Kind::Scientific { places, coefficient }).ok_or_else(bad);
    }
    if s == "E*" {
        return Ok(Kind::Engineering(EngineeringDigits::Auto));
    }
    if let Some(n) = s.strip_prefix("E*") {
        return digits_from(n).map(|n| Kind::Engineering(EngineeringDigits::Significant(n))).ok_or_else(bad);
    }
    if let Some(n) = s.strip_prefix("E.") {
        return count(n, 15).map(|n| Kind::Engineering(EngineeringDigits::Decimals(n))).ok_or_else(bad);
    }
    if let Some(n) = s.strip_prefix("2.") {
        return count(n, 99).map(|n| Kind::Power2(n.min(15))).ok_or_else(bad);
    }
    if let Some(n) = s.strip_prefix("L.") {
        return count(n, 15).map(Kind::PowerE).ok_or_else(bad);
    }
    if let Some(n) = s.strip_prefix('*') {
        let (n, trim) = n.strip_suffix('*').map_or((n, false), |n| (n, true));
        return digits_from(n).map(|digits| Kind::Significant { digits, trim }).ok_or_else(bad);
    }
    if let Some(n) = s.strip_prefix('.') {
        let (n, group) = n.strip_suffix(',').map_or((n, false), |n| (n, true));
        let (n, trim) = n.strip_suffix('*').map_or((n, false), |n| (n, true));
        return count(n, 15).map(|places| Kind::Decimal { places, trim, group }).ok_or_else(bad);
    }
    Err(bad())
}

fn hex_kind(s: &str) -> Option<Kind> {
    let (s, alternate) = s.strip_prefix('#').map_or((s, false), |s| (s, true));
    let (s, zeros) = s.strip_prefix('0').map_or((s, false), |s| (s, true));
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let width = if end == 0 { 0 } else { count(&s[..end], 40)? };
    let (s, wide) = s[end..].strip_prefix("I64").map_or((&s[end..], false), |s| (s, true));
    let upper = match s {
        "x" => false,
        "X" => true,
        _ => return None,
    };
    Some(Kind::Hex { upper, alternate, zeros, width, wide })
}

fn geographic(s: &str) -> Option<Kind> {
    let hemisphere = |letters: &str| {
        let (letters, before) = letters.strip_suffix('B').map_or((letters, false), |l| (l, true));
        match letters {
            "EW" => Some(Hemisphere { positive: 'E', negative: 'W', before }),
            "NS" => Some(Hemisphere { positive: 'N', negative: 'S', before }),
            _ => None,
        }
    };
    match s {
        "DMS" => return Some(Kind::Dms { marks: true }),
        "DMF" => return Some(Kind::Dms { marks: false }),
        _ => {}
    }
    if let Some(rest) = s.strip_prefix("D MD") {
        let (n, letters) = rest.split_once(' ').map_or((rest, None), |(a, b)| (a, Some(b.trim_start())));
        let places = count(n, 9)? as u32;
        let hemisphere = match letters {
            Some(l) => Some(hemisphere(l)?),
            None => None,
        };
        return Some(Kind::DegreeMinutes { places, hemisphere });
    }
    let (n, letters) = s.strip_prefix('D')?.split_once(' ')?;
    Some(Kind::DecimalDegrees { places: count(n, 15)?, hemisphere: hemisphere(letters.trim_start())? })
}

fn date_kind(rest: &str, list: &[&'static str], head: &str) -> Result<Kind, String> {
    if rest.bytes().all(|b| b.is_ascii_digit()) && !rest.is_empty() {
        let n = count(rest, list.len() - 1).ok_or_else(|| format!("{head}0 to {head}{}", list.len() - 1))?;
        return Ok(if head == "D" && (n == 6 || n == 17) {
            Kind::DateLetter(list[n])
        } else {
            Kind::DateTime(list[n].to_string())
        });
    }
    if rest.starts_with(' ') || !rest.chars().any(|c| "dMqyhHms".contains(c) || rest.starts_with("DD")) {
        return Err(format!("{head} is followed by a number or by date and time letters such as yyyy, MM, HH"));
    }
    Ok(Kind::DateTime(rest.to_string()))
}

/// The forms that begin with `#`: `#n`, `##`, `##+##`, `#.##`, percentages and fractions.
fn hash_kind(s: &str) -> Result<Kind, String> {
    let bad = || NOT_KNOWN.to_string();
    if let Some(body) = s.strip_suffix('%') {
        let (int, frac) = body.split_once('.').map_or((body, ""), |(a, b)| (a, b));
        let trim = !frac.starts_with('0');
        if !all(int, '#') || frac.len() > 12 || !(frac.is_empty() || all(frac, if trim { '#' } else { '0' })) {
            return Err(bad());
        }
        return Ok(Kind::Percent { places: frac.len(), trim });
    }
    if let Some((left, den)) = s.split_once('/') {
        let (mixed, num) = match left.split_once(' ') {
            Some((int, num)) if all(int, '#') => (true, num.trim_start()),
            Some(_) => return Err(bad()),
            None => (false, left),
        };
        if !all(num, '#') {
            return Err(bad());
        }
        return denominator(den).map(|denominator| Kind::Fraction { mixed, denominator });
    }
    let hashes = s.len() - s.trim_start_matches('#').len();
    let rest = &s[hashes..];
    if rest.is_empty() {
        return Ok(Kind::Integer(hashes.min(20)));
    }
    if hashes == 1
        && let Some(n) = count(rest, 20)
    {
        return Ok(Kind::Integer(n));
    }
    let separator = rest.chars().next().filter(|c| matches!(c, '+' | '.')).ok_or_else(bad)?;
    let after_text = &rest[1..];
    let after = after_text.len() - after_text.trim_start_matches('#').len();
    let tail = &after_text[after..];
    if after == 0 || after > 9 || hashes > 20 || tail.chars().any(|c| c == '#' || c.is_ascii_digit()) {
        return Err(bad());
    }
    Ok(Kind::Split { before: hashes, after: after as u32, separator, tail: tail.to_string() })
}

/// Drops the trailing zeros of the decimals of a number, keeping what follows them (an exponent or
/// an SI letter).
fn trim_number(s: &str) -> String {
    let end = s.char_indices().skip(1).find(|(_, c)| !c.is_ascii_digit() && *c != '.').map_or(s.len(), |(i, _)| i);
    format!("{}{}", digits::trim_zeros(&s[..end]), &s[end..])
}

fn superscript(n: i32) -> String {
    const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let mut out = String::new();
    if n < 0 {
        out.push('⁻');
    }
    out.extend(n.unsigned_abs().to_string().bytes().map(|b| DIGITS[usize::from(b - b'0')]));
    out
}

/// `v` as a mantissa times a power of `base` (2 or e).
fn power(v: f64, base: f64, places: usize, trim: bool, name: &str) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    let log = if base == 2.0 { a.log2() } else { a.ln() };
    // A value that is a power of the base up to the rounding of the logarithm counts as one.
    let mut e = if (log - log.round()).abs() < 1e-9 { log.round() } else { log.floor() } as i32;
    // Scaled in two steps so that the power itself stays finite.
    let mut mantissa = a / base.powi(e / 2) / base.powi(e - e / 2);
    let mut text = digits::fixed_shortest_half_up(mantissa, places);
    if base == 2.0 && text.parse::<f64>().is_ok_and(|m| m >= 2.0) {
        e += 1;
        mantissa /= 2.0;
        text = digits::fixed_shortest_half_up(mantissa, places);
    }
    if trim {
        text = trim_number(&text);
    }
    format!("{}{text}×{name}{}", if v < 0.0 { "-" } else { "" }, superscript(e))
}

fn gcd_free_best(x: f64, max: u64) -> (u64, u64) {
    // The closest fraction with a denominator of at most `max` to the exact value of `x` in [0, 1),
    // by continued fractions (the method of Python's `Fraction.limit_denominator`).
    let bits = x.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i32;
    let mantissa = if exponent == 0 { bits << 1 } else { (bits & ((1 << 52) - 1)) | (1 << 52) };
    let shift = 1075 - exponent;
    if x <= 0.0 || shift > 120 {
        return (0, 1);
    }
    let (mut n, mut d) = (u128::from(mantissa), 1u128 << shift.max(0));
    let (top, bottom, max) = (n, d, u128::from(max));
    let (mut p0, mut q0, mut p1, mut q1) = (0u128, 1u128, 1u128, 0u128);
    loop {
        if d == 0 {
            return (p1 as u64, q1 as u64);
        }
        let a = n / d;
        let q2 = a.saturating_mul(q1).saturating_add(q0);
        if q2 > max {
            break;
        }
        (p0, q0, p1, q1) = (p1, q1, p0 + a * p1, q2);
        (n, d) = (d, n - a * d);
    }
    let k = (max - q0) / q1;
    let (pa, qa) = (p0 + k * p1, q0 + k * q1);
    let distance = |p: u128, q: u128| (p as f64 / q as f64 - top as f64 / bottom as f64).abs();
    if distance(p1, q1) <= distance(pa, qa) { (p1 as u64, q1 as u64) } else { (pa as u64, qa as u64) }
}

/// The numerator and denominator that stand for `x` (in [0, 1) for a mixed number).
fn fraction(x: f64, denominator: &Denominator) -> (f64, u64) {
    match *denominator {
        Denominator::Fixed(d) => ((x * f64::from(d)).round(), u64::from(d)),
        Denominator::Digits(k) => {
            let whole = x.floor();
            let (n, d) = gcd_free_best(x - whole, 10u64.pow(k) - 1);
            (whole * d as f64 + n as f64, d)
        }
    }
}

/// Degrees, and the rest in `per` parts of a degree, rounded to a whole number of parts.
fn degrees(a: f64, per: u64) -> (String, u64) {
    let whole = a.floor();
    let mut parts = ((a - whole) * per as f64).round() as u64;
    let mut whole = whole;
    if parts >= per {
        parts -= per;
        whole += 1.0;
    }
    (format!("{whole:.0}"), parts)
}

impl CustomFormat {
    /// True when the format shows a date or a time of day.
    pub fn is_date_time(&self) -> bool {
        matches!(self.kind, Kind::DateTime(_) | Kind::DateLetter(_))
    }

    /// The text of one value; a missing value is `--`.
    pub fn format(&self, v: f64, rules: Rules) -> String {
        if v.is_nan() {
            return "--".into();
        }
        if v.is_infinite() {
            return if v > 0.0 { "inf" } else { "-inf" }.into();
        }
        let mut body = self.number(v, rules);
        if body.is_empty() {
            return body;
        }
        if self.plus && v > 0.0 && !body.starts_with('-') {
            body.insert(0, '+');
        }
        if self.long_minus
            && let Some(rest) = body.strip_prefix('-')
        {
            body = format!("\u{2212}{rest}");
        }
        format!("{}{body}{}", self.prefix, self.suffix)
    }

    fn number(&self, v: f64, rules: Rules) -> String {
        let a = v.abs();
        let sign = |zero: bool| if v < 0.0 && !zero { "-" } else { "" };
        // Whole numbers of the `#` forms: halves away from zero, held in 32 bits (measured).
        let whole = a.round().min(f64::from(i32::MAX)) as u64;
        match &self.kind {
            Kind::General => match rules {
                Rules::Display => digits::format_general(v, 9),
                Rules::Text => crate::text::format_general(v),
            },
            Kind::Significant { digits: n, trim } => match rules {
                Rules::Display => {
                    let s = digits::format_significant(v, *n);
                    if *trim { trim_number(&s) } else { s }
                }
                Rules::Text => crate::text::format_number(v, &format!("*{n}{}", if *trim { "*" } else { "" })),
            },
            Kind::Decimal { places, trim, group } => {
                let mut s = match rules {
                    Rules::Display => digits::fixed_shortest_half_up(v, *places),
                    Rules::Text => crate::text::format_number(v, &format!(".{places}")),
                };
                if *trim {
                    s = trim_number(&s);
                }
                if *group && !s.contains('E') { digits::group_thousands(&s) } else { s }
            }
            Kind::Scientific { places, coefficient } => {
                let s = digits::format_scientific(v, *places);
                match s.split_once('E') {
                    Some((m, _)) if *coefficient => m.to_string(),
                    _ => s,
                }
            }
            Kind::ScientificSignificant(n) => digits::format_scientific(v, n - 1),
            Kind::Power10(n) => {
                let s = digits::format_scientific(v, n - 1);
                let (m, e) = s.split_once('E').unwrap_or((&s, "0"));
                format!("{m}×10{}", superscript(e.parse().unwrap_or(0)))
            }
            Kind::Engineering(d) => match (rules, d) {
                (Rules::Text, EngineeringDigits::Significant(n)) => crate::text::format_number(v, &format!("E*{n}")),
                (Rules::Text, EngineeringDigits::Auto) => crate::text::format_number(v, "E*"),
                _ => digits::format_engineering(v, *d),
            },
            Kind::Power2(places) => power(v, 2.0, *places, true, "2"),
            Kind::PowerE(places) => power(v, std::f64::consts::E, *places, false, "e"),
            Kind::Integer(width) => format!("{}{whole:0width$}", sign(whole == 0)),
            Kind::Split { before, after, separator, tail } => {
                let unit = 10u64.pow(*after);
                let after = *after as usize;
                format!("{}{:0before$}{separator}{:0after$}{tail}", sign(whole == 0), whole / unit, whole % unit)
            }
            Kind::Percent { places, trim } => {
                let p = a * 100.0;
                if !p.is_finite() {
                    return digits::format_general(v, 9);
                }
                let mut s = digits::fixed_shortest_half_up(p, *places);
                if *trim {
                    s = trim_number(&s);
                }
                format!("{}{s}%", sign(s.bytes().all(|b| matches!(b, b'0' | b'.'))))
            }
            Kind::Fraction { mixed, denominator } => {
                if a >= 1e15 {
                    return format!("{v:.0}");
                }
                let base = if *mixed { a.floor() } else { 0.0 };
                let (mut n, d) = fraction(a - base, denominator);
                let mut base = base;
                if *mixed && n >= d as f64 {
                    base += 1.0;
                    n -= d as f64;
                }
                let sign = sign(base == 0.0 && n == 0.0);
                match (n == 0.0, base == 0.0) {
                    (true, _) => format!("{sign}{base:.0}"),
                    (false, true) => format!("{sign}{n:.0}/{d}"),
                    (false, false) => format!("{sign}{base:.0} {n:.0}/{d}"),
                }
            }
            Kind::PiDecimal => {
                let c = crate::text::format_general(v / PI);
                match c.as_str() {
                    "0" => c,
                    "1" => "π".into(),
                    "-1" => "-π".into(),
                    _ => format!("{c}π"),
                }
            }
            Kind::PiFraction(denominator) => {
                let c = a / PI;
                if c >= 1e15 {
                    return format!("{}π", crate::text::format_general(v / PI));
                }
                let (n, d) = fraction(c, denominator);
                if n == 0.0 {
                    return "0".into();
                }
                let n_text = if n == 1.0 { String::new() } else { format!("{n:.0}") };
                let d_text = if d == 1 { String::new() } else { format!("/{d}") };
                format!("{}{n_text}π{d_text}", sign(false))
            }
            Kind::Dms { marks } => {
                let (deg, seconds) = degrees(a, 3600);
                let (m, s) = (seconds / 60, seconds % 60);
                let sign = sign(deg == "0" && seconds == 0);
                if *marks { format!("{sign}{deg}°{m:02}'{s:02}\"") } else { format!("{sign}{deg} {m:02} {s:02}") }
            }
            Kind::DegreeMinutes { places, hemisphere } => {
                let unit = 10u64.pow(*places);
                let (deg, parts) = degrees(a, 60 * unit);
                let mut minutes = format!("{:02}", parts / unit);
                if *places > 0 {
                    minutes = format!("{minutes}.{:0w$}", parts % unit, w = *places as usize);
                }
                match hemisphere {
                    Some(h) => place(&format!("{deg}° {minutes}"), *h, v),
                    None => format!("{}{deg}° {minutes}", sign(deg == "0" && parts == 0)),
                }
            }
            Kind::DecimalDegrees { places, hemisphere } => {
                place(&format!("{}°", digits::fixed_shortest_half_up(a, *places)), *hemisphere, v)
            }
            Kind::DateTime(format) => {
                let s = crate::date_fn::format_date(v, format);
                if s.is_empty() { digits::format_general(v, 9) } else { s }
            }
            Kind::DateLetter(format) => crate::date_fn::format_date(v, format).chars().take(1).collect(),
            // The whole part counts: 1 is January and 13 January again (measured for Month columns).
            Kind::Month(style) => {
                let m = v.trunc();
                if !(1.0..=f64::from(i32::MAX)).contains(&m) {
                    return String::new();
                }
                styled(crate::date_fn::MONTHS[((m as i64 - 1) % 12) as usize], *style)
            }
            // 0 and 7 are Sunday, 6 is Saturday.
            Kind::Weekday(style) => {
                let d = v.trunc();
                if !(0.0..=f64::from(i32::MAX)).contains(&d) {
                    return String::new();
                }
                styled(crate::date_fn::DAYS[(d as i64 % 7) as usize], *style)
            }
            Kind::Hex { upper, alternate, zeros, width, wide } => {
                let t = v.trunc();
                let bits = if *wide {
                    t as i64 as u64
                } else {
                    u64::from(t.clamp(f64::from(i32::MIN), f64::from(u32::MAX)) as i64 as u32)
                };
                let digits = if *upper { format!("{bits:X}") } else { format!("{bits:x}") };
                let head = match (alternate, upper) {
                    (true, false) if bits != 0 => "0x",
                    (true, true) if bits != 0 => "0X",
                    _ => "",
                };
                let pad = width.saturating_sub(head.len() + digits.len());
                if *zeros {
                    format!("{head}{}{digits}", "0".repeat(pad))
                } else {
                    format!("{}{head}{digits}", " ".repeat(pad))
                }
            }
        }
    }
}

/// A coordinate with its hemisphere letter before or after it.
fn place(number: &str, h: Hemisphere, v: f64) -> String {
    let letter = if v < 0.0 { h.negative } else { h.positive };
    if h.before { format!("{letter} {number}") } else { format!("{number} {letter}") }
}

/// A month or day name as `CM0`, `CM1`, `CM2` write it.
fn styled(name: &str, style: usize) -> String {
    match style {
        0 => name[..3].to_string(),
        1 => name.to_string(),
        _ => name[..1].to_string(),
    }
}

#[cfg(test)]
mod tests;
