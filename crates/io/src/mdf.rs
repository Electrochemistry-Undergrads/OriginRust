//! ETAS INCA / ASAM MDF 3.x measurement files (`.dat`, `.mdf`) as workbooks (T662; `docs/spec/import-mdf.md`). The
//! workbook is laid out as Origin 2016's MDF filter (`impMDF`, its Origin C source `MDFFile.c`) did for Origin's own
//! sample and hand-made files; the bytes are read as the MDF 3.3 specification says.
//!
//! The file starts with a 64-byte ID block (`MDF     `, the version text and number, the byte order: 0 little-endian)
//! and the HD block at 64 (link to the first DG and the number of DGs). Each DG (data group) links the next DG, its
//! first CG (channel group), its data records and holds the number of record IDs; each CG links its next CG and first
//! CN (channel), and holds its record ID, record size and number of records; each CN links its next CN, its CC
//! (conversion), its comment TX, and holds its type (1 = time, the master), short name, description, first bit, bit
//! count, data type and (from 2.12) links to its long name and display name TX. Records sit one after the other in
//! the DG's data block, with a leading record ID byte when the DG has record IDs (and a trailing one when it has two);
//! a DG with several CGs is unsorted and its records are told apart by that ID.
//!
//! As Origin: one sheet named after the file and the book long name the file name; every channel of every data group
//! in CN order (a group's value channels, then its time channel as X), short names A, B ...; long name the CN long name
//! (else the short name), comment the CN comment, units the CC unit, user parameters "Sample Rate", "Bits Number",
//! "Signal Description" and "Display Identifier"; linear, tabular, polynomial, exponential, logarithmic and rational
//! conversions applied; text tables and string channels as text. Origin reads only version 3.00 and below, only the
//! first channel group of a data group, ignores the byte order and the additional byte offset and fails on two record
//! IDs; Sheaf reads them all.

use crate::error::IoError;
use sheaf_core::ColumnId;
use sheaf_core::column::{Column, ColumnData, Designation, default_short_name};
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most records read per channel group, and the most blocks followed.
const MAX_RECORDS: usize = 50_000_000;
const MAX_BLOCKS: usize = 100_000;

/// What an MDF file gave.
#[derive(Debug, Clone)]
pub struct MdfImport {
    pub workbook: Workbook,
    /// The version text of the ID block ("3.00").
    pub version: String,
    /// The number of channels read.
    pub channels: usize,
    pub warnings: Vec<String>,
}

/// Whether `bytes` start with the MDF ID block.
pub fn looks_like_mdf(bytes: &[u8]) -> bool {
    bytes.len() >= 64 && bytes.starts_with(b"MDF     ")
}

/// Reads numbers of the file's byte order.
#[derive(Clone, Copy)]
struct Bytes<'a> {
    b: &'a [u8],
    big: bool,
}

impl<'a> Bytes<'a> {
    fn slice(&self, at: usize, n: usize) -> Result<&'a [u8], String> {
        self.b.get(at..at.saturating_add(n)).ok_or_else(|| format!("a block at {at} runs past the end of the file"))
    }

    fn u16(&self, at: usize) -> Result<u16, String> {
        let s = self.slice(at, 2)?;
        Ok(if self.big { u16::from_be_bytes([s[0], s[1]]) } else { u16::from_le_bytes([s[0], s[1]]) })
    }

    fn u32(&self, at: usize) -> Result<u32, String> {
        let s = self.slice(at, 4)?;
        let a = [s[0], s[1], s[2], s[3]];
        Ok(if self.big { u32::from_be_bytes(a) } else { u32::from_le_bytes(a) })
    }

    fn f64(&self, at: usize) -> Result<f64, String> {
        let s = self.slice(at, 8)?;
        let a = [s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]];
        Ok(if self.big { f64::from_be_bytes(a) } else { f64::from_le_bytes(a) })
    }

    /// A block's start, checked against its two-letter ID; `None` for a null link.
    fn block(&self, at: u32, id: &[u8; 2]) -> Result<Option<usize>, String> {
        if at == 0 {
            return Ok(None);
        }
        let at = at as usize;
        if self.slice(at, 2)? != id {
            return Err(format!("the link to a {} block at {at} points elsewhere", String::from_utf8_lossy(id)));
        }
        Ok(Some(at))
    }

    /// The text of a TX block, empty for a null link.
    fn tx(&self, at: u32) -> Result<String, String> {
        let Some(at) = self.block(at, b"TX")? else { return Ok(String::new()) };
        let size = self.u16(at + 2)? as usize;
        Ok(fixed(self.slice(at + 4, size.saturating_sub(4))?))
    }
}

