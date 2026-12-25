//! String search and test functions after OriginLab's function reference (T809), and the number that
//! `value` reads from a text. The specification is `docs/spec/expression-language.md`, section 3.3.

use crate::funcs::{Func, NA};
use crate::text::{StrFn, Value};

pub(crate) static TABLE: &[(&str, Func)] = &[
    ("between", Func::Str(StrFn::Match(MatchFn::Between))),
    ("comparenocase", Func::Str(StrFn::Match(MatchFn::CompareNoCase))),
    ("findoneof", Func::Str(StrFn::Match(MatchFn::FindOneOf))),
    ("getat", Func::Str(StrFn::Match(MatchFn::GetAt))),
    ("gettoken", Func::Str(StrFn::Match(MatchFn::GetToken))),
    ("matchbegin", Func::Str(StrFn::Match(MatchFn::MatchBegin))),
    ("matchend", Func::Str(StrFn::Match(MatchFn::MatchEnd))),
    ("spanincluding", Func::Str(StrFn::Match(MatchFn::SpanIncluding))),
    ("spanexcluding", Func::Str(StrFn::Match(MatchFn::SpanExcluding))),
    ("stripleading", Func::Str(StrFn::Match(MatchFn::StripLeading))),
    ("numbervalue", Func::Str(StrFn::Match(MatchFn::NumberValue))),
    ("isempty", Func::Str(StrFn::Match(MatchFn::IsEmpty))),
    ("istext", Func::Str(StrFn::Match(MatchFn::IsText))),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MatchFn {
    Between,
    CompareNoCase,
    FindOneOf,
    GetAt,
    GetToken,
    MatchBegin,
    MatchEnd,
    SpanIncluding,
    SpanExcluding,
    StripLeading,
    NumberValue,
    IsEmpty,
    IsText,
}

impl MatchFn {
    pub(crate) fn arity(self) -> (usize, usize) {
        match self {
            MatchFn::StripLeading | MatchFn::IsEmpty | MatchFn::IsText => (1, 1),
            MatchFn::CompareNoCase
            | MatchFn::FindOneOf
            | MatchFn::GetAt
            | MatchFn::SpanIncluding
            | MatchFn::SpanExcluding => (2, 2),
            MatchFn::Between | MatchFn::GetToken => (3, 3),
            MatchFn::NumberValue => (1, 3),
            MatchFn::MatchBegin | MatchFn::MatchEnd => (2, 4),
        }
    }

    pub(crate) fn returns_text(self) -> bool {
        matches!(
            self,
            MatchFn::Between
                | MatchFn::GetToken
                | MatchFn::SpanIncluding
                | MatchFn::SpanExcluding
                | MatchFn::StripLeading
        )
    }

    pub(crate) fn text_arg(self, i: usize) -> bool {
        match self {
            MatchFn::GetAt => i == 0,
            MatchFn::GetToken => i != 1,
            MatchFn::MatchBegin | MatchFn::MatchEnd => i <= 1,
            _ => true,
        }
    }

    pub(crate) fn apply(self, args: &[Value]) -> Value {
        let text = |i: usize| args.get(i).cloned().map(Value::into_text).unwrap_or_default();
        let num = |i: usize, default: f64| args.get(i).map_or(default, Value::number);
        let s = text(0);
        match self {
            MatchFn::Between => Value::Text(between(&s, &text(1), &text(2))),
            MatchFn::CompareNoCase => Value::Num(match s.to_lowercase().cmp(&text(1).to_lowercase()) {
                std::cmp::Ordering::Less => -1.0,
                std::cmp::Ordering::Equal => 0.0,
                std::cmp::Ordering::Greater => 1.0,
            }),
            MatchFn::FindOneOf => {
                let find = text(1);
                Value::Num(s.chars().position(|c| find.contains(c)).map_or(0.0, |k| (k + 1) as f64))
            }
            MatchFn::GetAt => {
                let k = num(1, NA).round();
                let c = (k >= 1.0).then(|| s.chars().nth(k as usize - 1)).flatten();
                Value::Num(c.map_or(NA, |c| f64::from(u32::from(c))))
            }
            MatchFn::GetToken => {
                // The delimiter is a character, or its code as a number.
                let delimiter = match args.get(2) {
                    Some(Value::Num(code)) => char::from_u32(code.round().max(0.0) as u32),
                    _ => text(2).chars().next(),
                };
                let n = num(1, NA).round();
                let token = delimiter.filter(|_| n >= 1.0).and_then(|d| s.split(d).nth(n as usize - 1));
                Value::Text(token.unwrap_or_default().to_string())
            }
            MatchFn::MatchBegin | MatchFn::MatchEnd => {
                let case = num(3, 0.0);
                let case = case != 0.0 && !case.is_nan();
                let start = num(2, 1.0).round();
                let found = (start >= 1.0).then(|| wildcard(&s, &text(1), start as usize, case)).flatten();
                Value::Num(found.map_or(
                    -1.0,
                    |(first, last)| {
                        if self == MatchFn::MatchBegin { first as f64 } else { last as f64 }
                    },
                ))
            }
            MatchFn::SpanIncluding => {
                let set = text(1);
                Value::Text(s.chars().take_while(|&c| set.contains(c)).collect())
            }
            MatchFn::SpanExcluding => {
                let set = text(1);
                Value::Text(s.chars().take_while(|&c| !set.contains(c)).collect())
            }
            MatchFn::StripLeading => Value::Text(strip_leading(&s).to_string()),
            MatchFn::NumberValue => match &args[0] {
                Value::Num(x) => Value::Num(*x),
                Value::Text(s) => {
                    let decimal = args.get(1).map_or(Some('.'), |_| text(1).chars().next());
                    let group = args
                        .get(2)
                        .map_or_else(|| Some(if decimal == Some(',') { '.' } else { ',' }), |_| text(2).chars().next());
                    Value::Num(number_value(s, decimal, group))
                }
            },
            // A missing number cannot be told from an empty cell, so both are empty and neither is a number.
            MatchFn::IsEmpty => Value::Num(f64::from(match &args[0] {
                Value::Num(x) => x.is_nan(),
                Value::Text(s) => s.is_empty(),
            })),
            MatchFn::IsText => Value::Num(f64::from(match &args[0] {
                Value::Num(x) => x.is_nan(),
                Value::Text(s) => s.trim().parse::<f64>().ok().filter(|v| v.is_finite()).is_none(),
            })),
        }
    }
}

/// The text after the first `open` and before the next `close`; empty when either is absent.
fn between(s: &str, open: &str, close: &str) -> String {
    let inner = s.find(open).map(|at| &s[at + open.len()..]);
    inner.and_then(|rest| rest.find(close).map(|end| rest[..end].to_string())).unwrap_or_default()
}

/// The first match of a pattern with `*` and `?` in `within` from the 1-based `start`: the 1-based positions of
/// the first and the last character that a character of the pattern other than a wildcard stands on. Each `*`
/// takes as little as it can. A pattern of wildcards alone gives the ends of the match.
fn wildcard(within: &str, pattern: &str, start: usize, case: bool) -> Option<(usize, usize)> {
    let fold = |c: char| if case { c } else { c.to_lowercase().next().unwrap_or(c) };
    let text: Vec<char> = within.chars().map(fold).collect();
    let pat: Vec<char> = pattern.chars().map(fold).collect();
    if pat.is_empty() {
        return None;
    }
    // Long texts with many wildcards give up rather than take long.
    let mut work = 4_000_000usize;
    let mut at = vec![0; pat.len()];
    for from in start.saturating_sub(1)..text.len() {
        let (mut t, mut p) = (from, 0);
        // The last `*` and where it is to go on.
        let mut star: Option<(usize, usize)> = None;
        let found = loop {
            work = work.checked_sub(1)?;
            if p == pat.len() {
                break true;
            }
            if pat[p] == '*' {
                star = Some((p, t));
                at[p] = t;
                p += 1;
            } else if t < text.len() && (pat[p] == '?' || pat[p] == text[t]) {
                at[p] = t;
                p += 1;
                t += 1;
            } else {
                match star {
                    Some((sp, st)) if st < text.len() => {
                        star = Some((sp, st + 1));
                        (p, t) = (sp + 1, st + 1);
                    }
                    _ => break false,
                }
            }
        };
        if found {
            let literal = |k: &usize| !matches!(pat[*k], '*' | '?');
            let first = (0..pat.len()).find(literal).map_or(from, |k| at[k]);
            let last = (0..pat.len()).rev().find(literal).map_or(t.max(from + 1) - 1, |k| at[k]);
            return Some((first + 1, last + 1));
        }
    }
    None
}

/// The text without a leading list marker: a number, a single letter or a bullet, then white space, `)`, `.` or
/// `:`, and the white space after it. Without a marker the text stays.
fn strip_leading(s: &str) -> &str {
    let t = s.trim_start();
    let mut chars = t.chars();
    let Some(first) = chars.next() else { return s };
    let marker = if first.is_ascii_digit() {
        // `12` or `1.2.3`.
        let mut end = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
        while let Some(rest) = t[end..].strip_prefix('.') {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 {
                break;
            }
            end += 1 + digits;
        }
        end
    } else if first.is_alphabetic() {
        first.len_utf8()
    } else if "\u{2022}\u{25e6}\u{25aa}\u{2023}\u{b7}*-\u{2013}".contains(first) {
        if !chars.next().is_some_and(char::is_whitespace) {
            return s;
        }
        return t[first.len_utf8()..].trim_start();
    } else {
        return s;
    };
    match t[marker..].chars().next() {
        Some(c) if c.is_whitespace() => t[marker..].trim_start(),
        // `1- abc` (in the page's picture).
        Some('-') if first.is_ascii_digit() && t[marker + 1..].starts_with(char::is_whitespace) => {
            t[marker + 1..].trim_start()
        }
        // `1.5` and `e.g.` are no markers: a period or a colon must be followed by white space.
        Some(c @ ('.' | ':' | ')')) => {
            let rest = &t[marker + 1..];
            if c == ')' || rest.starts_with(char::is_whitespace) { rest.trim_start() } else { s }
        }
        _ => s,
    }
}

fn number_value(s: &str, decimal: Option<char>, group: Option<char>) -> f64 {
    let Some(decimal) = decimal else { return NA };
    let mut t: String = s.chars().filter(|&c| !c.is_whitespace() && (Some(c) != group || c == decimal)).collect();
    let mut scale = 1.0;
    while let Some(rest) = t.strip_suffix('%') {
        t.truncate(rest.len());
        scale *= 100.0;
    }
    if decimal != '.' {
        if t.contains('.') {
            return NA;
        }
        t = t.replace(decimal, ".");
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite()).map_or(NA, |v| v / scale)
}

/// The number `value(text[, decimal])` reads: a number that may be followed by `%` or by a unit prefix
/// (`2k`, `-1e3 m`; Origin 2016 gives -1 for the latter, measured). `decimal` 1: a comma is the decimal
/// separator and a period separates groups of digits; `decimal` 0: commas separate groups of digits. Without
/// `decimal` a comma makes the text no number (Origin 2016 gives a missing value for `1,234`). Empty text is 0.
pub(crate) fn value_of(s: &str, decimal: Option<bool>) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    let mut t = s.trim().to_string();
    let mut scale = 0i32;
    if let Some(rest) = t.strip_suffix('%') {
        t = rest.trim_end().to_string();
        scale = -2;
    } else if let Some(last) = t.chars().next_back() {
        let power = match last {
            'a' => -18,
            'f' => -15,
            'p' => -12,
            'n' => -9,
            'u' | '\u{b5}' | '\u{3bc}' => -6,
            'm' => -3,
            'k' => 3,
            'M' => 6,
            'G' => 9,
            'T' => 12,
            'P' => 15,
            'E' => 18,
            _ => 0,
        };
        if power != 0 {
            t.truncate(t.len() - last.len_utf8());
            t = t.trim_end().to_string();
            scale = power;
        }
    }
    if let Some(comma) = decimal {
        let (point, group) = if comma { (',', '.') } else { ('.', ',') };
        if t.contains(group) {
            if !grouped(&t, group, point) {
                return NA;
            }
            t = t.replace(group, "");
        }
        if comma {
            t = t.replace(',', ".");
        }
    }
    let Some(v) = t.parse::<f64>().ok().filter(|v| v.is_finite()) else { return NA };
    // By an exact power of ten, so that `-1e3 m` is -1.
    let power = 10f64.powi(scale.abs());
    let v = if scale < 0 { v / power } else { v * power };
    if v.is_finite() { v } else { NA }
}

/// Whether the digits before the decimal separator are in groups of three.
fn grouped(t: &str, group: char, point: char) -> bool {
    let whole = t.split(point).next().unwrap_or(t).trim_start_matches(['+', '-']);
    let mut groups = whole.split(group);
    let digits = |g: &str| g.bytes().all(|b| b.is_ascii_digit());
    groups.next().is_some_and(|g| (1..=3).contains(&g.len()) && digits(g))
        && groups.all(|g| g.len() == 3 && digits(g))
        && !t.split_once(point).is_some_and(|(_, after)| after.contains(group))
}
