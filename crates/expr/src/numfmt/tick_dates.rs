//! The labels of an axis over a column in a custom date or time format.

use super::{CustomFormat, Kind, Rules, counts_days, has};
use crate::date_fn::{Token, format_tokens};

/// The date in front of a time format that shows none, as on the axis of a built-in Time column.
const PLAIN_DATE: &str = "M/d/yyyy";
const DAY: f64 = 86_400.0;

impl CustomFormat {
    /// The labels of ticks that are `step` days apart on an axis over a column in this date or time format. The rule is
    /// that of a built-in date column: steps of a day or more show the date, shorter ones the time of day, with the date
    /// in front when the ticks cover more than one day. The format itself is used where it shows that much.
    pub fn tick_labels(&self, ticks: &[f64], step: f64) -> Vec<String> {
        let (Some(first), Some(last)) = (ticks.first(), ticks.last()) else { return Vec::new() };
        let new = self.for_ticks(*first, *last, step);
        let format = new.as_ref().unwrap_or(self);
        // Day numbers have rounding noise: a tick just before midnight is midnight, not 24:00 of the day before.
        let unit = match &format.kind {
            Kind::DateTime { format, .. } => smallest_unit(&format_tokens(format)).min(1.0),
            _ => 1.0,
        };
        let per_day = (DAY / unit).round();
        let clean = |v: f64| Some((v * per_day).round() / per_day).filter(|c| c.is_finite()).unwrap_or(v);
        ticks.iter().map(|v| format.format(clean(*v), Rules::Display)).collect()
    }

    /// The format for ticks from `first` to `last`, `step` days apart, when this one cannot tell them apart; `None` when
    /// it can, or is no date or time.
    pub(super) fn for_ticks(&self, first: f64, last: f64, step: f64) -> Option<CustomFormat> {
        let format = match &self.kind {
            Kind::DateTime { format, .. } => format.as_str(),
            Kind::DateLetter(format) => format,
            _ => return None,
        };
        let tokens = format_tokens(format);
        // The noise of a day number must not move a tick to the day, hour or minute before.
        let whole = |v: f64, per_day: f64| ((v * DAY * 1000.0).round() / (DAY * 1000.0) * per_day + 1e-7).floor();
        let covers_many = |per_day: f64| whole(first, per_day) != whole(last, per_day);
        let long = step >= 1.0 - 1e-9;
        let elapsed = counts_days(&tokens);
        let dated = has(&tokens, "dMqy") || (has(&tokens, "D") && !elapsed);
        // Without a date, `H` counts the hours of all days of a number below 240 days (`date_fn::format_date`).
        let day = has(&tokens, "dD") || (has(&tokens, "H") && !dated && last < 240.0);
        let hour = has(&tokens, "H") || (has(&tokens, "h") && (has(&tokens, "t") || last - first < 0.5));
        let minute = has(&tokens, "m") || step >= 1.0 / 24.0 - 1e-12;
        let fine = step * DAY * (1.0 + 1e-6) >= smallest_unit(&tokens);
        let tells = if long {
            // A month or a year repeats here, as with the built-in formats that show no more.
            day || dated
        } else {
            fine && (day || !covers_many(1.0)) && (hour || !covers_many(24.0)) && (minute || !covers_many(1440.0))
        };
        if tells {
            return None;
        }
        let time = match step {
            s if s < 1.0 / DAY - 1e-12 => "HH:mm:ss.###",
            s if s < 1.0 / 1440.0 - 1e-12 => "HH:mm:ss",
            _ => "HH:mm",
        };
        let (format, calendar) = if long {
            (PLAIN_DATE.to_string(), true)
        } else if elapsed {
            (format!("DDD:{time}"), false)
        } else if !covers_many(1.0) {
            (time.to_string(), false)
        } else if fine && hour && minute && !dated {
            (format!("{PLAIN_DATE} {format}"), true)
        } else {
            // The column's own date, as far as it says which day it is.
            let date = date_part(format);
            let date = if has(&format_tokens(&date), "dD") { date } else { format!("{PLAIN_DATE} ") };
            (format!("{date}{time}"), true)
        };
        Some(CustomFormat { kind: Kind::DateTime { format, calendar }, ..self.clone() })
    }
}

/// The smallest unit of time that a format shows, in seconds.
fn smallest_unit(tokens: &[Token]) -> f64 {
    let decimals = tokens.iter().filter_map(|t| if let Token::Spec('#', n) = t { Some(*n) } else { None }).max();
    match decimals {
        Some(n) => 0.1_f64.powi(n.min(6) as i32),
        None if has(tokens, "s") => 1.0,
        None if has(tokens, "m") => 60.0,
        None if has(tokens, "hH") => 3600.0,
        None if has(tokens, "t") => DAY / 2.0,
        None => DAY,
    }
}

/// A format up to its first letter of a time of day, ready for a time to follow.
fn date_part(format: &str) -> String {
    let mut quoted = false;
    for (i, c) in format.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            _ if !quoted && "hHmst#".contains(c) => return format[..i].to_string(),
            _ => {}
        }
    }
    // A quote that was left open would take in the time.
    format!("{format}{} ", if quoted { "'" } else { "" })
}
