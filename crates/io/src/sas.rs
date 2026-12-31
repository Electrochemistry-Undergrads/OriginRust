//! SAS data sets (`.sas7bdat`) as workbooks (T669; `docs/spec/import-sas.md`). The layout follows Origin 2016's SAS
//! filter (`impSAS`, its Origin C `ImportFiles_SAS.cpp`), whose reader is also the description of the format followed
//! here (with the community description of sas7bdat for what Origin skips).
//!
//! The header (its length at 196, after a 4-byte shift when byte 35 is 0x33) holds "SAS FILE" at 84, the 64-bit flag
//! (byte 32 = 0x33, which also widens the page count), the byte order (byte 37: 1 little-endian), the page size (200)
//! and the page count (204). Each page has its type at 32 (64-bit) or 16 (0 meta, 256 data, 512 and 640 mix), its
//! data row count 2 bytes later and its subheader count 4 bytes later, then a table of subheader pointers (offset and
//! length, 24 or 12 bytes each). Subheaders are told apart by their first word (in big-endian files its bytes are the
//! other way round, see `signature`), here its first 4 bytes in little-endian files: F7F7F7F7 row size (row length,
//! total rows, rows on a mix page), F6F6F6F6 column size (column count), FDFFFFFF column text, FFFFFFFF column names
//! (text references: subheader index, offset after the signature, length), FCFFFFFF column attributes (data offset,
//! width, type 1 number or 2 text), FEFBFFFF format and label (references at 46 and 52, or 34 and 40). Rows follow the
//! pointer table on data pages, and the subheaders (aligned to 8) on mix pages; a number narrower than 8 bytes holds
//! the high bytes of a little-endian double.
//!
//! As Origin: one sheet named after the file and the book long name the file name; a Text & Numeric column per SAS
//! column whose long name is the column's name and comment its label; the DATE, MMDDYY, DDMMYY, YYMMDD, IS8601DA and
//! WEEKDATE formats give dates (days from 1960 plus 2436934), HHMM and TIME times (seconds as a fraction of a day),
//! DATETIME both. Origin keeps text padding, truncates seconds and reads compressed files as empty columns; Argos trims
//! trailing spaces, keeps fractions of a second and reads compressed files row by row (T669: RLE and RDC, in `unpack`).
//! In a compressed file a row is a subheader of its own (pointer compression 4, or 0 with type 1), unpacked to the row
//! length when it is shorter; a damaged row is an error.

mod unpack;

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::datetime::{DatePattern, TimePattern};
use argos_core::format::NumberFormat;
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::collections::BTreeMap;
use std::path::Path;

const MAX_ROWS: usize = 50_000_000;
const MAX_COLUMNS: usize = 32_000;
/// The longest row a compressed data set may give (what it unpacks to).
const MAX_PACKED_ROW: usize = 1 << 24;
/// The most bytes one packed byte can give: two bytes of RLE stand for up to 4112 spaces (RDC gives less). Rows that
/// unpack to more than this times the file's size share their packed bytes, which only a damaged file does (T669).
const UNPACK_RATIO: usize = 2056;

/// What a text cell takes beside its characters and its place among the numbers: its entry in the map (32 bytes, in
/// nodes that are little more than half full: about 56) and the overhead of its heap block (up to 24) (T669).
const TEXT_COST: usize = 80;

/// The most bytes (as `push_row` counts them) that the packed rows of a file of `len` bytes may leave in memory: 1024
/// times the file up to 2 GiB, and 64 times the file where that is more (T669).
fn keep_limit(len: usize) -> usize {
    len.saturating_mul(1024).min(1 << 31).max(len.saturating_mul(64))
}
/// Days from the astronomical day count's origin to 1960-01-01, SAS's day 0.
const SAS_EPOCH: f64 = 2_436_934.0;

/// What a SAS data set gave.
#[derive(Debug, Clone)]
pub struct SasImport {
    pub workbook: Workbook,
    pub rows: usize,
    pub warnings: Vec<String>,
}

/// Whether `bytes` hold "SAS FILE" at 84.
pub fn looks_like_sas(bytes: &[u8]) -> bool {
    bytes.get(84..92) == Some(b"SAS FILE")
}

#[derive(Clone, Copy)]
struct Fmt {
    wide: bool,
    big: bool,
}

