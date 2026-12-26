//! The labels of an axis over a column in a custom date or time format.

use super::{CustomFormat, Kind, counts_days, has};
use crate::date_fn::{Token, format_tokens};

/// The date in front of a time format that shows none, as on the axis of a built-in Time column.
const PLAIN_DATE: &str = "M/d/yyyy";
const DAY: f64 = 86_400.0;

impl CustomFormat {
    /// The format string for ticks from `first` to `last`, `step` days apart, when this format cannot tell them apart;
    /// `None` when it can, or is no date or time. The rule is that of a built-in date column: steps of a day or more
    /// show the date, shorter ones the time of day, with the date in front when the ticks cover more than one day.
    pub fn for_ticks(&self, first: f64, last: f64, step: f64) -> Option<String> {
        let format = match &self.kind {
            Kind::DateTime { format, .. } => format.as_str(),
            Kind::DateLetter(format) => format,
            _ => return None,
        };
        let tokens = format_tokens(format);
        // Ticks carry a little rounding noise, which must not move one to the day or hour before.
        let whole = |v: f64, per_day: f64| ((v * DAY * 1000.0).round() / (DAY * 1000.0) * per_day + 1e-7).floor();
        let long = step >= 1.0 - 1e-9;
        let many_days = whole(first, 1.0) != whole(last, 1.0);
        let elapsed = counts_days(&tokens);
        let dated = has(&tokens, "dMqy") || (has(&tokens, "D") && !elapsed);
        // Without a date, `H` counts the hours of all days of a number below 240 days (`date_fn::format_date`).
        let day = dated || elapsed || (has(&tokens, "H") && last < 240.0);
        let hour = has(&tokens, "H") || (has(&tokens, "h") && (has(&tokens, "t") || last - first < 0.5));
        let fine = step * DAY * (1.0 + 1e-6) >= smallest_unit(&tokens);
        let tells =
            if long { day } else { fine && (day || !many_days) && (hour || whole(first, 24.0) == whole(last, 24.0)) };
        if tells {
            return None;
        }
        let time = match step * DAY {
            s if s < 1.0 - 1e-6 => "HH:mm:ss.###",
            s if s < 60.0 - 1e-6 => "HH:mm:ss",
            _ => "HH:mm",
        };
        let code = if long {
            format!("D{PLAIN_DATE}")
        } else if elapsed {
            format!("TDDD:{time}")
        } else if !many_days {
            format!("T{time}")
        } else if fine && hour {
            format!("D{PLAIN_DATE} {format}")
        } else {
            // The column's own date, as far as it says which day it is.
            let date = &format[..time_starts(format)];
            let between = if date.len() == format.len() { " " } else { "" };
            if has(&format_tokens(date), "dD") {
                format!("D{date}{between}{time}")
            } else {
                format!("D{PLAIN_DATE} {time}")
            }
        };
        let quoted = |s: &str| if s.is_empty() { String::new() } else { format!("\"{s}\"") };
        Some(format!("{}{code}{}", quoted(&self.prefix), quoted(&self.suffix)))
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

/// Where the first letter of a time of day stands in a format, outside `'...'`; the length without one.
fn time_starts(format: &str) -> usize {
    let mut quoted = false;
    for (i, c) in format.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            _ if !quoted && "hHmst#".contains(c) => return i,
            _ => {}
        }
    }
    format.len()
}
