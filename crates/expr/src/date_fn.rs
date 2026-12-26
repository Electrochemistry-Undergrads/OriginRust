//! Date and time functions after OriginLab's function reference (T809): parts of a date number, weeks,
//! differences, names, and dates as text. The specification is `docs/spec/expression-language.md`, section 3.3.
//!
//! A date number is the Julian day number (2458849 is 2020-01-01) plus the time of day as a fraction.
//! A number without a date gives -1 (the value Origin 2016 gives `year` and the other parts, T262); a text
//! that is not a date gives a missing value, an empty text for the functions that return text.

use crate::funcs::{self, Func, NA};
use crate::stats_fn::{ColumnFn, column_fn};
use crate::text::{StrFn, Value};

/// What a part of a date returns for a number without one.
const NO_DATE: f64 = -1.0;

pub(crate) static TABLE: &[(&str, Func)] = &[
    ("weekday", Func::Span(weekday, 1, 2)),
    ("hour", Func::Span(hour, 1, 2)),
    ("minute", Func::Span(minute, 1, 2)),
    ("second", Func::Span(second, 1, 3)),
    ("weeknum", Func::Span(weeknum, 1, 3)),
    ("quarter", Func::U(quarter)),
    ("unixtime", Func::Span(unixtime, 1, 3)),
    column_fn!("addday", ColumnFn::new(1, 1, &[0], |c, _| add_day(&c[0])).vector()),
    ("datepart", Func::Str(StrFn::Date(DateFn::Part))),
    ("datedif", Func::Str(StrFn::Date(DateFn::Dif))),
    ("monthname", Func::Str(StrFn::Date(DateFn::MonthName))),
    ("weekdayname", Func::Str(StrFn::Date(DateFn::WeekdayName))),
    ("yearname", Func::Str(StrFn::Date(DateFn::YearName))),
    ("date2str", Func::Str(StrFn::Date(DateFn::Date2str))),
    ("time2str", Func::Str(StrFn::Date(DateFn::Time2str))),
];

/// The date functions that take or give text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DateFn {
    /// `date(text[, format])`.
    Parse,
    /// `time(text[, format])`.
    ParseTime,
    Part,
    Dif,
    MonthName,
    WeekdayName,
    YearName,
    Date2str,
    Time2str,
}

impl DateFn {
    pub(crate) fn arity(self) -> (usize, usize) {
        match self {
            DateFn::Parse | DateFn::ParseTime | DateFn::MonthName | DateFn::YearName => (1, 2),
            DateFn::Part => (2, 3),
            DateFn::Dif => (3, 3),
            DateFn::WeekdayName => (1, 3),
            DateFn::Date2str | DateFn::Time2str => (2, 2),
        }
    }

    pub(crate) fn returns_text(self) -> bool {
        matches!(self, DateFn::MonthName | DateFn::WeekdayName | DateFn::YearName | DateFn::Date2str | DateFn::Time2str)
    }

    pub(crate) fn text_arg(self, i: usize) -> bool {
        match self {
            DateFn::Parse | DateFn::ParseTime => true,
            DateFn::Part => i == 0,
            DateFn::Dif => i == 2,
            DateFn::Date2str | DateFn::Time2str => i == 1,
            DateFn::MonthName | DateFn::WeekdayName | DateFn::YearName => false,
        }
    }

    pub(crate) fn apply(self, args: &[Value]) -> Value {
        let num = |i: usize, default: f64| args.get(i).map_or(default, Value::number);
        let text = |i: usize| args.get(i).cloned().map(Value::into_text).unwrap_or_default();
        match self {
            DateFn::Parse | DateFn::ParseTime => {
                // A number is not a date text (measured: `date(2020)` leaves the column empty).
                let Value::Text(s) = &args[0] else { return Value::Num(NA) };
                let format = args.get(1).map(|_| text(1));
                Value::Num(match self {
                    DateFn::Parse => parse_date(s, format.as_deref()),
                    _ => parse_time(s, format.as_deref()),
                })
            }
            DateFn::Part => Value::Num(date_part(&text(0), num(1, NA), num(2, 0.0))),
            DateFn::Dif => Value::Num(date_dif(num(0, NA), num(1, NA), &text(2))),
            DateFn::MonthName => Value::Text(month_name(num(0, NA), num(1, 3.0))),
            DateFn::WeekdayName => Value::Text(weekday_name(num(0, NA), num(1, 3.0), num(2, 3.0))),
            DateFn::YearName => Value::Text(year_name(num(0, NA), num(1, 1.0))),
            DateFn::Date2str | DateFn::Time2str => Value::Text(format_date(num(0, NA), &text(1))),
        }
    }
}

