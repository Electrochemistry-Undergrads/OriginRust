//! The digits of a number as Origin's column displays write them (rounding, scientific,
//! engineering and significant-digit forms). `argos_core::format` shows cells and tick labels
//! with these, and the custom formats of `crate::numfmt` are built on them.

/// Puts a comma between groups of three digits of the integer part of a plain decimal text.
pub fn group_thousands(s: &str) -> String {
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s),
    };
    let (int, frac) = rest.split_once('.').map_or((rest, None), |(a, b)| (a, Some(b)));
    let mut out = String::from(sign);
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    out
}

/// How many digits Engineering shows in the mantissa.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EngineeringDigits {
    /// This many digits after the point ("Set Decimal Places=").
    Decimals(usize),
    /// This many significant digits ("Significant Digits=").
    Significant(usize),
    /// Origin's "Default Decimal Digits": 5 after the point, trailing zeros dropped.
    Auto,
}

/// The SI letters Origin's Engineering display has, from 1E-18 (`a`) to 1E18 (`E`), in steps of
/// three in the exponent. The micro sign is U+00B5. Beyond them the exponent is written out.
const SI_PREFIXES: [&str; 13] = ["a", "f", "p", "n", "\u{b5}", "m", "", "k", "M", "G", "T", "P", "E"];

/// `x` (finite, not negative) written with `decimals` digits after the point, rounding ties up
/// (Origin rounds 2.5 to 3 and 12.5 to 13 where C printf gives 2 and 12).
fn fixed_half_up(x: f64, decimals: usize) -> String {
    // Fifty digits show the exact value of every double that matters here, so a tie is a tie.
    let exact = format!("{x:.50}");
    let (int, frac) = exact.split_once('.').expect("a point");
    let mut digits: Vec<u8> = int.bytes().chain(frac.bytes().take(decimals)).map(|b| b - b'0').collect();
    if frac.as_bytes().get(decimals).is_some_and(|&b| b >= b'5') {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, 1);
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let int_len = digits.len() - decimals;
    let mut text: String = digits[..int_len].iter().map(|d| char::from(b'0' + d)).collect();
    if decimals > 0 {
        text.push('.');
        text.extend(digits[int_len..].iter().map(|d| char::from(b'0' + d)));
    }
    text
}

/// Plain decimal text with `decimals` digits after the point, rounding ties up, of the plain decimal text `plain`
/// (digits with an optional point, no sign).
fn half_up_plain(plain: &str, decimals: usize) -> String {
    let (int, frac) = plain.split_once('.').unwrap_or((plain, ""));
    let frac_digits: Vec<u8> = frac.bytes().map(|b| b - b'0').collect();
    let mut digits: Vec<u8> = int.bytes().map(|b| b - b'0').collect();
    digits.extend((0..decimals).map(|i| frac_digits.get(i).copied().unwrap_or(0)));
    if frac_digits.get(decimals).is_some_and(|&d| d >= 5) {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, 1);
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let int_len = digits.len() - decimals;
    let mut text: String = digits[..int_len].iter().map(|d| char::from(b'0' + d)).collect();
    if text.is_empty() {
        text.push('0');
    }
    if decimals > 0 {
        text.push('.');
        text.extend(digits[int_len..].iter().map(|d| char::from(b'0' + d)));
    }
    text
}

/// 100 times `x` (finite, not negative) with `decimals` digits after the point, ties up. The point of the shortest
/// decimal moves by two places: the product as a double would turn 0.285 into 28.499999999999996.
pub fn percent_half_up(x: f64, decimals: usize) -> String {
    let plain = format!("{x}");
    let (int, frac) = plain.split_once('.').unwrap_or((&plain, ""));
    let frac = format!("{frac:0<2}");
    let int = format!("{int}{}", &frac[..2]);
    let int = int.trim_start_matches('0');
    half_up_plain(&format!("{}.{}", if int.is_empty() { "0" } else { int }, &frac[2..]), decimals)
}