/// Text up to the first NUL, trimmed.
fn fixed(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    b[..end].iter().map(|&c| char::from(c)).collect::<String>().trim().to_string()
}

/// A conversion (CC block).
enum Conversion {
    None,
    /// A numeric formula of the raw value.
    Formula(Box<dyn Fn(f64) -> f64>),
    /// Text from the raw value.
    Text(Box<dyn Fn(f64) -> String>),
}

/// Reads a CC block: its unit and conversion.
fn conversion(f: Bytes, at: u32, warnings: &mut Vec<String>, name: &str) -> Result<(String, Conversion), String> {
    let Some(at) = f.block(at, b"CC")? else { return Ok((String::new(), Conversion::None)) };
    let unit = fixed(f.slice(at + 22, 20)?);
    let id = f.u16(at + 42)?;
    let n = f.u16(at + 44)? as usize;
    let p = |i: usize| f.f64(at + 46 + 8 * i);
    let ps = |k: usize| (0..k).map(p).collect::<Result<Vec<f64>, String>>();
    let conv = match id {
        0 => {
            let v = ps(2)?;
            Conversion::Formula(Box::new(move |x| v[0] + v[1] * x))
        }
        1 | 2 => {
            let pairs: Vec<(f64, f64)> =
                (0..n).map(|i| Ok((p(2 * i)?, p(2 * i + 1)?))).collect::<Result<_, String>>()?;
            let interpolate = id == 1;
            Conversion::Formula(Box::new(move |x| table(&pairs, x, interpolate)))
        }
        6 => {
            let v = ps(6)?;
            Conversion::Formula(Box::new(move |x| {
                let d = x - v[4] - v[5];
                (v[1] - v[3] * d) / (v[2] * d - v[0])
            }))
        }
        7 => {
            let v = ps(7)?;
            Conversion::Formula(Box::new(move |x| {
                if v[0] == 0.0 {
                    ((v[2] / (x - v[6]) - v[5]) / v[3]).ln() / v[4]
                } else {
                    (((x - v[6]) * v[5] - v[2]) / v[0]).ln() / v[1]
                }
            }))
        }
        8 => {
            let v = ps(7)?;
            Conversion::Formula(Box::new(move |x| {
                if v[3] == 0.0 {
                    (((x - v[6]) * v[5] - v[2]) / v[0]).exp() / v[1]
                } else {
                    ((v[2] / (x - v[6]) - v[5]) / v[3]).exp() / v[4]
                }
            }))
        }
        9 => {
            let v = ps(6)?;
            Conversion::Formula(Box::new(move |x| (v[0] * x * x + v[1] * x + v[2]) / (v[3] * x * x + v[4] * x + v[5])))
        }
        11 => {
            let entries: Vec<(f64, String)> = (0..n)
                .map(|i| Ok((f.f64(at + 46 + 40 * i)?, fixed(f.slice(at + 54 + 40 * i, 32)?))))
                .collect::<Result<_, String>>()?;
            Conversion::Text(Box::new(move |x| {
                entries.iter().find(|(v, _)| *v == x).map_or_else(|| number_text(x), |(_, t)| t.clone())
            }))
        }
        12 => {
            // The first entry's link is the default text; the others are lower, upper and a text link.
            let mut entries = Vec::with_capacity(n);
            for i in 0..n {
                let base = at + 46 + 20 * i;
                entries.push((f.f64(base)?, f.f64(base + 8)?, f.tx(f.u32(base + 16)?)?));
            }
            let default = entries.first().map(|e| e.2.clone()).unwrap_or_default();
            let ranges: Vec<(f64, f64, String)> = entries.into_iter().skip(1).collect();
            Conversion::Text(Box::new(move |x| {
                ranges.iter().find(|(lo, hi, _)| *lo <= x && x <= *hi).map_or_else(|| default.clone(), |r| r.2.clone())
            }))
        }
        65535 => Conversion::None,
        other => {
            warnings.push(format!("{name}: conversion {other} is not applied; the raw values are kept"));
            Conversion::None
        }
    };
    Ok((unit, conv))
}

/// A table lookup: with interpolation between the pairs, or the value of the last pair at or below `x`.
fn table(pairs: &[(f64, f64)], x: f64, interpolate: bool) -> f64 {
    let Some(first) = pairs.first() else { return x };
    if x <= first.0 {
        return first.1;
    }
    for w in pairs.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x < x1 {
            return if interpolate && x1 != x0 { y0 + (y1 - y0) * (x - x0) / (x1 - x0) } else { y0 };
        }
    }
    pairs[pairs.len() - 1].1
}

