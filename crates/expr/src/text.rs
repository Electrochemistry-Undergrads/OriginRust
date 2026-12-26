//! Text values and the string functions of column formulas (`left`, `mid`, `text`, `value`, ...).
//!
//! The behaviour follows what Origin gave for the same formulas; the measurements are in
//! `docs/spec/expression-language.md`, section 3.

use crate::convert::{self, Conv};
use crate::date_fn::DateFn;
use crate::funcs::NA;
use crate::match_fn::{MatchFn, value_of};

/// The result of a formula in one row: a number (NaN is a missing value) or a text.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Num(f64),
    Text(String),
}

impl Value {
    /// The number, or a missing value for a text (text counts as missing in calculations).
    pub fn number(&self) -> f64 {
        match self {
            Value::Num(x) => *x,
            Value::Text(_) => NA,
        }
    }

    /// The text of the value: a text as it is, a number as `text(x)` writes it (`--` when missing).
    pub fn into_text(self) -> String {
        match self {
            Value::Text(s) => s,
            Value::Num(x) => format_general(x),
        }
    }
}

/// The value as it is read: a text ends before its first `char(0)`.
pub(crate) fn clip(v: Value) -> Value {
    match v {
        Value::Text(mut s) => {
            if let Some(at) = s.find('\0') {
                s.truncate(at);
            }
            Value::Text(s)
        }
        number => number,
    }
}

/// The string functions. Arguments are texts or numbers; a number is written as text first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StrFn {
    Left,
    Right,
    Mid,
    Len,
    Upper,
    Lower,
    Trim,
    Find,
    Search,
    Replace,
    Substitute,
    Char,
    Code,
    Compare,
    Exact,
    Text,
    Format,
    Value,
    /// `NumExtract(s[, count, decimal])` (Origin 2026 SR1, T265): the count-th run of a number in `s`.
    NumExtract,
    /// `NumBreak(s[, offset, decimal])` (Origin 2026 SR1, T265): where number and text first change.
    NumBreak,
    /// `token(s, n)` (Argos's own, T430 Flash Fill): the n-th word of `s`, a word being a run of letters and
    /// digits; a negative n counts from the end (-1 the last); empty text when there is no such word.
    Token,
    /// Number systems and units (`base`, `hex2dec`, `convert`, ..., T785).
    Conv(Conv),
    /// Date functions that take or give text (T809).
    Date(DateFn),
    /// Search and test functions (T809).
    Match(MatchFn),
    /// Internal lowering of %([Book]Sheet,column,row[,format]); evaluated against the host.
    WorksheetCell,
}

impl StrFn {
    /// `(fewest, most)` arguments.
    pub(crate) fn arity(self) -> (usize, usize) {
        match self {
            StrFn::Left | StrFn::Right | StrFn::Exact => (2, 2),
            StrFn::Mid | StrFn::Find | StrFn::Search | StrFn::Compare => (2, 3),
            StrFn::Len | StrFn::Upper | StrFn::Lower | StrFn::Char | StrFn::Code => (1, 1),
            StrFn::Trim | StrFn::Value => (1, 2),
            StrFn::Replace => (4, 4),
            StrFn::Substitute => (3, 4),
            StrFn::Text | StrFn::Format => (1, 2),
            StrFn::WorksheetCell => (2, 3),
            StrFn::NumExtract | StrFn::NumBreak => (1, 3),
            StrFn::Token => (2, 2),
            StrFn::Conv(c) => c.arity(),
            StrFn::Date(d) => d.arity(),
            StrFn::Match(m) => m.arity(),
        }
    }
}

impl StrFn {
    /// Whether the result is a text (else a number).
    pub(crate) fn returns_text(self) -> bool {
        match self {
            StrFn::Conv(c) => c.returns_text(),
            StrFn::Date(d) => d.returns_text(),
            StrFn::Match(m) => m.returns_text(),
            StrFn::Len
            | StrFn::Find
            | StrFn::Search
            | StrFn::Compare
            | StrFn::Exact
            | StrFn::Value
            | StrFn::Code
            | StrFn::NumBreak => false,
            _ => true,
        }
    }