pub(crate) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// Sunday first.
pub(crate) const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// An option argument: the nearest whole number, or `None` outside `lo..=hi`.
fn option(v: f64, lo: i64, hi: i64) -> Option<i64> {
    let r = v.round();
    (r >= lo as f64 && r <= hi as f64).then_some(r as i64)
}

/// The day of a date number, counted from 1970-01-01.
fn day_number(v: f64) -> Option<i64> {
    funcs::civil_of(v)?;
    Some((v - funcs::UNIX_EPOCH_VALUE).floor() as i64)
}

/// 0 = Sunday, of a day counted from 1970-01-01 (a Thursday).
fn sunday_index(day: i64) -> i64 {
    (day + 4).rem_euclid(7)
}

/// `weekday(d[, n])`: n = 0 Sunday 0 to 6 (default), 1 Sunday 1 to 7, 2 Monday 0 to 6, 3 Monday 1 to 7.
/// Origin 2016 gives the n = 1 form too (measured).
fn weekday(a: &[f64]) -> f64 {
    let Some(n) = option(a.get(1).copied().unwrap_or(0.0), 0, 3) else { return NA };
    day_number(a[0]).map_or(NO_DATE, |day| weekday_in(sunday_index(day), n) as f64)
}

/// A Sunday-based day index in numbering `n` of `weekday`.
fn weekday_in(sunday: i64, n: i64) -> i64 {
    match n {
        0 => sunday,
        1 => sunday + 1,
        2 => (sunday + 6) % 7,
        _ => (sunday + 6) % 7 + 1,
    }
}

/// The milliseconds of a duration in days, for the `elapsed` argument. A negative one has none (Argos's choice).
fn elapsed_millis(v: f64) -> Option<i64> {
    (0.0..=1.0e10).contains(&v).then(|| (v * 86_400_000.0).round() as i64)
}

fn elapsed(a: &[f64], i: usize) -> bool {
    a.get(i).is_some_and(|&e| funcs::truthy(e))
}

fn hour(a: &[f64]) -> f64 {
    if elapsed(a, 1) {
        return elapsed_millis(a[0]).map_or(NO_DATE, |ms| (ms / 3_600_000) as f64);
    }
    funcs::day_millis(a[0]).map_or(NO_DATE, |ms| (ms / 3_600_000) as f64)
}

fn minute(a: &[f64]) -> f64 {
    if elapsed(a, 1) {
        return elapsed_millis(a[0]).map_or(NO_DATE, |ms| (ms / 60_000) as f64);
    }
    funcs::day_millis(a[0]).map_or(NO_DATE, |ms| (ms / 60_000 % 60) as f64)
}

/// `second(d[, n[, elapsed]])`: n = 1 (default) to the millisecond, n = 0 with all its digits.
fn second(a: &[f64]) -> f64 {
    let Some(n) = option(a.get(1).copied().unwrap_or(1.0), 0, 1) else { return NA };
    let v = a[0];
    if elapsed(a, 2) {
        return elapsed_millis(v).map_or(NO_DATE, |ms| if n == 1 { ms as f64 / 1000.0 } else { v * 86_400.0 });
    }
    let Some(ms) = funcs::day_millis(v) else { return NO_DATE };
    if n == 1 {
        return (ms % 60_000) as f64 / 1000.0;
    }
    funcs::day_seconds(v).map_or(NO_DATE, |s| s.rem_euclid(60.0))
}

/// The week of the year of a day. `monday`: weeks start on Monday (else Sunday). `iso`: the first week is the
/// first with four days of the new year (else the week of 1 January).
fn week_of(day: i64, monday: bool, iso: bool) -> i64 {
    // Days since the start of the week.
    let into = |d: i64| (sunday_index(d) - i64::from(monday)).rem_euclid(7);
    let (y, _, _) = funcs::civil_from_days(day);
    if iso {
        // The week belongs to the year of its fourth day.
        let fourth = day - into(day) + 3;
        let (year, _, _) = funcs::civil_from_days(fourth);
        (fourth - funcs::days_from_civil(year, 1, 1)) / 7 + 1
    } else {
        let first = funcs::days_from_civil(y, 1, 1);
        (day - first + into(first)) / 7 + 1
    }
}