fn number_text(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 { format!("{}", x as i64) } else { format!("{x}") }
}

/// One channel as declared in its CN block.
struct Channel {
    master: bool,
    long_name: String,
    comment: String,
    description: String,
    display: String,
    sample_rate: f64,
    first_bit: usize,
    bits: usize,
    data_type: u16,
    byte_offset: usize,
    cc: u32,
}

/// The value of one channel in one record.
enum Value {
    Number(f64),
    Text(String),
}

fn extract(rec: &[u8], ch: &Channel, big_file: bool) -> Value {
    let start = ch.first_bit / 8 + ch.byte_offset;
    let shift = ch.first_bit % 8;
    let width = (shift + ch.bits).div_ceil(8);
    let Some(raw) = rec.get(start..start + width) else { return Value::Number(f64::NAN) };
    let big = match ch.data_type {
        9..=12 => true,
        13..=16 => false,
        _ => big_file,
    };
    match ch.data_type {
        7 | 8 => return Value::Text(fixed(raw)),
        2 | 3 | 11 | 12 | 15 | 16 if shift == 0 && (ch.bits == 32 || ch.bits == 64) => {
            let v = if ch.bits == 32 {
                let a = [raw[0], raw[1], raw[2], raw[3]];
                f64::from(f32::from_bits(if big { u32::from_be_bytes(a) } else { u32::from_le_bytes(a) }))
            } else {
                let a = [raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7]];
                f64::from_bits(if big { u64::from_be_bytes(a) } else { u64::from_le_bytes(a) })
            };
            return Value::Number(v);
        }
        _ => {}
    }
    if ch.bits == 0 || ch.bits > 64 || width > 9 {
        return Value::Number(f64::NAN);
    }
    let mut u: u128 = 0;
    for (k, &c) in raw.iter().enumerate() {
        let k = if big { raw.len() - 1 - k } else { k };
        u |= u128::from(c) << (8 * k);
    }
    let u = (u >> if big { 8 * width - shift - ch.bits } else { shift }) as u64;
    let u = if ch.bits == 64 { u } else { u & ((1u64 << ch.bits) - 1) };
    let signed = matches!(ch.data_type, 1 | 10 | 14);
    Value::Number(if signed && ch.bits < 64 && (u >> (ch.bits - 1)) & 1 == 1 {
        (u as i64 - (1i64 << ch.bits)) as f64
    } else if signed {
        u as i64 as f64
    } else {
        u as f64
    })
}

