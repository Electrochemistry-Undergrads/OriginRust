//! Excel formulas kept as column formulas (T417, Origin 2026's formula-preserving Excel import; Argos's own rules,
//! not measured; `docs/spec/import-export.md`, "Excel formulas").
//!
//! A column keeps its cells' formula when every data row that holds a value holds a formula and all of them are
//! one formula written for their own row: `B2 = A2*2`, `B3 = A3*2`, ... becomes `col(A)*2` (the short names of the
//! imported columns). The values stay as Excel stored them; the formula recalculates automatically from then on.
//!
//! What can be read: numbers, `+ - * / ^` and parentheses, references to cells of the same row in imported columns
//! (`A2`, `$A2`), and the functions SQRT, EXP, LN, LOG10, ABS, SIN, COS, TAN, ASIN, ACOS, ATAN, SINH, COSH, TANH,
//! ROUND and PI(). Anything else (other rows, `$` rows, ranges, other sheets, text, comparisons, other functions)
//! keeps only the stored values, with a warning. A unary minus is refused next to `^` (Excel's `-2^2` is 4).

/// Excel functions with the same meaning in Argos's formulas, and their Argos names.
const FUNCTIONS: [(&str, &str); 14] = [
    ("SQRT", "sqrt"),
    ("EXP", "exp"),
    ("LN", "ln"),
    ("LOG10", "log10"),
    ("ABS", "abs"),
    ("SIN", "sin"),
    ("COS", "cos"),
    ("TAN", "tan"),
    ("ASIN", "asin"),
    ("ACOS", "acos"),
    ("ATAN", "atan"),
    ("SINH", "sinh"),
    ("COSH", "cosh"),
    ("TANH", "tanh"),
];

/// Excel aggregate functions over a range and their Argos cell-formula names (T464; `sum` is the total in a cell).
const AGGREGATES: [(&str, &str); 4] = [("SUM", "sum"), ("AVERAGE", "mean"), ("MIN", "min"), ("MAX", "max")];

/// More Excel functions a cell formula reads (T499) and their Argos names: `IF`, the other range statistics (sample
/// STDEV and VAR, population STDEVP), and `INT` (rounds down: Argos's `floor`), `MOD` (the divisor's sign: `rmod2`),
/// `TRUNC` (`int`), `POWER`, `SIGN`, and `COUNT` of ranges (T499: `count(range,1)`, the numbers only; AND, OR and NOT
/// are rewritten by `spreadsheet_calls` before this table is used).
const CELL_FUNCTIONS: [(&str, &str); 14] = [
    ("COUNT", "count"),
    ("IF", "if"),
    ("MEDIAN", "median"),
    ("STDEV", "sd"),
    ("STDEV.S", "sd"),
    ("STDEVP", "stddevp"),
    ("STDEV.P", "stddevp"),
    ("VAR", "var"),
    ("VAR.S", "var"),
    ("POWER", "pow"),
    ("TRUNC", "int"),
    ("SIGN", "sign"),
    ("INT", "floor"),
    ("MOD", "rmod2"),
];

/// Excel's distribution functions (T786) and GAMMALN, read by [`distribution`]. Their cumulative or density flag must
/// be literally TRUE, FALSE, 1 or 0.
const DISTRIBUTIONS: &[&str] = &[
    "NORM.S.DIST",
    "NORMSDIST",
    "NORM.DIST",
    "NORMDIST",
    "NORM.S.INV",
    "NORMSINV",
    "NORM.INV",
    "NORMINV",
    "T.DIST",
    "T.DIST.RT",
    "T.DIST.2T",
    "TDIST",
    "T.INV",
    "T.INV.2T",
    "TINV",
    "CHISQ.DIST",
    "CHISQ.DIST.RT",
    "CHIDIST",
    "CHISQ.INV",
    "CHISQ.INV.RT",
    "CHIINV",
    "F.DIST",
    "F.DIST.RT",
    "FDIST",
    "F.INV",
    "F.INV.RT",
    "FINV",
    "BETA.DIST",
    "BETA.INV",
    "BETAINV",
    "GAMMA.DIST",
    "GAMMADIST",
    "GAMMA.INV",
    "GAMMAINV",
    "EXPON.DIST",
    "EXPONDIST",
    "WEIBULL.DIST",
    "WEIBULL",
    "LOGNORM.DIST",
    "LOGNORMDIST",
    "LOGNORM.INV",
    "LOGINV",
    "BINOM.DIST",
    "BINOMDIST",
    "POISSON.DIST",
    "POISSON",
    "GAMMALN",
    "GAMMALN.PRECISE",
];