impl Fmt {
    fn uint(&self, b: &[u8], at: usize, n: usize) -> Option<u64> {
        let s = b.get(at..at + n)?;
        Some(if self.big {
            s.iter().fold(0u64, |a, &c| (a << 8) | u64::from(c))
        } else {
            s.iter().rev().fold(0u64, |a, &c| (a << 8) | u64::from(c))
        })
    }

    /// A pointer-sized integer (8 bytes in 64-bit files, else 4).
    fn word(&self, b: &[u8], at: usize) -> Option<u64> {
        self.uint(b, at, if self.wide { 8 } else { 4 })
    }

    fn i16(&self, b: &[u8], at: usize) -> Option<i64> {
        self.uint(b, at, 2).map(|v| i64::from(v as u16 as i16))
    }

    fn w(&self) -> usize {
        if self.wide { 8 } else { 4 }
    }
}

/// A text reference: (column text subheader index, offset after its signature, length).
type TextRef = (usize, usize, usize);

#[derive(Default)]
struct Meta {
    row_length: usize,
    total_rows: usize,
    mix_rows: usize,
    columns: usize,
    texts: Vec<Vec<u8>>,
    names: Vec<TextRef>,
    attrs: Vec<(usize, usize, u8)>,
    formats: Vec<(TextRef, TextRef)>,
}

fn resolve(m: &Meta, f: Fmt, r: TextRef) -> String {
    let (i, off, len) = r;
    let Some(t) = m.texts.get(i) else { return String::new() };
    let start = off + f.w();
    let s = t.get(start..(start + len).min(t.len())).unwrap_or(&[]);
    s.iter().map(|&c| char::from(c)).collect::<String>().trim_end().to_string()
}

/// The subheaders of a page: (offset, length, compression, type) of each pointer. The compression byte is 0 for a
/// plain subheader, 1 for a truncated one (skipped) and 4 for a compressed row; the type is 1 for a row kept as it is.
fn pointers(f: Fmt, page: &[u8], base: usize, count: usize) -> Vec<(usize, usize, u8, u8)> {
    let e = if f.wide { 24 } else { 12 };
    (0..count)
        .filter_map(|k| {
            let at = base + 8 + k * e;
            let byte = |i: usize| page.get(i).copied().unwrap_or(0);
            Some((
                f.word(page, at)? as usize,
                f.word(page, at + f.w())? as usize,
                byte(at + 2 * f.w()),
                byte(at + 2 * f.w() + 1),
            ))
        })
        .collect()
}

/// The signature of a subheader as little-endian files write it (4 bytes). Big-endian files hold the word the other way
/// round (FFFFFFFD for FDFFFFFF, after FFFFFFFF in 64-bit files), but in 64-bit ones F7F7F7F7 and F6F6F6F6 come first
/// too, with FFFFFBFE after them (seen in real files of both kinds, T669).
fn signature(f: Fmt, s: &[u8]) -> Option<[u8; 4]> {
    let word = |at: usize| s.get(at..at + 4).and_then(|b| <[u8; 4]>::try_from(b).ok());
    let first = word(0)?;
    if !f.big || matches!(first, [0xF7, 0xF7, 0xF7, 0xF7] | [0xF6, 0xF6, 0xF6, 0xF6]) {
        return Some(first);
    }
    let mut b = if !f.wide {
        first
    } else if first == [0xFF; 4] {
        word(4)?
    } else {
        return None;
    };
    b.reverse();
    Some(b)
}

/// Whether a subheader starts with one of the metadata signatures: those `subheader` reads, and the column list and
/// subheader counts it ignores (T669: such a subheader is not a compressed row, even with a pointer as one).
/// In 64-bit files the signature is 8 bytes: a row whose first number is 0.9999999999999999 starts with FFFFFFFF too.
/// (`signature` looks at the other half in big-endian files, where no such number starts like one.)
fn known(f: Fmt, s: &[u8]) -> bool {
    let half: [u8; 4] = if matches!(s.first(), Some(0xF7 | 0xF6)) { [0; 4] } else { [0xFF; 4] };
    if f.wide && !f.big && s.get(4..8) != Some(&half[..]) {
        return false;
    }
    matches!(
        signature(f, s),
        Some(
            [0xF7, 0xF7, 0xF7, 0xF7]
                | [0xF6, 0xF6, 0xF6, 0xF6]
                | [0xFD, 0xFF, 0xFF, 0xFF]
                | [0xFF, 0xFF, 0xFF, 0xFF]
                | [0xFC, 0xFF, 0xFF, 0xFF]
                | [0xFE, 0xFB, 0xFF, 0xFF]
                | [0xFE, 0xFF, 0xFF, 0xFF]
                | [0x00, 0xFC, 0xFF, 0xFF]
        )
    )
}

