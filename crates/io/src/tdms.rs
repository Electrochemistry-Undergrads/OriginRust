//! National Instruments TDMS files (`.tdms`, version 4712 and 4713) as workbooks (T656; `docs/spec/import-tdms.md`).
//! The layout is the one Origin 2016's NI TDM filter (`impNITDM`) gave hand-made files.
//!
//! A file is a chain of segments. Each starts with a 28-byte lead-in (`TDSm`, a table-of-contents mask, the
//! version, the offset of the next segment and of the raw data, both counted from the end of the lead-in), may hold
//! metadata (objects `/`, `/'group'` and `/'group'/'channel'` with a raw-data index and properties) and raw data:
//! the listed channels' values one channel after the other, or interleaved, repeated in chunks. A segment without a
//! new object list keeps the previous one; an index of 0 repeats the channel's previous index.
//!
//! As Origin: one sheet per group named after the group, a column per channel with the channel's name as long name,
//! `unit_string` as units and `description` as comment, a string channel as a text column, a LabVIEW time stamp
//! channel (type 0x44, UTC, no zone shift) as a date-time column; the first column of each sheet is X, the others Y;
//! the book's long name is the file's `name` property, else the file's name without its extension. Segments add to
//! the channels' values, which are the stored ones (`wf_increment` and `wf_start_offset` are not applied). Complex
//! channels are left out with a warning and their bytes are stepped over, so the channels after them read right.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::datetime::{DatePattern, TimePattern};
use argos_core::format::NumberFormat;
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::collections::HashMap;
use std::path::Path;

const LEAD_IN: usize = 28;
const TOC_META: u32 = 1 << 1;
const TOC_NEW_OBJ: u32 = 1 << 2;
const TOC_RAW: u32 = 1 << 3;
const TOC_INTERLEAVED: u32 = 1 << 5;
const TOC_BIG_ENDIAN: u32 = 1 << 6;
const TOC_DAQMX: u32 = 1 << 7;
/// The most values read from one file.
const MAX_VALUES: usize = 50_000_000;

/// Whether `bytes` start like a TDMS file.
pub fn looks_like_tdms(bytes: &[u8]) -> bool {
    bytes.len() >= LEAD_IN && &bytes[..4] == b"TDSm"
}

/// What a TDMS file gave.
#[derive(Debug, Clone)]
pub struct TdmsImport {
    pub workbook: Workbook,
    /// The groups and their channel counts.
    pub header: Vec<(String, String)>,
    pub warnings: Vec<String>,
}

/// A property value: only text and numbers are kept.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Text(String),
    Number(f64),
    Other,
}

/// A channel's raw-data index: data type, values per chunk and, for strings, their bytes per chunk.
#[derive(Debug, Clone, Copy)]
struct Index {
    kind: u32,
    count: u64,
    bytes: u64,
}

#[derive(Debug, Default)]
struct Object {
    path: String,
    props: Vec<(String, Value)>,
    index: Option<Index>,
    numbers: Vec<f64>,
    texts: Vec<String>,
}

impl Object {
    fn text(&self, name: &str) -> Option<&str> {
        self.props.iter().find(|(n, _)| n == name).and_then(|(_, v)| match v {
            Value::Text(t) => Some(t.as_str()),
            _ => None,
        })
    }
}

/// The byte width of a numeric data type, `None` for strings and types Argos does not read.
fn width(kind: u32) -> Option<usize> {
    match kind {
        1 | 5 | 0x21 => Some(1),
        2 | 6 => Some(2),
        3 | 7 | 9 => Some(4),
        4 | 8 | 10 => Some(8),
        0x44 => Some(16),
        _ => None,
    }
}

/// The byte size of a channel's value, also for the types that are not read (complex numbers): their bytes are
/// stepped over so the channels after them read right. `None` when the size is not known.
fn stored_width(kind: u32) -> Option<usize> {
    width(kind).or(match kind {
        0x08_000C => Some(8),
        0x10_000D => Some(16),
        _ => None,
    })
}