/// The Argos cell formula (T448 syntax, without `=`) for the Excel formula `text` of a cell (T464): references name
/// the imported columns (`column` gives the short name of a 0-based sheet column; it must be capital letters) and
/// the data rows (`data_row` gives the 0-based data row of a 0-based sheet row); `$` markers are kept; ranges in one
/// column; numbers, `+ - * / ^`, parentheses, commas, PI(), the functions of [`FUNCTIONS`], ROUND and SUM, AVERAGE,
/// MIN and MAX, and (T499) the comparisons `= <> < > <= >=` (written `== != < > <= >=`) and the functions of
/// [`CELL_FUNCTIONS`]. `None` for anything else (other sheets, text, other functions, a header row).
pub(crate) fn translate_cell(
    text: &str,
    data_row: &dyn Fn(usize) -> Option<usize>,
    column: &dyn Fn(usize) -> Option<String>,
    logical: &dyn Fn(usize) -> bool,
) -> Option<String> {
    let text = without_prefix(text.trim().trim_start_matches('='));
    // AND, OR, NOT and COUNT become Argos's operators and count (T464, T499), or the formula is refused.
    let text = argos_core::cell_formula::spreadsheet_calls(&text)?;
    // COUNT counts the numbers of a range, but Argos keeps Excel's TRUE and FALSE as 1 and 0: refused then.
    if text.contains("count(") && columns_of(&text).into_iter().any(logical) {
        return None;
    }
    translate_inner(&text, data_row, column)
}

/// The Argos cell formula of an Excel formula without its `=` (see [`translate_cell`]); the calls of Excel's
/// functions have been rewritten already, so the text of the arguments of a distribution function comes here too.
fn translate_inner(
    text: &str,
    data_row: &dyn Fn(usize) -> Option<usize>,
    column: &dyn Fn(usize) -> Option<String>,
) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    // `$?LETTERS$?DIGITS` at `i`: (cell text in Argos, end).
    let reference = |i: usize| -> Option<(String, usize)> {
        let mut k = i;
        let col_abs = chars.get(k) == Some(&'$');
        if col_abs {
            k += 1;
        }
        let l0 = k;
        while k < chars.len() && chars[k].is_ascii_alphabetic() {
            k += 1;
        }
        let letters: String = chars[l0..k].iter().collect::<String>().to_ascii_uppercase();
        let row_abs = chars.get(k) == Some(&'$');
        if row_abs {
            k += 1;
        }
        let d0 = k;
        while k < chars.len() && chars[k].is_ascii_digit() {
            k += 1;
        }
        if letters.is_empty() || k == d0 || chars.get(k).is_some_and(|c| c.is_ascii_alphanumeric() || *c == '(') {
            return None;
        }
        let excel_row: usize = chars[d0..k].iter().collect::<String>().parse().ok()?;
        let row = data_row(excel_row.checked_sub(1)?)? + 1;
        let name = column(column_index(&letters)?)?;
        if !name.chars().all(|c| c.is_ascii_uppercase()) {
            return None;
        }
        let d = |abs: bool| if abs { "$" } else { "" };
        Some((format!("{}{name}{}{row}", d(col_abs), d(row_abs)), k))
    };
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            out.push(' ');
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || matches!(chars[i], 'e' | 'E')) {
                if matches!(chars[i], 'e' | 'E') && chars.get(i + 1).is_some_and(|n| matches!(n, '+' | '-')) {
                    i += 1;
                }
                i += 1;
            }
            let number: String = chars[start..i].iter().collect();
            number.parse::<f64>().ok()?;
            out.push_str(&number);
        } else if c.is_ascii_alphabetic() || c == '$' {
            // A function name, or a reference (with a range after `:`).
            let start = i;
            let mut k = i;
            while k < chars.len() && (chars[k].is_ascii_alphanumeric() || matches!(chars[k], '_' | '.')) {
                k += 1;
            }
            let word: String = chars[start..k].iter().collect::<String>().to_ascii_uppercase();
            if c != '$' && chars[k..].iter().find(|c| !c.is_whitespace()) == Some(&'(') {
                if word == "PI" {
                    let rest: String = chars[k..].iter().filter(|c| !c.is_whitespace()).take(2).collect();
                    if rest != "()" {
                        return None;
                    }
                    while chars[k] != ')' {
                        k += 1;
                    }
                    out.push_str("pi");
                    i = k + 1;
                    continue;
                }
                if DISTRIBUTIONS.contains(&word.as_str()) {
                    let open = (k..chars.len()).find(|&j| !chars[j].is_whitespace())?;
                    let (raw, end) = argos_core::cell_formula::call_args(&chars, open)?;
                    let text = distribution(&word, &raw, &|a: &str| translate_inner(a, data_row, column))?;
                    out.push_str(&as_operand(text));
                    i = end;
                    continue;
                }
                let name = match word.as_str() {
                    "ROUND" => "round",
                    w => {
                        FUNCTIONS.iter().chain(AGGREGATES.iter()).chain(CELL_FUNCTIONS.iter()).find(|(e, _)| *e == w)?.1
                    }
                };
                out.push_str(name);
                i = k;
                continue;
            }
            let (cell, end) = reference(i)?;
            if chars.get(end) == Some(&':') {
                let (last, end2) = reference(end + 1)?;
                let letters = |s: &str| s.chars().filter(|c| c.is_ascii_uppercase()).collect::<String>();
                if letters(&cell) != letters(&last) {
                    return None;
                }
                out.push_str(&format!("{cell}:{last}"));
                i = end2;
            } else {
                out.push_str(&cell);
                i = end;
            }
        } else if matches!(c, '+' | '-' | '*' | '/' | '^' | '(' | ')' | ',') {
            out.push(c);
            i += 1;
        } else if (c == '&' || c == '|') && chars.get(i + 1) == Some(&c) {
            // The `&&` and `||` of AND and OR (T464), written by `spreadsheet_calls`.
            out.push_str(if c == '&' { "&&" } else { "||" });
            i += 2;
        } else if c == '!' && chars[i + 1..].iter().find(|c| !c.is_whitespace()) == Some(&'(') {
            // The `!` of NOT (T464).
            out.push('!');
            i += 1;
        } else if matches!(c, '<' | '>' | '=') {
            // T499: Excel's comparisons in Argos's spelling.
            let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
            let (op, len) = match two.as_str() {
                "<>" => ("!=", 2),
                "<=" | ">=" => (two.as_str(), 2),
                _ if c == '=' => ("==", 1),
                _ => (if c == '<' { "<" } else { ">" }, 1),
            };
            out.push_str(op);
            i += len;
        } else {
            return None;
        }
    }
    (!out.trim().is_empty()).then_some(out)
}