/// `weeknum(d[, n1, n2])`: n1 = 1 weeks start on Sunday (default), 2 on Monday; n2 = 1 the week of 1 January
/// is week 1 (default), 2 the first week with four days of the year (ISO 8601 with n1 = 2).
fn weeknum(a: &[f64]) -> f64 {
    let n1 = option(a.get(1).copied().unwrap_or(1.0), 1, 2);
    let n2 = option(a.get(2).copied().unwrap_or(1.0), 1, 2);
    let (Some(n1), Some(n2)) = (n1, n2) else { return NA };
    day_number(a[0]).map_or(NO_DATE, |day| week_of(day, n1 == 2, n2 == 2) as f64)
}

fn quarter(v: f64) -> f64 {
    funcs::civil_of(v).map_or(NO_DATE, |(_, m, _)| ((m - 1) / 3 + 1) as f64)
}

/// `unixtime(d1[, offset, n])`: seconds since 1970 to a date number (n = 0), or back (n = 1). The offset is the
/// time zone in hours east of UTC: the date number is local time.
fn unixtime(a: &[f64]) -> f64 {
    let offset = a.get(1).copied().unwrap_or(0.0);
    let Some(n) = option(a.get(2).copied().unwrap_or(0.0), 0, 1) else { return NA };
    if n == 0 {
        funcs::UNIX_EPOCH_VALUE + (a[0] + offset * 3600.0) / 86_400.0
    } else {
        (a[0] - funcs::UNIX_EPOCH_VALUE) * 86_400.0 - offset * 3600.0
    }
}

/// `addday(times)`: a column of times of day that starts again after 24 hours, with the days added: each time that
/// is smaller than the one before it starts the next day. Missing values stay and are passed over.
fn add_day(times: &[f64]) -> Vec<f64> {
    let mut days = 0.0;
    let mut last = NA;
    times
        .iter()
        .map(|&t| {
            if t < last {
                days += 1.0;
            }
            if !t.is_nan() {
                last = t;
            }
            t + days
        })
        .collect()
}

/// `datepart(part, d[, n])`. `n` (only `w` and `ww`) is the start of the week as in `weekday`; 4 (only `ww`)
/// is the ISO week.
fn date_part(part: &str, v: f64, n: f64) -> f64 {
    let part = part.to_ascii_lowercase();
    let Some(n) = option(n, 0, if part == "ww" { 4 } else { 3 }) else { return NA };
    // The time parts also serve a time without a date.
    if matches!(part.as_str(), "h" | "n" | "s" | "ms" | "to") {
        let Some(ms) = funcs::day_millis(v) else { return NO_DATE };
        return match part.as_str() {
            "h" => (ms / 3_600_000) as f64,
            "n" => (ms / 60_000 % 60) as f64,
            "s" => (ms / 1000 % 60) as f64,
            "ms" => (ms % 1000) as f64,
            _ => v - v.floor(),
        };
    }
    let (Some((y, m, d)), Some(day)) = (funcs::civil_of(v), day_number(v)) else { return NO_DATE };
    let of_year = day - funcs::days_from_civil(y, 1, 1) + 1;
    match part.as_str() {
        "yyyy" => y as f64,
        "q" => ((m - 1) / 3 + 1) as f64,
        "m" => m as f64,
        "y" => of_year as f64,
        "d" => d as f64,
        "ww" => week_of(day, n >= 2, n == 4) as f64,
        "w" => weekday_in(sunday_index(day), n) as f64,
        "do" => v.floor(),
        "dyt" => of_year as f64 + (v - v.floor()),
        _ => NA,
    }
}

