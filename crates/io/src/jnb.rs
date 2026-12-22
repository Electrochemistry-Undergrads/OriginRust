//! SigmaPlot notebooks (`.jnb`) as workbooks (T668; `docs/spec/import-jnb.md`). The layout and the worksheet stream
//! format follow Origin 2016's SigmaPlot filter (`impJNB`, its Origin C `readjnb.C`), which is the only description
//! of the format; the notebook is an OLE compound file read by [`crate::cfb`].
//!
//! Each worksheet is a stream named `JNBContents` (in a storage per notebook section) next to a `JNBSummaryInformation`
//! stream whose text holds the worksheet's name before "Worksheet". The stream (little-endian) starts with a 40-byte
//! header: 360704, the bytes left (the logical end is that plus 8), 28674, a 16-byte "JSDataWorksheet", a version
//! word (8324 old, 8334 for SigmaPlot 11 and later), a flag (3, 4, 5 or 8) and a type size (16 or 12; 8 is not read);
//! the highest column index follows at 48 (old files), 72 (new, type 16) or 68 (new, type 12). Records follow, the
//! first found on a stride of 5 (old) or 4 (new) bytes by its marker (type 1 or 2, then 20 05 00): a type byte, three
//! bytes, the length to the next record, the body. A DATA record (type 1) gives a column (at 12), a block flag (28)
//! and the last row index (44); from 56 its cells are 16-byte slots whose last byte is a tag: 22 a float64, 0 to 15 a
//! short text of that length, 32 a long text (length at 4, text after the slot), 18, 21 and 255 an empty cell. A NAME
//! record (type 2) gives a column's name (a 256-byte field at 16) and its column (280). Type 134 ends the stream.
//!
//! As Origin: one book, a sheet per worksheet named as the summary says; the columns up to the highest index, A as X
//! and the others Y; Text & Numeric cells; a NAME record's name as the long name; no units or comments.

use crate::cfb::{Cfb, looks_like_cfb};
use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::collections::BTreeMap;
use std::path::Path;

const MAX_ROWS: usize = 10_000_000;
const MAX_COLUMNS: usize = 32_000;

/// What a SigmaPlot notebook gave.
#[derive(Debug, Clone)]
pub struct JnbImport {
    pub workbook: Workbook,
    pub warnings: Vec<String>,
}

/// Whether `bytes` are a compound file holding a `JNBContents` stream.
pub fn looks_like_jnb(bytes: &[u8]) -> bool {
    looks_like_cfb(bytes) && Cfb::open(bytes).is_ok_and(|c| c.entries.iter().any(|e| e.name == "JNBContents"))
}