/// `x` (finite, not negative) as plain decimal text of its value rounded to 17 significant digits, the first step
/// of the C runtime's conversion that Origin 2016's Significant and Scientific displays round from (measured
/// 2026-12-08: 0.995 with 2 significant digits shows `1.00` because 0.99499999999999999556 is 0.99500000000000000 at
/// 17 digits, while 0.95 with 1 digit shows `0.9`).
fn plain_17(x: f64) -> String {
    if x == 0.0 {
        return "0".to_string();
    }
    let sci = format!("{x:.16e}");
    let (m, e) = sci.split_once('e').expect("exponent form");
    let e: i32 = e.parse().expect("integer exponent");
    let digits: String = m.chars().filter(char::is_ascii_digit).collect();
    if e >= 16 {
        format!("{digits}{}", "0".repeat((e - 16) as usize))
    } else if e >= 0 {
        let (a, b) = digits.split_at(e as usize + 1);
        format!("{a}.{b}")
    } else {
        format!("0.{}{digits}", "0".repeat((-e - 1) as usize))
    }
}

/// Origin 2016's Set Decimal Places display: `v` with `decimals` digits after the point, rounding ties up on the
/// shortest decimal that gives the same double back (measured 2026-12-08: 2.675 with 2 decimals is `2.68`, 0.125 is
/// `0.13`, 1.005 is `1.01`, while 2.6749999999999994 is `2.67`).
pub fn fixed_shortest_half_up(v: f64, decimals: usize) -> String {
    let text = half_up_plain(&format!("{}", v.abs()), decimals);
    if v.is_sign_negative() && v != 0.0 { format!("-{text}") } else { text }
}

/// Base-10 exponent of `x` (finite, positive) after rounding it to `sig` significant digits.
fn exponent_rounded(x: f64, sig: usize) -> i32 {
    let sci = format!("{:.*e}", sig - 1, x);
    sci.split_once('e').and_then(|(_, e)| e.parse().ok()).expect("exponent form")
}

/// Origin's Engineering display: the mantissa is from 1 up to 1000 and the exponent a multiple of
/// 3, written as an SI letter from `a` to `E` (`15.0k`, `2.50m`, `150.0\u{b5}`) and as a lower
/// case exponent beyond (`1.5e21`, `150.0e-24`). Measured in Origin 2016 (workbook-model.md):
/// the letter is picked from the value rounded to 6 significant digits, and the mantissa is not
/// corrected afterwards (999.96 with one digit is `1000.0`, not `1.0k`).
pub fn format_engineering(v: f64, digits: EngineeringDigits) -> String {
    let sign = if v.is_sign_negative() && v != 0.0 { "-" } else { "" };
    let x = v.abs();
    if x == 0.0 {
        return match digits {
            EngineeringDigits::Decimals(d) => format!("{x:.d$}"),
            EngineeringDigits::Significant(n) => format!("{x:.*}", n - 1),
            EngineeringDigits::Auto => "0".to_string(),
        };
    }
    let exp3 = exponent_rounded(x, 6).div_euclid(3) * 3;
    // Parse the decimal scale instead of computing it with powi, whose rounding can differ
    // from the input literal: 1e-24 / 10f64.powi(-24) can be just below 1 and incorrectly
    // gain an extra significant digit ("1.0e-24" instead of "1e-24").
    let scale: f64 = format!("1e{exp3}").parse().expect("decimal power of ten");
    // Below the normal numbers the power is not exact (or is zero): scale up instead.
    let m = if scale >= f64::MIN_POSITIVE {
        x / scale
    } else {
        x * 1e150 * format!("1e{}", -exp3 - 150).parse().unwrap_or(1.0)
    };
    // The mantissa is the quotient as a double: Set Decimal Places rounds its shortest decimal and Significant
    // Digits its 17-digit value, ties up (measured 2026-12-08: 2675 is 2.675 and shows `2.68k` with 2 decimals but
    // `2.67k` with 3 digits, from 2.6749999999999998; 0.95 is 949.99999999999989 and shows `9.5E+02m` with 2 digits).
    let body = match digits {
        EngineeringDigits::Decimals(d) => half_up_plain(&format!("{m}"), d),
        EngineeringDigits::Auto => trim_zeros(&fixed_half_up(m, 5)).to_string(),
        EngineeringDigits::Significant(n) => significant_mantissa(&plain_17(m), n),
    };
    let idx = exp3 / 3 + 6;
    if (0..SI_PREFIXES.len() as i32).contains(&idx) {
        format!("{sign}{body}{}", SI_PREFIXES[idx as usize])
    } else {
        format!("{sign}{body}e{exp3}")
    }
}