/// The text with the prefixes `_xlfn._xlws.` and `_xlfn.` that Excel's file stores before newer function names
/// removed, outside quotes (T786): `_xlfn.NORM.S.DIST(` is `NORM.S.DIST(`.
fn without_prefix(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let (mut i, mut quoted) = (0, false);
    while i < chars.len() {
        if chars[i] == '"' {
            quoted = !quoted;
        }
        if !quoted {
            let ahead: String = chars[i..(i + 12).min(chars.len())].iter().collect::<String>().to_ascii_lowercase();
            if ahead.starts_with("_xlfn._xlws.") {
                i += 12;
                continue;
            }
            if ahead.starts_with("_xlfn.") {
                i += 6;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The 0-based sheet columns of the references in `text` (`A1`, `$B$2`).
fn columns_of(text: &str) -> Vec<usize> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '$'))
        .filter_map(|token| {
            let token = token.replace('$', "");
            let letters: String = token.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
            let digits = &token[letters.len()..];
            (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
                .then(|| column_index(&letters.to_ascii_uppercase()))
                .flatten()
        })
        .collect()
}

/// Whether `text` is one call `name(...)`, so that it needs no parentheses as an operand.
fn is_call(text: &str) -> bool {
    let Some(open) = text.find('(') else { return false };
    let name = &text[..open];
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    let mut depth = 0usize;
    for (k, c) in text[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return open + k + 1 == text.len();
                }
            }
            _ => {}
        }
    }
    false
}

/// `text` as an operand: a call stays, anything else goes into parentheses.
fn as_operand(text: String) -> String {
    if is_call(&text) { text } else { format!("({text})") }
}

