//! JCAMP-DX spectra (`.jdx`, `.dx`, `.jcm`) as workbooks (T646; the reading follows the public JCAMP-DX text
//! standard, the layout Origin 2016's JCAMP filter measured on hand-made files; `docs/spec/import-jcamp.md`).
//!
//! A file is a list of labelled records `##LABEL=value`; text after `$$` on a line is a comment. A block runs from
//! `##TITLE=` to `##END=`; a compound file (`##BLOCKS=`) nests blocks inside a link block. As in Origin, the file
//! becomes one sheet named after it, and every block with data adds an X and a Y column, with `##XUNITS=` and
//! `##YUNITS=` as their units and no long names. Labels compare without case, spaces, `-`, `/` or `_` (`##X UNITS` is
//! `##XUNITS`).
//!
//! The data records are:
//! - `##XYDATA=(X++(Y..Y))`: each line holds an X and then Y values at equal X steps, written plainly (AFFN) or in the
//!   compressed ASDF forms: SQZ (`@A-I a-i` begin a value with its sign and first digit), DIF (`%J-R j-r` begin a
//!   difference from the value before), DUP (`S-Z s` give how many times the value or difference before occurs). After
//!   a line that ends in DIF form the next line starts with the last Y again (the Y check), which is checked and
//!   dropped. X runs evenly from `##FIRSTX` to `##LASTX` over the values read; without them the lines' X values times
//!   `##XFACTOR` are used, with `##DELTAX` (or the step between lines) inside a line. Y values are multiplied by
//!   `##YFACTOR`.
//! - `##XYPOINTS=(XY..XY)` and `##PEAK TABLE=(XY..XY)` (or `(XYW..XYW)`, `(XYM..XYM)`, whose third column is named
//!   Width or Multiplicity): groups of plain numbers, separated by commas, semicolons or spaces; X times `##XFACTOR`,
//!   Y times `##YFACTOR`. Origin 2016 refuses a peak table; Sheaf reads it.
//!
//! `##NTUPLES` blocks (multi-dimensional NMR and MS data) are not read; the import says so.

use crate::error::IoError;
use sheaf_core::ColumnId;
use sheaf_core::column::{Column, ColumnData, Designation, default_short_name};
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{WindowId, Workbook, Worksheet};

/// The most points read per block.
const MAX_POINTS: usize = 50_000_000;

/// What a JCAMP-DX file gave.
#[derive(Debug, Clone)]
pub struct JcampImport {
    pub workbook: Workbook,
    /// The text records of every block (not the data), in file order, labels as written.
    pub header: Vec<(String, String)>,
    pub warnings: Vec<String>,
}

/// A record's label with case, spaces, `-`, `/` and `_` removed, when `line` starts one.
fn label_of(line: &str) -> Option<String> {
    let rest = line.trim_start_matches('\u{feff}').trim_start().strip_prefix("##")?;
    let end = rest.find('=')?;
    Some(normal(&rest[..end]))
}

fn normal(label: &str) -> String {
    label.chars().filter(|c| !matches!(c, ' ' | '-' | '/' | '_' | '\t')).flat_map(char::to_uppercase).collect()
}

/// Whether `text` reads like a JCAMP-DX file: its first record is `##TITLE=` and a `##JCAMP-DX=` record follows soon.
pub fn looks_like_jcamp(text: &str) -> bool {
    let mut lines = text.lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty());
    let first = lines.find(|l| !l.starts_with("$$"));
    first.and_then(label_of).as_deref() == Some("TITLE")
        && text.lines().take(60).any(|l| label_of(l).as_deref() == Some("JCAMPDX"))
}

/// One record: the label as written, its normalized form, the value on its own line and the lines after it.
struct Record {
    raw: String,
    label: String,
    value: String,
    lines: Vec<String>,
}

impl Record {
    /// The value with its continuation lines, for text records.
    fn text(&self) -> String {
        let mut all = vec![self.value.clone()];
        all.extend(self.lines.iter().cloned());
        all.retain(|l| !l.is_empty());
        all.join(" ")
    }
}