/// Reads an MDF 3.x file; `source` is its path (it names the sheet and the book).
pub fn read_mdf(bytes: &[u8], source: &str) -> Result<MdfImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if !looks_like_mdf(bytes) {
        return Err(fail("this is not an MDF file (it does not start with \"MDF\")".into()));
    }
    let version = fixed(&bytes[8..16]);
    let number = u16::from_le_bytes([bytes[28], bytes[29]]);
    if number >= 400 || version.starts_with('4') {
        return Err(fail(format!("MDF version {version} is not read (only 2.x and 3.x)")));
    }
    let big = u16::from_le_bytes([bytes[24], bytes[25]]) != 0;
    let f = Bytes { b: bytes, big };
    let mut warnings = Vec::new();
    let columns = (|| -> Result<Vec<Column>, String> {
        f.block(64, b"HD")?.ok_or("there is no HD block")?;
        let mut columns = Vec::new();
        let mut dg_link = f.u32(68)?;
        let mut blocks = 0;
        while let Some(dg) = f.block(dg_link, b"DG")? {
            dg_link = f.u32(dg + 4)?;
            let data = f.u32(dg + 16)? as usize;
            let ids = f.u16(dg + 22)? as usize;
            // The groups of this DG: (record ID, record size, records, channels).
            let mut groups = Vec::new();
            let mut cg_link = f.u32(dg + 8)?;
            while let Some(cg) = f.block(cg_link, b"CG")? {
                blocks += 1;
                if blocks > MAX_BLOCKS {
                    return Err("too many blocks".into());
                }
                cg_link = f.u32(cg + 4)?;
                let id = f.u16(cg + 16)?;
                let size = f.u16(cg + 20)? as usize;
                let records = (f.u32(cg + 22)? as usize).min(MAX_RECORDS);
                let mut channels = Vec::new();
                let mut cn_link = f.u32(cg + 8)?;
                while let Some(cn) = f.block(cn_link, b"CN")? {
                    blocks += 1;
                    if blocks > MAX_BLOCKS {
                        return Err("too many blocks".into());
                    }
                    let block_size = f.u16(cn + 2)? as usize;
                    cn_link = f.u32(cn + 4)?;
                    let short = fixed(f.slice(cn + 26, 32)?);
                    let long = if block_size >= 222 { f.tx(f.u32(cn + 218)?)? } else { String::new() };
                    channels.push(Channel {
                        master: f.u16(cn + 24)? == 1,
                        long_name: if long.is_empty() { short } else { long },
                        comment: f.tx(f.u32(cn + 20)?)?,
                        description: fixed(f.slice(cn + 58, 128)?),
                        display: if block_size >= 226 { f.tx(f.u32(cn + 222)?)? } else { String::new() },
                        sample_rate: if block_size >= 218 { f.f64(cn + 210)? } else { 0.0 },
                        first_bit: f.u16(cn + 186)? as usize,
                        bits: f.u16(cn + 188)? as usize,
                        data_type: f.u16(cn + 190)?,
                        byte_offset: if block_size >= 228 { f.u16(cn + 226)? as usize } else { 0 },
                        cc: f.u32(cn + 8)?,
                    });
                }
                groups.push((id, size, records, channels));
            }
            if groups.is_empty() || groups.iter().all(|g| g.2 == 0) {
                continue;
            }
            // The records of each group, sorted or not.
            let mut records: Vec<Vec<&[u8]>> = vec![Vec::new(); groups.len()];
            let mut at = data;
            if groups.len() == 1 {
                let (_, size, n, _) = &groups[0];
                for _ in 0..*n {
                    let rec = f.slice(at + ids.min(1), *size)?;
                    records[0].push(rec);
                    at += size + ids;
                }
            } else {
                if ids == 0 {
                    return Err("a data group with several channel groups has no record IDs".into());
                }
                let total: usize = groups.iter().map(|g| g.2).sum();
                for _ in 0..total {
                    let id = u16::from(f.slice(at, 1)?[0]);
                    let Some(k) = groups.iter().position(|g| g.0 == id) else {
                        return Err(format!("record ID {id} belongs to no channel group"));
                    };
                    records[k].push(f.slice(at + 1, groups[k].1)?);
                    at += 1 + groups[k].1 + (ids - 1);
                }
            }
            for ((_, _, _, channels), recs) in groups.iter().zip(&records) {
                if recs.is_empty() {
                    continue;
                }
                for ch in channels {
                    let (unit, conv) = conversion(f, ch.cc, &mut warnings, &ch.long_name)?;
                    let values: Vec<Value> = recs.iter().map(|r| extract(r, ch, big)).collect();
                    let text =
                        matches!(conv, Conversion::Text(_)) || values.iter().any(|v| matches!(v, Value::Text(_)));
                    let data = if text {
                        ColumnData::text(
                            values
                                .into_iter()
                                .map(|v| match (v, &conv) {
                                    (Value::Text(t), _) => t,
                                    (Value::Number(x), Conversion::Text(t)) => t(x),
                                    (Value::Number(x), _) => number_text(x),
                                })
                                .collect(),
                        )
                    } else {
                        ColumnData::numeric(
                            values
                                .into_iter()
                                .map(|v| {
                                    let x = if let Value::Number(x) = v { x } else { f64::NAN };
                                    let y = if let Conversion::Formula(c) = &conv { c(x) } else { x };
                                    if y.is_finite() { y } else { f64::NAN }
                                })
                                .collect(),
                        )
                    };
                    let n = columns.len();
                    let designation = if ch.master { Designation::X } else { Designation::Y };
                    let mut col = Column::new(ColumnId(n as u64 + 1), default_short_name(n), designation, data);
                    col.long_name = ch.long_name.clone();
                    col.comments = ch.comment.clone();
                    col.units = unit;
                    col.params.insert("Sample Rate".into(), number_text(ch.sample_rate));
                    col.params.insert("Bits Number".into(), ch.bits.to_string());
                    col.params.insert("Signal Description".into(), ch.description.clone());
                    col.params.insert("Display Identifier".into(), ch.display.clone());
                    columns.push(col);
                }
            }
        }
        Ok(columns)
    })()
    .map_err(fail)?;
    if columns.is_empty() {
        return Err(fail("the file holds no channel with records".into()));
    }
    let count = columns.len();
    let mut sheet = Worksheet::new({
        let name: String = stem.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    sheet.columns = columns;
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "mdf"));
    Ok(MdfImport { workbook, version, channels: count, warnings })
}

#[cfg(test)]
mod tests;