/// The bytes at `off..off + len` of `b`, or `None` when they are not all there (the sum cannot overflow).
fn span(b: &[u8], off: usize, len: usize) -> Option<&[u8]> {
    b.get(off..off.checked_add(len)?)
}

/// Adds the cells of one row to the columns: a number or NaN for a text, and the text keyed by the row number.
/// Gives the bytes it kept: 8 for each column, and for each text that is not blank its characters and `TEXT_COST`.
fn push_row(
    m: &Meta,
    f: Fmt,
    row: &[u8],
    rows: usize,
    numbers: &mut [Vec<f64>],
    texts: &mut [BTreeMap<usize, String>],
) -> usize {
    let mut kept = 0usize;
    for (c, &(off, width, t)) in m.attrs.iter().take(m.columns).enumerate() {
        let cell = span(row, off, width).unwrap_or(&[]);
        kept += 8;
        if t == 2 {
            numbers[c].push(f64::NAN);
            let len = cell.iter().rposition(|&b| b != b' ' && b != 0).map_or(0, |i| i + 1);
            if len > 0 {
                let s: String = cell[..len].iter().map(|&b| char::from(b)).collect();
                kept += s.capacity() + TEXT_COST;
                texts[c].insert(rows, s);
            }
        } else {
            let mut d = [0u8; 8];
            let n = cell.len().min(8);
            if f.big {
                d[..n].copy_from_slice(&cell[..n]);
                numbers[c].push(f64::from_be_bytes(d));
            } else {
                d[8 - n..].copy_from_slice(&cell[cell.len() - n..]);
                numbers[c].push(f64::from_le_bytes(d));
            }
        }
    }
    kept
}

fn subheader(f: Fmt, m: &mut Meta, s: &[u8]) {
    let w = f.w();
    let Some(sig) = signature(f, s) else { return };
    let refs = |at: usize| -> Option<TextRef> {
        Some((f.uint(s, at, 2)? as usize, f.uint(s, at + 2, 2)? as usize, f.uint(s, at + 4, 2)? as usize))
    };
    match sig {
        [0xF7, 0xF7, 0xF7, 0xF7] if m.row_length == 0 => {
            m.row_length = f.word(s, 5 * w).unwrap_or(0) as usize;
            m.total_rows = f.word(s, 6 * w).unwrap_or(0) as usize;
            m.mix_rows = f.word(s, 15 * w).unwrap_or(0) as usize;
        }
        [0xF6, 0xF6, 0xF6, 0xF6] if m.columns == 0 => m.columns = f.word(s, w).unwrap_or(0) as usize,
        [0xFD, 0xFF, 0xFF, 0xFF] => m.texts.push(s.to_vec()),
        [0xFF, 0xFF, 0xFF, 0xFF] => {
            let n = s.len().saturating_sub(if f.wide { 28 } else { 20 }) / 8;
            let first = if f.wide { 16 } else { 12 };
            m.names.extend((0..n).filter_map(|j| refs(first + 8 * j)));
        }
        [0xFC, 0xFF, 0xFF, 0xFF] => {
            let e = if f.wide { 16 } else { 12 };
            let n = s.len().saturating_sub(if f.wide { 28 } else { 20 }) / e;
            for j in 1..=n {
                let at = j * e;
                if let (Some(o), Some(width), Some(&t)) = (f.word(s, at), f.uint(s, at + w, 4), s.get(at + w + 6)) {
                    m.attrs.push((o as usize, width as usize, t));
                }
            }
        }
        [0xFE, 0xFB, 0xFF, 0xFF] => {
            let (fa, la) = if f.wide { (46, 52) } else { (34, 40) };
            if let (Some(fr), Some(lr)) = (refs(fa), refs(la)) {
                m.formats.push((fr, lr));
            }
        }
        _ => {}
    }
}