fn records(text: &str) -> Vec<Record> {
    let mut out: Vec<Record> = Vec::new();
    for line in text.lines() {
        let line = line.trim_start_matches('\u{feff}');
        let line = line.split("$$").next().unwrap_or("").trim();
        if let Some(label) = label_of(line) {
            let rest = line.trim_start().strip_prefix("##").unwrap_or(line);
            let (raw, value) = rest.split_once('=').unwrap_or((rest, ""));
            out.push(Record { raw: raw.trim().to_string(), label, value: value.trim().to_string(), lines: Vec::new() });
        } else if let Some(last) = out.last_mut()
            && !line.is_empty()
        {
            last.lines.push(line.to_string());
        }
    }
    out
}

/// A block's records, from its `##TITLE=` to its `##END=`.
struct Block {
    /// Its place among the titles of the file.
    order: usize,
    records: Vec<Record>,
}

impl Block {
    fn get(&self, label: &str) -> Option<&Record> {
        self.records.iter().find(|r| r.label == label)
    }

    fn text(&self, label: &str) -> Option<String> {
        self.get(label).map(Record::text).filter(|t| !t.is_empty())
    }

    fn number(&self, label: &str) -> Option<f64> {
        self.get(label).and_then(|r| r.value.trim().parse::<f64>().ok()).filter(|v| v.is_finite())
    }
}

fn blocks(records: Vec<Record>, warnings: &mut Vec<String>) -> Vec<Block> {
    let mut done = Vec::new();
    let mut open: Vec<Block> = Vec::new();
    for r in records {
        match r.label.as_str() {
            "TITLE" => {
                let order = done.len() + open.len();
                open.push(Block { order, records: vec![r] });
            }
            "END" => {
                if let Some(b) = open.pop() {
                    done.push(b);
                }
            }
            _ => {
                if let Some(b) = open.last_mut() {
                    b.records.push(r);
                }
            }
        }
    }
    if !open.is_empty() {
        warnings.push("the file ends inside a block (no ##END=); its records were read".to_string());
        while let Some(b) = open.pop() {
            done.push(b);
        }
    }
    // Inner blocks end first; put them back in the order their titles came.
    done.sort_by_key(|b| b.order);
    done
}

/// The kinds of ASDF tokens.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Value,
    Dif,
    Dup,
}

/// The kind, sign and first digit a character starts, when it starts a token.
fn token_start(c: char) -> Option<(Kind, String)> {
    let digit = |base: char, minus: bool| {
        let d = (b'0' + c as u8 - base as u8 + 1) as char;
        (if minus { "-" } else { "" }).to_string() + &d.to_string()
    };
    Some(match c {
        '0'..='9' | '.' => (Kind::Value, c.to_string()),
        '+' => (Kind::Value, String::new()),
        '-' => (Kind::Value, "-".to_string()),
        '@' => (Kind::Value, "0".to_string()),
        'A'..='I' => (Kind::Value, digit('A', false)),
        'a'..='i' => (Kind::Value, digit('a', true)),
        '%' => (Kind::Dif, "0".to_string()),
        'J'..='R' => (Kind::Dif, digit('J', false)),
        'j'..='r' => (Kind::Dif, digit('j', true)),
        'S'..='Z' => (Kind::Dup, digit('S', false)),
        's' => (Kind::Dup, "9".to_string()),
        _ => return None,
    })
}

/// One data line of `##XYDATA=`: its numbers (the X first) and whether it ends in DIF form. `carry` is the last Y of
/// the line before, for a difference that starts a line.
fn decode_line(line: &str, carry: Option<f64>) -> Result<(Vec<f64>, bool), String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out: Vec<f64> = Vec::new();
    let mut last_dif: Option<f64> = None;
    let mut ends_dif = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if matches!(c, ' ' | '\t' | ',' | ';') {
            i += 1;
            continue;
        }
        if c == '?' {
            out.push(f64::NAN);
            last_dif = None;
            ends_dif = false;
            i += 1;
            continue;
        }
        let Some((kind, mut digits)) = token_start(c) else {
            return Err(format!("the character {c:?} is not part of the data"));
        };
        let plain = matches!(c, '0'..='9' | '.' | '+' | '-');
        i += 1;
        while i < chars.len() {
            let d = chars[i];
            let exponent = plain
                && matches!(d, 'E' | 'e')
                && matches!(chars.get(i + 1), Some('+' | '-'))
                && chars.get(i + 2).is_some_and(char::is_ascii_digit);
            if d.is_ascii_digit() || d == '.' {
                digits.push(d);
                i += 1;
            } else if exponent {
                digits.push('E');
                digits.push(chars[i + 1]);
                i += 2;
            } else {
                break;
            }
        }
        match kind {
            Kind::Value => {
                let v: f64 = digits.parse().map_err(|_| format!("{digits:?} is not a number"))?;
                out.push(v);
                last_dif = None;
                ends_dif = false;
            }
            Kind::Dif => {
                let d: f64 = digits.parse().map_err(|_| format!("{digits:?} is not a difference"))?;
                let base = if out.len() > 1 { out.last().copied() } else { carry };
                let Some(base) = base else {
                    return Err("a difference has no value before it".to_string());
                };
                out.push(base + d);
                last_dif = Some(d);
                ends_dif = true;
            }
            Kind::Dup => {
                let n: usize = digits.parse().map_err(|_| format!("{digits:?} is not a count"))?;
                let Some(&last) = out.last() else {
                    return Err("a repeat count has no value before it".to_string());
                };
                if n > MAX_POINTS {
                    return Err(format!("a repeat count of {n} is too large"));
                }
                let mut v = last;
                for _ in 1..n {
                    v += last_dif.unwrap_or(0.0);
                    out.push(if last_dif.is_some() { v } else { last });
                }
            }
        }
    }
    Ok((out, ends_dif))
}