/// The Argos text of an Excel distribution function `name` (upper case) with the arguments `raw` (T786). `tr`
/// translates one argument. Argos's functions keep the meaning of Excel's: the cumulative flag picks the cdf or the
/// density; the degrees of freedom of T, chi-square and F are cut to whole numbers, as Excel does, unless they
/// are written as digits. `None` when the arguments are not of the function, or Excel's meaning is not Argos's
/// (`T.DIST` as a density, `F.DIST` as a density, `BETA.DIST` with bounds).
fn distribution(name: &str, raw: &[String], tr: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let flag = |i: usize| -> Option<bool> {
        match raw.get(i)?.trim().to_ascii_uppercase().as_str() {
            "TRUE" | "1" => Some(true),
            "FALSE" | "0" => Some(false),
            _ => None,
        }
    };
    let arg = |i: usize| tr(raw.get(i)?);
    // Degrees of freedom: the whole number Excel uses.
    let whole = |i: usize| -> Option<String> {
        let t = raw.get(i)?.trim();
        if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) {
            Some(t.to_string())
        } else {
            Some(format!("int({})", arg(i)?))
        }
    };
    let n = raw.len();
    let text = match (name, n) {
        ("NORM.S.DIST", 2) => {
            let z = arg(0)?;
            if flag(1)? { format!("normcdf({z})") } else { format!("normpdf({z},0,1)") }
        }
        ("NORMSDIST", 1) => format!("normcdf({})", arg(0)?),
        ("NORM.DIST" | "NORMDIST", 4) => {
            let (x, m, s) = (arg(0)?, arg(1)?, arg(2)?);
            if flag(3)? { format!("normcdf((({x})-({m}))/({s}))") } else { format!("normpdf({x},{m},{s})") }
        }
        ("NORM.S.INV" | "NORMSINV", 1) => format!("norminv({})", arg(0)?),
        ("NORM.INV" | "NORMINV", 3) => format!("(({})+({})*norminv({}))", arg(1)?, arg(2)?, arg(0)?),
        ("T.DIST", 3) => {
            if !flag(2)? {
                return None;
            }
            format!("tcdf({},{})", arg(0)?, whole(1)?)
        }
        ("T.DIST.RT", 2) => format!("tcdf({},{},1)", arg(0)?, whole(1)?),
        ("T.DIST.2T", 2) => format!("tcdf({},{},3)", arg(0)?, whole(1)?),
        ("TDIST", 3) => {
            let tails = match raw[2].trim() {
                "1" => 1,
                "2" => 3,
                _ => return None,
            };
            format!("tcdf({},{},{tails})", arg(0)?, whole(1)?)
        }
        ("T.INV", 2) => format!("tinv({},{})", arg(0)?, whole(1)?),
        ("T.INV.2T" | "TINV", 2) => format!("-tinv(({})/2,{})", arg(0)?, whole(1)?),
        ("CHISQ.DIST", 3) => {
            if flag(2)? {
                format!("chi2cdf({},{})", arg(0)?, whole(1)?)
            } else {
                format!("gampdf({},({})/2,2)", arg(0)?, whole(1)?)
            }
        }
        ("CHISQ.DIST.RT" | "CHIDIST", 2) => format!("chi2cdf({},{},1)", arg(0)?, whole(1)?),
        ("CHISQ.INV", 2) => format!("chi2inv({},{})", arg(0)?, whole(1)?),
        ("CHISQ.INV.RT" | "CHIINV", 2) => format!("chi2inv((1-({})),{})", arg(0)?, whole(1)?),
        ("F.DIST", 4) => {
            if !flag(3)? {
                return None;
            }
            format!("fcdf({},{},{})", arg(0)?, whole(1)?, whole(2)?)
        }
        ("F.DIST.RT" | "FDIST", 3) => format!("fcdf({},{},{},1)", arg(0)?, whole(1)?, whole(2)?),
        ("F.INV", 3) => format!("finv({},{},{})", arg(0)?, whole(1)?, whole(2)?),
        ("F.INV.RT" | "FINV", 3) => format!("finv((1-({})),{},{})", arg(0)?, whole(1)?, whole(2)?),
        ("BETA.DIST", 4) => {
            let (x, a, b) = (arg(0)?, arg(1)?, arg(2)?);
            if flag(3)? { format!("betacdf({x},{a},{b})") } else { format!("betapdf({x},{a},{b})") }
        }
        ("BETA.INV" | "BETAINV", 3) => format!("betainv({},{},{})", arg(0)?, arg(1)?, arg(2)?),
        ("GAMMA.DIST" | "GAMMADIST", 4) => {
            let (x, a, b) = (arg(0)?, arg(1)?, arg(2)?);
            if flag(3)? { format!("gamcdf({x},{a},{b})") } else { format!("gampdf({x},{a},{b})") }
        }
        ("GAMMA.INV" | "GAMMAINV", 3) => format!("gaminv({},{},{})", arg(0)?, arg(1)?, arg(2)?),
        ("EXPON.DIST" | "EXPONDIST", 3) => {
            let (x, l) = (arg(0)?, arg(1)?);
            if flag(2)? { format!("expcdf({x},{l})") } else { format!("exppdf({x},{l})") }
        }
        // Excel's arguments are (x, shape, scale); Argos's wblcdf and wblpdf take the scale before the shape.
        ("WEIBULL.DIST" | "WEIBULL", 4) => {
            let (x, shape, scale) = (arg(0)?, arg(1)?, arg(2)?);
            if flag(3)? { format!("wblcdf({x},{scale},{shape})") } else { format!("wblpdf({x},{scale},{shape})") }
        }
        ("LOGNORM.DIST", 4) => {
            let (x, m, s) = (arg(0)?, arg(1)?, arg(2)?);
            if flag(3)? { format!("logncdf({x},{m},{s})") } else { format!("lognpdf({x},{m},{s})") }
        }
        ("LOGNORMDIST", 3) => format!("logncdf({},{},{})", arg(0)?, arg(1)?, arg(2)?),
        ("LOGNORM.INV" | "LOGINV", 3) => format!("logninv({},{},{})", arg(0)?, arg(1)?, arg(2)?),
        ("BINOM.DIST" | "BINOMDIST", 4) => {
            let (k, trials, p) = (arg(0)?, arg(1)?, arg(2)?);
            if flag(3)? { format!("binocdf({k},{trials},{p})") } else { format!("binopdf({k},{trials},{p})") }
        }
        ("POISSON.DIST" | "POISSON", 3) => {
            let (x, mean) = (arg(0)?, arg(1)?);
            if flag(2)? { format!("poisscdf({x},{mean})") } else { format!("poisspdf({x},{mean})") }
        }
        ("GAMMALN" | "GAMMALN.PRECISE", 1) => format!("gammaln({})", arg(0)?),
        _ => return None,
    };
    Some(text)
}