/// Reads a SAS data set; `source` is its path (it names the sheet and the book).
pub fn read_sas(bytes: &[u8], source: &str) -> Result<SasImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if !looks_like_sas(bytes) || bytes.len() < 288 {
        return Err(fail("this is not a SAS data set (no \"SAS FILE\" at 84)".into()));
    }
    let wide = bytes[32] == 0x33;
    let a1 = if bytes[35] == 0x33 { 4 } else { 0 };
    let f = Fmt { wide, big: bytes[37] == 0 };
    let header_len = f.uint(bytes, 196 + a1, 4).unwrap_or(0) as usize;
    let page_size = f.uint(bytes, 200 + a1, 4).unwrap_or(0) as usize;
    let page_count = f.uint(bytes, 204 + a1, if wide { 8 } else { 4 }).unwrap_or(0) as usize;
    if page_size == 0 || page_count == 0 {
        return Err(fail("the data set has no pages".into()));
    }
    let base = if wide { 32 } else { 16 };
    let page = |i: usize| bytes.get(header_len + i * page_size..header_len + (i + 1) * page_size);
    let mut m = Meta::default();
    // Each page with its kind, row count and its compressed rows (the subheaders packed as rows, in pointer order).
    let mut pages: Vec<(&[u8], u16, usize, Vec<&[u8]>)> = Vec::new();
    for i in 0..page_count {
        let Some(p) = page(i) else { break };
        let kind = f.uint(p, base, 2).unwrap_or(0) as u16;
        let count = f.uint(p, base + 4, 2).unwrap_or(0) as usize;
        let meta = matches!(kind, 0 | 512 | 640 | 16384);
        let mut packed = Vec::new();
        if meta || kind == 256 {
            for (off, len, compression, typ) in pointers(f, p, base, count) {
                if len == 0 {
                    continue;
                }
                let Some(s) = span(p, off, len) else { continue };
                if compression == 4 || (compression == 0 && typ == 1 && !known(f, s)) {
                    packed.push(s);
                } else if meta && compression != 1 {
                    subheader(f, &mut m, s);
                }
            }
        }
        pages.push((p, kind, count, packed));
    }
    // The compression is named in the column text (T669): RLE, or RDC.
    let mark = |b: &[u8]| m.texts.iter().any(|t| t.windows(8).any(|w| w == b));
    let unpack: Option<fn(&[u8], usize) -> Option<Vec<u8>>> = if mark(b"SASYZCRL") {
        Some(unpack::rle)
    } else if mark(b"SASYZCR2") {
        Some(unpack::rdc)
    } else {
        None
    };
    if m.columns == 0 || m.columns > MAX_COLUMNS || m.attrs.len() < m.columns || m.row_length == 0 {
        return Err(fail("the data set's column subheaders are missing or do not agree".into()));
    }
    if unpack.is_some() && m.row_length > MAX_PACKED_ROW {
        return Err(fail(format!("the rows of the compressed data set are {} bytes long, too many", m.row_length)));
    }
    // Columns lie side by side in a row. Ones that overlap would keep the same unpacked bytes many times (T669).
    let widths = m.attrs.iter().take(m.columns).fold(0usize, |sum, a| sum.saturating_add(a.1));
    if unpack.is_some() && widths > m.row_length {
        return Err(fail(format!(
            "the columns of the compressed data set are {widths} bytes wide together, more than its rows of {} bytes",
            m.row_length
        )));
    }
    let total = m.total_rows.min(MAX_ROWS);
    // Capacity from the rows the file can hold, not from a count a damaged header may give (T690). A compressed row
    // takes less than a row length, so each packed row adds one.
    let packed_rows: usize = if unpack.is_some() { pages.iter().map(|p| p.3.len()).sum() } else { 0 };
    let room = total.min(bytes.len() / m.row_length.max(1) + packed_rows);
    let (unpack_limit, keep_limit) = (bytes.len().saturating_mul(UNPACK_RATIO), keep_limit(bytes.len()));
    let (mut unpacked, mut kept) = (0usize, 0usize);
    let mut numbers: Vec<Vec<f64>> = vec![Vec::with_capacity(room); m.columns];
    let mut texts: Vec<BTreeMap<usize, String>> = vec![BTreeMap::new(); m.columns];
    let mut rows = 0usize;
    for (p, kind, count, packed) in pages {
        let (start, n) = match kind {
            // A page of a compressed file with packed rows has no raw rows, whatever its kind and counts say: those
            // would be read from the pointer table or free space (T669). Rows missed so give the row count warning.
            _ if unpack.is_some() && !packed.is_empty() => (0, 0),
            256 => (base + 8, f.i16(p, base + 2).unwrap_or(0).max(0) as usize),
            512 | 640 => {
                let s = base + 8 + count * if wide { 24 } else { 12 };
                (s.div_ceil(8) * 8, m.mix_rows)
            }
            _ => (0, 0),
        };
        for r in 0..n {
            if rows >= total {
                break;
            }
            let Some(row) = r.checked_mul(m.row_length).and_then(|o| span(p, start.checked_add(o)?, m.row_length))
            else {
                break;
            };
            push_row(&m, f, row, rows, &mut numbers, &mut texts);
            rows += 1;
        }
        if let Some(unpack) = unpack {
            for s in packed {
                if rows >= total {
                    break;
                }
                // Charged before it is unpacked: a row of the row length is the most it can give.
                unpacked = unpacked.saturating_add(m.row_length);
                if unpacked > unpack_limit {
                    return Err(fail(format!(
                        "the rows of the compressed data set unpack to more than {unpack_limit} bytes, too many for a {} byte file",
                        bytes.len()
                    )));
                }
                let row = if s.len() == m.row_length {
                    std::borrow::Cow::Borrowed(s)
                } else if s.len() < m.row_length {
                    match unpack(s, m.row_length) {
                        Some(v) => std::borrow::Cow::Owned(v),
                        None => {
                            return Err(fail(format!(
                                "row {} of the compressed data set does not unpack to {} bytes",
                                rows + 1,
                                m.row_length
                            )));
                        }
                    }
                } else {
                    return Err(fail(format!("row {} of the compressed data set is longer than a row", rows + 1)));
                };
                kept = kept.saturating_add(push_row(&m, f, &row, rows, &mut numbers, &mut texts));
                if kept > keep_limit {
                    return Err(fail(format!(
                        "the cells of the compressed data set take more than {keep_limit} bytes, too many for a {} byte file",
                        bytes.len()
                    )));
                }
                rows += 1;
            }
        }
    }
    let mut warnings = Vec::new();
    if rows < m.total_rows {
        warnings.push(format!("{} rows were expected, {rows} found", m.total_rows));
    }
    let mut sheet = Worksheet::new({
        let n: String = stem.chars().take(31).collect();
        if n.trim().is_empty() { "Sheet1".to_string() } else { n }
    });
    for c in 0..m.columns {
        let name = m.names.get(c).map(|&r| resolve(&m, f, r)).unwrap_or_default();
        let (format, label) =
            m.formats.get(c).map(|&(fr, lr)| (resolve(&m, f, fr), resolve(&m, f, lr))).unwrap_or_default();
        let mut values = std::mem::take(&mut numbers[c]);
        let kind = match format.as_str() {
            "MMDDYY" | "DDMMYY" | "YYMMDD" | "DATE" | "IS8601DA" | "WEEKDATE" => {
                values.iter_mut().for_each(|v| *v += SAS_EPOCH);
                Some(NumberFormat::Date(DatePattern::default()))
            }
            "HHMM" | "TIME" => {
                values.iter_mut().for_each(|v| *v /= 86_400.0);
                Some(NumberFormat::Time(if format == "HHMM" { TimePattern::Hm } else { TimePattern::Hms }))
            }
            "DATETIME" => {
                values.iter_mut().for_each(|v| *v = *v / 86_400.0 + SAS_EPOCH);
                Some(NumberFormat::DateTime(DatePattern::default(), TimePattern::Hms))
            }
            _ => None,
        };
        // As Origin 2016 (measured, T686): the first column is X (its book template's), the others Y.
        let mut col = Column::new(
            ColumnId(c as u64 + 1),
            default_short_name(c),
            if c == 0 { Designation::X } else { Designation::Y },
            ColumnData::mixed(values, std::mem::take(&mut texts[c])),
        );
        col.long_name = name;
        col.comments = label;
        if let Some(k) = kind {
            col.format = k;
        }
        sheet.columns.push(col);
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "sas"));
    Ok(SasImport { workbook, rows, warnings })
}

#[cfg(test)]
mod tests;