/// The X and Y values of a `##XYDATA=(X++(Y..Y))` block.
fn xydata(block: &Block, lines: &[String], warnings: &mut Vec<String>) -> Result<(Vec<f64>, Vec<f64>), String> {
    let mut ys: Vec<f64> = Vec::new();
    let mut starts: Vec<(f64, usize)> = Vec::new();
    let mut prev_dif = false;
    let mut carry: Option<f64> = None;
    let mut check_warned = false;
    for (n, line) in lines.iter().enumerate() {
        let (values, ends_dif) = decode_line(line, carry).map_err(|e| format!("data line {}: {e}", n + 1))?;
        let Some((&x, mut y)) = values.split_first() else { continue };
        let mut first = ys.len();
        if prev_dif && !y.is_empty() {
            if let Some(&last) = ys.last() {
                let same = (y[0] - last).abs() <= 1e-9 * last.abs().max(1.0) || (y[0].is_nan() && last.is_nan());
                if !same && !check_warned {
                    warnings.push(format!(
                        "the Y check value on data line {} is {} but the line before ended at {last}",
                        n + 1,
                        y[0]
                    ));
                    check_warned = true;
                }
                first -= 1;
            }
            y = &y[1..];
        }
        starts.push((x, first));
        if let Some(&last) = values.last().filter(|_| values.len() > 1) {
            carry = Some(last);
        }
        ys.extend_from_slice(y);
        if ys.len() > MAX_POINTS {
            return Err(format!("more than {MAX_POINTS} points"));
        }
        prev_dif = ends_dif;
    }
    let n = ys.len();
    if let Some(expected) = block.number("NPOINTS")
        && expected as usize != n
    {
        warnings.push(format!("##NPOINTS= says {expected} points but {n} were read"));
    }
    let xfactor = block.number("XFACTOR").unwrap_or(1.0);
    let yfactor = block.number("YFACTOR").unwrap_or(1.0);
    let xs: Vec<f64> = match (block.number("FIRSTX"), block.number("LASTX")) {
        (Some(a), Some(b)) if n > 1 => (0..n).map(|i| a + (b - a) * i as f64 / (n - 1) as f64).collect(),
        (Some(a), _) if n == 1 => vec![a],
        _ => {
            // The lines' own X values, stepping by DELTAX (or the step to the next line) inside each line.
            let delta = block.number("DELTAX");
            let mut xs = vec![f64::NAN; n];
            let mut step = delta.unwrap_or(f64::NAN);
            for (k, &(x, at)) in starts.iter().enumerate() {
                let x0 = x * xfactor;
                let end = starts.get(k + 1).map_or(n, |s| s.1);
                if delta.is_none()
                    && let Some(&(next, next_at)) = starts.get(k + 1)
                    && next_at > at
                {
                    step = (next * xfactor - x0) / (next_at - at) as f64;
                }
                for (j, slot) in xs.iter_mut().enumerate().take(end).skip(at) {
                    *slot = x0 + step * (j - at) as f64;
                }
            }
            if n > 1 && step.is_nan() {
                warnings.push("no ##FIRSTX=/##LASTX= and no step between lines: X is missing".to_string());
            }
            xs
        }
    };
    Ok((xs, ys.into_iter().map(|y| y * yfactor).collect()))
}