    /// Whether argument `i` is read as text (a bare column is its text) rather than as a number.
    /// `text(col(A), fmt)` formats the number of the cell, as Origin does.
    pub(crate) fn text_arg(self, i: usize) -> bool {
        match self {
            StrFn::Text | StrFn::Format => i > 0,
            StrFn::Char => false,
            StrFn::Conv(c) => c.text_arg(i),
            StrFn::Date(d) => d.text_arg(i),
            StrFn::Match(m) => m.text_arg(i),
            StrFn::Trim | StrFn::Value => i == 0,
            StrFn::Left | StrFn::Right | StrFn::Mid => i == 0,
            StrFn::Replace => i == 0 || i == 3,
            StrFn::Substitute => i < 3,
            StrFn::Find | StrFn::Search | StrFn::Compare => i <= 1,
            StrFn::NumExtract | StrFn::NumBreak | StrFn::Token => i == 0,
            _ => true,
        }
    }
}

fn count(v: &Value) -> f64 {
    v.number()
}

/// Whole number of characters from a count argument; negative or missing counts are zero.
fn chars_of(n: f64) -> usize {
    if n.is_nan() { 0 } else { n.round().clamp(0.0, 1.0e9) as usize }
}

/// A 1-based start position; anything below 1 counts as 1 (Origin: `mid(s,0,3)` is `mid(s,1,3)`).
fn start_of(n: f64) -> usize {
    if n.is_nan() { 1 } else { n.round().clamp(1.0, 1.0e9) as usize }
}

/// Which characters of `s` belong to a number (T265): the digits, and the decimal separator when it
/// stands between two digits. The separator is the period, or the comma when `comma` is set (Origin's
/// `decimal` argument: the separator opposite to the system's, which is the period for Argos).
fn numeric_mask(s: &[char], comma: bool) -> Vec<bool> {
    let sep = if comma { ',' } else { '.' };
    (0..s.len())
        .map(|i| {
            s[i].is_ascii_digit()
                || (s[i] == sep && i > 0 && i + 1 < s.len() && s[i - 1].is_ascii_digit() && s[i + 1].is_ascii_digit())
        })
        .collect()
}

/// The words of `s` for `token(s, n)`: its runs of letters and digits, in order.
pub fn tokens(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).collect()
}

/// `token(s, n)`: word `n` of `s` (1 the first, -1 the last), or empty text.
pub fn token(s: &str, n: f64) -> String {
    let words = tokens(s);
    if !n.is_finite() || n.fract() != 0.0 || n == 0.0 || n.abs() > words.len() as f64 {
        return String::new();
    }
    let k = n.abs() as usize;
    let at = if n > 0.0 { k - 1 } else { words.len() - k };
    words[at].to_string()
}

/// `NumExtract(s, count, decimal)`: the `count`-th run of number characters (1 the first, the
/// default; 0 the last), as text; empty text when there is no such run. A `-` is not a sign.
fn num_extract(s: &str, count: f64, comma: bool) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mask = numeric_mask(&chars, comma);
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (i, &m) in mask.iter().enumerate() {
        if m {
            match runs.last_mut() {
                Some(r) if r.1 == i => r.1 = i + 1,
                _ => runs.push((i, i + 1)),
            }
        }
    }
    let pick = if count.is_nan() { 1.0 } else { count.round() };
    let run = if pick == 0.0 {
        runs.last()
    } else if pick >= 1.0 && pick <= runs.len() as f64 {
        runs.get(pick as usize - 1)
    } else {
        None
    };
    run.map_or_else(String::new, |&(a, b)| chars[a..b].iter().collect())
}

/// `NumBreak(s, offset, decimal)`: from the 1-based `offset` (default 1), the 1-based position of
/// the first character whose kind (number or not) differs from the character at `offset`; 0 when
/// the kind does not change before the end, or when `offset` is past the end.
fn num_break(s: &str, offset: f64, comma: bool) -> f64 {
    let chars: Vec<char> = s.chars().collect();
    let mask = numeric_mask(&chars, comma);
    let start = start_of(offset) - 1;
    let Some(&kind) = mask.get(start) else { return 0.0 };
    mask[start..].iter().position(|&m| m != kind).map_or(0.0, |k| (start + k + 1) as f64)
}