/// `datedif(start, end, unit)`: complete years (`Y`), months (`M`) or days (`D`) from `start` to `end`; `MD` the
/// days past the last complete month, `YM` the months past the last complete year. Missing when `end` is before
/// `start`.
fn date_dif(start: f64, end: f64, unit: &str) -> f64 {
    let (Some(a), Some(b)) = (day_number(start), day_number(end)) else { return NA };
    if b < a {
        return NA;
    }
    let ((y1, m1, d1), (y2, m2, d2)) = (funcs::civil_from_days(a), funcs::civil_from_days(b));
    let months = (y2 - y1) * 12 + (m2 - m1) - i64::from(d2 < d1);
    let out = match unit.to_ascii_uppercase().as_str() {
        "Y" => months / 12,
        "M" => months,
        "D" => b - a,
        "YM" => months % 12,
        "MD" if d2 >= d1 => d2 - d1,
        "MD" => {
            // From the start day in the month before the end (its last day when it has no such day).
            let (y, m) = if m2 == 1 { (y2 - 1, 12) } else { (y2, m2 - 1) };
            d2 + (funcs::days_in_month(y, m) - d1).max(0)
        }
        _ => return NA,
    };
    out as f64
}

/// `monthname(d[, n])`: n = 0 the full name, 1 its first letter, 3 (default) and -1 three letters.
fn month_name(v: f64, n: f64) -> String {
    let n = n.round();
    let Some((_, m, _)) = funcs::civil_of(v) else { return "-1".into() };
    let name = MONTHS[m as usize - 1];
    match n as i64 {
        0 if n == 0.0 => name.into(),
        1 => name[..1].into(),
        3 | -1 => name[..3].into(),
        _ => String::new(),
    }
}

/// `weekdayname(d[, n1, n2])`: `d` is a date number, or a weekday number in the numbering `n2` of `weekday`
/// (default 3: Monday 1 to Sunday 7). n1 = -1 three capitals, 0 the full name, 1 one letter, 3 (default) three.
fn weekday_name(v: f64, n1: f64, n2: f64) -> String {
    let sunday = match day_number(v) {
        Some(day) => sunday_index(day),
        None => {
            let Some(n2) = option(n2, 0, 3) else { return String::new() };
            let number = v.round();
            let Some(s) = (0..7).find(|&s| weekday_in(s, n2) as f64 == number) else { return String::new() };
            s
        }
    };
    let name = DAYS[sunday as usize];
    let n1 = n1.round();
    if n1 == -1.0 {
        name[..3].to_uppercase()
    } else if n1 == 0.0 {
        name.into()
    } else if n1 == 1.0 {
        name[..1].into()
    } else if n1 == 3.0 {
        name[..3].into()
    } else {
        String::new()
    }
}

/// `yearname(d[, n])`: the year of a date number, or `d` itself when it is a year (0 to 9999). n = 0 two digits,
/// 1 (default) with an apostrophe, 2 four digits.
fn year_name(v: f64, n: f64) -> String {
    let year = match funcs::civil_of(v) {
        Some((y, _, _)) => y,
        None if (0.0..=9999.0).contains(&v) && v.fract() == 0.0 => v as i64,
        None => return "-1".into(),
    };
    match option(n, 0, 2) {
        Some(0) => format!("{:02}", year % 100),
        Some(1) => format!("'{:02}", year % 100),
        Some(2) => format!("{year:04}"),
        _ => String::new(),
    }
}

/// One piece of a date and time format: a run of the same specifier letter, or literal text.
#[derive(Debug, PartialEq)]
pub(crate) enum Token {
    Spec(char, usize),
    Literal(char),
}

/// Splits a format into specifiers (`d M q y h H m s # t D`) and literal characters; `'...'` is literal.
pub(crate) fn format_tokens(format: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            let mut any = false;
            for l in chars.by_ref().take_while(|&l| l != '\'') {
                out.push(Token::Literal(l));
                any = true;
            }
            if !any {
                out.push(Token::Literal('\''));
            }
        } else if "dDMqyhHms#t".contains(c) {
            let mut n = 1;
            while chars.next_if_eq(&c).is_some() {
                n += 1;
            }
            out.push(Token::Spec(c, n));
        } else {
            out.push(Token::Literal(c));
        }
    }
    out
}