/// Origin's date number of 1904-01-01 00:00 (TDMS time stamps count from there, in UTC).
const TDMS_EPOCH: f64 = 2_416_480.0;

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
    big: bool,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let s = self.b.get(self.at..end)?;
        self.at = end;
        Some(s)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut a: [u8; N] = self.take(N)?.try_into().ok()?;
        if self.big {
            a.reverse();
        }
        Some(a)
    }

    fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }

    fn string(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        Some(String::from_utf8_lossy(self.take(n)?).into_owned())
    }

    /// One value of a numeric type, as a number.
    fn number(&mut self, kind: u32) -> Option<f64> {
        Some(match kind {
            1 => f64::from(self.take(1)?[0] as i8),
            5 | 0x21 => f64::from(self.take(1)?[0]),
            2 => f64::from(i16::from_le_bytes(self.array()?)),
            6 => f64::from(u16::from_le_bytes(self.array()?)),
            3 => f64::from(i32::from_le_bytes(self.array()?)),
            7 => f64::from(u32::from_le_bytes(self.array()?)),
            4 => i64::from_le_bytes(self.array()?) as f64,
            8 => u64::from_le_bytes(self.array()?) as f64,
            9 => f64::from(f32::from_le_bytes(self.array()?)),
            10 => f64::from_le_bytes(self.array()?),
            0x44 => {
                // Little endian: the 2^-64 s fraction, then whole seconds; a big endian file keeps the seconds first.
                let (fraction, seconds) = if self.big {
                    let seconds = i64::from_le_bytes(self.array()?);
                    (u64::from_le_bytes(self.array()?), seconds)
                } else {
                    let fraction = u64::from_le_bytes(self.array()?);
                    (fraction, i64::from_le_bytes(self.array()?))
                };
                TDMS_EPOCH + (seconds as f64 + fraction as f64 / 2f64.powi(64)) / 86_400.0
            }
            _ => return None,
        })
    }

    /// A property value of type `kind`; `None` when the type's size is unknown (the rest cannot be read).
    fn value(&mut self, kind: u32) -> Option<Value> {
        Some(match kind {
            0x20 => Value::Text(self.string()?),
            0x44 => {
                self.take(16)?;
                Value::Other
            }
            k if width(k).is_some() => Value::Number(self.number(k)?),
            0x19 => {
                self.take(8)?;
                Value::Other
            }
            0x1A | 0x0B => {
                self.take(16)?;
                Value::Other
            }
            _ => return None,
        })
    }
}

/// The group and channel names of an object path `/'group'/'channel'` (a `''` inside a name is a quote).
fn path_parts(path: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut chars = path.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\'' {
            continue;
        }
        let mut name = String::new();
        while let Some(c) = chars.next() {
            if c == '\'' {
                if chars.peek() == Some(&'\'') {
                    chars.next();
                    name.push('\'');
                } else {
                    break;
                }
            } else {
                name.push(c);
            }
        }
        parts.push(name);
    }
    parts
}