/// The groups of a `##XYPOINTS=` or `##PEAK TABLE=` block, `width` numbers each.
fn groups(lines: &[String], width: usize, warnings: &mut Vec<String>) -> Result<Vec<Vec<f64>>, String> {
    let mut numbers = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        for token in line.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|t| !t.is_empty()) {
            let v = if token == "?" {
                f64::NAN
            } else {
                token.parse::<f64>().map_err(|_| format!("data line {}: {token:?} is not a number", n + 1))?
            };
            numbers.push(v);
        }
        if numbers.len() > MAX_POINTS * width {
            return Err(format!("more than {MAX_POINTS} points"));
        }
    }
    if numbers.len() % width != 0 {
        warnings.push(format!("{} numbers left over after the last group of {width}", numbers.len() % width));
    }
    let mut columns = vec![Vec::with_capacity(numbers.len() / width); width];
    for group in numbers.chunks_exact(width) {
        for (c, v) in columns.iter_mut().zip(group) {
            c.push(*v);
        }
    }
    Ok(columns)
}

/// The sheet name Origin gives an imported file: its name without the extension, at most 31 characters.
fn sheet_name(file_name: &str) -> String {
    let stem = std::path::Path::new(file_name).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
    let name: String = stem.chars().filter(|c| !c.is_control()).take(31).collect();
    if name.trim().is_empty() { "Sheet1".to_string() } else { name }
}

fn column(index: usize, designation: Designation, values: Vec<f64>, units: &str) -> Column {
    let mut col =
        Column::new(ColumnId(index as u64 + 1), default_short_name(index), designation, ColumnData::numeric(values));
    col.units = units.to_string();
    col
}