/// `date2str(d, format)` and `time2str(d, format)`: the date number written with Origin's specifiers, by the rules
/// measured for the display of Date and Time columns (`docs/spec/workbook-model.md`): rounded to the last digit
/// shown (never finer than a second without `#`), then cut into fields; the date comes from the whole part alone, so
/// the hour can be 24. Without date specifiers a number below 240 days counts all its hours, unless `DDD` counts the
/// days, and a negative one is its magnitude behind a minus sign. Empty when `v` has no date to write.
pub(crate) fn format_date(v: f64, format: &str) -> String {
    let tokens = format_tokens(format);
    let needs_date = tokens
        .iter()
        .any(|t| matches!(t, Token::Spec('d' | 'M' | 'q' | 'y', _)) || matches!(t, Token::Spec('D', ..=2)));
    let counts_days = tokens.iter().any(|t| matches!(t, Token::Spec('D', 3..)));
    let needs_time =
        counts_days || tokens.iter().any(|t| matches!(t, Token::Spec('h' | 'H' | 'm' | 's' | '#' | 't', _)));
    if !v.is_finite() || v.abs() >= 1.0e8 || v < 0.0 && needs_date {
        return String::new();
    }
    if v < 0.0 && needs_time {
        return format!("-{}", format_date(-v, format));
    }
    let decimals = tokens.iter().filter_map(|t| if let Token::Spec('#', n) = t { Some(*n) } else { None });
    let decimals = decimals.max().unwrap_or(0).min(6) as u32;
    let day = v.floor();
    // In millionths of a second, a whole number of the smallest unit of the format.
    let units = ((v - day) * (86_400 * 10_i64.pow(decimals)) as f64).round() as i64;
    let micros = units * 10_i64.pow(6 - decimals);
    let date = funcs::civil_of(day);
    if needs_date && date.is_none() {
        return String::new();
    }
    let (y, m, d) = date.unwrap_or((0, 1, 1));
    let weekday = day_number(day).map_or(0, sunday_index) as usize;
    let mut hour = micros / 3_600_000_000;
    if !needs_date && !counts_days && (1.0..240.0).contains(&day) {
        hour += day as i64 * 24;
    }
    let (minute, second) = (micros / 60_000_000 % 60, micros / 1_000_000 % 60);
    let mut out = String::new();
    let pad = |x: i64, n: usize| if n >= 2 { format!("{x:02}") } else { x.to_string() };
    for t in tokens {
        match t {
            Token::Literal(c) => out.push(c),
            Token::Spec(c, n) => out.push_str(&match c {
                'd' if n >= 4 => DAYS[weekday].to_string(),
                'd' if n == 3 => DAYS[weekday][..3].to_string(),
                'd' => pad(d, n),
                'D' if n >= 3 => format!("{:03}", day as i64),
                'D' => weekday_in(weekday as i64, 3).to_string(),
                'M' if n >= 4 => MONTHS[m as usize - 1].to_string(),
                'M' if n == 3 => MONTHS[m as usize - 1][..3].to_string(),
                'M' => pad(m, n),
                'q' => ((m - 1) / 3 + 1).to_string(),
                'y' if n >= 3 => format!("{y:04}"),
                'y' => format!("{:02}", y % 100),
                'H' => pad(hour, n),
                'h' => pad((hour % 24 + 11) % 12 + 1, n),
                'm' => pad(minute, n),
                's' => pad(second, n),
                '#' => {
                    let digits = format!("{:06}", micros % 1_000_000);
                    (0..n).map(|k| digits.chars().nth(k).unwrap_or('0')).collect()
                }
                _ => {
                    let half = if hour % 24 < 12 { "AM" } else { "PM" };
                    half[..n.min(2)].to_string()
                }
            }),
        }
    }
    out
}

/// Reads a text from the left.
struct Scanner<'a>(&'a str);

impl Scanner<'_> {
    fn space(&mut self) {
        self.0 = self.0.trim_start();
    }

    fn eat(&mut self, c: char) -> bool {
        match self.0.strip_prefix(c) {
            Some(rest) => {
                self.0 = rest;
                true
            }
            None => false,
        }
    }

    /// Up to `most` digits.
    fn number(&mut self, most: usize) -> Option<(i64, usize)> {
        let n = self.0.bytes().take(most).take_while(u8::is_ascii_digit).count();
        let (head, rest) = self.0.split_at(n);
        let value = head.parse().ok()?;
        self.0 = rest;
        Some((value, n))
    }

    fn word(&mut self) -> &str {
        let n = self.0.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(self.0.len());
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        head
    }
}