/// Reads the bytes of a TDMS file; `source` is its path.
pub fn read_tdms(bytes: &[u8], source: &str) -> Result<TdmsImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if !looks_like_tdms(bytes) {
        return Err(fail("the file does not start with a TDMS segment (TDSm)".into()));
    }
    let mut objects: Vec<Object> = Vec::new();
    let mut by_path: HashMap<String, usize> = HashMap::new();
    let mut active: Vec<usize> = Vec::new();
    let mut warnings = Vec::new();
    let mut total = 0usize;
    let mut at = 0usize;
    while at + LEAD_IN <= bytes.len() && &bytes[at..at + 4] == b"TDSm" {
        let toc = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().expect("4 bytes"));
        let big = toc & TOC_BIG_ENDIAN != 0;
        let mut lead = Cursor { b: bytes, at: at + 12, big };
        let (next, raw_offset) = (lead.u64().unwrap_or(0), lead.u64().unwrap_or(0));
        let start = at + LEAD_IN;
        let end = if next == u64::MAX {
            bytes.len()
        } else {
            usize::try_from(next).ok().and_then(|n| start.checked_add(n)).unwrap_or(usize::MAX).min(bytes.len())
        };
        if toc & TOC_DAQMX != 0 {
            return Err(fail("DAQmx raw data is not read".into()));
        }
        if toc & TOC_META != 0 {
            if toc & TOC_NEW_OBJ != 0 {
                active.clear();
            }
            let mut c = Cursor { b: &bytes[..end], at: start, big };
            let bad = || fail("the segment's metadata is cut short or damaged".into());
            let n = c.u32().ok_or_else(bad)?;
            for _ in 0..n {
                let p = c.string().ok_or_else(bad)?;
                let i = *by_path.entry(p.clone()).or_insert_with(|| {
                    objects.push(Object { path: p.clone(), ..Object::default() });
                    objects.len() - 1
                });
                match c.u32().ok_or_else(bad)? {
                    0xFFFF_FFFF => active.retain(|&a| a != i),
                    0 => {
                        if objects[i].index.is_some() && !active.contains(&i) {
                            active.push(i);
                        }
                    }
                    0x6912_0000 | 0x6913_0000 => return Err(fail("DAQmx raw data is not read".into())),
                    _ => {
                        let kind = c.u32().ok_or_else(bad)?;
                        let _dimension = c.u32().ok_or_else(bad)?;
                        let count = c.u64().ok_or_else(bad)?;
                        let bytes_of = if kind == 0x20 { c.u64().ok_or_else(bad)? } else { 0 };
                        objects[i].index = Some(Index { kind, count, bytes: bytes_of });
                        if !active.contains(&i) {
                            active.push(i);
                        }
                    }
                }
                let props = c.u32().ok_or_else(bad)?;
                for _ in 0..props {
                    let name = c.string().ok_or_else(bad)?;
                    let kind = c.u32().ok_or_else(bad)?;
                    let value =
                        c.value(kind).ok_or_else(|| fail(format!("property {name} has data type {kind:#x}")))?;
                    match objects[i].props.iter_mut().find(|(n, _)| *n == name) {
                        Some(slot) => slot.1 = value,
                        None => objects[i].props.push((name, value)),
                    }
                }
            }
        }
        if toc & TOC_RAW != 0 {
            let raw_start = usize::try_from(raw_offset).ok().and_then(|r| start.checked_add(r)).unwrap_or(end).min(end);
            // Checked: a damaged count wrapped the chunk size and the loops below then ran for ever (T693).
            let indexed: Vec<(usize, Index)> =
                active.iter().filter_map(|&i| objects[i].index.map(|x| (i, x))).collect();
            let interleaved = toc & TOC_INTERLEAVED != 0;
            // A channel of unknown size with values cannot be stepped over: values after it (or all, interleaved)
            // would be read from wrong bytes, so that is an error. As the last channel with values of a contiguous
            // segment it hides only where the second chunk starts: the first chunk is read.
            let unknown =
                indexed.iter().position(|(_, x)| x.kind != 0x20 && x.count > 0 && stored_width(x.kind).is_none());
            if let Some(p) = unknown {
                let has_values = |part: &[(usize, Index)]| part.iter().any(|(_, x)| x.count > 0);
                if has_values(&indexed[p + 1..]) || (interleaved && has_values(&indexed[..p])) {
                    let (i, x) = indexed[p];
                    return Err(fail(format!(
                        "channel {} has data type {:#x}, whose size is not known",
                        objects[i].path, x.kind
                    )));
                }
            }
            let chunk = indexed
                .iter()
                .map(|&(_, x)| {
                    if x.kind == 0x20 {
                        // Each string has a 4-byte end offset within the bytes the index gives.
                        x.count.checked_mul(4).filter(|&o| o <= x.bytes).map(|_| x.bytes)
                    } else {
                        x.count.checked_mul(stored_width(x.kind).unwrap_or(0) as u64)
                    }
                })
                .try_fold(0u64, |a, b| b.and_then(|b| a.checked_add(b)))
                .ok_or_else(|| fail("a raw data index gives sizes that do not fit".into()))?;
            let room = (end - raw_start) as u64;
            if let Some(chunks) = room.checked_div(chunk).filter(|_| chunk > 0) {
                let first_only = unknown.filter(|_| chunks > 0).map(|p| indexed[p]);
                if let Some((i, x)) = first_only {
                    warnings.push(format!(
                        "channel {} has data type {:#x}, whose size is not known: only the first chunk of its segment \
                         is read, later ones (if any) are not",
                        objects[i].path, x.kind
                    ));
                } else if !room.is_multiple_of(chunk) {
                    warnings.push(format!("a segment holds {room} bytes of data, not a whole number of chunks"));
                }
                let mut c = Cursor { b: &bytes[..end], at: raw_start, big };
                for _ in 0..if first_only.is_some() { 1 } else { chunks } {
                    if interleaved {
                        let rows = active.iter().filter_map(|&i| objects[i].index).map(|x| x.count).max().unwrap_or(0);
                        for row in 0..rows {
                            let row_start = c.at;
                            for &i in &active {
                                let Some(x) = objects[i].index else { continue };
                                // A channel whose values are used up (or that has none) holds no bytes in this row.
                                if row >= x.count {
                                    continue;
                                }
                                match c.number(x.kind) {
                                    Some(v) => objects[i].numbers.push(v),
                                    None => {
                                        if let Some(w) = stored_width(x.kind) {
                                            c.take(w);
                                        }
                                    }
                                }
                            }
                            // A row without bytes: no later row has any (a damaged count would loop for ever).
                            if c.at == row_start || c.at >= c.b.len() {
                                break;
                            }
                        }
                    } else {
                        for &i in &active {
                            let Some(x) = objects[i].index else { continue };
                            if x.kind == 0x20 {
                                let ends: Vec<usize> =
                                    (0..x.count).map_while(|_| c.u32().map(|e| e as usize)).collect();
                                let base = c.at;
                                let mut from = 0;
                                for e in ends {
                                    let text = bytes.get(base + from..base + e).unwrap_or_default();
                                    objects[i].texts.push(String::from_utf8_lossy(text).into_owned());
                                    from = e;
                                }
                                c.at = base + from;
                            } else if width(x.kind).is_some() {
                                for _ in 0..x.count {
                                    let Some(v) = c.number(x.kind) else { break };
                                    objects[i].numbers.push(v);
                                }
                            } else if let Some(w) = stored_width(x.kind) {
                                let n = usize::try_from(x.count).ok().and_then(|n| n.checked_mul(w));
                                if let Some(n) = n {
                                    c.take(n);
                                }
                            }
                        }
                    }
                    total = active
                        .iter()
                        .map(|&i| objects[i].numbers.len() + objects[i].texts.len())
                        .sum::<usize>()
                        .max(total);
                    if total > MAX_VALUES {
                        return Err(fail(format!("more than {MAX_VALUES} values")));
                    }
                }
            }
        }
        if end <= at || end >= bytes.len() {
            break;
        }
        at = end;
    }
    // Groups in the order they appear, each with its channels.
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    let mut book_name = String::new();
    for (i, o) in objects.iter().enumerate() {
        let parts = path_parts(&o.path);
        match parts.as_slice() {
            [] if o.path == "/" => book_name = o.text("name").unwrap_or_default().to_string(),
            [g] => {
                if !groups.iter().any(|(n, _)| n == g) {
                    groups.push((g.clone(), Vec::new()));
                }
            }
            [g, _] => match groups.iter_mut().find(|(n, _)| n == g) {
                Some(entry) => entry.1.push(i),
                None => groups.push((g.clone(), vec![i])),
            },
            _ => {}
        }
    }
    let mut sheets = Vec::new();
    let mut header = Vec::new();
    for (g, channels) in &groups {
        let mut sheet = Worksheet::new({
            let name: String = g.chars().take(31).collect();
            if name.trim().is_empty() { format!("Sheet{}", sheets.len() + 1) } else { name }
        });
        for &i in channels {
            let o = &objects[i];
            let Some(index) = o.index else { continue };
            let data = if index.kind == 0x20 {
                ColumnData::text(o.texts.clone())
            } else if width(index.kind).is_some() {
                ColumnData::numeric(o.numbers.clone())
            } else {
                warnings.push(format!("channel {} has data type {:#x}, which is not read", o.path, index.kind));
                continue;
            };
            let at = sheet.columns.len();
            let designation = if at == 0 { Designation::X } else { Designation::Y };
            let mut col = Column::new(ColumnId(at as u64 + 1), default_short_name(at), designation, data);
            if index.kind == 0x44 {
                col.format = NumberFormat::DateTime(DatePattern::default(), TimePattern::HmsMs);
            }
            col.long_name = path_parts(&o.path).pop().unwrap_or_default();
            col.units = o.text("unit_string").unwrap_or_default().to_string();
            col.comments = o.text("description").unwrap_or_default().to_string();
            sheet.columns.push(col);
        }
        header.push((g.clone(), format!("{} channel(s)", sheet.columns.len())));
        if !sheet.columns.is_empty() {
            sheets.push(sheet);
        }
    }
    if sheets.is_empty() {
        return Err(fail("the file holds no channel with data".into()));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    // Origin: the file's `name` property, else the file's name without its extension.
    let stem = path.file_stem().map_or_else(|| file_name.clone(), |s| s.to_string_lossy().into_owned());
    workbook.long_name = if book_name.is_empty() { stem } else { book_name };
    workbook.sheets = sheets;
    workbook.source = Some(ImportSource::new(source, "tdms"));
    Ok(TdmsImport { workbook, header, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_bytes_give_errors_not_hangs_or_panics() {
        // Every byte of a small TDMS file set to 0x00 and 0xFF in turn (T693): byte 156 at 0xFF made a raw data count
        // wrap the chunk size, and the value loops then ran for ever.
        let f: &[u8] = include_bytes!("../tests/fixtures/tdms_probe_c.tdms");
        assert!(read_tdms(f, "c.tdms").is_ok());
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let mut panics = Vec::new();
        for at in 0..f.len() {
            for v in [0x00u8, 0xFF] {
                let mut b = f.to_vec();
                b[at] = v;
                if std::panic::catch_unwind(|| drop(read_tdms(&b, "c.tdms"))).is_err() {
                    panics.push((at, v));
                }
            }
        }
        std::panic::set_hook(hook);
        assert!(panics.is_empty(), "{panics:?}");
    }

    fn s(text: &str) -> Vec<u8> {
        let mut v = (text.len() as u32).to_le_bytes().to_vec();
        v.extend(text.as_bytes());
        v
    }

    fn text_prop(name: &str, value: &str) -> Vec<u8> {
        [s(name), 0x20u32.to_le_bytes().to_vec(), s(value)].concat()
    }

    /// An object: its path, a numeric index (type, count) or none, and properties.
    fn obj(path: &str, index: Option<(u32, u64)>, props: &[Vec<u8>]) -> Vec<u8> {
        let mut v = s(path);
        match index {
            None => v.extend(0xFFFF_FFFFu32.to_le_bytes()),
            Some((kind, count)) => {
                v.extend(20u32.to_le_bytes());
                v.extend(kind.to_le_bytes());
                v.extend(1u32.to_le_bytes());
                v.extend(count.to_le_bytes());
            }
        }
        v.extend((props.len() as u32).to_le_bytes());
        for p in props {
            v.extend(p);
        }
        v
    }

    fn segment(toc: u32, objects: &[Vec<u8>], raw: &[u8]) -> Vec<u8> {
        let mut meta = (objects.len() as u32).to_le_bytes().to_vec();
        for o in objects {
            meta.extend(o);
        }
        let mut v = b"TDSm".to_vec();
        v.extend(toc.to_le_bytes());
        v.extend(4713u32.to_le_bytes());
        v.extend(((meta.len() + raw.len()) as u64).to_le_bytes());
        v.extend((meta.len() as u64).to_le_bytes());
        v.extend(meta);
        v.extend(raw);
        v
    }

    fn doubles(values: &[f64]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn numbers(c: &Column) -> Vec<f64> {
        c.numeric().unwrap().to_vec()
    }

    const ALL: u32 = TOC_META | TOC_NEW_OBJ | TOC_RAW;

    #[test]
    fn one_group_as_origin_read_it() {
        // Origin 2016 (scratch/t656 a.tdms): book long name "probe", sheet Measured, A(X) Time [s], B(Y) Volt [V]
        // with comment "probe 1"; wf_increment is not applied.
        let objects = [
            obj("/", None, &[text_prop("name", "probe")]),
            obj("/'Measured'", None, &[text_prop("description", "bench")]),
            obj("/'Measured'/'Time'", Some((10, 4)), &[text_prop("unit_string", "s")]),
            obj(
                "/'Measured'/'Volt'",
                Some((10, 4)),
                &[text_prop("unit_string", "V"), text_prop("description", "probe 1")],
            ),
        ];
        let raw = doubles(&[0.0, 0.5, 1.0, 1.5, 1.25, -2.5, 3.0, 4.75]);
        let r = read_tdms(&segment(ALL, &objects, &raw), "C:/lab/a.tdms").unwrap();
        assert_eq!(r.workbook.long_name, "probe");
        let sh = &r.workbook.sheets[0];
        assert_eq!(sh.name, "Measured");
        let (t, v) = (&sh.columns[0], &sh.columns[1]);
        assert_eq!((t.designation, t.long_name.as_str(), t.units.as_str()), (Designation::X, "Time", "s"));
        assert_eq!((v.designation, v.long_name.as_str(), v.units.as_str()), (Designation::Y, "Volt", "V"));
        assert_eq!(v.comments, "probe 1");
        assert_eq!(numbers(v), [1.25, -2.5, 3.0, 4.75]);
        assert!(v.sampling.is_none() && r.warnings.is_empty());
    }

    #[test]
    fn groups_types_and_lengths() {
        // b.tdms: sheets G1 (ints X, short Y of two rows) and G2 (single X in mA); no root name gives the stem.
        let objects = [
            obj("/", None, &[]),
            obj("/'G1'", None, &[]),
            obj("/'G1'/'ints'", Some((3, 3)), &[]),
            obj("/'G1'/'short'", Some((2, 2)), &[]),
            obj("/'G2'", None, &[]),
            obj("/'G2'/'single'", Some((9, 2)), &[text_prop("unit_string", "mA")]),
        ];
        let mut raw: Vec<u8> = [7i32, -3, 70000].iter().flat_map(|v| v.to_le_bytes()).collect();
        raw.extend([5i16, 6].iter().flat_map(|v| v.to_le_bytes()));
        raw.extend([0.5f32, 1.5].iter().flat_map(|v| v.to_le_bytes()));
        let r = read_tdms(&segment(ALL, &objects, &raw), "b.tdms").unwrap();
        assert_eq!(r.workbook.long_name, "b");
        let names: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["G1", "G2"]);
        let g1 = &r.workbook.sheets[0];
        assert_eq!((numbers(&g1.columns[0]), numbers(&g1.columns[1])), (vec![7.0, -3.0, 70000.0], vec![5.0, 6.0]));
        let g2 = &r.workbook.sheets[1].columns[0];
        assert_eq!((g2.designation, g2.units.as_str(), numbers(g2)), (Designation::X, "mA", vec![0.5, 1.5]));
    }

    #[test]
    fn segments_add_values_and_strings_are_text() {
        // c.tdms: x 1, 2 then 3, 4 in a second segment that repeats x's index; s is a string channel.
        let mut sidx = s("/'Run'/'s'");
        sidx.extend(28u32.to_le_bytes());
        sidx.extend(0x20u32.to_le_bytes());
        sidx.extend(1u32.to_le_bytes());
        sidx.extend(2u64.to_le_bytes());
        sidx.extend(13u64.to_le_bytes());
        sidx.extend(0u32.to_le_bytes());
        let objects = [obj("/", None, &[]), obj("/'Run'", None, &[]), obj("/'Run'/'x'", Some((10, 2)), &[]), sidx];
        let mut raw = doubles(&[1.0, 2.0]);
        raw.extend(2u32.to_le_bytes());
        raw.extend(5u32.to_le_bytes());
        raw.extend(b"abcde");
        let mut again = s("/'Run'/'x'");
        again.extend(0u32.to_le_bytes());
        again.extend(0u32.to_le_bytes());
        let mut file = segment(ALL, &objects, &raw);
        file.extend(segment(ALL, &[again], &doubles(&[3.0, 4.0])));
        let r = read_tdms(&file, "c.tdms").unwrap();
        let sh = &r.workbook.sheets[0];
        assert_eq!(numbers(&sh.columns[0]), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!((sh.columns[1].data.text_cell(0), sh.columns[1].data.text_cell(1)), (Some("ab"), Some("cde")));
        // A raw-only segment keeps the list: two more chunks of x alone.
        let mut file = segment(ALL, &[obj("/'R'/'x'", Some((10, 1)), &[])], &doubles(&[1.0]));
        file.extend(segment(TOC_RAW, &[], &doubles(&[2.0, 3.0])));
        let r = read_tdms(&file, "d.tdms").unwrap();
        assert_eq!(numbers(&r.workbook.sheets[0].columns[0]), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn interleaved_and_big_endian_data() {
        let objects = [obj("/'G'/'a'", Some((3, 2)), &[]), obj("/'G'/'b'", Some((3, 2)), &[])];
        let raw: Vec<u8> = [1i32, 10, 2, 20].iter().flat_map(|v| v.to_le_bytes()).collect();
        let r = read_tdms(&segment(ALL | TOC_INTERLEAVED, &objects, &raw), "i.tdms").unwrap();
        let sh = &r.workbook.sheets[0];
        assert_eq!((numbers(&sh.columns[0]), numbers(&sh.columns[1])), (vec![1.0, 2.0], vec![10.0, 20.0]));
        // Big endian: everything after the lead-in's mask is big endian.
        let mut v = b"TDSm".to_vec();
        v.extend((ALL | TOC_BIG_ENDIAN).to_le_bytes());
        let path = "/'G'/'a'";
        let mut meta = 1u32.to_be_bytes().to_vec();
        meta.extend((path.len() as u32).to_be_bytes());
        meta.extend(path.as_bytes());
        for x in [20u32, 6, 1] {
            meta.extend(x.to_be_bytes());
        }
        meta.extend(2u64.to_be_bytes());
        meta.extend(0u32.to_be_bytes());
        let raw: Vec<u8> = [300u16, 7].iter().flat_map(|v| v.to_be_bytes()).collect();
        v.extend(4713u32.to_be_bytes());
        v.extend(((meta.len() + raw.len()) as u64).to_be_bytes());
        v.extend((meta.len() as u64).to_be_bytes());
        v.extend(meta);
        v.extend(raw);
        assert_eq!(numbers(&read_tdms(&v, "e.tdms").unwrap().workbook.sheets[0].columns[0]), [300.0, 7.0]);
    }

    #[test]
    fn files_that_are_not_read_say_why() {
        assert!(read_tdms(b"not a tdms file at all, honestly", "x.tdms").unwrap_err().to_string().contains("TDSm"));
        let empty = segment(ALL, &[obj("/", None, &[]), obj("/'G'", None, &[])], &[]);
        assert!(read_tdms(&empty, "y.tdms").unwrap_err().to_string().contains("no channel"));
        let mut cut = segment(ALL, &[obj("/'G'/'a'", Some((10, 2)), &[])], &doubles(&[1.0, 2.0]));
        cut.truncate(40);
        assert!(read_tdms(&cut, "z.tdms").is_err());
    }

    /// A LabVIEW time stamp: the fraction in 2^-64 s, then whole seconds since 1904-01-01 UTC (little endian).
    fn stamp(seconds: i64, fraction: u64) -> Vec<u8> {
        [fraction.to_le_bytes().to_vec(), seconds.to_le_bytes().to_vec()].concat()
    }

    /// The same time stamp in a big endian file: the seconds come first.
    fn big_stamp(seconds: i64, fraction: u64) -> Vec<u8> {
        [seconds.to_be_bytes().to_vec(), fraction.to_be_bytes().to_vec()].concat()
    }

    /// Channel t holds 0 s and 43200.5 s after 1904-01-01 UTC (Origin's date number 2416480 is that day), v 1.5 and 2.5.
    fn stamps_and_values(r: &TdmsImport) {
        let sh = &r.workbook.sheets[0];
        let (t, v) = (&sh.columns[0], &sh.columns[1]);
        assert!(matches!(t.format, NumberFormat::DateTime(..)), "{:?}", t.format);
        let (got, want) = (numbers(t), [2_416_480.0, 2_416_480.0 + 43_200.5 / 86_400.0]);
        assert!(got.len() == 2 && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{got:?}");
        assert_eq!(numbers(v), [1.5, 2.5]);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn time_stamps_are_date_times_and_do_not_shift_the_next_channel() {
        let objects = [obj("/'G'/'t'", Some((0x44, 2)), &[]), obj("/'G'/'v'", Some((10, 2)), &[])];
        let raw = [stamp(0, 0), stamp(43_200, 1 << 63), doubles(&[1.5, 2.5])].concat();
        stamps_and_values(&read_tdms(&segment(ALL, &objects, &raw), "t.tdms").unwrap());
    }

    #[test]
    fn time_stamps_interleaved() {
        let objects = [obj("/'G'/'t'", Some((0x44, 2)), &[]), obj("/'G'/'v'", Some((10, 2)), &[])];
        let raw = [stamp(0, 0), doubles(&[1.5]), stamp(43_200, 1 << 63), doubles(&[2.5])].concat();
        stamps_and_values(&read_tdms(&segment(ALL | TOC_INTERLEAVED, &objects, &raw), "u.tdms").unwrap());
    }

    #[test]
    fn big_endian_time_stamps_have_seconds_first() {
        let mut meta = 2u32.to_be_bytes().to_vec();
        for (path, kind) in [("/'G'/'t'", 0x44u32), ("/'G'/'v'", 10)] {
            meta.extend((path.len() as u32).to_be_bytes());
            meta.extend(path.as_bytes());
            meta.extend(20u32.to_be_bytes());
            meta.extend(kind.to_be_bytes());
            meta.extend(1u32.to_be_bytes());
            meta.extend(2u64.to_be_bytes());
            meta.extend(0u32.to_be_bytes());
        }
        let raw =
            [big_stamp(0, 0), big_stamp(43_200, 1 << 63), 1.5f64.to_be_bytes().to_vec(), 2.5f64.to_be_bytes().to_vec()]
                .concat();
        let mut file = b"TDSm".to_vec();
        file.extend((ALL | TOC_BIG_ENDIAN).to_le_bytes());
        file.extend(4713u32.to_be_bytes());
        file.extend(((meta.len() + raw.len()) as u64).to_be_bytes());
        file.extend((meta.len() as u64).to_be_bytes());
        file.extend(meta);
        file.extend(raw);
        stamps_and_values(&read_tdms(&file, "w.tdms").unwrap());
    }

    #[test]
    fn complex_channels_are_stepped_over_with_a_warning() {
        // c: two complex singles (8 bytes each) and d: one complex double (16 bytes), both before v (two doubles).
        let objects = [
            obj("/'G'/'c'", Some((0x08000C, 2)), &[]),
            obj("/'G'/'d'", Some((0x10000D, 1)), &[]),
            obj("/'G'/'v'", Some((10, 2)), &[]),
        ];
        let raw = [vec![7u8; 32], doubles(&[1.5, 2.5])].concat();
        let r = read_tdms(&segment(ALL, &objects, &raw), "x.tdms").unwrap();
        let sh = &r.workbook.sheets[0];
        assert_eq!(sh.columns.len(), 1);
        assert_eq!(numbers(&sh.columns[0]), [1.5, 2.5]);
        assert_eq!(r.warnings.len(), 2, "{:?}", r.warnings);
        assert!(r.warnings.iter().all(|w| w.contains("not read")));
        // Interleaved: each row holds a complex single and a double.
        let objects = [obj("/'G'/'c'", Some((0x08000C, 2)), &[]), obj("/'G'/'v'", Some((10, 2)), &[])];
        let raw = [vec![7u8; 8], doubles(&[1.5]), vec![7u8; 8], doubles(&[2.5])].concat();
        let r = read_tdms(&segment(ALL | TOC_INTERLEAVED, &objects, &raw), "y.tdms").unwrap();
        assert_eq!(r.workbook.sheets[0].columns.len(), 1);
        assert_eq!(numbers(&r.workbook.sheets[0].columns[0]), [1.5, 2.5]);
        assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
        assert!(r.warnings[0].contains("not read"));
    }

    #[test]
    fn empty_channels_occupy_no_bytes_in_interleaved_rows() {
        for kind in [0x44, 0x08000C, 0x10000D, 10] {
            let objects = [obj("/'G'/'e'", Some((kind, 0)), &[]), obj("/'G'/'v'", Some((10, 2)), &[])];
            let r = read_tdms(&segment(ALL | TOC_INTERLEAVED, &objects, &doubles(&[1.5, 2.5])), "e.tdms").unwrap();
            let columns = &r.workbook.sheets[0].columns;
            assert_eq!(numbers(columns.last().unwrap()), [1.5, 2.5], "{kind:#x}");
            if columns.len() == 2 {
                assert!(numbers(&columns[0]).is_empty(), "{kind:#x}");
            }
        }
    }

    #[test]
    fn an_interleaved_segment_whose_rows_hold_no_bytes_ends() {
        // A damaged index: a string channel with bytes but no values, and u64::MAX values of a type of unknown size.
        // No row takes a byte, so the rows loop ran for ever.
        let mut text = s("/'G'/'s'");
        text.extend(28u32.to_le_bytes());
        text.extend(0x20u32.to_le_bytes());
        text.extend(1u32.to_le_bytes());
        text.extend(0u64.to_le_bytes());
        text.extend(16u64.to_le_bytes());
        text.extend(0u32.to_le_bytes());
        let objects = [text, obj("/'G'/'x'", Some((0x0B, u64::MAX)), &[])];
        let r = read_tdms(&segment(ALL | TOC_INTERLEAVED, &objects, &[0u8; 16]), "h.tdms").unwrap();
        assert_eq!(r.workbook.sheets[0].columns.len(), 1);
        assert!(r.warnings.iter().any(|w| w.contains("not read")), "{:?}", r.warnings);
    }

    #[test]
    fn a_time_stamp_property_is_ignored() {
        let when = [s("when"), 0x44u32.to_le_bytes().to_vec(), stamp(0, 0)].concat();
        let objects = [obj("/'G'/'a'", Some((10, 2)), &[when, text_prop("unit_string", "s")])];
        let r = read_tdms(&segment(ALL, &objects, &doubles(&[1.0, 2.0])), "p.tdms").unwrap();
        let a = &r.workbook.sheets[0].columns[0];
        assert_eq!((a.units.as_str(), numbers(a)), ("s", vec![1.0, 2.0]));
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn a_channel_of_unknown_size_before_others_is_an_error() {
        // x has a data type whose size is not known: the bytes of v after it cannot be found.
        let objects = [obj("/'G'/'x'", Some((0x0B, 1)), &[]), obj("/'G'/'v'", Some((10, 1)), &[])];
        let err = read_tdms(&segment(ALL, &objects, &[0u8; 24]), "q.tdms").unwrap_err();
        assert!(err.to_string().contains("size is not known"), "{err}");
    }

    #[test]
    fn a_channel_of_unknown_size_after_values_leaves_the_first_chunk_readable() {
        // v's values of the first chunk stand before x; where a second chunk starts is not known, and x's bytes
        // (7s here) must not be read as v's values.
        let first_chunk = |values: &[f64], rest: usize| {
            let objects =
                [obj("/'G'/'v'", Some((10, values.len() as u64)), &[]), obj("/'G'/'x'", Some((0x0B, 1)), &[])];
            let raw = [doubles(values), vec![7u8; rest]].concat();
            let r = read_tdms(&segment(ALL, &objects, &raw), "r.tdms").unwrap();
            assert_eq!(r.workbook.sheets[0].columns.len(), 1);
            assert_eq!(numbers(&r.workbook.sheets[0].columns[0]), values);
            assert_eq!(r.warnings.len(), 2, "{:?}", r.warnings);
            assert!(r.warnings[0].contains("only the first chunk"), "{:?}", r.warnings);
            assert!(r.warnings[1].contains("not read"), "{:?}", r.warnings);
        };
        first_chunk(&[1.5], 16);
        first_chunk(&[1.5], 40);
        first_chunk(&[1.5, 2.5, 3.5, 4.5], 16);
        // Interleaved, x stands between v's values: an error.
        let objects = [obj("/'G'/'v'", Some((10, 2)), &[]), obj("/'G'/'x'", Some((0x0B, 2)), &[])];
        let err = read_tdms(&segment(ALL | TOC_INTERLEAVED, &objects, &[0u8; 48]), "r.tdms").unwrap_err();
        assert!(err.to_string().contains("size is not known"), "{err}");
    }

    #[test]
    fn a_channel_of_unknown_size_with_no_values_occupies_no_bytes() {
        // x holds no values, so v reads right (as before the size check) and x only warns.
        let objects = [obj("/'G'/'x'", Some((0x0B, 0)), &[]), obj("/'G'/'v'", Some((10, 2)), &[])];
        let r = read_tdms(&segment(ALL, &objects, &doubles(&[1.5, 2.5])), "s.tdms").unwrap();
        assert_eq!(numbers(&r.workbook.sheets[0].columns[0]), [1.5, 2.5]);
        assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
        assert!(r.warnings[0].contains("not read"));
        let r = read_tdms(&segment(ALL | TOC_INTERLEAVED, &objects, &doubles(&[1.5, 2.5])), "t.tdms").unwrap();
        assert_eq!(numbers(&r.workbook.sheets[0].columns[0]), [1.5, 2.5]);
    }

    #[test]
    fn a_channel_of_unknown_size_alone_with_values_only_warns() {
        // x is the only channel with values: nothing after it is read, so its bytes cannot be misread.
        let objects = [obj("/'G'/'x'", Some((0x0B, 1)), &[]), obj("/'G'/'v'", Some((10, 0)), &[])];
        let r = read_tdms(&segment(ALL, &objects, &[0u8; 16]), "u.tdms").unwrap();
        assert!(r.warnings.iter().any(|w| w.contains("not read")), "{:?}", r.warnings);
    }
}
