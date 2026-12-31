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
//!   Y times `##YFACTOR`. Origin 2016 refuses a peak table; Argos reads it.
//!
//! - `##NTUPLES=` blocks (multi-dimensional NMR and MS data): each `##PAGE=` with its `##DATA TABLE=` becomes an X and
//!   a Y column (or only a Y column when its X values equal those of the page before, as the real and imaginary
//!   parts of an FID do). The variables' names, units and factors come from the `##SYMBOL=`, `##VAR_NAME=`,
//!   `##UNITS=`, `##FACTOR=`, `##FIRST=`, `##LAST=` and `##VAR_DIM=` lists. These columns follow those of the
//!   file's other blocks, so a book read before the block was understood keeps its columns. Argos's own layout.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::collections::HashMap;

/// The most points read per block.
const MAX_POINTS: usize = 50_000_000;

/// The most pages read from the `##NTUPLES=` blocks of a file.
const MAX_PAGES: usize = 10_000;

/// The most characters kept of a name, a unit or a page's comment: each is copied into the columns of every page.
const MAX_TEXT: usize = 1000;

/// The most entries read of an `##NTUPLES=` list: `##SYMBOL=` is searched for every page.
const MAX_ITEMS: usize = 1000;

/// The error of a table with more points than the room left for it (the file's limit, less the points read).
const TOO_MANY: &str = "the data has more points than Argos reads";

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
/// the line before, for a difference that starts a line. A repeat that would give more than `room` numbers is
/// [`TOO_MANY`], so a short line cannot take up the memory of the whole file.
fn decode_line(line: &str, carry: Option<f64>, room: usize) -> Result<(Vec<f64>, bool), String> {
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
                if out.len().saturating_add(n) > room {
                    return Err(TOO_MANY.to_string());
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

/// What a data table takes from its header: the point count, the X range and the factors.
struct Axis {
    /// The point count the header gives, and the label that names it in a warning.
    npoints: Option<f64>,
    points_label: &'static str,
    firstx: Option<f64>,
    lastx: Option<f64>,
    deltax: Option<f64>,
    xfactor: f64,
    yfactor: f64,
}

impl Axis {
    /// The axis of a block's own `##XYDATA=` table.
    fn of(block: &Block) -> Axis {
        Axis {
            npoints: block.number("NPOINTS"),
            points_label: "##NPOINTS=",
            firstx: block.number("FIRSTX"),
            lastx: block.number("LASTX"),
            deltax: block.number("DELTAX"),
            xfactor: block.number("XFACTOR").unwrap_or(1.0),
            yfactor: block.number("YFACTOR").unwrap_or(1.0),
        }
    }
}

/// The X and Y values of an `(X++(Y..Y))` table: the data `lines` under `axis`, at most `room` Y values.
fn xydata(
    axis: &Axis,
    lines: &[String],
    room: usize,
    warnings: &mut Vec<String>,
) -> Result<(Vec<f64>, Vec<f64>), String> {
    let mut ys: Vec<f64> = Vec::new();
    let mut starts: Vec<(f64, usize)> = Vec::new();
    let mut prev_dif = false;
    let mut carry: Option<f64> = None;
    let mut check_warned = false;
    for (n, line) in lines.iter().enumerate() {
        let (values, ends_dif) = match decode_line(line, carry, room.saturating_sub(ys.len())) {
            Ok(read) => read,
            Err(e) if e == TOO_MANY => return Err(e),
            Err(e) => return Err(format!("data line {}: {e}", n + 1)),
        };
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
        if ys.len() > room {
            return Err(TOO_MANY.to_string());
        }
        prev_dif = ends_dif;
    }
    let n = ys.len();
    if let Some(expected) = axis.npoints
        && expected as usize != n
    {
        warnings.push(format!("{} says {expected} points but {n} were read", axis.points_label));
    }
    let xfactor = axis.xfactor;
    let yfactor = axis.yfactor;
    let xs: Vec<f64> = match (axis.firstx, axis.lastx) {
        (Some(a), Some(b)) if n > 1 => (0..n).map(|i| a + (b - a) * i as f64 / (n - 1) as f64).collect(),
        (Some(a), _) if n == 1 => vec![a],
        _ => {
            // The lines' own X values, stepping by DELTAX (or the step to the next line) inside each line.
            let delta = axis.deltax;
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

/// The groups of a `##XYPOINTS=` or `##PEAK TABLE=` block, `width` numbers each, at most `room` groups.
fn groups(lines: &[String], width: usize, room: usize, warnings: &mut Vec<String>) -> Result<Vec<Vec<f64>>, String> {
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
        if numbers.len() > room.saturating_mul(width) {
            return Err(TOO_MANY.to_string());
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
    // The ##NTUPLES= blocks are read after the others, so that the columns of the file's other blocks keep their
    // places: a book read before this was understood is filled by position on Re-Import (reimport.rs).
    let mut tables = Vec::new();
    for block in &all {
        for r in &block.records {
            if !matches!(r.label.as_str(), "XYDATA" | "XYPOINTS" | "PEAKTABLE" | "DATATABLE" | "PAGE") {
                header.push((r.raw.clone(), r.text()));
            }
        }
        let title = block.text("TITLE").unwrap_or_default();
        if block.get("NTUPLES").is_some() {
            tables.push(block);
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
            let (xs, ys) = xydata(&Axis::of(block), &data.lines, MAX_POINTS, &mut warnings).map_err(what)?;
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
            let mut cols = groups(&data.lines, letters.len(), MAX_POINTS, &mut warnings).map_err(what)?.into_iter();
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
    // The kind of each column the import made, for Re-Import (`ImportSource::layout`); the pages add theirs.
    let layout = sheet.columns.iter().map(|c| if c.designation == Designation::X { 'X' } else { 'Y' }).collect();
    let mut pages = Pages { room: MAX_POINTS, read: 0, layout };
    for block in tables {
        if !ntuples(block, &mut sheet, &mut warnings, &mut pages) {
            break;
        }
    }
    if sheet.columns.is_empty() {
        return Err(fail(
            "no block holds ##XYDATA=, ##XYPOINTS=, ##PEAK TABLE= or ##NTUPLES= data that can be read".into(),
        ));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.to_string();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource { layout: vec![pages.layout], ..ImportSource::new(file_name, "jcamp") });
    Ok(JcampImport { workbook, header, warnings })
}

/// What the `##NTUPLES=` blocks of a file share. One limit for all their pages, so that many small pages cannot use
/// up memory.
struct Pages {
    /// The points the file may still give.
    room: usize,
    /// The pages seen.
    read: usize,
    /// The letters of [`ImportSource::layout`]: `X` or `Y` for each column, `|` where a block starts and `-` for a
    /// page that was skipped, so that a page read now and skipped later does not go unseen on Re-Import.
    layout: String,
}

/// `text` without what is beyond [`MAX_TEXT`] characters, and whether that cut something off.
fn cut(text: &str) -> (String, bool) {
    match text.char_indices().nth(MAX_TEXT) {
        Some((end, _)) => (text[..end].to_string(), true),
        None => (text.to_string(), false),
    }
}

/// A list of an `##NTUPLES=` block (`##SYMBOL=`, `##UNITS=` ...): its entries, split at the commas and trimmed, with a
/// warning when there are more than [`MAX_ITEMS`] or one is longer than [`MAX_TEXT`].
fn items(record: &Record, title: &str, warnings: &mut Vec<String>) -> Vec<String> {
    let text = record.text();
    let mut entries = text.split(',');
    let mut long = false;
    let list = entries
        .by_ref()
        .take(MAX_ITEMS)
        .map(|entry| {
            let (entry, was_cut) = cut(entry.trim());
            long |= was_cut;
            entry
        })
        .collect();
    if long {
        warnings.push(format!(
            "block {title:?}: an entry of ##{}= is cut to its first {MAX_TEXT} characters",
            record.label
        ));
    }
    if entries.next().is_some() {
        warnings.push(format!(
            "block {title:?}: ##{}= has more than {MAX_ITEMS} entries; the rest are not read",
            record.label
        ));
    }
    list
}

/// The number at `i` of a list, when it is a finite number.
fn number_at(list: &[String], i: usize) -> Option<f64> {
    list.get(i)?.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// The factor at `i` of a `##FACTOR=` list: 1 when there is none, and 1 with a warning when the entry is not a number
/// other than 0.
fn factor_at(factors: &[String], i: usize, name: &str, warnings: &mut Vec<String>) -> f64 {
    match factors.get(i) {
        None => 1.0,
        Some(t) => match t.parse::<f64>() {
            Ok(v) if v.is_finite() && v != 0.0 => v,
            _ => {
                warnings.push(format!("##FACTOR= entry {t:?} for {name} is not a number other than 0; 1 is used"));
                1.0
            }
        },
    }
}

/// The symbols of a `##DATA TABLE=` value: `(X++(Y..Y))` gives the X and Y names, and `(XY..XY)` the two one-letter
/// names of a list of pairs (the flag is true). Spaces are ignored and letters compare upper case.
fn table_form(value: &str) -> Option<(String, String, bool)> {
    let form: String = value.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_uppercase).collect();
    let inner = form.strip_prefix('(')?;
    if let Some((x, rest)) = inner.split_once("++(") {
        let (y, _) = rest.split_once("..")?;
        return (!x.is_empty() && !y.is_empty()).then(|| (x.to_string(), y.to_string(), false));
    }
    let (pair, _) = inner.split_once("..")?;
    let mut chars = pair.chars();
    let (x, y) = (chars.next()?, chars.next()?);
    let one_pair = chars.next().is_none() && x.is_ascii_alphabetic() && y.is_ascii_alphabetic();
    one_pair.then(|| (x.to_string(), y.to_string(), true))
}

/// Whether two columns of values are the same, NaN matching NaN.
fn same_values(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p == q || (p.is_nan() && q.is_nan()))
}

/// The pages of an `##NTUPLES=` block, each a `##PAGE=` with its `##DATA TABLE=`, as columns of `sheet`. The lists
/// (`##SYMBOL=`, `##VAR_NAME=`, `##UNITS=`, `##FACTOR=`, `##FIRST=`, `##LAST=`, `##VAR_DIM=`) give each variable's
/// name, units, factor and X range; a list between a `##PAGE=` and its table overrides the block's for that page.
/// A page whose X values equal those of the column before it (the real and imaginary parts) shares that X column.
/// A page that cannot be read is skipped with a warning. False when the file has more points or pages than `file`
/// allows: that page and all after it, also those of the blocks after this one, are not to be read.
fn ntuples(block: &Block, sheet: &mut Worksheet, warnings: &mut Vec<String>, file: &mut Pages) -> bool {
    // The texts the warnings and the columns of every page repeat are cut.
    let title = cut(&block.text("TITLE").unwrap_or_default()).0;
    let mut base: HashMap<&str, Vec<String>> = HashMap::new();
    let mut page: HashMap<&str, Vec<String>> = HashMap::new();
    let mut in_page = false;
    let mut comment = String::new();
    let mut tables = 0usize;
    let mut last_x: Option<usize> = None;
    let mut ended = false;
    file.layout.push('|');
    for r in &block.records {
        match r.label.as_str() {
            "PAGE" => {
                in_page = true;
                page.clear();
                let (text, long) = cut(&r.value);
                if long {
                    warnings
                        .push(format!("block {title:?}: a ##PAGE= value is cut to its first {MAX_TEXT} characters"));
                }
                comment = text;
            }
            "SYMBOL" | "VARNAME" | "VARDIM" | "UNITS" | "FACTOR" | "FIRST" | "LAST" => {
                let lists = if in_page { &mut page } else { &mut base };
                lists.insert(r.label.as_str(), items(r, &title, warnings));
            }
            "ENDNTUPLES" => ended = true,
            "DATATABLE" => {
                in_page = false;
                tables += 1;
                if file.read == MAX_PAGES {
                    warnings.push(format!(
                        "block {title:?}, page {comment:?}: the file has more than {MAX_PAGES} pages; this page and the \
                         pages after it are not read"
                    ));
                    return false;
                }
                file.read += 1;
                let list = |label: &str| page.get(label).or_else(|| base.get(label)).map_or(&[][..], Vec::as_slice);
                let symbols = list("SYMBOL");
                let Some((x_name, y_name, pairs)) = table_form(&r.value) else {
                    warnings.push(format!("block {title:?}, page {comment:?}: ##DATA TABLE={} is not read", r.value));
                    file.layout.push('-');
                    continue;
                };
                let find = |name: &str| symbols.iter().position(|s| s.eq_ignore_ascii_case(name));
                let (Some(a), Some(b)) = (find(&x_name), find(&y_name)) else {
                    warnings.push(format!(
                        "block {title:?}, page {comment:?}: {x_name} and {y_name} are not both in ##SYMBOL=; the page is not read"
                    ));
                    file.layout.push('-');
                    continue;
                };
                let (varname, units, vardim) = (list("VARNAME"), list("UNITS"), list("VARDIM"));
                let (firsts, lasts, factors) = (list("FIRST"), list("LAST"), list("FACTOR"));
                let xf = factor_at(factors, a, &x_name, warnings);
                let yf = factor_at(factors, b, &y_name, warnings);
                let text_at = |l: &[String], i: usize| l.get(i).cloned().unwrap_or_default();
                let npoints = number_at(vardim, a);
                let read = if pairs {
                    groups(&r.lines, 2, file.room, warnings).map(|cols| {
                        let mut cols = cols.into_iter();
                        let xs: Vec<f64> = cols.next().unwrap_or_default().into_iter().map(|x| x * xf).collect();
                        let ys: Vec<f64> = cols.next().unwrap_or_default().into_iter().map(|y| y * yf).collect();
                        if let Some(expected) = npoints
                            && expected as usize != xs.len()
                        {
                            warnings.push(format!("##VAR_DIM= says {expected} points but {} were read", xs.len()));
                        }
                        (xs, ys)
                    })
                } else {
                    let axis = Axis {
                        npoints,
                        points_label: "##VAR_DIM=",
                        firstx: number_at(firsts, a),
                        lastx: number_at(lasts, a),
                        deltax: None,
                        xfactor: xf,
                        yfactor: yf,
                    };
                    xydata(&axis, &r.lines, file.room, warnings)
                };
                let (xs, ys) = match read {
                    Ok(values) => values,
                    Err(e) if e == TOO_MANY => {
                        warnings.push(format!(
                            "block {title:?}, page {comment:?}: the pages need more than the {MAX_POINTS} points the file \
                             may hold; this page and the pages after it are not read"
                        ));
                        return false;
                    }
                    Err(e) => {
                        warnings.push(format!("block {title:?}, page {comment:?}: {e}; the page is not read"));
                        file.layout.push('-');
                        continue;
                    }
                };
                file.room -= ys.len();
                let same_x = last_x
                    .and_then(|k| sheet.columns.get(k))
                    .and_then(Column::numeric)
                    .is_some_and(|old| same_values(old, &xs));
                if !same_x {
                    let mut x = column(sheet.columns.len(), Designation::X, xs, &text_at(units, a));
                    x.long_name = text_at(varname, a);
                    last_x = Some(sheet.columns.len());
                    sheet.columns.push(x);
                    file.layout.push('X');
                }
                let mut y = column(sheet.columns.len(), Designation::Y, ys, &text_at(units, b));
                y.long_name = text_at(varname, b);
                y.comments = comment.clone();
                sheet.columns.push(y);
                file.layout.push('Y');
            }
            _ => {}
        }
    }
    if tables == 0 {
        warnings.push(format!("block {title:?} holds ##NTUPLES= without a data table"));
    }
    if !ended {
        warnings.push(format!("block {title:?} has no ##END NTUPLES= record"));
    }
    true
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
        assert_eq!(decode_line("1A0J0T%S", None, MAX_POINTS).unwrap(), (vec![1.0, 10.0, 20.0, 30.0, 30.0], true));
        assert_eq!(decode_line("1A0J0T%T", None, MAX_POINTS).unwrap(), (vec![1.0, 10.0, 20.0, 30.0, 30.0, 30.0], true));
        assert_eq!(decode_line("5a2@C", None, MAX_POINTS).unwrap(), (vec![5.0, -12.0, 0.0, 3.0], false));
        assert_eq!(decode_line("5A1U", None, MAX_POINTS).unwrap(), (vec![5.0, 11.0, 11.0, 11.0], false));
        assert_eq!(decode_line("7 1.5E+03,-2;?", None, MAX_POINTS).unwrap().0[1..3], [1500.0, -2.0]);
        assert!(decode_line("7 ?", None, MAX_POINTS).unwrap().0[1].is_nan());
        // A repeat is refused before its values are made, also when each alone would fit.
        assert_eq!(decode_line("0 1s", None, 5), Err(TOO_MANY.to_string()));
        assert_eq!(decode_line("0 1U U", None, 5), Err(TOO_MANY.to_string()));
        assert_eq!(decode_line("9j", Some(4.0), MAX_POINTS).unwrap(), (vec![9.0, 3.0], true));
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

    #[test]
    fn nmr_fid_pages_become_columns_sharing_the_time_axis() {
        // The real and imaginary pages have the same X values, so the imaginary page adds only its Y column.
        // The imaginary page is in DIF form: 1 2, then the check value 2 and 3 4.
        let text = "##TITLE=fid\n##JCAMP-DX=5.01\n##NTUPLES=NMR FID\n##VAR_NAME=TIME,FID/REAL,FID/IMAG,PAGE NUMBER\n\
                    ##SYMBOL=X,R,I,N\n##UNITS=SECONDS,ARBITRARY UNITS,ARBITRARY UNITS,\n##FACTOR=0.5,2,3,1\n\
                    ##FIRST=0,0,0,1\n##LAST=1.5,0,0,1\n##VAR_DIM=4,4,4,2\n\
                    ##PAGE=N=1\n##DATA TABLE=(X++(R..R)), XYDATA\n0 1 2\n1 3 4\n\
                    ##PAGE=N=2\n##DATA TABLE=(X++(I..I)), XYDATA\n0AJ\n1BJJ\n\
                    ##END NTUPLES=NMR FID\n##END=";
        let r = read(text);
        let s = &r.workbook.sheets[0];
        let designations: Vec<Designation> = s.columns.iter().map(|c| c.designation).collect();
        assert_eq!(designations, [Designation::X, Designation::Y, Designation::Y]);
        assert_eq!(col(&r, 0), [0.0, 0.5, 1.0, 1.5]);
        assert_eq!(col(&r, 1), [2.0, 4.0, 6.0, 8.0]);
        assert_eq!(col(&r, 2), [3.0, 6.0, 9.0, 12.0]);
        assert_eq!((s.columns[0].long_name.as_str(), s.columns[0].units.as_str()), ("TIME", "SECONDS"));
        assert_eq!((s.columns[1].long_name.as_str(), s.columns[1].comments.as_str()), ("FID/REAL", "N=1"));
        let imag = &s.columns[2];
        assert_eq!(
            (imag.long_name.as_str(), imag.comments.as_str(), imag.units.as_str()),
            ("FID/IMAG", "N=2", "ARBITRARY UNITS")
        );
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn ms_scans_read_as_pairs_each_with_its_own_x() {
        let text = "##TITLE=scans\n##JCAMP-DX=5.01\n##NTUPLES=MASS SPECTRUM\n##VAR_NAME=MASS,INTENSITY\n\
                    ##SYMBOL=X,Y\n##UNITS=AMU,COUNTS\n##FACTOR=1,2\n\
                    ##PAGE=T=1\n##DATA TABLE=(XY..XY), PEAKS\n100,5 101,6\n\
                    ##PAGE=T=2\n##DATA TABLE=(XY..XY), PEAKS\n200 7\n201 8\n\
                    ##END NTUPLES=MASS SPECTRUM\n##END=";
        let r = read(text);
        let s = &r.workbook.sheets[0];
        let designations: Vec<Designation> = s.columns.iter().map(|c| c.designation).collect();
        assert_eq!(designations, [Designation::X, Designation::Y, Designation::X, Designation::Y]);
        assert_eq!(col(&r, 0), [100.0, 101.0]);
        assert_eq!(col(&r, 1), [10.0, 12.0]);
        assert_eq!(col(&r, 2), [200.0, 201.0]);
        assert_eq!(col(&r, 3), [14.0, 16.0]);
        assert_eq!((s.columns[0].units.as_str(), s.columns[1].long_name.as_str()), ("AMU", "INTENSITY"));
        assert_eq!(s.columns[1].comments, "T=1");
        assert_eq!(s.columns[3].comments, "T=2");
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn a_list_after_a_page_overrides_the_block_s_for_that_page() {
        let text = "##TITLE=t\n##JCAMP-DX=5.01\n##NTUPLES=NMR\n##SYMBOL=X,R\n##FIRST=0,0\n##LAST=3,0\n##VAR_DIM=4,4\n\
                    ##PAGE=N=1\n##FIRST=10,0\n##LAST=13,0\n##DATA TABLE=(X++(R..R)), XYDATA\n0 1 2\n2 3 4\n\
                    ##PAGE=N=2\n##DATA TABLE=(X++(R..R)), XYDATA\n0 5 6\n2 7 8\n\
                    ##END NTUPLES=NMR\n##END=";
        let r = read(text);
        assert_eq!(col(&r, 0), [10.0, 11.0, 12.0, 13.0]);
        assert_eq!(col(&r, 2), [0.0, 1.0, 2.0, 3.0]);
        assert_eq!(col(&r, 3), [5.0, 6.0, 7.0, 8.0]);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn a_page_with_an_unknown_symbol_is_skipped_with_a_warning() {
        let text = "##TITLE=t\n##JCAMP-DX=5.01\n##NTUPLES=NMR\n##SYMBOL=X,R\n##FIRST=0,0\n##LAST=1,0\n##VAR_DIM=2,2\n\
                    ##PAGE=N=1\n##DATA TABLE=(X++(Q..Q)), XYDATA\n0 1 2\n\
                    ##PAGE=N=2\n##DATA TABLE=(X++(R..R)), XYDATA\n0 1 2\n\
                    ##END NTUPLES=NMR\n##END=";
        let r = read(text);
        assert_eq!(r.workbook.sheets[0].columns.len(), 2);
        assert_eq!(col(&r, 1), [1.0, 2.0]);
        assert!(r.warnings.iter().any(|w| w.contains("not both in ##SYMBOL=")), "{:?}", r.warnings);
    }

    #[test]
    fn damaged_ntuples_blocks_warn_and_never_panic() {
        // A factor of 0, a VAR_DIM that is not the data's count (and far too large), a symbol missing from a short
        // ##SYMBOL= list, a table of no known form, and no ##END NTUPLES=.
        let text = "##TITLE=bad\n##JCAMP-DX=5.01\n##NTUPLES=NMR\n##SYMBOL=X,R\n##VAR_NAME=TIME,FID\n\
                    ##FIRST=0,0\n##LAST=1,0\n##FACTOR=1,0\n##VAR_DIM=1e300,9\n\
                    ##PAGE=N=1\n##DATA TABLE=(X++(R..R)), XYDATA\n0 1 2\n1 3 4\n\
                    ##PAGE=N=2\n##DATA TABLE=(X++(Q..Q)), XYDATA\n0 1\n\
                    ##PAGE=N=3\n##DATA TABLE=(X--(R..R)), XYDATA\n0 1\n\
                    ##END=";
        let r = read_jcamp(text, "bad.jdx").unwrap();
        assert_eq!(r.workbook.sheets[0].columns.len(), 2);
        assert_eq!(col(&r, 1), [1.0, 2.0, 3.0, 4.0]);
        for expected in [
            "is not a number other than 0",
            "##VAR_DIM= says",
            "not both in ##SYMBOL=",
            "is not read",
            "##END NTUPLES=",
        ] {
            assert!(r.warnings.iter().any(|w| w.contains(expected)), "{expected}: {:?}", r.warnings);
        }
    }

    #[test]
    fn ntuples_columns_come_after_the_other_blocks_columns() {
        // The NTUPLES block comes first in the file; its columns still follow the XYDATA block's, so a book made
        // before the block was read keeps its columns in place.
        let text = "##TITLE=fid\n##JCAMP-DX=5.01\n##NTUPLES=NMR\n##SYMBOL=X,R\n##FIRST=0,0\n##LAST=1,0\n##VAR_DIM=2,2\n\
                    ##PAGE=N=1\n##DATA TABLE=(X++(R..R)), XYDATA\n0 5 6\n##END NTUPLES=NMR\n##END=\n\
                    ##TITLE=plain\n##JCAMP-DX=5.01\n##FIRSTX=0\n##LASTX=1\n##XYDATA=(X++(Y..Y))\n0 7 8\n##END=";
        let r = read(text);
        assert_eq!(r.workbook.sheets[0].columns.len(), 4);
        assert_eq!(col(&r, 1), [7.0, 8.0]);
        assert_eq!(col(&r, 3), [5.0, 6.0]);
    }

    fn col_of(p: &argos_core::Project, book: argos_core::WindowId, c: usize) -> Vec<f64> {
        p.workbook(book).unwrap().sheets[0].columns[c].numeric().unwrap().to_vec()
    }

    #[test]
    fn a_damaged_ntuples_page_warns_and_the_other_blocks_and_pages_stay() {
        // A token the decoder cannot read: the page is skipped, the XYDATA block and the page after it stay.
        let text = "##TITLE=mix\n##JCAMP-DX=5.01\n##FIRSTX=0\n##LASTX=1\n##XYDATA=(X++(Y..Y))\n0 7 8\n##END=\n\
                    ##TITLE=fid\n##JCAMP-DX=5.01\n##NTUPLES=NMR\n##SYMBOL=X,R\n##FIRST=0,0\n##LAST=1,0\n\
                    ##PAGE=N=1\n##DATA TABLE=(X++(R..R)), XYDATA\n0 1 #\n\
                    ##PAGE=N=2\n##DATA TABLE=(X++(R..R)), XYDATA\n0 5 6\n##END NTUPLES=NMR\n##END=";
        let r = read(text);
        assert_eq!(col(&r, 0), [0.0, 1.0]);
        assert_eq!(col(&r, 1), [7.0, 8.0]);
        assert_eq!(r.workbook.sheets[0].columns.len(), 4);
        assert_eq!(col(&r, 3), [5.0, 6.0]);
        assert!(
            r.warnings.iter().any(|w| w.contains("\"fid\"") && w.contains("N=1") && w.contains("is not part of")),
            "{:?}",
            r.warnings
        );
    }

    #[test]
    fn a_page_with_an_unreadable_peak_value_is_skipped_and_the_xydata_block_stays() {
        let text = "##TITLE=mix\n##JCAMP-DX=5.01\n##FIRSTX=0\n##LASTX=1\n##XYDATA=(X++(Y..Y))\n0 7 8\n##END=\n\
                    ##TITLE=scans\n##JCAMP-DX=5.01\n##NTUPLES=MASS SPECTRUM\n##SYMBOL=X,Y\n\
                    ##PAGE=T=1\n##DATA TABLE=(XY..XY), PEAKS\n100,5 101,n/a\n\
                    ##PAGE=T=2\n##DATA TABLE=(XY..XY), PEAKS\n200 7\n201 8\n##END NTUPLES=MASS SPECTRUM\n##END=";
        let r = read(text);
        assert_eq!(col(&r, 0), [0.0, 1.0]);
        assert_eq!(col(&r, 1), [7.0, 8.0]);
        assert_eq!(r.workbook.sheets[0].columns.len(), 4);
        assert_eq!(col(&r, 2), [200.0, 201.0]);
        assert_eq!(col(&r, 3), [7.0, 8.0]);
        assert!(
            r.warnings.iter().any(|w| w.contains("\"n/a\" is not a number") && w.contains("T=1")),
            "{:?}",
            r.warnings
        );
    }

    #[test]
    fn the_points_of_all_pages_share_one_limit_so_short_repeats_cannot_use_up_memory() {
        // Each page is a repeat of 9 values from 4 characters. With room for 20 points the first two pages fit; the
        // third needs more than the 2 left, so it and the pages after it are not read.
        let page = "##PAGE=N=1\n##DATA TABLE=(X++(R..R)), XYDATA\n0 1s\n";
        let text = format!(
            "##TITLE=t\n##JCAMP-DX=5.01\n##NTUPLES=NMR\n##SYMBOL=X,R\n##FIRST=0,0\n##LAST=1,0\n{page}{page}{page}{page}##END NTUPLES=NMR\n##END="
        );
        let mut warnings = Vec::new();
        let all = blocks(records(&text), &mut warnings);
        let mut sheet = Worksheet::new("t");
        let mut left = Pages { room: 20, read: 0, layout: String::new() };
        // The blocks after this one are not read either, and that this one has its ##END NTUPLES= is not doubted.
        assert!(!ntuples(&all[0], &mut sheet, &mut warnings, &mut left));
        assert!(!warnings.iter().any(|w| w.contains("END NTUPLES")), "{warnings:?}");
        let designations: Vec<Designation> = sheet.columns.iter().map(|c| c.designation).collect();
        assert_eq!(designations, [Designation::X, Designation::Y, Designation::Y]);
        assert_eq!(left.room, 2);
        assert!(warnings.iter().any(|w| w.contains("are not read")), "{warnings:?}");
    }

    #[test]
    fn a_book_is_not_filled_from_a_file_whose_pages_have_other_columns() {
        // Scans T=1 and T=2 with the same masses read as X Y Y. Filled by position, a file whose T=2 has other masses
        // (X Y X Y) would put them into the intensity column, so the re-import is refused; the same masses are read.
        let scans = |t2: &str| {
            format!(
                "##TITLE=scans\n##JCAMP-DX=5.01\n##NTUPLES=MASS SPECTRUM\n##VAR_NAME=MASS,INTENSITY\n\
                 ##SYMBOL=X,Y\n##UNITS=AMU,COUNTS\n##PAGE=T=1\n##DATA TABLE=(XY..XY), PEAKS\n100,5 101,6\n\
                 ##PAGE=T=2\n##DATA TABLE=(XY..XY), PEAKS\n{t2}\n##END NTUPLES=MASS SPECTRUM\n##END="
            )
        };
        let read = |t: &str| read_jcamp(t, "scans.jdx").unwrap().workbook;
        let shape = |p: &argos_core::Project, book| -> Vec<(Designation, Option<Vec<f64>>)> {
            let sheet = &p.workbook(book).unwrap().sheets[0];
            sheet.columns.iter().map(|c| (c.designation, c.numeric().map(<[f64]>::to_vec))).collect()
        };
        let refused = |r: Result<_, _>| matches!(r, Err(argos_core::project::ProjectError::ReimportLayoutChanged(_)));
        let mut project = argos_core::Project::new();
        let book = project.adopt_workbook(read(&scans("100,7 101,8")));
        let before = shape(&project, book);
        assert_eq!(before.iter().map(|c| c.0).collect::<Vec<_>>(), [Designation::X, Designation::Y, Designation::Y]);
        let moved = read(&scans("200 7\n201 8"));
        let e = project.replace_book_data(book, &moved).unwrap_err();
        assert!(matches!(e, argos_core::project::ProjectError::ReimportLayoutChanged(_)), "{e}");
        assert_eq!(shape(&project, book), before);
        let same = read(&scans("100,9 101,10"));
        assert!(project.replace_book_data(book, &same).is_ok());
        assert_eq!(col_of(&project, book, 2), [9.0, 10.0]);
        // A file with only T=1 has no data for the third column. It is refused, so that the layout stays the one the
        // columns were made for, and T=2 with other masses is refused after it too.
        let whole = scans("100,7 101,8");
        let at = whole.find("##PAGE=T=2").unwrap();
        let shorter = read(&format!("{}##END NTUPLES=\n##END=", &whole[..at]));
        for other in [&shorter, &moved] {
            assert!(refused(project.replace_book_data(book, other)));
            assert_eq!(col_of(&project, book, 2), [9.0, 10.0]);
        }
        // A file with one page more is read, and the file as it was before is after it.
        let longer = whole.replace("##END NTUPLES", "##PAGE=T=3\n##DATA TABLE=(XY..XY)\n100,1 101,2\n##END NTUPLES");
        assert!(project.replace_book_data(book, &read(&longer)).is_ok());
        assert!(project.replace_book_data(book, &same).is_ok());
        // A book saved before the layout was recorded is read as before; the pages its columns were not made for are
        // not recorded, so the file may lose them again.
        project.workbook_mut(book).unwrap().source.as_mut().unwrap().layout.clear();
        assert!(project.replace_book_data(book, &read(&longer)).is_ok());
        assert_eq!(project.workbook(book).unwrap().source.as_ref().unwrap().layout, ["|XYY"]);
        assert!(project.replace_book_data(book, &same).is_ok());
        project.workbook_mut(book).unwrap().source.as_mut().unwrap().layout.clear();
        assert!(project.replace_book_data(book, &moved).is_ok());
    }

    #[test]
    fn a_page_that_is_skipped_does_not_move_the_pages_after_it_on_reimport() {
        let refused = |r: Result<_, _>| matches!(r, Err(argos_core::project::ProjectError::ReimportLayoutChanged(_)));
        let file = |form: &str, pages: &[&str]| {
            let mut text = "##TITLE=t\n##JCAMP-DX=5.01\n##NTUPLES=MS\n##SYMBOL=X,Y\n".to_string();
            for (n, data) in pages.iter().enumerate() {
                text += &format!("##PAGE=T={}\n##DATA TABLE={form}\n{data}\n", n + 1);
            }
            read_jcamp(&(text + "##END NTUPLES=\n##END="), "t.jdx").unwrap().workbook
        };
        let (pairs, xpp) = ("(XY..XY)", "(X++(Y..Y))");
        let last_damaged = "0 9\n1 #";
        for (form, good, damaged) in [
            // Scans with masses of their own, and with the same masses.
            (pairs, ["1,5 2,6", "3,7 4,8", "5,9 6,10"], ["1,5 2,6", "3,n/a", "5,9 6,10"]),
            (pairs, ["1,5 2,6", "1,7 2,8", "1,9 2,10"], ["1,5 2,6", "1,n/a", "1,9 2,10"]),
            // The parts of an FID, the first and the last unreadable.
            (xpp, ["0 5\n1 6", "0 7\n1 8", "0 9\n1 10"], ["0 5\n1 #", "0 7\n1 8", "0 9\n1 10"]),
            (xpp, ["0 5\n1 6", "0 7\n1 8", "0 9\n1 10"], ["0 5\n1 6", "0 7\n1 8", last_damaged]),
        ] {
            let mut project = argos_core::Project::new();
            let book = project.adopt_workbook(file(form, &good));
            let before = project.workbook(book).unwrap().clone();
            assert!(refused(project.replace_book_data(book, &file(form, &damaged))), "{damaged:?}");
            assert_eq!(project.workbook(book).unwrap(), &before);
            assert!(project.replace_book_data(book, &file(form, &good)).is_ok());
            // Nor does a page that can be read again go into the columns of the one after it.
            let book = project.adopt_workbook(file(form, &damaged));
            let before = project.workbook(book).unwrap().sheets.clone();
            let repaired = project.replace_book_data(book, &file(form, &good));
            if damaged[2] == last_damaged {
                // The last page has no columns after it to move: the book's are filled as before, and it is not added.
                assert!(repaired.is_ok(), "{repaired:?}");
            } else {
                assert!(refused(repaired), "{damaged:?}");
            }
            assert_eq!(project.workbook(book).unwrap().sheets, before);
            assert!(project.replace_book_data(book, &file(form, &damaged)).is_ok());
        }
    }

    #[test]
    fn a_data_block_that_is_added_does_not_take_the_columns_of_the_pages() {
        let pages = "##TITLE=t\n##JCAMP-DX=5.01\n##NTUPLES=MS\n##SYMBOL=X,Y\n##PAGE=T=1\n##DATA TABLE=(XY..XY)\n\
                     1,5 2,6\n##END NTUPLES=\n##END=\n";
        let mut project = argos_core::Project::new();
        let book = project.adopt_workbook(read(pages).workbook);
        let more = format!("{pages}##TITLE=u\n##XYPOINTS=(XY..XY)\n7,8\n##END=");
        assert!(project.replace_book_data(book, &read(&more).workbook).is_err());
        assert_eq!(col_of(&project, book, 1), [5.0, 6.0]);
    }

    #[test]
    fn a_book_from_before_the_pages_were_read_keeps_to_its_columns() {
        // The book holds only the XYDATA block; the file's pages were not read then. It takes the block's data, now
        // and when the file has lost its pages.
        let plain = "##TITLE=p\n##JCAMP-DX=5.01\n##FIRSTX=0\n##LASTX=1\n##XYDATA=(X++(Y..Y))\n0 7 8\n##END=\n";
        let pages = "##TITLE=t\n##NTUPLES=MS\n##SYMBOL=X,Y\n##PAGE=T=1\n##DATA TABLE=(XY..XY)\n1,5 2,6\n\
                     ##END NTUPLES=\n##END=\n";
        let mut project = argos_core::Project::new();
        let book = project.adopt_workbook(read(plain).workbook);
        project.workbook_mut(book).unwrap().source.as_mut().unwrap().layout.clear();
        assert!(project.replace_book_data(book, &read(&format!("{plain}{pages}")).workbook).is_ok());
        assert_eq!(project.workbook(book).unwrap().sheets[0].columns.len(), 2);
        assert_eq!(col_of(&project, book, 1), [7.0, 8.0]);
        assert!(project.replace_book_data(book, &read(plain).workbook).is_ok());
    }

    #[test]
    fn a_book_from_before_the_layout_with_unticked_columns_records_the_place_of_its_last_column() {
        let block =
            |name: &str, y: f64| format!("##TITLE={name}\n##JCAMP-DX=5.01\n##XYPOINTS=(XY..XY)\n1,{y}\n##END=\n");
        let (a, b, c, d) = (block("a", 5.0), block("b", 6.0), block("c", 7.0), block("d", 8.0));
        // The file as it is read with these columns unticked.
        let read_without = |text: &str, unticked: &[usize]| {
            let mut imported = crate::Imported {
                path: "t.jdx".into(),
                workbook: read(text).workbook,
                format: "jcamp",
                suggested_template: argos_core::template::Template::Line,
                meta: Vec::new(),
                warnings: Vec::new(),
            };
            let excluded = std::collections::BTreeMap::from([(0, unticked.to_vec())]);
            crate::apply_import_column_selection(&mut imported, &excluded).unwrap();
            imported.workbook
        };
        for (unticked, recorded) in [(&[0, 1][..], "XYXYXY"), (&[1, 2], "XYXYXY"), (&[5], "XYXYX"), (&[4, 5], "XYXY")] {
            let mut project = argos_core::Project::new();
            let book = project.adopt_workbook(read_without(&format!("{a}{b}{c}"), unticked));
            project.workbook_mut(book).unwrap().source.as_mut().unwrap().layout.clear();
            let before = project.workbook(book).unwrap().sheets.clone();
            // A block the file has gained is not one of the book's.
            let longer = read_without(&format!("{a}{b}{c}{d}"), unticked);
            assert!(project.replace_book_data(book, &longer).is_ok());
            assert_eq!(project.workbook(book).unwrap().source.as_ref().unwrap().layout, [recorded], "{unticked:?}");
            assert_eq!(project.workbook(book).unwrap().sheets, before);
            if recorded.len() > 4 {
                // Without the block b, the data of c would go into the columns of b.
                let e = project.replace_book_data(book, &read_without(&format!("{a}{c}"), unticked)).unwrap_err();
                assert!(matches!(e, argos_core::project::ProjectError::ReimportLayoutChanged(_)), "{e}");
                assert_eq!(project.workbook(book).unwrap().sheets, before);
            }
        }
    }

    #[test]
    fn long_texts_and_lists_are_cut_so_that_many_pages_cannot_use_up_memory() {
        let long = "\u{e9}".repeat(MAX_TEXT + 1);
        // The warnings name the block by its title; this one is longer than a warning may be.
        let title = "\u{e9}".repeat(3 * MAX_TEXT);
        let many = ",Q".repeat(MAX_ITEMS);
        let text = format!(
            "##TITLE={title}\n##JCAMP-DX=5.01\n##NTUPLES=MS\n##SYMBOL=X,Y{many}\n##VAR_NAME=MASS,{long}\n\
             ##UNITS={long},COUNTS\n##PAGE={long}\n##DATA TABLE=(XY..XY)\n1 1\n\
             ##PAGE=T=2\n##DATA TABLE=(XY..XY)\n1 n/a\n##END NTUPLES=\n##END="
        );
        let r = read(&text);
        let columns = &r.workbook.sheets[0].columns;
        let cut = &long[..MAX_TEXT * 2];
        assert_eq!((columns[0].units.as_str(), columns[1].long_name.as_str()), (cut, cut));
        assert_eq!((columns[1].comments.as_str(), columns[1].units.as_str()), (cut, "COUNTS"));
        for expected in ["##VARNAME= is cut", "##UNITS= is cut", "##PAGE= value is cut", "##SYMBOL= has more than"] {
            assert!(r.warnings.iter().any(|w| w.contains(expected)), "{expected}: {:?}", r.warnings);
        }
        assert!(r.warnings.iter().all(|w| w.chars().count() < 2 * MAX_TEXT + 200));
    }

    #[test]
    fn the_pages_of_all_blocks_share_one_limit() {
        let head = "##TITLE=t\n##JCAMP-DX=5.01\n##NTUPLES=MS\n##SYMBOL=X,Y\n";
        let table = "##DATA TABLE=(XY..XY)\n1 1\n";
        let end = "##END NTUPLES=\n##END=\n";
        let text = format!("{head}{}{end}{head}{table}{table}{end}{head}{table}{end}", table.repeat(MAX_PAGES - 1));
        let r = read(&text);
        // The pages of a block share their X column; the first page of the second block is the last one read.
        assert_eq!(r.workbook.sheets[0].columns.len(), MAX_PAGES + 2);
        assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
        assert!(r.warnings[0].contains("more than 10000 pages"), "{:?}", r.warnings);
    }

    #[test]
    fn a_var_dim_that_is_not_the_number_of_pairs_warns() {
        let text = |dim: &str| {
            format!(
                "##TITLE=t\n##JCAMP-DX=5.01\n##NTUPLES=MS\n##SYMBOL=X,Y\n##VAR_DIM={dim}\n##PAGE=T=1\n\
                 ##DATA TABLE=(XY..XY), PEAKS\n1,5 2,6\n##END NTUPLES=\n##END="
            )
        };
        assert_eq!(read(&text("5,5")).warnings, ["##VAR_DIM= says 5 points but 2 were read"]);
        for good in ["2,2", ","] {
            assert!(read(&text(good)).warnings.is_empty());
        }
    }
}