/// Applies a string function to already evaluated arguments.
pub(crate) fn apply(f: StrFn, args: Vec<Value>) -> Value {
    let flag = |v: Option<&Value>, default: bool| v.map_or(default, |v| v.number() != 0.0 && !v.number().is_nan());
    match f {
        StrFn::Conv(c) => convert::apply(c, &args),
        StrFn::Date(d) => d.apply(&args),
        StrFn::Match(m) => m.apply(&args),
        StrFn::Char => {
            // Origin drops the fraction (measured: `char(66.5)` is B). The documented range is
            // 1..65535; other numbers and lone surrogate code points give empty text.
            let n = args[0].number().trunc();
            // `char(0)`, also of a missing value, is the character that ends a text (measured: `char(col(D))$+"x"`
            // is empty on a row without D).
            if n == 0.0 || n.is_nan() {
                return Value::Text("\0".into());
            }
            let ch = if (1.0..=65535.0).contains(&n) { char::from_u32(n as u32) } else { None };
            Value::Text(ch.map_or_else(String::new, |c| c.to_string()))
        }
        StrFn::Text | StrFn::Format => {
            let fmt = args.get(1).map(|v| v.clone().into_text());
            match &args[0] {
                Value::Text(s) => Value::Text(s.clone()),
                Value::Num(x) => Value::Text(format_number(*x, fmt.as_deref().unwrap_or("*"))),
            }
        }
        // The second argument, `decimal`, is the current help's; see `value_of`.
        StrFn::Value => match &args[0] {
            Value::Num(x) => Value::Num(*x),
            Value::Text(s) => Value::Num(value_of(s, args.get(1).map(|_| flag(args.get(1), false)))),
        },
        _ => {
            let mut it = args.into_iter();
            let s_val = it.next().unwrap_or(Value::Num(NA));
            let rest: Vec<Value> = it.collect();
            let s = s_val.into_text();
            let text_arg = |i: usize| rest.get(i).cloned().map(Value::into_text).unwrap_or_default();
            match f {
                StrFn::Left => Value::Text(s.chars().take(chars_of(count(&rest[0]))).collect()),
                StrFn::Right => {
                    let n = chars_of(count(&rest[0]));
                    let len = s.chars().count();
                    Value::Text(s.chars().skip(len.saturating_sub(n)).collect())
                }
                StrFn::Mid => {
                    let start = start_of(count(&rest[0]));
                    let it = s.chars().skip(start - 1);
                    // A negative count is the rest of the text, as no count (measured).
                    Value::Text(match rest.get(1).map(count) {
                        Some(n) if n.round() < 0.0 => it.collect(),
                        Some(n) => it.take(chars_of(n)).collect(),
                        None => it.collect(),
                    })
                }
                StrFn::Len => Value::Num(s.chars().count() as f64),
                StrFn::Code => Value::Num(s.chars().next().map_or(0, u32::from) as f64),
                // One character for one, as Origin: the sharp s and the micro sign stay (measured).
                StrFn::Upper => Value::Text(s.chars().map(upper_char).collect()),
                StrFn::Lower => Value::Text(s.to_lowercase()),
                // OriginLab's page: n = 0 leaves one space between words, n = 1 takes all of them out.
                StrFn::Trim => {
                    let all = flag(rest.first(), false);
                    let mut out = String::with_capacity(s.len());
                    for c in s.trim().chars() {
                        if c != ' ' || !all && !out.ends_with(' ') {
                            out.push(c);
                        }
                    }
                    Value::Text(out)
                }
                StrFn::Find | StrFn::Search => {
                    let (hay, needle) = if f == StrFn::Search {
                        (s.to_lowercase(), text_arg(0).to_lowercase())
                    } else {
                        (s, text_arg(0))
                    };
                    // A start below 1 or a missing one finds nothing (measured).
                    let start = rest.get(1).map_or(1.0, |v| count(v).round());
                    if !(1.0..=1.0e9).contains(&start) {
                        return Value::Num(-1.0);
                    }
                    let start = start as usize;
                    let from: usize = hay.chars().take(start - 1).map(char::len_utf8).sum();
                    Value::Num(match hay.get(from..).and_then(|t| t.find(&needle)) {
                        Some(byte) => (hay[..from + byte].chars().count() + 1) as f64,
                        None => -1.0,
                    })
                }
                StrFn::Replace => {
                    // Origin (measured): position and length round, missing reads 0; no length, a
                    // negative position or one past the end gives empty text; position 0 changes nothing.
                    let whole = |v: &Value| if v.number().is_nan() { 0.0 } else { v.number().round() };
                    let (pos, len) = (whole(&rest[0]), whole(&rest[1]));
                    let new = text_arg(2);
                    if len < 1.0 || pos < 0.0 || pos > s.chars().count() as f64 {
                        return Value::Text(String::new());
                    }
                    if pos == 0.0 {
                        return Value::Text(s);
                    }
                    let (pos, len) = (pos as usize, chars_of(len));
                    let head: String = s.chars().take(pos - 1).collect();
                    let tail: String = s.chars().skip(pos - 1 + len).collect();
                    Value::Text(format!("{head}{new}{tail}"))
                }
                StrFn::Substitute => {
                    // Origin's order is (within, replacement, search, occurrence), not
                    // (within, search, replacement). Zero or no occurrence replaces all.
                    let new = text_arg(0);
                    let find = text_arg(1);
                    // The occurrence rounds and a missing one is 0; a negative one changes nothing
                    // (measured). An empty search text leaves the text rather than inserting.
                    let n = rest.get(2).map_or(0.0, Value::number);
                    let n = if n.is_nan() { 0.0 } else { n.round() };
                    if find.is_empty() || n < 0.0 {
                        return Value::Text(s);
                    }
                    if n == 0.0 {
                        return Value::Text(s.replace(&find, &new));
                    }
                    let at = s.match_indices(&find).nth(n as usize - 1).map(|(at, _)| at);
                    let mut s = s;
                    if let Some(at) = at {
                        s.replace_range(at..at + find.len(), &new);
                    }
                    Value::Text(s)
                }
                // Origin: 1 when the texts are equal, else 0; the third argument says whether the
                // case matters (default: it does).
                StrFn::Compare => {
                    let case = flag(rest.get(1), true);
                    let other = text_arg(0);
                    Value::Num(f64::from(if case { s == other } else { s.to_lowercase() == other.to_lowercase() }))
                }
                StrFn::Exact => Value::Num(f64::from(s == text_arg(0))),
                StrFn::Token => Value::Text(token(&s, rest.first().map_or(1.0, Value::number))),
                StrFn::NumExtract => {
                    Value::Text(num_extract(&s, rest.first().map_or(1.0, Value::number), flag(rest.get(1), false)))
                }
                StrFn::NumBreak => {
                    Value::Num(num_break(&s, rest.first().map_or(1.0, Value::number), flag(rest.get(1), false)))
                }
                StrFn::Text
                | StrFn::Format
                | StrFn::Value
                | StrFn::Char
                | StrFn::Conv(_)
                | StrFn::Date(_)
                | StrFn::Match(_)
                | StrFn::WorksheetCell => {
                    unreachable!("handled above or by the worksheet evaluator")
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Numbers as text
// ---------------------------------------------------------------------------------------------

/// Upper case of one character; a character whose upper case is several stays.
fn upper_char(c: char) -> char {
    let mut up = c.to_uppercase();
    match (up.next(), up.next()) {
        (Some(u), None) if c != '\u{b5}' => u,
        _ => c,
    }
}

/// `a` rounded to `n` significant digits as `*n` and the scientific forms write it (measured): half up
/// on its first 17 significant digits, so that 4.35 (stored below) keeps 4.3 and 12345 goes to 12350.
fn half_up_17(a: f64, n: usize) -> f64 {
    let n = n.clamp(1, 16);
    let (e, digits) = sci_parts(a, 17);
    let kept: u64 = digits[..n].parse().unwrap_or(0);
    let up = digits.as_bytes().get(n).is_some_and(|d| *d >= b'5');
    format!("{}e{}", kept + u64::from(up), e - n as i32 + 1).parse().unwrap_or(a)
}

/// The exponent Origin chooses the number of decimals by: the logarithm in single precision, so that
/// 999.99996 counts as 1000 (measured).
fn single_exp10(a: f64) -> i32 {
    (a.log10() as f32).floor() as i32
}

/// `a` rounded to `decimals` places as `.n` writes it (measured): first to `kept` significant digits
/// (15), then half up on those decimal digits, so that 1.015 (stored a little below) gives 1.02.
fn digits_half_up(a: f64, decimals: usize, kept: usize) -> String {
    let (e, digits) = sci_parts(a, kept);
    // The digits as one whole number of units of 10^-decimals.
    let keep = e + 1 + decimals as i32;
    let mut units: Vec<u8> = digits.bytes().map(|b| b - b'0').collect();
    let up = usize::try_from(keep).ok().and_then(|k| units.get(k)).is_some_and(|&d| d >= 5);
    units.resize(keep.max(0) as usize, 0);
    if up {
        let mut k = units.len();
        loop {
            if k == 0 {
                units.insert(0, 1);
                break;
            }
            k -= 1;
            if units[k] == 9 {
                units[k] = 0;
            } else {
                units[k] += 1;
                break;
            }
        }
    }
    while units.len() < decimals + 1 {
        units.insert(0, 0);
    }
    let mut out: String = units.iter().map(|d| char::from(b'0' + d)).collect();
    if decimals > 0 {
        out.insert(out.len() - decimals, '.');
    }
    out
}

/// Decimal exponent of a positive number and its digits after rounding to `n` significant digits.
fn sci_parts(a: f64, n: usize) -> (i32, String) {
    let s = format!("{:.*e}", n.saturating_sub(1), a);
    let (mant, exp) = s.split_once('e').unwrap_or((&s, "0"));
    (exp.parse().unwrap_or(0), mant.replace('.', ""))
}

fn sci_text(neg: bool, a: f64, decimals: usize, plain: bool) -> String {
    // Halves go up (measured: `*4` of 12345 is 1.235E+04), which `{:e}` alone would not do.
    let a = if a > 0.0 { half_up_17(a, decimals + 1) } else { a };
    let (e, digits) = sci_parts(a, decimals + 1);
    let digits = if plain { digits.trim_end_matches('0').to_string() } else { digits };
    let digits = if digits.is_empty() { "0".to_string() } else { digits };
    let mant = if digits.len() > 1 { format!("{}.{}", &digits[..1], &digits[1..]) } else { digits };
    let sign = if neg { "-" } else { "" };
    if plain {
        format!("{sign}{mant}E{e}")
    } else {
        format!("{sign}{mant}E{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
    }
}

/// Fixed or scientific: fixed for exponents -3 to `n - 1`, and for exactly `10^n` (measured: with
/// `*2`, 100 is `100` and 500 is `5.0E+02`).
fn is_fixed(a: f64, e: i32, n: usize) -> bool {
    (-3..n as i32).contains(&e) || a == 10f64.powi(n as i32)
}

fn round_sig(a: f64, n: usize) -> f64 {
    format!("{:.*e}", n.saturating_sub(1), a).parse().unwrap_or(a)
}

/// `text(x)` and `text(x, "*")`: up to five decimals (six digits in scientific form), `--` for a
/// missing value.
pub(crate) fn format_general(x: f64) -> String {
    if x.is_nan() {
        return "--".into();
    }
    if x.is_infinite() {
        return if x < 0.0 { "-inf" } else { "inf" }.into();
    }
    if x == 0.0 {
        return "0".into();
    }
    let (neg, a) = (x < 0.0, x.abs());
    let (e, _) = sci_parts(a, 15);
    if is_fixed(a, e, 6) {
        // Up to five decimals, trailing zeros dropped.
        let text = format!("{:.5}", half_up_17(a, usize::try_from(e + 6).unwrap_or(1)));
        let text = text.trim_end_matches('0').trim_end_matches('.');
        format!("{}{text}", if neg { "-" } else { "" })
    } else {
        sci_text(neg, a, 5, true)
    }
}

/// A number written by one of Origin's format codes: `*` (general), `*n` (n significant digits),
/// `.n` (n decimals), `E*n` (engineering notation with a unit prefix), empty (the default @SD
/// precision of 14 significant digits), or a custom format (`crate::numfmt`). A string that is none
/// of these is written itself, and `%` alone reads as the empty code (both measured).
pub(crate) fn format_number(x: f64, fmt: &str) -> String {
    if x.is_nan() {
        return "--".into();
    }
    if x.is_infinite() {
        return format_general(x);
    }
    if fmt.is_empty() || fmt.trim() == "%" {
        return format_precision(x, 14);
    }
    // Quoted prefixes and suffixes and the sign flags belong to the custom formats.
    if fmt.contains('"') || fmt.trim_start().starts_with(['-', '+']) {
        return custom(x, fmt);
    }
    let fmt = fmt.trim();
    let (neg, a) = (x < 0.0, x.abs());
    let sign = if neg { "-" } else { "" };
    let number = |s: &str| s.parse::<usize>().ok().filter(|n| (1..=15).contains(n));
    if fmt == "E*" {
        return engineering(neg, a, None);
    }
    if let Some(n) = fmt.strip_prefix("E*").and_then(number) {
        return engineering(neg, a, Some(n));
    }
    // `*n` may be followed by more: a second `*` drops trailing zeros, anything else is ignored.
    let star = fmt.strip_prefix('*').map(|s| s.split_at(s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len())));
    if let Some((digits, rest)) = star
        && let Some(n) = number(digits)
    {
        let trimmed = rest.starts_with('*');
        if a == 0.0 {
            return if trimmed || n == 1 { "0".into() } else { format!("0.{}", "0".repeat(n - 1)) };
        }
        let (e, _) = sci_parts(a, 17);
        return if is_fixed(a, e, n) {
            // Rounded to n digits, then written with the decimals the single-precision exponent leaves.
            let value = half_up_17(a, n);
            let decimals = (n as i32 - 1 - single_exp10(a)).max(0) as usize;
            let text = format!("{value:.decimals$}");
            let text =
                if trimmed && text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
            format!("{sign}{text}")
        } else {
            sci_text(neg, a, n - 1, trimmed)
        };
    }
    // A bare `.` is `.0`.
    let dot = fmt.strip_prefix('.').and_then(|s| if s.is_empty() { Some(0) } else { s.parse::<usize>().ok() });
    if let Some(n) = dot.filter(|n| *n <= 15) {
        if a == 0.0 {
            return format!("{:.*}", n, 0.0);
        }
        // Fifteen decimals show 17 significant digits, fewer round the value at 15 first (measured).
        let kept = if n == 15 { 17 } else { 15 };
        let (e, _) = sci_parts(a, 15);
        return if is_fixed(a, e, 6) {
            format!("{sign}{}", digits_half_up(a, n, kept))
        } else {
            sci_text(neg, round_sig(a, kept), n, false)
        };
    }
    // `*0`, `*16` and the like: up to five decimals, or six digits in scientific form (measured).
    if let Some((digits, _)) = star
        && let Ok(n) = digits.parse::<usize>()
    {
        if a == 0.0 {
            return "0".into();
        }
        let (e, _) = sci_parts(a, 15);
        return if is_fixed(a, e, n.min(300)) {
            let text = format!("{:.5}", half_up_17(a, usize::try_from(e + 6).unwrap_or(1)));
            format!("{sign}{}", text.trim_end_matches('0').trim_end_matches('.'))
        } else {
            sci_text(neg, a, 5, false)
        };
    }
    custom(x, fmt)
}

/// A custom format, or the string itself when it is none.
fn custom(x: f64, fmt: &str) -> String {
    match crate::numfmt::parse(fmt) {
        Ok(f) => f.format(x, crate::numfmt::Rules::Text),
        // A digit code beyond what is read (`.20`) keeps the general form.
        Err(_) if fmt.trim_start().starts_with(['*', '.']) => format_general(x),
        Err(_) => fmt.to_string(),
    }
}

/// Default precision without fractional trailing zeros: Text/Format use 14, worksheet
/// substitution uses 15. Both choose small scientific notation before rounding to 0.001.
pub(crate) fn format_precision(x: f64, digits: usize) -> String {
    if !x.is_finite() {
        return format_general(x);
    }
    let formatted = if x != 0.0 && x.abs() < 0.001 {
        sci_text(x < 0.0, x.abs(), digits - 1, true)
    } else {
        format_number(x, &format!("*{digits}"))
    };
    let (mantissa, exponent) = formatted.split_once('E').map_or((formatted.as_str(), None), |(m, e)| (m, Some(e)));
    let mantissa = if mantissa.contains('.') { mantissa.trim_end_matches('0').trim_end_matches('.') } else { mantissa };
    exponent.map_or_else(|| mantissa.to_string(), |e| format!("{mantissa}E{}", e.parse::<i32>().unwrap_or(0)))
}

/// `E*n`, and `E*` (`digits` is `None`): a number times a unit prefix from `a` (1e-18) to `E` (1e18), and past
/// them times a power of 1000 written as `e-21` (measured from 1e-33 to 1e33 and at 1e-300 and 1e300).
fn engineering(neg: bool, a: f64, digits: Option<usize>) -> String {
    let sign = if neg { "-" } else { "" };
    if a == 0.0 {
        return format!("{:.*}", digits.map_or(0, |n| n - 1), 0.0);
    }
    // The unit is chosen by the single-precision exponent, and the number before it is written as `*n`
    // or `*` writes it (measured: `E*2` of 125 is 1.3E+02).
    let scale = single_exp10(a).div_euclid(3) * 3;
    let prefix = match scale {
        -18 => "a",
        -15 => "f",
        -12 => "p",
        -9 => "n",
        -6 => "\u{b5}",
        -3 => "m",
        0 => "",
        3 => "k",
        6 => "M",
        9 => "G",
        12 => "T",
        15 => "P",
        18 => "E",
        _ => &format!("e{scale}"),
    };
    // Parsed, not computed with `powi`, whose rounding differs between machines: 1e300 / 10f64.powi(300) can be
    // just below 1 and be written with a digit too many.
    let reduced = a / format!("1e{scale}").parse::<f64>().expect("decimal power of ten");
    let mantissa = match digits {
        Some(n) => format_number(reduced, &format!("*{n}")),
        None => format_general(reduced),
    };
    format!("{sign}{mantissa}{prefix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_form_matches_origin() {
        let cases = [
            (3.14259265, "3.14259"),
            (1234.5678, "1234.5678"),
            (12.3456789, "12.34568"),
            (0.00123456789, "0.00123"),
            (123456.789, "123456.789"),
            (0.001234, "0.00123"),
            (0.01234, "0.01234"),
            (0.000123456, "1.23456E-4"),
            (12345.0, "12345"),
            (123456.0, "123456"),
            (1234567.0, "1.23457E6"),
            (100000.5, "100000.5"),
            (1e6, "1000000"),
            (1e9, "1E9"),
            (1e15, "1E15"),
            (123456789012.0, "1.23457E11"),
            (1e-5, "1E-5"),
            (-0.5, "-0.5"),
            (100.0, "100"),
            (0.0, "0"),
            (-42.0, "-42"),
            (999.5, "999.5"),
        ];
        for (x, want) in cases {
            assert_eq!(format_general(x), want, "{x}");
        }
        assert_eq!(format_general(f64::NAN), "--");
    }
}