fn i32_at(b: &[u8], at: usize) -> Option<i32> {
    b.get(at..at + 4).map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// The worksheet's name from its summary stream: the text before "Worksheet", trimmed, without its first character
/// (Origin's rule).
fn sheet_name(summary: &[u8]) -> Option<String> {
    let end = summary.iter().position(|&c| c == 0).unwrap_or(summary.len());
    let text: String = summary[..end].iter().map(|&c| char::from(c)).collect();
    let at = text.find("Worksheet")?;
    // Drop the character before "Worksheet" (a whole character: a Latin-1 byte over 0x7F is two bytes here, T690).
    let mut head = text[..at].to_string();
    head.pop();
    let mut chars = head.trim().chars();
    chars.next();
    let name = chars.as_str().trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// One column's cells and long name.
#[derive(Default)]
struct Col {
    numbers: Vec<f64>,
    texts: BTreeMap<usize, String>,
    name: Option<String>,
}

/// Text of at most `n` bytes from `at`, stopping after a NUL; gives the text and the bytes used.
fn text_at(b: &[u8], at: usize, n: usize) -> (String, usize) {
    let s = b.get(at..(at + n).min(b.len())).unwrap_or(&[]);
    match s.iter().position(|&c| c == 0) {
        Some(z) => (s[..z].iter().map(|&c| char::from(c)).collect(), z + 1),
        None => (s.iter().map(|&c| char::from(c)).collect(), s.len()),
    }
}

/// Reads one `JNBContents` stream into columns.
fn worksheet(b: &[u8]) -> Result<Vec<Col>, String> {
    if b.first() != Some(&0) {
        return Err("the stream is text, not a worksheet".into());
    }
    let id = i32_at(b, 0).ok_or("the stream ends early")?;
    let size = (i32_at(b, 4).ok_or("the stream ends early")?.max(0) as usize + 8).min(b.len());
    if id != 360_704 || i32_at(b, 8) != Some(28_674) {
        return Err("the worksheet header is not one SigmaPlot writes".into());
    }
    let version = b.get(32..34).map(|s| u16::from_le_bytes([s[0], s[1]])).ok_or("the stream ends early")?;
    let new = match version {
        8324 => false,
        8334 => true,
        v => return Err(format!("worksheet version {v} is not read")),
    };
    let type_size = i32_at(b, 36).ok_or("the stream ends early")?;
    let (max_col_at, next) = match (type_size, new) {
        (16, false) | (12, false) => (48, 56),
        (16, true) => (72, 80),
        (12, true) => (68, 76),
        (t, _) => return Err(format!("worksheet type {t} is not read")),
    };
    let max_col = i32_at(b, max_col_at).ok_or("the stream ends early")?;
    let count = usize::try_from(max_col + 1).ok().filter(|&n| n <= MAX_COLUMNS).ok_or("a column count out of range")?;
    let mut cols: Vec<Col> = (0..count).map(|_| Col::default()).collect();
    // The first record, found on Origin's stride.
    let stride = if new { 4 } else { 5 };
    let mut at = next;
    loop {
        if at + 8 > size {
            return Err("no record was found".into());
        }
        if matches!(b[at], 1 | 2) && b[at + 1..at + 4] == [0x20, 0x05, 0x00] {
            break;
        }
        at += stride;
    }
    let mut guard = 0;
    while at + 8 <= size && guard < 1_000_000 {
        guard += 1;
        let kind = b[at];
        let len = i32_at(b, at + 4).unwrap_or(0).max(0) as usize;
        let body = at + 8;
        match kind {
            134 => break,
            1 => {
                let col = i32_at(b, body + 12).unwrap_or(-1);
                let flags = i32_at(b, body + 28).unwrap_or(0);
                let rows = (i32_at(b, body + 44).unwrap_or(-1) + 1).clamp(0, MAX_ROWS as i32) as usize;
                let Some(c) = usize::try_from(col).ok().filter(|&c| c < MAX_COLUMNS) else {
                    at = body + len;
                    continue;
                };
                if c >= cols.len() {
                    cols.resize_with(c + 1, Col::default);
                }
                let mut p = body + 56;
                if flags & 16 == 0 {
                    let tag = b.get(p + 15).copied().unwrap_or(0);
                    p += if tag < 16 { 16 } else { 16 + i32_at(b, p + 4).unwrap_or(0).max(0) as usize };
                } else {
                    p += 16 * (rows + 2);
                }
                let col = &mut cols[c];
                // Each row takes a 16-byte slot, so a stream holds at most len / 16 rows (a damaged count asked for
                // gigabytes; T690).
                let rows = rows.min(b.len() / 16);
                col.numbers = vec![f64::NAN; rows];
                for r in 0..rows {
                    let Some(&tag) = b.get(p + 15) else { break };
                    match tag {
                        22 => {
                            let v = b.get(p..p + 8).map(|s| f64::from_le_bytes(s.try_into().unwrap()));
                            col.numbers[r] = v.unwrap_or(f64::NAN);
                            p += 16;
                        }
                        32 => {
                            let n = i32_at(b, p + 4).unwrap_or(0).max(0) as usize;
                            let (t, used) = text_at(b, p + 16, n);
                            col.texts.insert(r, t);
                            p += 16 + used;
                        }
                        0..=15 => {
                            let (t, _) = text_at(b, p, usize::from(tag));
                            col.texts.insert(r, t);
                            p += 16;
                        }
                        _ => p += 16,
                    }
                }
            }
            2 => {
                let (name, _) = text_at(b, body + 16, 256);
                if let Some(c) =
                    i32_at(b, body + 280).and_then(|c| usize::try_from(c).ok()).filter(|&c| c < MAX_COLUMNS)
                {
                    if c >= cols.len() {
                        cols.resize_with(c + 1, Col::default);
                    }
                    cols[c].name = Some(name);
                }
            }
            _ => {}
        }
        if len == 0 {
            break;
        }
        at = body + len;
    }
    Ok(cols)
}

/// Reads a SigmaPlot notebook; `source` is its path.
pub fn read_jnb(bytes: &[u8], source: &str) -> Result<JnbImport, IoError> {
    let file_name =
        Path::new(source).file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    let cfb = Cfb::open(bytes).map_err(|e| fail(format!("this is not a SigmaPlot notebook: {e}")))?;
    let mut warnings = Vec::new();
    let mut sheets = Vec::new();
    for e in cfb.entries.iter().filter(|e| e.is_stream && e.name == "JNBContents") {
        let parent = e.path.rsplit_once('/').map_or("", |(p, _)| p);
        let stream = cfb.read(e).map_err(fail)?;
        let cols = match worksheet(&stream) {
            Ok(c) => c,
            Err(why) => {
                warnings.push(format!("{}: {why}", e.path));
                continue;
            }
        };
        let summary = cfb
            .entries
            .iter()
            .find(|s| s.is_stream && s.path == format!("{parent}/JNBSummaryInformation"))
            .and_then(|s| cfb.read(s).ok());
        let name = summary.as_deref().and_then(sheet_name).unwrap_or_else(|| format!("Sheet{}", sheets.len() + 1));
        let mut sheet = Worksheet::new(name.chars().take(31).collect::<String>());
        for (i, c) in cols.into_iter().enumerate() {
            let designation = if i == 0 { Designation::X } else { Designation::Y };
            let mut col = Column::new(
                ColumnId(i as u64 + 1),
                default_short_name(i),
                designation,
                ColumnData::mixed(c.numbers, c.texts),
            );
            col.long_name = c.name.unwrap_or_default();
            sheet.columns.push(col);
        }
        sheets.push(sheet);
    }
    if sheets.is_empty() {
        let why = warnings.first().cloned().unwrap_or_else(|| "the notebook holds no worksheet".to_string());
        return Err(fail(why));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = sheets;
    workbook.source = Some(ImportSource::new(source, "jnb"));
    Ok(JnbImport { workbook, warnings })
}

#[cfg(test)]
mod tests;