/// Reads the text of a JCAMP-DX file; `file_name` titles the workbook and names its sheet.
pub fn read_jcamp(text: &str, file_name: &str) -> Result<JcampImport, IoError> {
    let fail = |detail: String| IoError::NoData { source_name: file_name.to_string(), detail };
    if !looks_like_jcamp(text) {
        return Err(fail("this is not a JCAMP-DX file (no ##TITLE= and ##JCAMP-DX= records)".into()));
    }
    let mut warnings = Vec::new();
    let all = blocks(records(text), &mut warnings);
    let mut sheet = Worksheet::new(sheet_name(file_name));
    let mut header = Vec::new();
    for block in &all {
        for r in &block.records {
            if !matches!(r.label.as_str(), "XYDATA" | "XYPOINTS" | "PEAKTABLE" | "DATATABLE") {
                header.push((r.raw.clone(), r.text()));
            }
        }
        let title = block.text("TITLE").unwrap_or_default();
        if block.get("NTUPLES").is_some() {
            warnings.push(format!("block {title:?} holds ##NTUPLES= data, which is not read"));
            continue;
        }
        let Some(data) = block.records.iter().find(|r| matches!(r.label.as_str(), "XYDATA" | "XYPOINTS" | "PEAKTABLE"))
        else {
            continue;
        };
        let form: String = data.value.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_uppercase).collect();
        let xunits = block.text("XUNITS").unwrap_or_default();
        let yunits = block.text("YUNITS").unwrap_or_default();
        let what = |e: String| fail(format!("block {title:?}: {e}"));
        // Every block adds its X and Y columns to the one sheet, as Origin 2016 does.
        let at = sheet.columns.len();
        if data.label == "XYDATA" {
            if !(form.starts_with("(X++(") && form.ends_with("))")) {
                return Err(what(format!("##XYDATA={} is not of the form (X++(Y..Y))", data.value)));
            }
            let (xs, ys) = xydata(block, &data.lines, &mut warnings).map_err(what)?;
            sheet.columns.push(column(at, Designation::X, xs, &xunits));
            sheet.columns.push(column(at + 1, Designation::Y, ys, &yunits));
        } else {
            let letters: String = form
                .trim_start_matches('(')
                .split("..")
                .next()
                .unwrap_or("")
                .chars()
                .filter(char::is_ascii_alphabetic)
                .collect();
            if !(letters.starts_with("XY") && (2..=3).contains(&letters.len())) {
                return Err(what(format!("##{}={} is not of the form (XY..XY)", data.raw, data.value)));
            }
            let mut cols = groups(&data.lines, letters.len(), &mut warnings).map_err(what)?.into_iter();
            let xfactor = block.number("XFACTOR").unwrap_or(1.0);
            let yfactor = block.number("YFACTOR").unwrap_or(1.0);
            let xs = cols.next().unwrap_or_default().into_iter().map(|x| x * xfactor).collect();
            let ys = cols.next().unwrap_or_default().into_iter().map(|y| y * yfactor).collect();
            sheet.columns.push(column(at, Designation::X, xs, &xunits));
            sheet.columns.push(column(at + 1, Designation::Y, ys, &yunits));
            if let Some(third) = cols.next() {
                let mut w = column(at + 2, Designation::Y, third, "");
                w.long_name = if letters.ends_with('W') { "Width" } else { "Multiplicity" }.to_string();
                sheet.columns.push(w);
            }
        }
    }
    if sheet.columns.is_empty() {
        return Err(fail("no block holds ##XYDATA=, ##XYPOINTS= or ##PEAK TABLE= data that can be read".into()));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.to_string();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(file_name, "jcamp"));
    Ok(JcampImport { workbook, header, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> JcampImport {
        read_jcamp(text, "test.jdx").unwrap()
    }

    fn col(r: &JcampImport, c: usize) -> Vec<f64> {
        r.workbook.sheets[0].columns[c].numeric().unwrap().to_vec()
    }

    #[test]
    fn plain_xydata_reads_with_factors_and_units() {
        let text = "##TITLE= Water\n##JCAMP-DX= 4.24\n##DATA TYPE= INFRARED SPECTRUM\n##XUNITS= 1/CM\n\
                    ##YUNITS= ABSORBANCE\n##XFACTOR= 1\n##YFACTOR= 0.5\n##FIRSTX= 400\n##LASTX= 700\n\
                    ##NPOINTS= 4\n##XYDATA=(X++(Y..Y))\n400 100 200 $$ a comment\n600 300 400\n##END=\n";
        assert!(looks_like_jcamp(text));
        let r = read(text);
        assert_eq!(col(&r, 0), [400.0, 500.0, 600.0, 700.0]);
        assert_eq!(col(&r, 1), [50.0, 100.0, 150.0, 200.0]);
        // Origin 2016's layout: the sheet is named after the file, units from XUNITS and YUNITS, no long names.
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "test");
        assert_eq!(s.columns[0].units, "1/CM");
        assert_eq!((s.columns[1].long_name.as_str(), s.columns[1].units.as_str()), ("", "ABSORBANCE"));
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert!(r.header.iter().any(|(k, v)| k == "DATA TYPE" && v == "INFRARED SPECTRUM"));
    }

    #[test]
    fn asdf_forms_decode_with_the_y_check() {
        // 10 20 30 30 30 -5 written as SQZ and DIF with DUP; the next line repeats -5 as the Y check.
        assert_eq!(decode_line("1A0J0T%S", None).unwrap(), (vec![1.0, 10.0, 20.0, 30.0, 30.0], true));
        assert_eq!(decode_line("1A0J0T%T", None).unwrap(), (vec![1.0, 10.0, 20.0, 30.0, 30.0, 30.0], true));
        assert_eq!(decode_line("5a2@C", None).unwrap(), (vec![5.0, -12.0, 0.0, 3.0], false));
        assert_eq!(decode_line("5A1U", None).unwrap(), (vec![5.0, 11.0, 11.0, 11.0], false));
        assert_eq!(decode_line("7 1.5E+03,-2;?", None).unwrap().0[1..3], [1500.0, -2.0]);
        assert!(decode_line("7 ?", None).unwrap().0[1].is_nan());
        assert_eq!(decode_line("9j", Some(4.0)).unwrap(), (vec![9.0, 3.0], true));
        // The second line's check value 60 is not the 40 the first ended at: a warning, and it is dropped.
        let text = "##TITLE=dif\n##JCAMP-DX=5.01\n##FIRSTX=0\n##LASTX=3\n##NPOINTS=6\n##XYDATA=(X++(Y..Y))\n\
                    0A0J0K0\n3F0j5\n6E5\n##END=";
        let r = read(text);
        assert_eq!(col(&r, 1), [10.0, 20.0, 40.0, 45.0]);
        // Four points over FIRSTX..LASTX, NPOINTS said six.
        assert_eq!(col(&r, 0), [0.0, 1.0, 2.0, 3.0]);
        assert!(r.warnings.iter().any(|w| w.contains("check value")), "{:?}", r.warnings);
        assert!(r.warnings.iter().any(|w| w.contains("NPOINTS")));
    }

    #[test]
    fn a_good_check_value_is_dropped_quietly() {
        // Each line after a DIF line starts with the Y check (2, then 4, then 5), dropped.
        let text = "##TITLE=t\n##JCAMP-DX=5.01\n##FIRSTX=1\n##LASTX=6\n##NPOINTS=6\n##XYDATA=(X++(Y..Y))\n\
                    1@JJ\n3BJJ\n5DJ\n6E\n##END=";
        let r = read(text);
        assert_eq!(col(&r, 1), [0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
        assert_eq!(col(&r, 0), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn without_firstx_the_line_x_values_are_used() {
        let text = "##TITLE=t\n##JCAMP-DX=4.24\n##XFACTOR=2\n##XYDATA=(X++(Y..Y))\n10 1 2\n12 3 4\n##END=";
        let r = read(text);
        assert_eq!(col(&r, 0), [20.0, 22.0, 24.0, 26.0]);
        assert_eq!(col(&r, 1), [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn peak_tables_and_xypoints_read_as_groups() {
        let text = "##TITLE=peaks\n##JCAMP-DX=4.24\n##YFACTOR=10\n##PEAK TABLE=(XYW..XYW)\n\
                    100.5,2,0.5 200,3,0.25;\n300,4,1\n##END=";
        let r = read(text);
        assert_eq!(col(&r, 0), [100.5, 200.0, 300.0]);
        assert_eq!(col(&r, 1), [20.0, 30.0, 40.0]);
        assert_eq!(col(&r, 2), [0.5, 0.25, 1.0]);
        assert_eq!(r.workbook.sheets[0].columns[2].long_name, "Width");
        let text = "##TITLE=pts\n##JCAMP-DX=4.24\n##XYPOINTS=(XY..XY)\n1, 5; 2, 6\n3, ?\n##END=";
        let r = read(text);
        assert_eq!(col(&r, 0), [1.0, 2.0, 3.0]);
        assert!(col(&r, 1)[2].is_nan());
    }

    #[test]
    fn a_compound_file_puts_each_block_s_columns_side_by_side() {
        let text = "$$ made by hand\n##TITLE= Link\n##JCAMP-DX= 5.01\n##DATA TYPE= LINK\n##BLOCKS= 2\n\
                    ##TITLE= Run\n##JCAMP-DX= 5.01\n##FIRSTX=0\n##LASTX=1\n##XYDATA=(X++(Y..Y))\n0 1 2\n##END=\n\
                    ##TITLE= Run\n##JCAMP-DX= 5.01\n##PEAKTABLE=(XY..XY)\n5,6\n##END=\n##END=\n";
        let r = read(text);
        assert_eq!(r.workbook.sheets.len(), 1);
        let designations: Vec<Designation> = r.workbook.sheets[0].columns.iter().map(|c| c.designation).collect();
        assert_eq!(designations, [Designation::X, Designation::Y, Designation::X, Designation::Y]);
        assert_eq!(col(&r, 1), [1.0, 2.0]);
        assert_eq!(col(&r, 2), [5.0]);
        assert!(r.header.iter().any(|(k, v)| k == "BLOCKS" && v == "2"));
    }

    #[test]
    fn files_that_are_not_readable_say_why() {
        assert!(!looks_like_jcamp("x,y\n1,2\n"));
        assert!(!looks_like_jcamp("##TITLE= no version\n1 2\n"));
        let e = read_jcamp("##TITLE=t\n##JCAMP-DX=5\n##NTUPLES=NMR\n##END=", "a.jdx").unwrap_err().to_string();
        assert!(e.contains("no block holds"), "{e}");
        let e = read_jcamp("##TITLE=t\n##JCAMP-DX=5\n##XYDATA=(X++(Y..Y))\n1 2 #\n##END=", "a.jdx").unwrap_err();
        assert!(e.to_string().contains("data line 1"), "{e}");
        let e = read_jcamp("##TITLE=t\n##JCAMP-DX=5\n##XYDATA=(XY..XY)\n1 2\n##END=", "a.jdx").unwrap_err();
        assert!(e.to_string().contains("(X++(Y..Y))"), "{e}");
    }
}