/// The 0-based column of Excel column letters (`A` 0, `Z` 25, `AA` 26).
fn column_index(letters: &str) -> Option<usize> {
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    letters
        .chars()
        .try_fold(0usize, |acc, c| c.is_ascii_uppercase().then(|| acc * 26 + (c as usize - 'A' as usize + 1)))
        .map(|n| n - 1)
}

/// The Argos formula for the Excel formula `text` of 0-based sheet row `row`, with `column` naming the imported
/// column of a 0-based sheet column; `None` when it cannot be read (see the module documentation).
pub(crate) fn translate(text: &str, row: usize, column: &dyn Fn(usize) -> Option<String>) -> Option<String> {
    let text = without_prefix(text.trim().trim_start_matches('='));
    let text = text.as_str();
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    // Whether the previous token ends an operand (so that a following + or - is binary).
    let mut operand = false;
    let (mut unary, mut power) = (false, false);
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            out.push(' ');
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && matches!(chars[i], 'e' | 'E') {
                let mut k = i + 1;
                if k < chars.len() && matches!(chars[k], '+' | '-') {
                    k += 1;
                }
                if k < chars.len() && chars[k].is_ascii_digit() {
                    i = k;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            let number: String = chars[start..i].iter().collect();
            number.parse::<f64>().ok()?;
            out.push_str(&number);
            operand = true;
        } else if c.is_ascii_alphabetic() || c == '$' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '$' | '_' | '.')) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let next = chars[i..].iter().find(|c| !c.is_whitespace()).copied();
            if next == Some('(') {
                let upper = word.to_ascii_uppercase();
                if upper == "PI" {
                    // PI() is the constant.
                    let rest: String = chars[i..].iter().filter(|c| !c.is_whitespace()).take(2).collect();
                    if rest != "()" {
                        return None;
                    }
                    while chars[i] != ')' {
                        i += 1;
                    }
                    i += 1;
                    out.push_str("pi");
                    operand = true;
                    continue;
                }
                if DISTRIBUTIONS.contains(&upper.as_str()) {
                    let open = (i..chars.len()).find(|&j| !chars[j].is_whitespace())?;
                    let (raw, end) = argos_core::cell_formula::call_args(&chars, open)?;
                    let text = distribution(&upper, &raw, &|a: &str| translate(a, row, column))?;
                    out.push_str(&as_operand(text));
                    operand = true;
                    i = end;
                    continue;
                }
                let name = if upper == "ROUND" { "round" } else { FUNCTIONS.iter().find(|(e, _)| *e == upper)?.1 };
                out.push_str(name);
                operand = false;
                continue;
            }
            if matches!(next, Some(':' | '!')) {
                return None;
            }
            // A reference: optional $, letters, digits without $ (the same row).
            let w = word.strip_prefix('$').unwrap_or(&word);
            let letters: String = w.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
            let digits = &w[letters.len()..];
            if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let excel_row: usize = digits.parse().ok()?;
            if excel_row != row + 1 {
                return None;
            }
            let name = column(column_index(&letters.to_ascii_uppercase())?)?;
            out.push_str(&format!("col({name})"));
            operand = true;
        } else {
            match c {
                '+' | '-' => {
                    if !operand {
                        unary = true;
                    }
                    operand = false;
                }
                '*' | '/' | '(' | ',' => operand = false,
                '^' => {
                    power = true;
                    operand = false;
                }
                ')' => operand = true,
                _ => return None,
            }
            out.push(c);
            i += 1;
        }
    }
    if out.trim().is_empty() || (unary && power) {
        return None;
    }
    argos_expr::Expr::parse(&out).ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(c: usize) -> Option<String> {
        (c < 4).then(|| ["A", "B", "C", "D"][c].to_string())
    }

    fn t(text: &str, row: usize) -> Option<String> {
        translate(text, row, &names)
    }

    #[test]
    fn same_row_arithmetic_and_functions_are_read() {
        assert_eq!(t("=A2*2", 1).as_deref(), Some("col(A)*2"));
        assert_eq!(t("A7^2 + SQRT($B7)", 6).as_deref(), Some("col(A)^2 + sqrt(col(B))"));
        assert_eq!(t("=ROUND(C3/1e-3, 2)*PI()", 2).as_deref(), Some("round(col(C)/1e-3, 2)*pi"));
        assert_eq!(t("=-A2+D2", 1).as_deref(), Some("-col(A)+col(D)"));
        assert_eq!(t("=log10(a2)", 1).as_deref(), Some("log10(col(A))"), "letter case of names is ignored");
    }

    #[test]
    fn cell_formulas_read_comparisons_and_more_functions() {
        // T499: a cell formula of rows 1.. as data rows 0.. (no header).
        let cell = |text: &str| translate_cell(text, &|r| Some(r), &names, &|_| false);
        assert_eq!(cell("=IF(A2>3, B2, 0)").as_deref(), Some("if(A2>3, B2, 0)"));
        assert_eq!(cell("=IF(A1<>B1,1,2)").as_deref(), Some("if(A1!=B1,1,2)"));
        assert_eq!(cell("=IF(A1=B1,1,2)+(C1<=D1)+(C1>=2)").as_deref(), Some("if(A1==B1,1,2)+(C1<=D1)+(C1>=2)"));
        assert_eq!(cell("=STDEV.S(A1:A9)/MEDIAN($B$1:$B$9)").as_deref(), Some("sd(A1:A9)/median($B$1:$B$9)"));
        assert_eq!(
            cell("=STDEVP(A1:A3)+VAR(A1:A3)+POWER(A1,2)").as_deref(),
            Some("stddevp(A1:A3)+var(A1:A3)+pow(A1,2)")
        );
        assert_eq!(
            cell("=INT(A1)+MOD(A1,3)+TRUNC(B1)+SIGN(C1)").as_deref(),
            Some("floor(A1)+rmod2(A1,3)+int(B1)+sign(C1)")
        );
        for text in ["=A1&\"x\"", "=VLOOKUP(A1,B1:C3,2)", "=TRUE"] {
            assert_eq!(cell(text), None, "{text}");
        }
    }

    #[test]
    fn and_or_not_and_count_become_operators_and_count() {
        // T464, T499: Excel's AND, OR, NOT and COUNT as Argos's &&, ||, ! and count(range,1).
        let cell = |text: &str| translate_cell(text, &|r| Some(r), &names, &|_| false);
        assert_eq!(cell("=IF(AND(A1>1,B1<=2),1,0)").as_deref(), Some("if(((A1>1)&&(B1<=2)),1,0)"));
        assert_eq!(cell("=OR(A1=1,NOT(B1<>2))").as_deref(), Some("((A1==1)||((!(B1!=2))))"));
        assert_eq!(cell("=NOT(A1>2)").as_deref(), Some("(!(A1>2))"));
        assert_eq!(cell("=COUNT(A1:A3)").as_deref(), Some("count(A1:A3,1)"));
        assert_eq!(cell("=count ( $A$1:A2 , B1:B3 )").as_deref(), Some("(count($A$1:A2,1)+count(B1:B3,1))"));
        assert_eq!(cell("=AND(ROUND(A1,2)>1,B1<2)").as_deref(), Some("((round(A1,2)>1)&&(B1<2))"));
        assert_eq!(cell("=AND(A1>1,OR(B1>2,C1>3))").as_deref(), Some("((A1>1)&&(((B1>2)||(C1>3))))"));
        // The values: Excel's AND, OR and NOT of literals give 5 here.
        let host = argos_expr::SimpleHost::new();
        let value = |text: &str| argos_expr::Expr::parse(&cell(text).unwrap()).unwrap().eval(&host).unwrap();
        assert_eq!(value("=IF(AND(2>1,NOT(3>4)),5,6)"), 5.0);
        assert_eq!(value("=IF(OR(1>2,AND(1=1,2<>3)),5,6)"), 5.0);
        assert_eq!(value("=IF(AND(1>2,1=1),5,6)"), 6.0);
        for text in [
            "=AND(A1:A3)",
            "=AND(A1,B1>2)",
            "=AND()",
            "=AND(A1,)",
            "=NOT(A1>1,B1>1)",
            "=NOT()",
            "=NOT(A1:A3)",
            "=COUNT(A1)",
            "=COUNT(A1:A1)",
            "=COUNT(A1:A3,1)",
            "=COUNTIF(A1:A3,1)",
            "=Sheet1!A1",
            "=AND(A1>1,Sheet1!A1)",
        ] {
            assert_eq!(cell(text), None, "{text}");
        }
    }

    #[test]
    fn count_of_a_column_with_logical_cells_keeps_its_value() {
        // A TRUE or FALSE cell is 1 or 0 in Argos, but Excel's COUNT does not count it: such a range is refused.
        let a_logical = |c: usize| c == 0;
        let b_logical = |c: usize| c == 1;
        assert_eq!(translate_cell("=COUNT(A1:A3)", &|r| Some(r), &names, &a_logical), None);
        assert_eq!(
            translate_cell("=COUNT(B1:B3)", &|r| Some(r), &names, &a_logical).as_deref(),
            Some("count(B1:B3,1)")
        );
        assert_eq!(
            translate_cell("=COUNT(A1:A3)", &|r| Some(r), &names, &b_logical).as_deref(),
            Some("count(A1:A3,1)")
        );
        assert_eq!(
            translate_cell("=AND(A1>1,A2<2)", &|r| Some(r), &names, &a_logical).as_deref(),
            Some("((A1>1)&&(A2<2))"),
            "AND of comparisons reads the values as before"
        );
    }

    /// The value of a distribution formula with literal arguments, as Argos computes the translated text.
    fn value(text: &str) -> f64 {
        let out = t(text, 0).unwrap_or_else(|| panic!("{text} is refused"));
        argos_expr::Expr::parse(&out).unwrap().eval(&argos_expr::SimpleHost::new()).unwrap()
    }

    #[test]
    fn distribution_functions_become_argos_functions_with_their_arguments() {
        // T786: Excel's argument order, tails and flags (the column translator; the cell translator is the same).
        assert_eq!(t("=NORM.DIST(A2,B2,C2,TRUE)", 1).as_deref(), Some("normcdf(((col(A))-(col(B)))/(col(C)))"));
        assert_eq!(t("=NORM.DIST(A2,B2,C2,FALSE)", 1).as_deref(), Some("normpdf(col(A),col(B),col(C))"));
        // WEIBULL takes the shape before the scale; Argos's wblcdf the scale before the shape.
        assert_eq!(t("=WEIBULL.DIST(A2,B2,C2,TRUE)", 1).as_deref(), Some("wblcdf(col(A),col(C),col(B))"));
        assert_eq!(t("=T.DIST.2T(A2,3)", 1).as_deref(), Some("tcdf(col(A),3,3)"), "tail 3 is both tails");
        assert_eq!(
            t("=T.DIST.RT(A2,B2)", 1).as_deref(),
            Some("tcdf(col(A),int(col(B)),1)"),
            "df is cut to a whole number"
        );
        assert_eq!(t("=TDIST(A2,3,2)", 1).as_deref(), Some("tcdf(col(A),3,3)"));
        assert_eq!(t("=1-_xlfn.NORM.S.DIST(A2/2,TRUE)", 1).as_deref(), Some("1-normcdf(col(A)/2)"));
        assert_eq!(t("=-_xlfn.T.INV.2T(0.05,A2)", 1).as_deref(), Some("-(-tinv((0.05)/2,int(col(A))))"));
        // The cell translator: the same, and a nested function of a range statistic keeps its range.
        let cell = |text: &str| translate_cell(text, &|r| Some(r), &names, &|_| false);
        assert_eq!(cell("=_xlfn.STDEV.S(A1:A9)/2").as_deref(), Some("sd(A1:A9)/2"));
        assert_eq!(cell("=_xlfn.NORM.S.INV(_xlfn.NORM.S.DIST(A2,TRUE))").as_deref(), Some("norminv(normcdf(A2))"));
        assert_eq!(cell("=CHISQ.DIST.RT(B1,C1)").as_deref(), Some("chi2cdf(B1,int(C1),1)"));
        assert_eq!(cell("=CHISQ.DIST.RT(B1,2)+1").as_deref(), Some("chi2cdf(B1,2,1)+1"));
    }

    #[test]
    fn distribution_functions_give_the_values_excel_gives() {
        // Reference values: the normal ones from erf, the others in closed form (Poisson sums, exact fractions, the
        // df = 1 and df = 2 forms, the exponential and Weibull laws), computed in double precision.
        for (text, want) in [
            ("=NORM.DIST(42,40,1.5,TRUE)", 0.9087887802741321),
            ("=NORM.S.DIST(1,FALSE)", 0.24197072451914337),
            ("=NORMSDIST(1)", 0.8413447460685429),
            ("=T.DIST.2T(1.5,2)", 0.2723931248910011),
            ("=T.DIST.RT(2.7,2.5)", 0.5 - 2.7 / (2.0 * 2.7f64.mul_add(2.7, 2.0).sqrt())),
            ("=T.DIST.RT(1,1)", 0.25),
            ("=T.DIST.2T(1,1)", 0.5),
            ("=T.INV.2T(0.5,1)", 1.0),
            ("=T.INV(0.75,1)", 1.0),
            ("=TDIST(1,1,1)", 0.25),
            ("=CHISQ.DIST.RT(18.307,10)", 0.05000058909139812),
            ("=CHISQ.DIST.RT(2,2.9)", (-1.0f64).exp()),
            ("=CHIDIST(2,2)", (-1.0f64).exp()),
            ("=CHISQ.DIST(2,2,FALSE)", 0.18393972058572117),
            ("=CHISQ.INV(0.5,2)", 1.3862943611198906),
            ("=F.DIST.RT(3,2,4)", 0.16),
            ("=FINV(0.5,2,4)", 0.8284271247461903),
            ("=WEIBULL.DIST(105,20,100,TRUE)", 0.9295813900692769),
            ("=WEIBULL.DIST(2,1,4,TRUE)", 0.3934693402873666),
            ("=BINOM.DIST(6,10,0.5,FALSE)", 0.205078125),
            ("=BINOM.DIST(6,10,0.5,TRUE)", 0.828125),
            ("=POISSON.DIST(2,5,TRUE)", 0.12465201948308113),
            ("=LOGNORM.DIST(1,0,1,FALSE)", 0.3989422804014327),
            ("=LOGNORM.DIST(1,0,1,TRUE)", 0.5),
            ("=GAMMALN(5)", 3.1780538303479458),
            ("=EXPON.DIST(1,2,TRUE)", 0.8646647167633873),
            ("=GAMMA.DIST(2,1,1,TRUE)", 0.8646647167633873),
            ("=GAMMA.DIST(2,1,2,FALSE)", 0.18393972058572117),
            ("=BETA.DIST(0.5,2,2,TRUE)", 0.5),
            ("=BETA.DIST(0.25,1,1,FALSE)", 1.0),
            ("=BETA.DIST(0.25,2,1,TRUE)", 0.0625),
            ("=NORM.INV(0.5,10,2)", 10.0),
        ] {
            let got = value(text);
            assert!((got - want).abs() < 1e-9, "{text}: {got} instead of {want}");
        }
    }

    #[test]
    fn distribution_functions_that_differ_from_argos_are_refused() {
        for text in [
            "=NORM.S.DIST(A2,B2)",
            "=NORM.S.DIST(A2,2,TRUE)",
            "=NORM.DIST(A2,B2,C2)",
            "=T.DIST(A2,3,FALSE)",
            "=F.DIST(A2,3,4,FALSE)",
            "=BETA.DIST(A2,1,2,TRUE,0,1)",
            "=TDIST(A2,3,0)",
            "=CHISQ.DIST(A2,3,TRUE,1)",
            "=NORM.S.DIST(A3,TRUE)",
        ] {
            assert_eq!(t(text, 1), None, "{text}");
        }
        assert_eq!(translate_cell("=_xlfn.NORM.S.DIST(A2,B1)", &|r| Some(r), &names, &|_| false), None);
    }

    #[test]
    fn other_rows_ranges_and_unknown_things_are_refused() {
        for (text, row) in [
            ("=A3*2", 1),
            ("=A$2*2", 1),
            ("=SUM($A$2:A2)", 1),
            ("=Sheet2!A2", 1),
            ("=IF(A2>1,1,0)", 1),
            ("=A2&\"x\"", 1),
            ("=E2*2", 1),
            ("=-A2^2", 1),
            ("=A2%", 1),
            ("=", 1),
            ("=TRUE", 1),
        ] {
            assert_eq!(t(text, row), None, "{text}");
        }
    }
}