/// The fields read from a date text.
#[derive(Default)]
struct Fields {
    year: Option<i64>,
    month: Option<i64>,
    day: Option<i64>,
    /// Elapsed days of a time (`DDD`).
    days: i64,
    hour: i64,
    minute: i64,
    second: f64,
    pm: Option<bool>,
}

impl Fields {
    /// The time of day (or duration) as a fraction of a day.
    fn time(&self) -> f64 {
        let hour = match self.pm {
            Some(pm) => self.hour % 12 + if pm { 12 } else { 0 },
            None => self.hour,
        };
        self.days as f64 + (hour as f64 * 3600.0 + self.minute as f64 * 60.0 + self.second) / 86_400.0
    }

    fn date(&self) -> f64 {
        let (Some(y), Some(m), Some(d)) = (self.year, self.month, self.day) else { return NA };
        if !(1..=12).contains(&m) || d < 1 || d > funcs::days_in_month(y, m) {
            return NA;
        }
        funcs::days_from_civil(y, m, d) as f64 + funcs::UNIX_EPOCH_VALUE
    }
}

/// The index of the name that `word` is, whole or its first three letters.
fn named(word: &str, names: &[&str]) -> Option<usize> {
    names.iter().position(|n| word.eq_ignore_ascii_case(n) || word.eq_ignore_ascii_case(&n[..3]))
}

/// Whether a specifier reads digits.
fn reads_digits(t: Option<&Token>) -> bool {
    matches!(
        t,
        Some(Token::Spec('y' | 'H' | 'h' | 'm' | 's', _) | Token::Spec('M' | 'd', ..=2) | Token::Spec('D', 3..))
    )
}

/// Reads the digits of the numeric specifier `tokens[i]`, and how many there were. Directly beside another such
/// specifier (`HHmmss`) a field has its own width, all of it when the letter is doubled; else it takes what digits
/// stand there (`35:400:500`), a month or day two and a year four.
fn digits(s: &mut Scanner<'_>, tokens: &[Token], i: usize) -> Option<(i64, usize)> {
    let Token::Spec(c, n) = tokens[i] else { return None };
    let before = i.checked_sub(1).and_then(|k| tokens.get(k));
    if reads_digits(before) || reads_digits(tokens.get(i + 1)) {
        let width = match c {
            'y' if n >= 3 => 4,
            'D' => n,
            _ => 2,
        };
        let (value, read) = s.number(width)?;
        return (n < 2 || read == width).then_some((value, read));
    }
    s.number(match c {
        'y' => 4,
        'M' | 'd' => 2,
        _ => 9,
    })
}

/// Reads `text` by the specifiers of `format`. `None` when it does not fit; what follows the format is left in the
/// scanner.
fn read_format<'a>(text: &'a str, format: &str) -> Option<(Fields, &'a str)> {
    let mut s = Scanner(text.trim());
    let mut f = Fields::default();
    let tokens = format_tokens(format);
    let mut i = 0;
    while i < tokens.len() {
        // Time arguments are optional at the end, but not the rest of a run such as `HHmmss`.
        let in_run = i > 0 && reads_digits(tokens.get(i - 1)) && reads_digits(tokens.get(i));
        if s.0.is_empty() && !in_run && f.year.is_some() && f.month.is_some() && f.day.is_some() {
            break;
        }
        match tokens[i] {
            Token::Literal(c) if c.is_whitespace() => s.space(),
            Token::Literal(c) => {
                let found = s.eat(c) || matches!(c, '/' | '-' | '.') && (s.eat('/') || s.eat('-') || s.eat('.'));
                if !found {
                    return None;
                }
            }
            Token::Spec('y', _) => {
                let (y, read) = digits(&mut s, &tokens, i)?;
                // Two digits: below 45 is 20xx (OriginLab's page, and measured for `date(y,m,d)`).
                f.year = Some(if read <= 2 { y + if y < 45 { 2000 } else { 1900 } } else { y });
            }
            Token::Spec('M', n) if n >= 3 => f.month = Some(named(s.word(), &MONTHS)? as i64 + 1),
            Token::Spec('M', _) => f.month = Some(digits(&mut s, &tokens, i)?.0),
            // A day name is checked to be one, not against the calendar.
            Token::Spec('d', n) if n >= 3 => {
                named(s.word(), &DAYS)?;
            }
            Token::Spec('d', _) => f.day = Some(digits(&mut s, &tokens, i)?.0),
            Token::Spec('D', n) if n >= 3 => f.days = digits(&mut s, &tokens, i)?.0,
            Token::Spec('H' | 'h', _) => f.hour = digits(&mut s, &tokens, i)?.0,
            Token::Spec('m', _) => f.minute = digits(&mut s, &tokens, i)?.0,
            Token::Spec('s', _) => {
                f.second = digits(&mut s, &tokens, i)?.0 as f64;
                f.second += fraction(&mut s);
                // `ss.##`: the fraction is read with the seconds, so its point and `#` are done.
                if matches!(tokens.get(i + 1..i + 3), Some([Token::Literal('.'), Token::Spec('#', _)])) {
                    i += 2;
                }
            }
            // Already read with the seconds.
            Token::Spec('#', _) => {}
            Token::Spec('t', _) => f.pm = Some(am_pm(s.word())?),
            Token::Spec(..) => return None,
        }
        i += 1;
    }
    Some((f, s.0))
}

