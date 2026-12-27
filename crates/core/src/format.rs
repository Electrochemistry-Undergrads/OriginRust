//! Turning numbers into text for worksheet cells and tick labels.

use crate::datetime::{self, DatePattern, TimePattern};
use argos_expr::numfmt;
use serde::{Deserialize, Serialize};

use argos_expr::digits::group_thousands;
pub use argos_expr::digits::{
    EngineeringDigits, fixed_shortest_half_up, format_engineering, format_full_precision, format_general,
    format_origin_digits, format_scientific, format_scientific_auto, format_significant,
};
pub use argos_expr::numfmt::Meaning;

/// How a month or weekday name is written (Origin offers a short, a full and a one-letter form).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NameStyle {
    /// `Jan`, `Wed`.
    #[default]
    Short,
    /// `January`, `Wednesday`.
    Full,
    /// `J`, `W`.
    Letter,
}

impl NameStyle {
    pub const ALL: [NameStyle; 3] = [NameStyle::Short, NameStyle::Full, NameStyle::Letter];

    /// What Origin's Column Properties list shows for the style: a sample of the first month
    /// (`Jan`, `January`, `J`) or of Monday (`Mon`, `Monday`, `M`).
    pub fn sample(&self, month: bool) -> &'static str {
        match (self, month) {
            (NameStyle::Short, true) => "Jan",
            (NameStyle::Full, true) => "January",
            (NameStyle::Letter, true) => "J",
            (NameStyle::Short, false) => "Mon",
            (NameStyle::Full, false) => "Monday",
            (NameStyle::Letter, false) => "M",
        }
    }

    fn apply(&self, name: &str) -> String {
        match self {
            NameStyle::Short => name[..3].to_string(),
            NameStyle::Full => name.to_string(),
            NameStyle::Letter => name[..1].to_string(),
        }
    }
}

/// A custom format string (`argos_expr::numfmt`), interned so that the formats stay `Copy`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FormatCode(&'static str);

/// The most different strings the process keeps.
const MAX_CODES: usize = 10_000;

fn intern(code: &str) -> Option<&'static str> {
    static CODES: std::sync::Mutex<std::collections::BTreeSet<&'static str>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    let mut codes = CODES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(&c) = codes.get(code) {
        return Some(c);
    }
    if codes.len() >= MAX_CODES || code.len() > 4 * numfmt::MAX_LEN {
        return None;
    }
    let c: &'static str = Box::leak(code.into());
    codes.insert(c);
    Some(c)
}

impl FormatCode {
    /// The code of a format string that can be read; the error says why it cannot.
    pub fn new(code: &str) -> Result<FormatCode, String> {
        let code = code.trim();
        numfmt::parse(code)?;
        intern(code).map(FormatCode).ok_or_else(|| "too many different custom formats".to_string())
    }

    pub fn as_str(self) -> &'static str {
        self.0
    }

    /// What the numbers shown in this format are.
    pub fn meaning(self) -> Meaning {
        numfmt::parse(self.0).map_or(Meaning::Number, |f| f.meaning())
    }

    pub fn is_date_time(self) -> bool {
        self.meaning().is_date_time()
    }

    /// True when the format tells the day, the month and the year.
    pub fn is_whole_date(self) -> bool {
        numfmt::parse(self.0).is_ok_and(|f| f.is_whole_date())
    }

    /// The labels of the ticks of an axis over a column in this date or time format, `step` days apart
    /// (`CustomFormat::tick_labels`).
    pub fn tick_labels(self, ticks: &[f64], step: f64) -> Vec<String> {
        match numfmt::parse(self.0) {
            Ok(f) => f.tick_labels(ticks, step),
            Err(_) => ticks.iter().map(|v| self.format(*v)).collect(),
        }
    }

    /// The value as this format shows it; a format of a newer build that cannot be read gives the
    /// General text.
    pub fn format(self, v: f64) -> String {
        numfmt::parse(self.0).map_or_else(|_| format_general(v, 9), |f| f.format(v, numfmt::Rules::Display))
    }
}

impl Serialize for FormatCode {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for FormatCode {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let code = String::deserialize(d)?;
        intern(&code).map(FormatCode).ok_or_else(|| serde::de::Error::custom("a custom format is too long"))
    }
}

/// How a numeric column shows its values.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case", tag = "kind", content = "digits")]
pub enum NumberFormat {
    /// Origin's General format. `NumberFormat::format` gives up to 9 significant digits,
    /// switching to scientific notation for very large or very small magnitudes, trailing zeros
    /// dropped; that is the text of cell editing and of results. What the worksheet grid and Copy
    /// show for this format is `Column::shown_text` (5 decimals as Origin's Options default), and
    /// what Export and Copy with full precision write is `format_full_precision` (15 digits).
    #[default]
    General,
    /// A fixed number of digits after the decimal point.
    Decimal(u8),
    /// Scientific notation with a fixed number of digits after the decimal point.
    Scientific(u8),
    /// Origin's Scientific display with Default Decimal Digits (T317, measured in T314): up to six
    /// significant digits with trailing zeros dropped (`1E+02`, `1.2345E+04`, `3.14159E+00`).
    ScientificAuto,
    /// A fixed number of significant digits.
    Significant(u8),
    /// Origin's Engineering display with this many digits after the point of the mantissa
    /// (`15.0k`, `2.50m`, `3.3M`); same as [`NumberFormat::EngineeringSi`]. An older Argos build
    /// wrote exponents such as `15.0E3` for this variant; project files that hold it now show the
    /// SI letters.
    Engineering(u8),
    /// Origin's Engineering display ("Engineering:1K") with this many digits after the point of
    /// the mantissa (`15.0k`, `2.50m`, `3.3M`): the SI letter a (1E-18) to E (1E18), outside it
    /// the exponent in steps of 3 in lower case (`1.5e21`, `15.0e-24`).
    EngineeringSi(u8),
    /// Engineering display with this many significant digits in the mantissa (Origin's
    /// "Significant Digits=" with Engineering).
    EngineeringSig(u8),
    /// Engineering display with Origin's default digits: up to 5 digits after the point of the
    /// mantissa, trailing zeros dropped (`15k`, `2.5m`, `1.23457M`).
    EngineeringAuto,
    /// Decimal notation with a comma between thousands (`1,234,567.50`), this many digits after
    /// the point (Origin's `Decimal:1,000`).
    DecimalGrouped(u8),
    /// The whole part of the number is a month (1 = January, repeating every 12), shown by name;
    /// zero, negative numbers and numbers beyond a 32-bit integer show nothing.
    Month(NameStyle),
    /// The whole part of the number is a day of the week (0 and 7 = Sunday, 1 = Monday, 6 =
    /// Saturday, repeating every 7), shown by name; negative numbers show nothing.
    Weekday(NameStyle),
    /// The number is a date (days, see `datetime`), shown as text such as `2026-11-11`.
    Date(DatePattern),
    /// The number is a time of day (a fraction of a day), shown as `13:45:10`.
    Time(TimePattern),
    /// The number is a date with a time of day, shown as `2026-11-11 13:45:10`.
    DateTime(DatePattern, TimePattern),
    /// Origin's Custom Display: the format string typed in Column Properties.
    Custom(FormatCode),
}