/// A mantissa (plain decimal text, positive) with `n` significant digits: plain with the decimals that leaves; when
/// the integer part has more digits than `n` the form `1.2E+02`, except that a power of ten with one digit more than
/// `n` stays plain (`100` with two digits). Origin's rule, measured.
fn significant_mantissa(m: &str, n: usize) -> String {
    let (int, frac) = m.split_once('.').unwrap_or((m, ""));
    let digits = format!("{int}{frac}");
    let Some(first) = digits.bytes().position(|b| b != b'0') else {
        return half_up_plain("0", n - 1);
    };
    // Base-10 exponent of the leading digit.
    let e0 = int.len() as i32 - 1 - first as i32;
    let decimals = n as i32 - 1 - e0;
    if decimals >= 0 {
        return half_up_plain(m, decimals as usize);
    }
    let rest = &digits[first + 1..];
    if decimals == -1 && digits.as_bytes()[first] == b'1' && rest.bytes().all(|b| b == b'0') {
        return half_up_plain(m, 0);
    }
    // Scientific: n - 1 digits after the point, the exponent with a sign and two digits at least.
    let mut text = half_up_plain(&format!("{}.{rest}", &digits[first..=first]), n - 1);
    let mut e = e0;
    if text.starts_with("10") {
        text = half_up_plain("1", n - 1);
        e += 1;
    }
    format!("{text}E{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
}

/// Formats with at most `sig` significant digits and no trailing zeros.
/// Magnitudes below 1e-4 or at or above 1e`sig` use scientific notation
/// such as `1.5E-5`.
pub fn format_general(v: f64, sig: usize) -> String {
    if v == 0.0 {
        return "0".to_string();
    }
    if !v.is_finite() {
        return v.to_string();
    }
    let sig = sig.clamp(1, 17);
    // Round to `sig` significant digits first, then decide on the notation,
    // so that 9.9999999999 with sig = 3 becomes "10" and not "1E1".
    let sci = format!("{:.*e}", sig - 1, v);
    let (mantissa, exp) = sci.split_once('e').expect("exponent form");
    let exp: i32 = exp.parse().expect("integer exponent");
    if exp < -4 || exp >= sig as i32 {
        let m = trim_zeros(mantissa);
        format!("{m}E{exp}")
    } else {
        let decimals = (sig as i32 - 1 - exp).max(0) as usize;
        trim_zeros(&format!("{v:.decimals$}")).to_string()
    }
}

/// The text Origin writes for a number when it exports with full precision (measured with `expASC`,
/// `docs/spec/import-ascii.md` section 13): 15 significant digits, trailing zeros dropped, plain
/// notation from 1E-3 up to 1E15 (inclusive), scientific notation such as `1.5E-4` or `1.5E16`
/// (capital E, no plus sign, no leading zeros in the exponent) outside that range.
pub fn format_full_precision(v: f64) -> String {
    format_origin_digits(v, 15)
}

/// Origin's text of a number with `sig` significant digits (1 to 17), trailing zeros dropped: plain
/// from 1E-3 up to below 1E`sig`, and also for exactly 1E`sig`; otherwise scientific notation such
/// as `1.5E-4` (capital E, no plus sign, no leading zeros in the exponent). With 15 digits this is
/// [`format_full_precision`]; with 14 it is the text m2w writes into a label row (measured T726:
/// `1E-4`, `0.001`, `100000000000000`, `1.2345678901235E14`, `1E15`).
pub fn format_origin_digits(v: f64, sig: usize) -> String {
    let sig = sig.clamp(1, 17);
    if v == 0.0 {
        return "0".to_string();
    }
    if !v.is_finite() {
        return if v.is_nan() {
            String::new()
        } else if v > 0.0 {
            "inf".into()
        } else {
            "-inf".into()
        };
    }
    // Ties away from zero, as Origin (T726: 123456789012345 with 14 digits is 1.2345678901235E14).
    let sign = if v < 0.0 { "-" } else { "" };
    let (digits, exp) = round_significant(v.abs(), sig);
    let digits = digits.trim_end_matches('0');
    let sig = sig as i32;
    if !(-3..=sig).contains(&exp) || (exp == sig && digits != "1") {
        let rest = if digits.len() > 1 { format!(".{}", &digits[1..]) } else { String::new() };
        format!("{sign}{}{rest}E{exp}", &digits[..1])
    } else if exp < 0 {
        format!("{sign}0.{}{digits}", "0".repeat((-exp - 1) as usize))
    } else {
        let int_len = exp as usize + 1;
        if digits.len() <= int_len {
            format!("{sign}{digits}{}", "0".repeat(int_len - digits.len()))
        } else {
            format!("{sign}{}.{}", &digits[..int_len], &digits[int_len..])
        }
    }
}

/// Scientific notation with `digits` decimals, written like `1.50E-5`.
/// Origin's Scientific display (measured in Origin 2016, T314): the mantissa with `digits` digits
/// after the point and the exponent with a sign and at least two digits (`1.23E+02`, `5.0E-01`,
/// `0E+00`), rounding the value at 17 significant digits with ties away from zero (125 with one decimal is
/// `1.3E+02`, 0.995 with one decimal `1.0E+00`, 2.675 with two `2.67E+00`).
pub fn format_scientific(v: f64, digits: usize) -> String {
    let sign = if v.is_sign_negative() && v != 0.0 { "-" } else { "" };
    let x = v.abs();
    let (mantissa, e) = if x == 0.0 { ("0".repeat(digits + 1), 0) } else { round_significant(x, digits + 1) };
    let mut text = mantissa[..1].to_string();
    if digits > 0 {
        text.push('.');
        text.push_str(&mantissa[1..]);
    }
    format!("{sign}{text}E{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
}

/// Origin's Scientific display with Default Decimal Digits (T317): six significant digits, then the
/// trailing zeros of the mantissa dropped (`1E+02`, `1.1E+02`, `9.999E+01`).
pub fn format_scientific_auto(v: f64) -> String {
    let full = format_scientific(v, 5);
    let (mantissa, exponent) = full.split_once('E').expect("exponent form");
    format!("{}E{exponent}", trim_zeros(mantissa))
}

/// The first `n` significant digits of `x` (finite, positive) and its base-10 exponent, rounding with ties away
/// from zero the value already rounded to 17 significant digits ([`plain_17`]; T314, measured again 2026-12-08).
fn round_significant(x: f64, n: usize) -> (String, i32) {
    let exact = format!("{x:.16e}");
    let (m, e) = exact.split_once('e').expect("exponent form");
    let mut exp: i32 = e.parse().expect("exponent");
    let mut digits: Vec<u8> = m.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    let up = digits.get(n).is_some_and(|&d| d >= 5);
    digits.truncate(n);
    if up {
        let mut i = n;
        loop {
            if i == 0 {
                digits.insert(0, 1);
                digits.truncate(n);
                exp += 1;
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    (digits.iter().map(|d| char::from(b'0' + d)).collect(), exp)
}

/// Origin's plain display with "Significant Digits=" n (measured in Origin 2016, T314): with `e`
/// the exponent of the value, plain text with `n - 1 - e` decimals (zeros kept: 15 with 3 digits is
/// `15.0`, 0.0999 with 1 is `0.10`) while `-3 <= e < n`; a power of ten with `e == n` stays plain
/// (100 with 2 digits is `100`); otherwise the Scientific form with `n` significant digits
/// (`1.10E+03`, `1.23E-04`). Rounding is that of [`format_scientific`], from the 17-digit value
/// ([`plain_17`]).
pub fn format_significant(v: f64, n: usize) -> String {
    let n = n.max(1);
    let sign = if v.is_sign_negative() && v != 0.0 { "-" } else { "" };
    let x = v.abs();
    if x == 0.0 {
        return half_up_plain("0", n - 1);
    }
    let shortest = format!("{x:e}");
    let e: i32 = shortest.split_once('e').and_then(|(_, e)| e.parse().ok()).expect("exponent form");
    let decimals = n as i32 - 1 - e;
    let power_of_ten = shortest.starts_with("1e");
    if e >= -3 && decimals >= 0 {
        format!("{sign}{}", half_up_plain(&plain_17(x), decimals as usize))
    } else if decimals == -1 && power_of_ten {
        format!("{sign}{}", half_up_plain(&plain_17(x), 0))
    } else {
        format_scientific(v, n - 1)
    }
}

pub fn trim_zeros(s: &str) -> &str {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { s }
}