/// `.123` after the seconds, or 0.
fn fraction(s: &mut Scanner<'_>) -> f64 {
    let digits = s.0.strip_prefix('.').map_or(0, |r| r.bytes().take_while(u8::is_ascii_digit).count());
    if digits == 0 {
        return 0.0;
    }
    let (head, rest) = s.0.split_at(digits + 1);
    s.0 = rest;
    head.parse().unwrap_or(0.0)
}

fn am_pm(word: &str) -> Option<bool> {
    match word.to_ascii_uppercase().as_str() {
        "A" | "AM" => Some(false),
        "P" | "PM" => Some(true),
        _ => None,
    }
}

/// A time written `H[:m[:s.f]] [AM|PM]`, the whole of `text`.
fn read_clock(text: &str, f: &mut Fields) -> Option<()> {
    let mut s = Scanner(text.trim());
    f.hour = s.number(9)?.0;
    if s.eat(':') {
        f.minute = s.number(9)?.0;
        if s.eat(':') {
            f.second = s.number(9)?.0 as f64;
            f.second += fraction(&mut s);
        }
    }
    s.space();
    if !s.0.is_empty() {
        f.pm = Some(am_pm(s.word())?);
    }
    s.0.is_empty().then_some(())
}

/// `date(text[, format])`: the format is a specifier string, or 1 (`MM/dd/yyyy`, the default), 2 (`dd/MM/yyyy`) or
/// 3 (`yyyy/MM/dd`); a time may follow the date.
fn parse_date(text: &str, format: Option<&str>) -> f64 {
    let format = match format.map(str::trim) {
        None | Some("1") => "MM/dd/yyyy",
        Some("2") => "dd/MM/yyyy",
        Some("3") => "yyyy/MM/dd",
        Some(f) => f,
    };
    let Some((mut fields, rest)) = read_format(text, format) else { return NA };
    if !rest.trim().is_empty() {
        // The time stands apart from the date: digits left over by a field are not an hour.
        let read = &text.trim()[..text.trim().len() - rest.len()];
        if !rest.starts_with(char::is_whitespace) && !read.ends_with(char::is_whitespace) {
            return NA;
        }
        let timed = format_tokens(format).iter().any(|t| matches!(t, Token::Spec('H' | 'h' | 'm' | 's', _)));
        if timed || read_clock(rest, &mut fields).is_none() {
            return NA;
        }
    }
    fields.date() + fields.time()
}

/// `time(text[, format])`: the fraction of a day (above 1 when the hours say so); the default format is
/// `H[:m[:s]]`. The numbered formats of Column Properties are not supported.
fn parse_time(text: &str, format: Option<&str>) -> f64 {
    let mut fields = Fields::default();
    match format {
        None => match read_clock(text, &mut fields) {
            Some(()) => fields.time(),
            None => NA,
        },
        Some(format) if format.trim().parse::<f64>().is_ok() => NA,
        Some(format) => match read_format(text, format) {
            Some((f, rest)) if rest.trim().is_empty() => f.time(),
            _ => NA,
        },
    }
}