impl NumberFormat {
    /// Formats one value. NaN (a missing value) is shown as `--`.
    pub fn format(&self, v: f64) -> String {
        if v.is_nan() {
            return "--".to_string();
        }
        if v.is_infinite() {
            return if v > 0.0 { "inf".into() } else { "-inf".into() };
        }
        match *self {
            NumberFormat::General => format_general(v, 9),
            NumberFormat::Decimal(d) => fixed_shortest_half_up(v, usize::from(d)),
            NumberFormat::Scientific(d) => format_scientific(v, usize::from(d)),
            NumberFormat::ScientificAuto => format_scientific_auto(v),
            NumberFormat::Significant(d) => format_significant(v, usize::from(d.max(1))),
            NumberFormat::Engineering(d) | NumberFormat::EngineeringSi(d) => {
                format_engineering(v, EngineeringDigits::Decimals(usize::from(d)))
            }
            NumberFormat::EngineeringSig(n) => {
                format_engineering(v, EngineeringDigits::Significant(usize::from(n.max(1))))
            }
            NumberFormat::EngineeringAuto => format_engineering(v, EngineeringDigits::Auto),
            NumberFormat::DecimalGrouped(d) => group_thousands(&fixed_shortest_half_up(v, usize::from(d))),
            // Origin's measured rule: the whole part counts, 1 is January and 13 is January again;
            // zero, negative numbers and numbers beyond a 32-bit integer show nothing.
            NumberFormat::Month(style) => match whole_part(v) {
                Some(m) if m >= 1 => style.apply(datetime::MONTHS[((m - 1) % 12) as usize]),
                _ => String::new(),
            },
            // 0 and 7 are Sunday, 1 is Monday and 6 is Saturday, repeating every 7; negative
            // numbers show nothing (`WEEKDAYS` starts with Monday).
            NumberFormat::Weekday(style) => match whole_part(v) {
                Some(d) if d >= 0 => style.apply(datetime::WEEKDAYS[((d + 6) % 7) as usize]),
                _ => String::new(),
            },
            NumberFormat::Date(_) | NumberFormat::DateTime(..) if !datetime::in_range(v) => format_general(v, 9),
            NumberFormat::Date(d) => datetime::format_date(v, d),
            NumberFormat::Time(t) => datetime::format_time(v, t),
            NumberFormat::DateTime(d, t) => datetime::format_date_time(v, d, t),
            NumberFormat::Custom(code) => code.format(v),
        }
    }

    /// What the numbers of a column in this format are. Ask this, not the variants: a custom format can be any of them.
    pub fn meaning(&self) -> Meaning {
        match self {
            NumberFormat::Date(_) => Meaning::Date,
            NumberFormat::DateTime(..) => Meaning::DateTime,
            NumberFormat::Time(t) => Meaning::Time { elapsed: t.is_elapsed() },
            NumberFormat::Month(_) => Meaning::Month,
            NumberFormat::Weekday(_) => Meaning::Weekday,
            NumberFormat::Custom(code) => code.meaning(),
            _ => Meaning::Number,
        }
    }

    /// True when the number is shown as a calendar date: the Date and date-time formats and a custom `D` format.
    pub fn is_calendar_date(&self) -> bool {
        self.meaning().is_calendar_date()
    }

    /// True for the date, time and date-time formats.
    pub fn is_date_time(&self) -> bool {
        self.meaning().is_date_time()
    }
}

/// The whole part of `v` (cut toward zero) when it fits a 32-bit signed integer, as in Origin's
/// Month and Day of Week columns.
fn whole_part(v: f64) -> Option<i64> {
    let t = v.trunc();
    (t >= f64::from(i32::MIN) && t <= f64::from(i32::MAX)).then_some(t as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engineering_rounds_near_ties_as_origin_2016() {
        // Measured 2026-12-08 (re-workspace/scratch/sig-round p6): Origin 2016's Engineering display, Set Decimal Places
        // and Significant Digits= on near-tie values.
        let cases = [
            (2.675, EngineeringDigits::Decimals(2), "2.68"),
            (8.45, EngineeringDigits::Decimals(2), "8.45"),
            (0.95, EngineeringDigits::Decimals(2), "950.00m"),
            (1.005, EngineeringDigits::Decimals(2), "1.01"),
            (1.45, EngineeringDigits::Decimals(2), "1.45"),
            (0.995, EngineeringDigits::Decimals(2), "995.00m"),
            (1.15, EngineeringDigits::Decimals(2), "1.15"),
            (0.015, EngineeringDigits::Decimals(2), "15.00m"),
            (2675.0, EngineeringDigits::Decimals(2), "2.68k"),
            (0.002675, EngineeringDigits::Decimals(2), "2.68m"),
            (12.5, EngineeringDigits::Decimals(2), "12.50"),
            (0.125, EngineeringDigits::Decimals(2), "125.00m"),
            (99.95, EngineeringDigits::Decimals(2), "99.95"),
            (999.95, EngineeringDigits::Decimals(2), "999.95"),
            (2.675, EngineeringDigits::Significant(2), "2.7"),
            (8.45, EngineeringDigits::Significant(2), "8.4"),
            (0.95, EngineeringDigits::Significant(2), "9.5E+02m"),
            (1.005, EngineeringDigits::Significant(2), "1.0"),
            (1.45, EngineeringDigits::Significant(2), "1.5"),
            (0.995, EngineeringDigits::Significant(2), "1.0E+03m"),
            (1.15, EngineeringDigits::Significant(2), "1.1"),
            (0.015, EngineeringDigits::Significant(2), "15m"),
            (2675.0, EngineeringDigits::Significant(2), "2.7k"),
            (0.002675, EngineeringDigits::Significant(2), "2.7m"),
            (12.5, EngineeringDigits::Significant(2), "13"),
            (0.125, EngineeringDigits::Significant(2), "1.3E+02m"),
            (99.95, EngineeringDigits::Significant(2), "100"),
            (999.95, EngineeringDigits::Significant(2), "1.0E+03"),
            (2.675, EngineeringDigits::Significant(3), "2.67"),
            (8.45, EngineeringDigits::Significant(3), "8.45"),
            (0.95, EngineeringDigits::Significant(3), "950m"),
            (1.005, EngineeringDigits::Significant(3), "1.00"),
            (1.45, EngineeringDigits::Significant(3), "1.45"),
            (0.995, EngineeringDigits::Significant(3), "995m"),
            (1.15, EngineeringDigits::Significant(3), "1.15"),
            (0.015, EngineeringDigits::Significant(3), "15.0m"),
            (2675.0, EngineeringDigits::Significant(3), "2.67k"),
            (0.002675, EngineeringDigits::Significant(3), "2.67m"),
            (12.5, EngineeringDigits::Significant(3), "12.5"),
            (0.125, EngineeringDigits::Significant(3), "125m"),
            (99.95, EngineeringDigits::Significant(3), "100.0"),
            (999.95, EngineeringDigits::Significant(3), "1000"),
        ];
        let mut bad = Vec::new();
        for (v, digits, want) in cases {
            let got = format_engineering(v, digits);
            if got != want {
                bad.push(format!("{v} {digits:?}: got {got}, Origin {want}"));
            }
        }
        assert!(
            bad.is_empty(),
            "{} differ:
{}",
            bad.len(),
            bad.join(
                "
"
            )
        );
    }

    #[test]
    fn rounding_as_origin_2016_displays_near_ties() {
        // Measured 2026-12-08 (re-workspace/scratch/sig-round): Significant Digits and Scientific round the value at 17
        // significant digits; Set Decimal Places rounds its shortest decimal; ties go up.
        let sig = [
            (0.995, 2, "1.00"),
            (0.95, 1, "0.9"),
            (1.45, 2, "1.5"),
            (8.45, 2, "8.4"),
            (2.675, 3, "2.67"),
            (0.4445, 3, "0.445"),
            (0.9995, 3, "1.000"),
            (0.85, 1, "0.8"),
            (0.015, 1, "0.01"),
            (1.15, 2, "1.1"),
            (0.0615, 2, "0.061"),
            (0.125, 2, "0.13"),
            (2.5e-7, 1, "2E-07"),
            (6.75, 2, "6.8"),
        ];
        for (v, n, want) in sig {
            assert_eq!(format_significant(v, n), want, "{v} with {n} significant digits");
        }
        let sci = [(2.675, 2, "2.67E+00"), (1.005, 2, "1.00E+00"), (0.995, 1, "1.0E+00"), (1.45, 1, "1.5E+00")];
        for (v, d, want) in sci {
            assert_eq!(format_scientific(v, d), want, "{v} with {d} decimals");
        }
        let dec = [
            (0.995, 2, "1.00"),
            (1.45, 1, "1.5"),
            (2.675, 2, "2.68"),
            (0.125, 2, "0.13"),
            (8.45, 1, "8.5"),
            (1.005, 2, "1.01"),
            (0.95, 1, "1.0"),
            (0.015, 2, "0.02"),
            (1.15, 1, "1.2"),
            (2.6749999999999994, 2, "2.67"),
            (0.12499999999999999, 2, "0.12"),
            (-2.675, 2, "-2.68"),
            (-0.001, 2, "-0.00"),
            (1234.5, 0, "1235"),
        ];
        for (v, d, want) in dec {
            assert_eq!(NumberFormat::Decimal(d).format(v), want, "{v} with {d} decimals");
        }
        assert_eq!(NumberFormat::DecimalGrouped(2).format(1234.565), "1,234.57");
    }

    #[test]
    fn huge_values_in_a_date_format_show_as_plain_numbers() {
        for v in [1e300, -1e300, 1e19, 1e15, -1e15] {
            let a = NumberFormat::Date(DatePattern::Iso).format(v);
            let b = NumberFormat::DateTime(DatePattern::Iso, TimePattern::Hms).format(v);
            let c = NumberFormat::Time(TimePattern::Hms).format(v);
            assert_eq!(a, format_general(v, 9));
            assert_eq!(b, a);
            assert!(!c.is_empty());
        }
        assert_eq!(datetime::parts(1e300).month, datetime::parts(3.7e7).month);
    }

    #[test]
    fn general_format_drops_noise_and_trailing_zeros() {
        assert_eq!(format_general(0.0, 9), "0");
        assert_eq!(format_general(1.0, 9), "1");
        assert_eq!(format_general(0.1 + 0.2, 9), "0.3");
        assert_eq!(format_general(-12.5, 9), "-12.5");
        assert_eq!(format_general(1.2345e-5, 9), "1.2345E-5");
        assert_eq!(format_general(1.5e12, 9), "1.5E12");
        assert_eq!(format_general(123456789.0, 9), "123456789");
        assert_eq!(format_general(9.9999999999, 3), "10");
        assert_eq!(format_general(0.0001, 9), "0.0001");
    }

    #[test]
    fn full_precision_matches_origin_export() {
        // Values and texts measured with expASC in Origin.
        let cases: [(f64, &str); 20] = [
            (123456.789, "123456.789"),
            (0.123456789012345, "0.123456789012345"),
            (1e-7, "1E-7"),
            (-1.23456e-4, "-1.23456E-4"),
            (1e15, "1000000000000000"),
            (1e16, "1E16"),
            (123456789012345678.0, "1.23456789012346E17"),
            (1.0 / 3.0, "0.333333333333333"),
            (0.001, "0.001"),
            (0.00012, "1.2E-4"),
            (123456789012345.0, "123456789012345"),
            (1234567890123456.0, "1.23456789012346E15"),
            (1.5e15, "1.5E15"),
            (12345678.9, "12345678.9"),
            (-1e-10, "-1E-10"),
            (123456.7891234567, "123456.789123457"),
            (2e15, "2E15"),
            (1e300, "1E300"),
            (100.0, "100"),
            (-0.0, "0"),
        ];
        for (v, want) in cases {
            assert_eq!(format_full_precision(v), want, "{v:e}");
        }
    }

    #[test]
    fn fourteen_digits_match_origins_m2w_label_text() {
        // Matrix coordinates and the text Origin 2016's m2w wrote into the Parameters row (T726).
        let cases: [(f64, &str); 18] = [
            (0.0001, "1E-4"),
            (0.00001, "1E-5"),
            (0.001, "0.001"),
            (-0.5, "-0.5"),
            (123456789012345.0, "1.2345678901235E14"),
            (1e14, "100000000000000"),
            (1e13, "10000000000000"),
            (12345678901234.5, "12345678901235"),
            (2.5e-5, "2.5E-5"),
            (1e15, "1E15"),
            (33333.333333333336, "33333.333333333"),
            (0.1, "0.1"),
            (1.5e-4, "1.5E-4"),
            (99999.99999999999, "100000"),
            (0.30000000000000004, "0.3"),
            (1e16, "1E16"),
            (2e-9, "2E-9"),
            (1.0 / 3.0, "0.33333333333333"),
        ];
        for (v, want) in cases {
            assert_eq!(format_origin_digits(v, 14), want, "{v:e}");
        }
        assert_eq!(format_origin_digits(1e-7 / 3.0, 14), "3.3333333333333E-8");
    }

    #[test]
    #[allow(clippy::approx_constant)] // 3.14159 is a value of the measurement, not pi
    fn significant_and_scientific_give_what_origin_2016_shows() {
        // T314: Origin 2016's cell text (cell(r,c)$) for a plain Decimal:1000 column with Significant Digits=
        // and for Scientific with Set Decimal Places= (re-workspace/scratch/t314/sig.out.txt). Not matched and
        // left out: 0.995 with 2 significant digits (Origin 1.00, Argos 0.99) and in Scientific with 1 decimal
        // (Origin 1.0E+00, Argos 9.9E-01); 0.995 is stored just below the tie.
        use NumberFormat::{Scientific, Significant};
        let cases = [
            (Significant(1), 100.0, "1E+02"),
            (Significant(1), 110.0, "1E+02"),
            (Significant(1), 123.0, "1E+02"),
            (Significant(1), 125.0, "1E+02"),
            (Significant(1), 150.0, "2E+02"),
            (Significant(1), 999.0, "1E+03"),
            (Significant(1), 101.0, "1E+02"),
            (Significant(1), 99.99, "1E+02"),
            (Significant(1), 9.99, "10"),
            (Significant(1), 9.5, "10"),
            (Significant(1), 10.0, "10"),
            (Significant(1), 15.0, "2E+01"),
            (Significant(1), 19.0, "2E+01"),
            (Significant(1), 95.0, "1E+02"),
            (Significant(1), 99.0, "1E+02"),
            (Significant(1), 0.5, "0.5"),
            (Significant(1), 0.95, "0.9"),
            (Significant(1), 1.5, "2"),
            (Significant(1), 12.5, "1E+01"),
            (Significant(1), 1000.0, "1E+03"),
            (Significant(1), 1100.0, "1E+03"),
            (Significant(1), 999.4, "1E+03"),
            (Significant(1), 995.0, "1E+03"),
            (Significant(1), -123.0, "-1E+02"),
            (Significant(1), -100.0, "-1E+02"),
            (Significant(1), 0.0, "0"),
            (Significant(1), 0.1, "0.1"),
            (Significant(1), 0.01, "0.01"),
            (Significant(1), 0.00123, "0.001"),
            (Significant(1), 0.000123, "1E-04"),
            (Significant(1), 1.23e-05, "1E-05"),
            (Significant(1), 0.0999, "0.10"),
            (Significant(1), 0.995, "1.0"),
            (Significant(1), 12345.0, "1E+04"),
            (Significant(1), 123456.0, "1E+05"),
            (Significant(1), 1500000.0, "2E+06"),
            (Significant(1), 2.5e-07, "2E-07"),
            (Significant(1), 0.001, "0.001"),
            (Significant(1), 1234.5, "1E+03"),
            (Significant(1), 7.0, "7"),
            (Significant(1), 3.14159, "3"),
            (Significant(2), 100.0, "100"),
            (Significant(2), 110.0, "1.1E+02"),
            (Significant(2), 123.0, "1.2E+02"),
            (Significant(2), 125.0, "1.3E+02"),
            (Significant(2), 150.0, "1.5E+02"),
            (Significant(2), 999.0, "1.0E+03"),
            (Significant(2), 101.0, "1.0E+02"),
            (Significant(2), 99.99, "100"),
            (Significant(2), 9.99, "10.0"),
            (Significant(2), 9.5, "9.5"),
            (Significant(2), 10.0, "10"),
            (Significant(2), 15.0, "15"),
            (Significant(2), 19.0, "19"),
            (Significant(2), 95.0, "95"),
            (Significant(2), 99.0, "99"),
            (Significant(2), 0.5, "0.50"),
            (Significant(2), 0.95, "0.95"),
            (Significant(2), 1.5, "1.5"),
            (Significant(2), 12.5, "13"),
            (Significant(2), 1000.0, "1.0E+03"),
            (Significant(2), 1100.0, "1.1E+03"),
            (Significant(2), 999.4, "1.0E+03"),
            (Significant(2), 995.0, "1.0E+03"),
            (Significant(2), -123.0, "-1.2E+02"),
            (Significant(2), -100.0, "-100"),
            (Significant(2), 0.0, "0.0"),
            (Significant(2), 0.1, "0.10"),
            (Significant(2), 0.01, "0.010"),
            (Significant(2), 0.00123, "0.0012"),
            (Significant(2), 0.000123, "1.2E-04"),
            (Significant(2), 1.23e-05, "1.2E-05"),
            (Significant(2), 0.0999, "0.100"),
            (Significant(2), 12345.0, "1.2E+04"),
            (Significant(2), 123456.0, "1.2E+05"),
            (Significant(2), 1500000.0, "1.5E+06"),
            (Significant(2), 2.5e-07, "2.5E-07"),
            (Significant(2), 0.001, "0.0010"),
            (Significant(2), 1234.5, "1.2E+03"),
            (Significant(2), 7.0, "7.0"),
            (Significant(2), 3.14159, "3.1"),
            (Significant(3), 100.0, "100"),
            (Significant(3), 110.0, "110"),
            (Significant(3), 123.0, "123"),
            (Significant(3), 125.0, "125"),
            (Significant(3), 150.0, "150"),
            (Significant(3), 999.0, "999"),
            (Significant(3), 101.0, "101"),
            (Significant(3), 99.99, "100.0"),
            (Significant(3), 9.99, "9.99"),
            (Significant(3), 9.5, "9.50"),
            (Significant(3), 10.0, "10.0"),
            (Significant(3), 15.0, "15.0"),
            (Significant(3), 19.0, "19.0"),
            (Significant(3), 95.0, "95.0"),
            (Significant(3), 99.0, "99.0"),
            (Significant(3), 0.5, "0.500"),
            (Significant(3), 0.95, "0.950"),
            (Significant(3), 1.5, "1.50"),
            (Significant(3), 12.5, "12.5"),
            (Significant(3), 1000.0, "1000"),
            (Significant(3), 1100.0, "1.10E+03"),
            (Significant(3), 999.4, "999"),
            (Significant(3), 995.0, "995"),
            (Significant(3), -123.0, "-123"),
            (Significant(3), -100.0, "-100"),
            (Significant(3), 0.0, "0.00"),
            (Significant(3), 0.1, "0.100"),
            (Significant(3), 0.01, "0.0100"),
            (Significant(3), 0.00123, "0.00123"),
            (Significant(3), 0.000123, "1.23E-04"),
            (Significant(3), 1.23e-05, "1.23E-05"),
            (Significant(3), 0.0999, "0.0999"),
            (Significant(3), 0.995, "0.995"),
            (Significant(3), 12345.0, "1.23E+04"),
            (Significant(3), 123456.0, "1.23E+05"),
            (Significant(3), 1500000.0, "1.50E+06"),
            (Significant(3), 2.5e-07, "2.50E-07"),
            (Significant(3), 0.001, "0.00100"),
            (Significant(3), 1234.5, "1.23E+03"),
            (Significant(3), 7.0, "7.00"),
            (Significant(3), 3.14159, "3.14"),
            (Significant(4), 100.0, "100.0"),
            (Significant(4), 110.0, "110.0"),
            (Significant(4), 123.0, "123.0"),
            (Significant(4), 125.0, "125.0"),
            (Significant(4), 150.0, "150.0"),
            (Significant(4), 999.0, "999.0"),
            (Significant(4), 101.0, "101.0"),
            (Significant(4), 99.99, "99.99"),
            (Significant(4), 9.99, "9.990"),
            (Significant(4), 9.5, "9.500"),
            (Significant(4), 10.0, "10.00"),
            (Significant(4), 15.0, "15.00"),
            (Significant(4), 19.0, "19.00"),
            (Significant(4), 95.0, "95.00"),
            (Significant(4), 99.0, "99.00"),
            (Significant(4), 0.5, "0.5000"),
            (Significant(4), 0.95, "0.9500"),
            (Significant(4), 1.5, "1.500"),
            (Significant(4), 12.5, "12.50"),
            (Significant(4), 1000.0, "1000"),
            (Significant(4), 1100.0, "1100"),
            (Significant(4), 999.4, "999.4"),
            (Significant(4), 995.0, "995.0"),
            (Significant(4), -123.0, "-123.0"),
            (Significant(4), -100.0, "-100.0"),
            (Significant(4), 0.0, "0.000"),
            (Significant(4), 0.1, "0.1000"),
            (Significant(4), 0.01, "0.01000"),
            (Significant(4), 0.00123, "0.001230"),
            (Significant(4), 0.000123, "1.230E-04"),
            (Significant(4), 1.23e-05, "1.230E-05"),
            (Significant(4), 0.0999, "0.09990"),
            (Significant(4), 0.995, "0.9950"),
            (Significant(4), 12345.0, "1.235E+04"),
            (Significant(4), 123456.0, "1.235E+05"),
            (Significant(4), 1500000.0, "1.500E+06"),
            (Significant(4), 2.5e-07, "2.500E-07"),
            (Significant(4), 0.001, "0.001000"),
            (Significant(4), 1234.5, "1235"),
            (Significant(4), 7.0, "7.000"),
            (Significant(4), 3.14159, "3.142"),
            (Scientific(0), 100.0, "1E+02"),
            (Scientific(0), 110.0, "1E+02"),
            (Scientific(0), 123.0, "1E+02"),
            (Scientific(0), 125.0, "1E+02"),
            (Scientific(0), 150.0, "2E+02"),
            (Scientific(0), 999.0, "1E+03"),
            (Scientific(0), 101.0, "1E+02"),
            (Scientific(0), 99.99, "1E+02"),
            (Scientific(0), 9.99, "1E+01"),
            (Scientific(0), 9.5, "1E+01"),
            (Scientific(0), 10.0, "1E+01"),
            (Scientific(0), 15.0, "2E+01"),
            (Scientific(0), 19.0, "2E+01"),
            (Scientific(0), 95.0, "1E+02"),
            (Scientific(0), 99.0, "1E+02"),
            (Scientific(0), 0.5, "5E-01"),
            (Scientific(0), 0.95, "9E-01"),
            (Scientific(0), 1.5, "2E+00"),
            (Scientific(0), 12.5, "1E+01"),
            (Scientific(0), 1000.0, "1E+03"),
            (Scientific(0), 1100.0, "1E+03"),
            (Scientific(0), 999.4, "1E+03"),
            (Scientific(0), 995.0, "1E+03"),
            (Scientific(0), -123.0, "-1E+02"),
            (Scientific(0), -100.0, "-1E+02"),
            (Scientific(0), 0.0, "0E+00"),
            (Scientific(0), 0.1, "1E-01"),
            (Scientific(0), 0.01, "1E-02"),
            (Scientific(0), 0.00123, "1E-03"),
            (Scientific(0), 0.000123, "1E-04"),
            (Scientific(0), 1.23e-05, "1E-05"),
            (Scientific(0), 0.0999, "1E-01"),
            (Scientific(0), 0.995, "1E+00"),
            (Scientific(0), 12345.0, "1E+04"),
            (Scientific(0), 123456.0, "1E+05"),
            (Scientific(0), 1500000.0, "2E+06"),
            (Scientific(0), 2.5e-07, "2E-07"),
            (Scientific(0), 0.001, "1E-03"),
            (Scientific(0), 1234.5, "1E+03"),
            (Scientific(0), 7.0, "7E+00"),
            (Scientific(0), 3.14159, "3E+00"),
            (Scientific(1), 100.0, "1.0E+02"),
            (Scientific(1), 110.0, "1.1E+02"),
            (Scientific(1), 123.0, "1.2E+02"),
            (Scientific(1), 125.0, "1.3E+02"),
            (Scientific(1), 150.0, "1.5E+02"),
            (Scientific(1), 999.0, "1.0E+03"),
            (Scientific(1), 101.0, "1.0E+02"),
            (Scientific(1), 99.99, "1.0E+02"),
            (Scientific(1), 9.99, "1.0E+01"),
            (Scientific(1), 9.5, "9.5E+00"),
            (Scientific(1), 10.0, "1.0E+01"),
            (Scientific(1), 15.0, "1.5E+01"),
            (Scientific(1), 19.0, "1.9E+01"),
            (Scientific(1), 95.0, "9.5E+01"),
            (Scientific(1), 99.0, "9.9E+01"),
            (Scientific(1), 0.5, "5.0E-01"),
            (Scientific(1), 0.95, "9.5E-01"),
            (Scientific(1), 1.5, "1.5E+00"),
            (Scientific(1), 12.5, "1.3E+01"),
            (Scientific(1), 1000.0, "1.0E+03"),
            (Scientific(1), 1100.0, "1.1E+03"),
            (Scientific(1), 999.4, "1.0E+03"),
            (Scientific(1), 995.0, "1.0E+03"),
            (Scientific(1), -123.0, "-1.2E+02"),
            (Scientific(1), -100.0, "-1.0E+02"),
            (Scientific(1), 0.0, "0.0E+00"),
            (Scientific(1), 0.1, "1.0E-01"),
            (Scientific(1), 0.01, "1.0E-02"),
            (Scientific(1), 0.00123, "1.2E-03"),
            (Scientific(1), 0.000123, "1.2E-04"),
            (Scientific(1), 1.23e-05, "1.2E-05"),
            (Scientific(1), 0.0999, "1.0E-01"),
            (Scientific(1), 12345.0, "1.2E+04"),
            (Scientific(1), 123456.0, "1.2E+05"),
            (Scientific(1), 1500000.0, "1.5E+06"),
            (Scientific(1), 2.5e-07, "2.5E-07"),
            (Scientific(1), 0.001, "1.0E-03"),
            (Scientific(1), 1234.5, "1.2E+03"),
            (Scientific(1), 7.0, "7.0E+00"),
            (Scientific(1), 3.14159, "3.1E+00"),
            (Scientific(2), 100.0, "1.00E+02"),
            (Scientific(2), 110.0, "1.10E+02"),
            (Scientific(2), 123.0, "1.23E+02"),
            (Scientific(2), 125.0, "1.25E+02"),
            (Scientific(2), 150.0, "1.50E+02"),
            (Scientific(2), 999.0, "9.99E+02"),
            (Scientific(2), 101.0, "1.01E+02"),
            (Scientific(2), 99.99, "1.00E+02"),
            (Scientific(2), 9.99, "9.99E+00"),
            (Scientific(2), 9.5, "9.50E+00"),
            (Scientific(2), 10.0, "1.00E+01"),
            (Scientific(2), 15.0, "1.50E+01"),
            (Scientific(2), 19.0, "1.90E+01"),
            (Scientific(2), 95.0, "9.50E+01"),
            (Scientific(2), 99.0, "9.90E+01"),
            (Scientific(2), 0.5, "5.00E-01"),
            (Scientific(2), 0.95, "9.50E-01"),
            (Scientific(2), 1.5, "1.50E+00"),
            (Scientific(2), 12.5, "1.25E+01"),
            (Scientific(2), 1000.0, "1.00E+03"),
            (Scientific(2), 1100.0, "1.10E+03"),
            (Scientific(2), 999.4, "9.99E+02"),
            (Scientific(2), 995.0, "9.95E+02"),
            (Scientific(2), -123.0, "-1.23E+02"),
            (Scientific(2), -100.0, "-1.00E+02"),
            (Scientific(2), 0.0, "0.00E+00"),
            (Scientific(2), 0.1, "1.00E-01"),
            (Scientific(2), 0.01, "1.00E-02"),
            (Scientific(2), 0.00123, "1.23E-03"),
            (Scientific(2), 0.000123, "1.23E-04"),
            (Scientific(2), 1.23e-05, "1.23E-05"),
            (Scientific(2), 0.0999, "9.99E-02"),
            (Scientific(2), 0.995, "9.95E-01"),
            (Scientific(2), 12345.0, "1.23E+04"),
            (Scientific(2), 123456.0, "1.23E+05"),
            (Scientific(2), 1500000.0, "1.50E+06"),
            (Scientific(2), 2.5e-07, "2.50E-07"),
            (Scientific(2), 0.001, "1.00E-03"),
            (Scientific(2), 1234.5, "1.23E+03"),
            (Scientific(2), 7.0, "7.00E+00"),
            (Scientific(2), 3.14159, "3.14E+00"),
            (Scientific(3), 100.0, "1.000E+02"),
            (Scientific(3), 110.0, "1.100E+02"),
            (Scientific(3), 123.0, "1.230E+02"),
            (Scientific(3), 125.0, "1.250E+02"),
            (Scientific(3), 150.0, "1.500E+02"),
            (Scientific(3), 999.0, "9.990E+02"),
            (Scientific(3), 101.0, "1.010E+02"),
            (Scientific(3), 99.99, "9.999E+01"),
            (Scientific(3), 9.99, "9.990E+00"),
            (Scientific(3), 9.5, "9.500E+00"),
            (Scientific(3), 10.0, "1.000E+01"),
            (Scientific(3), 15.0, "1.500E+01"),
            (Scientific(3), 19.0, "1.900E+01"),
            (Scientific(3), 95.0, "9.500E+01"),
            (Scientific(3), 99.0, "9.900E+01"),
            (Scientific(3), 0.5, "5.000E-01"),
            (Scientific(3), 0.95, "9.500E-01"),
            (Scientific(3), 1.5, "1.500E+00"),
            (Scientific(3), 12.5, "1.250E+01"),
            (Scientific(3), 1000.0, "1.000E+03"),
            (Scientific(3), 1100.0, "1.100E+03"),
            (Scientific(3), 999.4, "9.994E+02"),
            (Scientific(3), 995.0, "9.950E+02"),
            (Scientific(3), -123.0, "-1.230E+02"),
            (Scientific(3), -100.0, "-1.000E+02"),
            (Scientific(3), 0.0, "0.000E+00"),
            (Scientific(3), 0.1, "1.000E-01"),
            (Scientific(3), 0.01, "1.000E-02"),
            (Scientific(3), 0.00123, "1.230E-03"),
            (Scientific(3), 0.000123, "1.230E-04"),
            (Scientific(3), 1.23e-05, "1.230E-05"),
            (Scientific(3), 0.0999, "9.990E-02"),
            (Scientific(3), 0.995, "9.950E-01"),
            (Scientific(3), 12345.0, "1.235E+04"),
            (Scientific(3), 123456.0, "1.235E+05"),
            (Scientific(3), 1500000.0, "1.500E+06"),
            (Scientific(3), 2.5e-07, "2.500E-07"),
            (Scientific(3), 0.001, "1.000E-03"),
            (Scientific(3), 1234.5, "1.235E+03"),
            (Scientific(3), 7.0, "7.000E+00"),
            (Scientific(3), 3.14159, "3.142E+00"),
        ];
        for (format, v, want) in cases {
            assert_eq!(format.format(v), want, "{format:?} of {v}");
        }
    }
    #[test]
    fn scientific_with_default_digits_keeps_six_significant_digits_without_trailing_zeros() {
        // T317, measured in T314 (Origin 2016, digitMode 0 on a Scientific column).
        for (v, want) in [
            (100.0, "1E+02"),
            (110.0, "1.1E+02"),
            (99.99, "9.999E+01"),
            (12345.0, "1.2345E+04"),
            (123456.0, "1.23456E+05"),
            (0.0, "0E+00"),
            (-123.0, "-1.23E+02"),
            (2.5e-7, "2.5E-07"),
            (1234.5, "1.2345E+03"),
        ] {
            assert_eq!(NumberFormat::ScientificAuto.format(v), want, "{v}");
        }
    }

    #[test]
    fn fixed_formats() {
        assert_eq!(NumberFormat::Decimal(2).format(7.126), "7.13");
        assert_eq!(NumberFormat::Scientific(2).format(0.000015), "1.50E-05");
        assert_eq!(NumberFormat::Significant(3).format(1234.5), "1.23E+03");
        assert_eq!(NumberFormat::General.format(f64::NAN), "--");
    }

    #[test]
    fn date_time_formats_show_text_and_missing_stays_dashes() {
        let v = 2_461_355.573_032_407_6;
        assert_eq!(NumberFormat::DateTime(DatePattern::Iso, TimePattern::Hms).format(v), "2026-11-11 13:45:10");
        assert_eq!(NumberFormat::Date(DatePattern::Mdy).format(v), "11/11/2026");
        assert_eq!(NumberFormat::Time(TimePattern::Hm).format(0.572_916_666_666_666_6), "13:45");
        // A time-only cell ignores a whole-day part.
        assert_eq!(NumberFormat::Time(TimePattern::Hms).format(v), "13:45:10");
        assert_eq!(NumberFormat::Date(DatePattern::Iso).format(f64::NAN), "--");
        assert!(NumberFormat::Time(TimePattern::Hm).is_date_time());
        assert!(!NumberFormat::General.is_date_time());
    }

    #[test]
    fn old_project_files_and_new_formats_serialize() {
        let old: NumberFormat = serde_json::from_str(r#"{"kind":"decimal","digits":2}"#).unwrap();
        assert_eq!(old, NumberFormat::Decimal(2));
        let none: NumberFormat = serde_json::from_str(r#"{"kind":"general"}"#).unwrap();
        assert_eq!(none, NumberFormat::General);
        for f in [
            NumberFormat::Date(DatePattern::DMonY),
            NumberFormat::Time(TimePattern::HmsMs),
            NumberFormat::DateTime(DatePattern::Iso, TimePattern::Hm),
        ] {
            let json = serde_json::to_string(&f).unwrap();
            assert_eq!(serde_json::from_str::<NumberFormat>(&json).unwrap(), f, "{json}");
        }
    }

    #[test]
    fn engineering_follows_origins_measured_digits_and_letters() {
        // Texts measured in Origin 2016 (Numeric column, Display Engineering:1K; workbook-model.md).
        let dec = |d: u8, v: f64| NumberFormat::EngineeringSi(d).format(v);
        assert_eq!(dec(1, 15000.0), "15.0k");
        assert_eq!(dec(2, 2.5e-3), "2.50m");
        assert_eq!(dec(0, 2.5e-3), "3m");
        assert_eq!(dec(1, 3.3e6), "3.3M");
        assert_eq!(dec(1, 2e-9), "2.0n");
        assert_eq!(dec(1, 47.0), "47.0");
        assert_eq!(dec(1, -15000.0), "-15.0k");
        assert_eq!(dec(1, 0.0), "0.0");
        assert_eq!(dec(0, 0.0), "0");
        assert_eq!(dec(2, 15e-5), "150.00\u{b5}");
        // The letters run from a to E; beyond them the exponent is a multiple of 3, lower case.
        let letters: Vec<String> =
            [-19, -17, -16, -14, -8, -5, -2, 0, 2, 4, 6, 7, 10, 12, 14, 16, 18, 19, 22, 24, 25, 30]
                .iter()
                .map(|e| dec(1, 1.5 * 10f64.powi(*e)))
                .collect();
        let want = [
            "150.0e-21",
            "15.0a",
            "150.0a",
            "15.0f",
            "15.0n",
            "15.0\u{b5}",
            "15.0m",
            "1.5",
            "150.0",
            "15.0k",
            "1.5M",
            "15.0M",
            "15.0G",
            "1.5T",
            "150.0T",
            "15.0P",
            "1.5E",
            "15.0E",
            "15.0e21",
            "1.5e24",
            "15.0e24",
            "1.5e30",
        ];
        for (got, want) in letters.iter().zip(want) {
            assert_eq!(got, want);
        }
        assert_eq!(dec(1, 1.5e-24), "1.5e-24");
        assert_eq!(dec(1, 1.5e-25), "150.0e-27");
        assert_eq!(dec(1, 1.5e-30), "1.5e-30");
        // Rounding ties go up and the letter does not change after rounding.
        assert_eq!(dec(0, 1500.0), "2k");
        assert_eq!(dec(0, 999.96), "1000");
        assert_eq!(dec(1, 999.96), "1000.0");
        assert_eq!(dec(1, 999999.96), "1.0M");
        assert_eq!(dec(1, 999999.0), "1000.0k");
        assert_eq!(dec(1, 0.99999), "1000.0m");
        assert_eq!(dec(1, 123456789012.0), "123.5G");
        assert_eq!(NumberFormat::Engineering(1).format(15000.0), "15.0k");
        assert_eq!(NumberFormat::EngineeringSi(1).format(f64::NAN), "--");
    }

    #[test]
    fn engineering_default_and_significant_digits_follow_origin() {
        let auto = |v: f64| NumberFormat::EngineeringAuto.format(v);
        assert_eq!(auto(15000.0), "15k");
        assert_eq!(auto(0.0025), "2.5m");
        assert_eq!(auto(1234567.0), "1.23457M");
        assert_eq!(auto(12345.678), "12.34568k");
        assert_eq!(auto(999999.5), "1M");
        assert_eq!(auto(0.1), "100m");
        assert_eq!(auto(0.0), "0");
        assert_eq!(auto(-15000.0), "-15k");
        let sig = |n: u8, v: f64| NumberFormat::EngineeringSig(n).format(v);
        assert_eq!(sig(3, 15000.0), "15.0k");
        assert_eq!(sig(3, 1234567.0), "1.23M");
        assert_eq!(sig(3, 0.0025), "2.50m");
        assert_eq!(sig(3, 1.0), "1.00");
        assert_eq!(sig(3, 0.0), "0.00");
        assert_eq!(sig(2, 12345.678), "12k");
        assert_eq!(sig(1, 2.5e-3), "3m");
        assert_eq!(sig(2, 12.5), "13");
        assert_eq!(sig(4, 100.0), "100.0");
        // More integer digits than significant digits give the exponent form, except a power of ten
        // with one digit too many.
        assert_eq!(sig(1, 15.0), "2E+01");
        assert_eq!(sig(1, 100.0), "1E+02");
        assert_eq!(sig(1, 10.0), "10");
        assert_eq!(sig(2, 100.0), "100");
        assert_eq!(sig(2, 110.0), "1.1E+02");
        assert_eq!(sig(2, 101.0), "1.0E+02");
        assert_eq!(sig(2, 999.9), "1.0E+03");
        assert_eq!(sig(3, 999.9), "1000");
        assert_eq!(sig(2, 99.99), "100");
        assert_eq!(sig(1, 9.5), "10");
        assert_eq!(sig(2, 123456789012.0), "1.2E+02G");
        assert_eq!(sig(1, 1e-24), "1e-24");
        assert_eq!(sig(2, 1e-24), "1.0e-24");
    }

    #[test]
    fn engineering_powers_of_ten_keep_the_requested_significant_digits() {
        for (value, one, two) in [
            (1e-24, "1e-24", "1.0e-24"),
            (-1e-24, "-1e-24", "-1.0e-24"),
            (1e-18, "1a", "1.0a"),
            (1e-3, "1m", "1.0m"),
            (1.0, "1", "1.0"),
            (1e3, "1k", "1.0k"),
            (1e18, "1E", "1.0E"),
            (1e24, "1e24", "1.0e24"),
        ] {
            assert_eq!(NumberFormat::EngineeringSig(1).format(value), one, "{value:e}");
            assert_eq!(NumberFormat::EngineeringSig(2).format(value), two, "{value:e}");
        }
    }

    #[test]
    fn decimal_with_thousands_separators() {
        let f = NumberFormat::DecimalGrouped(2);
        assert_eq!(f.format(1234567.5), "1,234,567.50");
        assert_eq!(f.format(-1000.0), "-1,000.00");
        assert_eq!(f.format(999.0), "999.00");
        assert_eq!(NumberFormat::DecimalGrouped(0).format(1000.0), "1,000");
        assert_eq!(NumberFormat::DecimalGrouped(1).format(100000.0), "100,000.0");
    }

    #[test]
    fn month_and_weekday_formats_show_names() {
        assert_eq!(NumberFormat::Month(NameStyle::Short).format(1.0), "Jan");
        assert_eq!(NumberFormat::Month(NameStyle::Full).format(11.0), "November");
        assert_eq!(NumberFormat::Month(NameStyle::Letter).format(12.0), "D");
        assert!(!NumberFormat::Weekday(NameStyle::Full).is_date_time());
        assert!(!NumberFormat::Month(NameStyle::Short).is_date_time());
        let json = serde_json::to_string(&NumberFormat::Weekday(NameStyle::Full)).unwrap();
        assert_eq!(serde_json::from_str::<NumberFormat>(&json).unwrap(), NumberFormat::Weekday(NameStyle::Full));
    }

    #[test]
    fn month_and_weekday_numbers_follow_origins_measured_rules() {
        // Measured in Origin 2016 (column format Month and Day of Week, docs/spec/workbook-model.md).
        let month = |v: f64| NumberFormat::Month(NameStyle::Short).format(v);
        assert_eq!(
            [1.0, 2.0, 9.0, 12.0, 13.0, 14.0, 15.0].map(month),
            ["Jan", "Feb", "Sep", "Dec", "Jan", "Feb", "Mar"]
        );
        // The whole part counts: 1.5 is January, 6.9 is June, 0.5 is nothing.
        assert_eq!([1.5, 2.5, 6.9, 12.99].map(month), ["Jan", "Feb", "Jun", "Dec"]);
        for v in [0.0, 0.5, -0.5, -1.0, -8.0] {
            assert_eq!(month(v), "", "{v}");
        }
        // The cycle goes on to large numbers: 100 and 1E6 and 1E9 are April, 2147483647 is July.
        assert_eq!([100.0, 1e6, 1e9, 2_147_483_647.0].map(month), ["Apr", "Apr", "Apr", "Jul"]);
        // Past a 32-bit integer nothing is shown.
        for v in [2_147_483_648.0, 4_294_967_295.0, 3e9, 1e10, 1e300] {
            assert_eq!(month(v), "", "{v}");
        }
        assert_eq!(NumberFormat::Month(NameStyle::Full).format(8.0), "August");
        assert_eq!(NumberFormat::Month(NameStyle::Letter).format(9.0), "S");

        let day = |v: f64| NumberFormat::Weekday(NameStyle::Short).format(v);
        // 0 and 7 are Sunday, 1 is Monday and 6 is Saturday, repeating every 7.
        assert_eq!(
            [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0].map(day),
            ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
        );
        assert_eq!(
            [8.0, 9.0, 13.0, 14.0, 15.0, 100.0, 1e6].map(day),
            ["Mon", "Tue", "Sat", "Sun", "Mon", "Tue", "Mon"]
        );
        assert_eq!(
            [0.5, 1.5, 2.5, 6.9, 7.5, -0.5, -0.9999].map(day),
            ["Sun", "Mon", "Tue", "Sat", "Sun", "Sun", "Sun"]
        );
        for v in [-1.0, -1.5, -7.0, 2_147_483_648.0, 1e10, 1e19] {
            assert_eq!(day(v), "", "{v}");
        }
        assert_eq!(NumberFormat::Weekday(NameStyle::Full).format(3.0), "Wednesday");
        assert_eq!(NumberFormat::Weekday(NameStyle::Letter).format(4.0), "T");
        assert_eq!(NumberFormat::Weekday(NameStyle::Letter).format(6.0), "S");
    }

    #[test]
    fn every_date_pattern_shows_origins_text_for_a_fixed_value() {
        // 2026-11-11 13:45:10 (a Wednesday); the texts are Origin's subformats (workbook-model.md).
        let v = 2_461_355.573_032_407_6;
        let want = [
            (DatePattern::Mdy, "11/11/2026"),
            (DatePattern::MdyDash, "11-11-2026"),
            (DatePattern::Dmy, "11/11/2026"),
            (DatePattern::DmyDash, "11-11-2026"),
            (DatePattern::DmyDot, "11.11.2026"),
            (DatePattern::Iso, "2026-11-11"),
            (DatePattern::DMonY, "11-Nov-2026"),
            (DatePattern::LongDate, "Wednesday, November 11, 2026"),
            (DatePattern::MonthDay, "Nov 11"),
            (DatePattern::MonthDayNum, "11/11"),
            (DatePattern::DayOnly, "11"),
            (DatePattern::WeekdayShort, "Wed"),
            (DatePattern::WeekdayLetter, "W"),
            (DatePattern::YearOnly, "2026"),
            (DatePattern::Year2, "26"),
            (DatePattern::Yymmdd, "261111"),
            (DatePattern::MonthShort, "Nov"),
            (DatePattern::MonthLetter, "N"),
            (DatePattern::Quarter, "Q4"),
        ];
        assert_eq!(want.len(), DatePattern::ALL.len());
        for (p, text) in want {
            assert_eq!(NumberFormat::Date(p).format(v), text, "{p:?}");
        }
        // Single digits and other quarters.
        let feb5 = datetime::date_value(2026, 2, 5).unwrap();
        assert_eq!(NumberFormat::Date(DatePattern::Mdy).format(feb5), "2/5/2026");
        assert_eq!(NumberFormat::Date(DatePattern::MonthDayNum).format(feb5), "2/5");
        assert_eq!(NumberFormat::Date(DatePattern::Quarter).format(feb5), "Q1");
        assert_eq!(NumberFormat::Date(DatePattern::Year2).format(datetime::date_value(2005, 1, 1).unwrap()), "05");
    }

    #[test]
    fn every_time_pattern_shows_origins_text_for_a_fixed_value() {
        // 13:45:10.256 as a fraction of a day; the step of each pattern rounds the seconds.
        let v = (13.0 * 3600.0 + 45.0 * 60.0 + 10.256) / 86_400.0;
        let want = [
            (TimePattern::Hm, "13:45"),
            (TimePattern::H, "13"),
            (TimePattern::Hms, "13:45:10"),
            (TimePattern::HmsCs, "13:45:10.26"),
            (TimePattern::H12, "01 PM"),
            (TimePattern::Hm12, "01:45 PM"),
            (TimePattern::Ms, "45:10"),
            (TimePattern::MsCs, "45:10.26"),
            (TimePattern::Hhmm, "1345"),
            (TimePattern::Hhmmss, "134510"),
            (TimePattern::HmsMs, "13:45:10.256"),
            (TimePattern::ElapsedD, "000"),
            (TimePattern::ElapsedDh, "000:13"),
            (TimePattern::ElapsedDhm, "000:13:45"),
            (TimePattern::ElapsedDhms, "000:13:45:10"),
            (TimePattern::ElapsedDhmsCs, "000:13:45:10.26"),
            (TimePattern::ElapsedDhmsMicro, "000:13:45:10.256000"),
        ];
        assert_eq!(want.len(), TimePattern::ALL.len());
        for (p, text) in want {
            assert_eq!(NumberFormat::Time(p).format(v), text, "{p:?}");
        }
        // Midnight and noon on the 12-hour clock.
        assert_eq!(NumberFormat::Time(TimePattern::Hm12).format(0.0), "12:00 AM");
        assert_eq!(NumberFormat::Time(TimePattern::H12).format(0.5), "12 PM");
        // A calendar date never shows the serial number as an elapsed day count.
        let s = NumberFormat::DateTime(DatePattern::Iso, TimePattern::ElapsedDh).format(2461355.5);
        assert!(s.ends_with(" 12"), "{s}");
    }

    #[test]
    fn time_columns_count_hours_round_and_sign_like_origin() {
        // Every text below was shown by Origin 2016 for a Time column (workbook-model.md).
        let t = |p: TimePattern, v: f64| NumberFormat::Time(p).format(v);
        use TimePattern::*;
        // Hours do not wrap while the number is below 240 days.
        assert_eq!(t(Hm, 1.0625), "25:30");
        assert_eq!(t(Hms, 2.5), "60:00:00");
        assert_eq!(t(Hms, 100.5), "2412:00:00");
        assert_eq!(t(Hms, 230.5), "5532:00:00");
        assert_eq!(t(Hms, 239.9999), "5759:59:51");
        assert_eq!(t(Hhmm, 1.0625), "2530");
        assert_eq!(t(Hhmmss, 2.5), "600000");
        assert_eq!(t(H, 2.5), "60");
        assert_eq!(t(HmsMs, 1.0625), "25:30:00.000");
        // From 240 days on only the time of day is shown, also for dates.
        assert_eq!(t(Hms, 240.0), "00:00:00");
        assert_eq!(t(Hms, 240.0001), "00:00:09");
        assert_eq!(t(Hms, 1000.5), "12:00:00");
        assert_eq!(t(Hms, 2_461_355.5), "12:00:00");
        assert_eq!(t(Hm, 2_461_355.573_032_407), "13:45");
        // The 12-hour clock and the minute patterns wrap.
        assert_eq!(t(H12, 1.0625), "01 AM");
        assert_eq!(t(Hm12, 2.5), "12:00 PM");
        assert_eq!(t(Ms, 1.0625), "30:00");
        assert_eq!(t(Ms, 0.99999), "59:59");
        // Rounding is to the step of the pattern; the hours then do not wrap at 24.
        assert_eq!(t(Hms, 0.0004), "00:00:35");
        assert_eq!(t(HmsCs, 0.0004), "00:00:34.56");
        assert_eq!(t(Hm, 0.00068981), "00:01");
        assert_eq!(t(Hms, 0.0000058), "00:00:01");
        assert_eq!(t(HmsCs, 0.000001), "00:00:00.09");
        assert_eq!(t(Hms, 0.99999999), "24:00:00");
        assert_eq!(t(Hm, 0.99999999), "24:00");
        assert_eq!(t(HmsMs, 0.99999999), "23:59:59.999");
        assert_eq!(t(H12, 0.99999999), "12 AM");
        assert_eq!(t(Ms, 0.99999999), "00:00");
        assert_eq!(t(HmsCs, 0.0416666), "00:59:59.99");
        assert_eq!(t(Hms, 0.0416666), "01:00:00");
        // Elapsed patterns: whole days of the number, and the hours stay below or at 24.
        assert_eq!(t(ElapsedD, 1.0625), "001");
        assert_eq!(t(ElapsedDh, 1.0625), "001:01");
        assert_eq!(t(ElapsedDhm, 2.5), "002:12:00");
        assert_eq!(t(ElapsedDhms, 1.0625), "001:01:30:00");
        assert_eq!(t(ElapsedDhmsCs, 0.0007), "000:00:01:00.48");
        assert_eq!(t(ElapsedDhmsMicro, 0.99999999), "000:23:59:59.999136");
        assert_eq!(t(ElapsedDhms, 0.99999999), "000:24:00:00");
        assert_eq!(t(ElapsedDh, 2_461_355.5), "2461355:12");
        // A negative number is its magnitude behind a minus sign, even when it shows as zero.
        assert_eq!(t(Hm, -0.0625), "-01:30");
        assert_eq!(t(Hm, -1.0625), "-25:30");
        assert_eq!(t(Hms, -2.5), "-60:00:00");
        assert_eq!(t(Hms, -0.0000115741), "-00:00:01");
        assert_eq!(t(Hm, -0.0004), "-00:00");
        assert_eq!(t(Hms, -1e-9), "-00:00:00");
        assert_eq!(t(HmsCs, -0.000001), "-00:00:00.09");
        assert_eq!(t(H12, -0.0625), "-01 AM");
        assert_eq!(t(H12, -0.5), "-12 PM");
        assert_eq!(t(Hhmm, -1.0625), "-2530");
        assert_eq!(t(Ms, -1.0625), "-30:00");
        assert_eq!(t(ElapsedD, -1.0625), "-001");
        assert_eq!(t(ElapsedDh, -1.0625), "-001:01");
        assert_eq!(t(ElapsedDhm, -2.5), "-002:12:00");
        assert_eq!(t(ElapsedDhms, -1.0), "-001:00:00:00");
        assert_eq!(t(ElapsedDhmsCs, -0.0007), "-000:00:01:00.48");
        assert_eq!(t(Hms, -240.0), "-00:00:00");
        assert_eq!(t(Hms, -1000.5), "-12:00:00");
        assert_eq!(t(Hms, -2_461_355.5), "-12:00:00");
        // Zero has no sign.
        assert_eq!(t(Hms, 0.0), "00:00:00");
        assert_eq!(t(ElapsedDhm, 0.0), "000:00:00");
    }
}

#[cfg(test)]
mod custom_tests {
    use super::*;

    #[test]
    fn a_custom_format_shows_cells_and_is_saved_as_its_string() {
        let code = FormatCode::new(" #.0% ").unwrap();
        let format = NumberFormat::Custom(code);
        assert_eq!(format.format(0.125), "12.5%");
        assert_eq!(format.format(f64::NAN), "--");
        let text = serde_json::to_string(&format).unwrap();
        assert_eq!(text, r##"{"kind":"custom","digits":"#.0%"}"##);
        assert_eq!(serde_json::from_str::<NumberFormat>(&text).unwrap(), format);
        assert!(FormatCode::new("0.00").is_err());
        // A string that this build cannot read (a newer file) shows as General.
        let newer: NumberFormat = serde_json::from_str(r#"{"kind":"custom","digits":"Q9"}"#).unwrap();
        assert_eq!(newer.format(0.125), "0.125");
        assert!(NumberFormat::Custom(FormatCode::new("Dyyyy-MM-dd").unwrap()).is_date_time());
        assert!(!format.is_date_time());
    }
}
