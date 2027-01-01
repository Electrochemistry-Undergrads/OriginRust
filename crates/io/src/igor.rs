//! Igor Pro binary waves (`.ibw`) and packed experiments (`.pxp`) as workbooks (T652; `docs/spec/import-igor.md`).
//! The reading follows WaveMetrics' public binary-wave layout; the workbook is laid out as Origin 2016's IgorPro
//! filter (`impIgorPro`) did for hand-made files.
//!
//! A binary wave is a bin header (version 1, 2, 3 or 5 in its first two bytes, which also give the byte order), a
//! wave header and the data. Versions 1-3 have an 8, 16 or 20-byte bin header and a 110-byte wave header (type at 0,
//! name at 6, point count at 42, X step and start at 48 and 56); version 5 has a 64-byte bin header and a 320-byte
//! wave header (point count at 12, type at 16, name at 28, dimension sizes at 68, steps at 84, starts at 116). Types:
//! 2 float, 4 double, 8, 0x10 and 0x20 signed integers of 1, 2 and 4 bytes, 0x80 eight bytes, 0x40 unsigned, 1
//! complex, 0 text (version 5 only: the strings follow the header, their end positions in an index block). A packed experiment is a list of records (type, version, length); type 3 holds a binary wave.
//!
//! As Origin: one sheet named Sheet1 and no book long name; each one-dimensional wave is a Y column named after the
//! wave, with its values as stored and its X scaling (start, step) as the sampling interval; no units. Origin opens
//! a wave of several dimensions as a matrix; those, two-dimensional text waves and complex waves are left out here
//! with a warning. One-dimensional text waves become Label columns of text.

use crate::error::IoError;
use crate::text::utf8_or_1252;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::sampling::SamplingInterval;
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most points read per wave, and the most records in an experiment.
const MAX_POINTS: usize = 50_000_000;
const MAX_RECORDS: usize = 1_000_000;

/// What an Igor file gave.
#[derive(Debug, Clone)]
pub struct IgorImport {
    pub workbook: Workbook,
    /// The waves read, and those left out with the reason.
    pub waves: Vec<String>,
    pub warnings: Vec<String>,
}

/// One wave as read: numbers, or (T652) the strings of a text wave.
struct Wave {
    name: String,
    values: Values,
    start: f64,
    step: f64,
}

enum Values {
    Numbers(Vec<f64>),
    Text(Vec<String>),
}

/// Little- or big-endian reads.
#[derive(Clone, Copy)]
struct Order {
    big: bool,
}

impl Order {
    fn bytes<const N: usize>(self, b: &[u8], at: usize) -> Option<[u8; N]> {
        let mut out: [u8; N] = b.get(at..at + N)?.try_into().ok()?;
        if self.big {
            out.reverse();
        }
        Some(out)
    }

    fn i16(self, b: &[u8], at: usize) -> Option<i16> {
        self.bytes(b, at).map(i16::from_le_bytes)
    }

    fn i32(self, b: &[u8], at: usize) -> Option<i32> {
        self.bytes(b, at).map(i32::from_le_bytes)
    }

    fn f64(self, b: &[u8], at: usize) -> Option<f64> {
        self.bytes(b, at).map(f64::from_le_bytes)
    }
}

fn name(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim().to_string()
}

/// The version and byte order of a binary wave.
fn version(b: &[u8]) -> Option<(i16, Order)> {
    for big in [false, true] {
        let order = Order { big };
        let v = order.i16(b, 0)?;
        if matches!(v, 1 | 2 | 3 | 5) {
            return Some((v, order));
        }
    }
    None
}

/// Reads one binary wave; `Err` holds why it is left out.
fn wave(b: &[u8]) -> Result<Wave, String> {
    let (v, o) = version(b).ok_or("not an Igor binary wave (version 1, 2, 3 or 5)")?;
    let short = "the wave ends inside its header";
    let (kind, name, npnts, dims, step, start, data_at) = if v == 5 {
        let w = 64;
        let dims: Vec<i32> = (0..4).map(|k| o.i32(b, w + 68 + 4 * k).unwrap_or(0)).collect();
        (
            o.i16(b, w + 16).ok_or(short)?,
            name(b.get(w + 28..w + 60).ok_or(short)?),
            o.i32(b, w + 12).ok_or(short)?,
            dims,
            o.f64(b, w + 84).ok_or(short)?,
            o.f64(b, w + 116).ok_or(short)?,
            w + 320,
        )
    } else {
        let w = match v {
            1 => 8,
            2 => 16,
            _ => 20,
        };
        let npnts = o.i32(b, w + 42).ok_or(short)?;
        (
            o.i16(b, w).ok_or(short)?,
            name(b.get(w + 6..w + 26).ok_or(short)?),
            npnts,
            vec![npnts, 0, 0, 0],
            o.f64(b, w + 48).ok_or(short)?,
            o.f64(b, w + 56).ok_or(short)?,
            w + 110,
        )
    };
    let name = if name.is_empty() { "wave".to_string() } else { name };
    if dims.iter().skip(1).any(|d| *d > 0) {
        let n: Vec<String> = dims.iter().filter(|d| **d > 0).map(i32::to_string).collect();
        return Err(format!(
            "{name} has {} dimensions ({}); Origin opens such waves as matrices",
            n.len(),
            n.join(" x ")
        ));
    }
    if kind == 0 && v != 5 {
        return Err(format!("{name} is a text wave"));
    }
    if kind == 0 {
        let texts = text_values(b, o, &name, npnts)?;
        return Ok(Wave { name, values: Values::Text(texts), start, step });
    }
    if kind & 1 != 0 {
        return Err(format!("{name} is a complex wave"));
    }
    let unsigned = kind & 0x40 != 0;
    let width = match kind & !0x40 {
        2 | 0x20 => 4,
        4 | 0x80 => 8,
        8 => 1,
        0x10 => 2,
        k => return Err(format!("{name} has type {k:#x}")),
    };
    let n = usize::try_from(npnts).map_err(|_| format!("{name} has {npnts} points"))?;
    if n > MAX_POINTS {
        return Err(format!("{name} has {n} points"));
    }
    let data = b.get(data_at..data_at + n * width).ok_or_else(|| format!("{name}: the file ends inside the data"))?;
    let values = data
        .chunks_exact(width)
        .map(|c| {
            let mut x = [0u8; 8];
            x[..width].copy_from_slice(c);
            if o.big {
                x[..width].reverse();
            }
            match (kind & !0x40, unsigned) {
                (2, _) => f64::from(f32::from_le_bytes([x[0], x[1], x[2], x[3]])),
                (4, _) => f64::from_le_bytes(x),
                (8, false) => f64::from(x[0] as i8),
                (8, true) => f64::from(x[0]),
                (0x10, false) => f64::from(i16::from_le_bytes([x[0], x[1]])),
                (0x10, true) => f64::from(u16::from_le_bytes([x[0], x[1]])),
                (0x20, false) => f64::from(i32::from_le_bytes([x[0], x[1], x[2], x[3]])),
                (0x20, true) => f64::from(u32::from_le_bytes([x[0], x[1], x[2], x[3]])),
                (_, false) => i64::from_le_bytes(x) as f64,
                (_, true) => u64::from_le_bytes(x) as f64,
            }
        })
        .collect();
    Ok(Wave { name, values: Values::Numbers(values), start, step })
}

/// The byte size of a section of a version-5 wave, from the header at `at`; a negative size is refused.
fn section_size(b: &[u8], o: Order, at: usize, name: &str) -> Result<usize, String> {
    let v = o.i32(b, at).ok_or_else(|| format!("{name}: the wave ends inside its header"))?;
    usize::try_from(v).map_err(|_| format!("{name}: a section has a negative size"))
}

/// The strings of a version-5 text wave (T652). The text starts after the wave header, at 384, and is the wave's
/// size less that header; the string positions come in an index block after the wave's other sections, one
/// 4-byte end position per string. Nothing in the file is trusted: sizes and positions are checked first.
fn text_values(b: &[u8], o: Order, name: &str, npnts: i32) -> Result<Vec<String>, String> {
    let bad = |why: &str| format!("{name}: {why}");
    let wave_size = section_size(b, o, 4, name)?;
    let mut after = 0usize;
    // Formula, note, data units, the four dimension units and the four dimension labels.
    for at in [8, 12, 16].into_iter().chain((0..8).map(|k| 20 + 4 * k)) {
        after = after.checked_add(section_size(b, o, at, name)?).ok_or_else(|| bad("the sections are too large"))?;
    }
    let index_size = section_size(b, o, 52, name)?;
    let text_len = wave_size.checked_sub(320).ok_or_else(|| bad("the wave is shorter than its header"))?;
    let n = usize::try_from(npnts).map_err(|_| bad("a negative number of points"))?;
    if n > MAX_POINTS {
        return Err(bad("too many points"));
    }
    if index_size != 4 * n {
        return Err(bad("the string positions do not match the number of strings"));
    }
    let index_at = 64usize.checked_add(wave_size).and_then(|x| x.checked_add(after)).ok_or_else(|| bad("too large"))?;
    // Both blocks are checked against the file before anything is reserved for n strings.
    let index = b
        .get(index_at..index_at.saturating_add(index_size))
        .ok_or_else(|| bad("the file ends inside the string positions"))?;
    let text = b.get(384..384 + text_len).ok_or_else(|| bad("the file ends inside the text"))?;
    let mut out = Vec::with_capacity(n);
    let mut start = 0usize;
    for k in 0..n {
        let end = o
            .i32(index, 4 * k)
            .and_then(|e| usize::try_from(e).ok())
            .filter(|e| *e >= start && *e <= text.len())
            .ok_or_else(|| bad("the string positions do not fit the text"))?;
        out.push(utf8_or_1252(&text[start..end]));
        start = end;
    }
    Ok(out)
}

/// The binary waves of a packed experiment, in file order, with the byte order its records use.
fn packed(b: &[u8]) -> Result<Vec<&[u8]>, String> {
    let mut best = Err("not an Igor packed experiment (no records)".to_string());
    for big in [false, true] {
        let o = Order { big };
        let mut at = 0;
        let mut waves = Vec::new();
        let mut ok = true;
        let mut count = 0;
        while at + 8 <= b.len() {
            let kind = o.bytes::<2>(b, at).map(u16::from_le_bytes).unwrap_or(0);
            let len = o.i32(b, at + 4).unwrap_or(-1);
            let Ok(len) = usize::try_from(len) else {
                ok = false;
                break;
            };
            if kind & 0x7FFF > 64 || at + 8 + len > b.len() || count > MAX_RECORDS {
                ok = false;
                break;
            }
            if kind & 0x7FFF == 3 && kind & 0x8000 == 0 {
                waves.push(&b[at + 8..at + 8 + len]);
            }
            at += 8 + len;
            count += 1;
        }
        if ok && at == b.len() && count > 0 {
            return Ok(waves);
        }
        if ok && count > 0 {
            best = Ok(waves);
        }
    }
    best
}

/// Reads an Igor binary wave (`pxp` false) or packed experiment; `source` is its path.
pub fn read_igor(bytes: &[u8], source: &str, pxp: bool) -> Result<IgorImport, IoError> {
    let file_name =
        Path::new(source).file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    let blobs = if pxp { packed(bytes).map_err(fail)? } else { vec![bytes] };
    let mut sheet = Worksheet::new("Sheet1");
    let mut warnings = Vec::new();
    let mut waves = Vec::new();
    for blob in blobs {
        match wave(blob) {
            Ok(w) => {
                let at = sheet.columns.len();
                let id = ColumnId(at as u64 + 1);
                let mut col = match w.values {
                    Values::Numbers(v) => {
                        let mut col = Column::new(id, default_short_name(at), Designation::Y, ColumnData::numeric(v));
                        col.sampling = Some(SamplingInterval {
                            x0: w.start,
                            inc: w.step,
                            long_name: String::new(),
                            units: String::new(),
                        });
                        col
                    }
                    Values::Text(t) => Column::new(id, default_short_name(at), Designation::Label, ColumnData::text(t)),
                };
                col.long_name = w.name.clone();
                sheet.columns.push(col);
                waves.push(w.name);
            }
            Err(e) if !pxp => return Err(fail(e)),
            Err(e) => warnings.push(format!("not imported: {e}")),
        }
    }
    if sheet.columns.is_empty() {
        return Err(fail("the experiment has no one-dimensional waves that can be read".into()));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "igor"));
    Ok(IgorImport { workbook, waves, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A version-5 wave: name, type, values as bytes (little-endian unless `big`), dimensions, step and start.
    fn v5(name: &str, kind: i16, data: &[u8], dims: [i32; 4], step: f64, start: f64, big: bool) -> Vec<u8> {
        let put = |out: &mut Vec<u8>, at: usize, b: &[u8]| {
            let mut b = b.to_vec();
            if big {
                b.reverse();
            }
            out[at..at + b.len()].copy_from_slice(&b);
        };
        let mut out = vec![0u8; 384];
        put(&mut out, 0, &5i16.to_le_bytes());
        put(&mut out, 4, &(320 + data.len() as i32).to_le_bytes());
        let npnts: i32 = dims.iter().filter(|d| **d > 0).product();
        put(&mut out, 64 + 12, &npnts.to_le_bytes());
        put(&mut out, 64 + 16, &kind.to_le_bytes());
        out[64 + 28..64 + 28 + name.len()].copy_from_slice(name.as_bytes());
        for (k, d) in dims.iter().enumerate() {
            put(&mut out, 64 + 68 + 4 * k, &d.to_le_bytes());
        }
        put(&mut out, 64 + 84, &step.to_le_bytes());
        put(&mut out, 64 + 116, &start.to_le_bytes());
        out.extend(data);
        out
    }

    fn values(r: &IgorImport, c: usize) -> Vec<f64> {
        r.workbook.sheets[0].columns[c].numeric().unwrap().to_vec()
    }

    #[test]
    fn a_wave_as_origin_read_it() {
        // Origin 2016: Sheet1, a column named volts with 1.5, -2, 4.25 and the interval 10, 0.5; no units.
        let data: Vec<u8> = [1.5f64, -2.0, 4.25].iter().flat_map(|v| v.to_le_bytes()).collect();
        let r = read_igor(&v5("volts", 4, &data, [3, 0, 0, 0], 0.5, 10.0, false), "a.ibw", false).unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "Sheet1");
        assert!(r.workbook.long_name.is_empty());
        assert_eq!(values(&r, 0), [1.5, -2.0, 4.25]);
        let c = &s.columns[0];
        assert_eq!((c.long_name.as_str(), c.units.as_str(), c.designation), ("volts", "", Designation::Y));
        let i = c.sampling.as_ref().unwrap();
        assert_eq!((i.x0, i.inc), (10.0, 0.5));
    }

    #[test]
    fn integer_types_and_big_endian() {
        let d: Vec<u8> = [7i16, -7, 300].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(
            values(&read_igor(&v5("c", 0x10, &d, [3, 0, 0, 0], 1.0, 0.0, false), "b.ibw", false).unwrap(), 0),
            [7.0, -7.0, 300.0]
        );
        let r = read_igor(&v5("u", 0x48, &[1, 200, 255], [3, 0, 0, 0], 1.0, 0.0, false), "c.ibw", false).unwrap();
        assert_eq!(values(&r, 0), [1.0, 200.0, 255.0]);
        // Big-endian int32, as Origin read be.ibw: 70000, -3.
        let d: Vec<u8> = [70000i32, -3].iter().flat_map(|v| v.to_be_bytes()).collect();
        let r = read_igor(&v5("big", 0x20, &d, [2, 0, 0, 0], 1.0, 0.0, true), "be.ibw", false).unwrap();
        assert_eq!(values(&r, 0), [70000.0, -3.0]);
        let d: Vec<u8> = [0.5f32, 0.25].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(
            values(&read_igor(&v5("f", 2, &d, [2, 0, 0, 0], 1.0, 0.0, false), "d.ibw", false).unwrap(), 0),
            [0.5, 0.25]
        );
    }

    #[test]
    fn a_version_2_wave() {
        // As Origin read v2.ibw: 3.5, -1 named old, interval 100, 2.
        let mut b = vec![0u8; 126];
        b[0..2].copy_from_slice(&2i16.to_le_bytes());
        b[16..18].copy_from_slice(&4i16.to_le_bytes());
        b[22..25].copy_from_slice(b"old");
        b[58..62].copy_from_slice(&2i32.to_le_bytes());
        b[64..72].copy_from_slice(&2f64.to_le_bytes());
        b[72..80].copy_from_slice(&100f64.to_le_bytes());
        b.extend([3.5f64, -1.0].iter().flat_map(|v| v.to_le_bytes()));
        b.extend([0u8; 16]);
        let r = read_igor(&b, "v2.ibw", false).unwrap();
        assert_eq!(values(&r, 0), [3.5, -1.0]);
        assert_eq!(r.workbook.sheets[0].columns[0].long_name, "old");
        let i = r.workbook.sheets[0].columns[0].sampling.as_ref().unwrap();
        assert_eq!((i.x0, i.inc), (100.0, 2.0));
    }

    #[test]
    fn a_packed_experiment_gives_a_column_per_wave() {
        // As Origin read p.pxp: one sheet with volts and counts; here a 2-D wave is left out with a warning.
        let rec = |kind: u16, data: &[u8]| {
            let mut r = kind.to_le_bytes().to_vec();
            r.extend(0i16.to_le_bytes());
            r.extend((data.len() as i32).to_le_bytes());
            r.extend(data);
            r
        };
        let a: Vec<u8> = [1.0f64, 2.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let b: Vec<u8> = [5i16, 6].iter().flat_map(|v| v.to_le_bytes()).collect();
        let g: Vec<u8> = [1.0f64; 6].iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut file = rec(2, b"history");
        file.extend(rec(3, &v5("volts", 4, &a, [2, 0, 0, 0], 1.0, 0.0, false)));
        file.extend(rec(3, &v5("counts", 0x10, &b, [2, 0, 0, 0], 1.0, 0.0, false)));
        file.extend(rec(3, &v5("grid", 4, &g, [2, 3, 0, 0], 1.0, 0.0, false)));
        file.extend(rec(0x8003, &v5("old", 4, &a, [2, 0, 0, 0], 1.0, 0.0, false)));
        let r = read_igor(&file, "p.pxp", true).unwrap();
        let names: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["volts", "counts"]);
        assert_eq!(values(&r, 1), [5.0, 6.0]);
        assert!(r.warnings[0].contains("grid has 2 dimensions (2 x 3)"), "{:?}", r.warnings);
    }

    #[test]
    fn waves_that_are_not_read_say_why() {
        // A version 2 wave of type 0: text waves are read in version 5 only.
        let mut t2 = vec![0u8; 126];
        t2[0..2].copy_from_slice(&2i16.to_le_bytes());
        let e = read_igor(&t2, "t.ibw", false).unwrap_err();
        assert!(e.to_string().contains("text wave"), "{e}");
        let e = read_igor(&v5("g", 4, &[0; 48], [2, 3, 0, 0], 1.0, 0.0, false), "g.ibw", false).unwrap_err();
        assert!(e.to_string().contains("matrices"), "{e}");
        let mut cut = v5("c", 4, &[0; 16], [2, 0, 0, 0], 1.0, 0.0, false);
        cut.truncate(cut.len() - 4);
        assert!(read_igor(&cut, "c.ibw", false).unwrap_err().to_string().contains("ends inside the data"));
        assert!(read_igor(b"PK\x03\x04", "x.ibw", false).is_err());
    }

    /// A version-5 text wave: the strings (bytes), a note of `note` bytes before the string positions, in the
    /// byte order `big`. Laid out as Igor writes it: the text at 384, then the note, then one end position per string.
    fn v5_text_with(name: &str, strings: &[&[u8]], note: &[u8], big: bool) -> Vec<u8> {
        let text: Vec<u8> = strings.concat();
        let mut out = v5(name, 0, &text, [strings.len() as i32, 0, 0, 0], 1.0, 0.0, big);
        let int = |v: i32| -> [u8; 4] {
            let b = v.to_le_bytes();
            if big { [b[3], b[2], b[1], b[0]] } else { b }
        };
        out[64 + 12..64 + 16].copy_from_slice(&int(strings.len() as i32));
        out[12..16].copy_from_slice(&int(note.len() as i32));
        out[52..56].copy_from_slice(&int(4 * strings.len() as i32));
        out.extend(note);
        let mut end = 0;
        for s in strings {
            end += s.len() as i32;
            out.extend(int(end));
        }
        out
    }

    fn v5_text(name: &str, strings: &[&str], big: bool) -> Vec<u8> {
        let bytes: Vec<&[u8]> = strings.iter().map(|s| s.as_bytes()).collect();
        v5_text_with(name, &bytes, &[], big)
    }

    fn texts(r: &IgorImport, c: usize) -> Vec<String> {
        let col = &r.workbook.sheets[0].columns[c];
        (0..col.len()).map(|row| col.cell_text(row).to_string()).collect()
    }

    #[test]
    fn a_text_wave_is_read_as_text_in_both_byte_orders() {
        for big in [false, true] {
            let b = v5_text("words", &["Mary", "had", "a", "little", "lamb"], big);
            // The layout of the format: the text at 384, then the ends 4, 7, 8, 14, 18 (as igor2 reads them).
            assert_eq!(&b[384..402], b"Maryhadalittlelamb");
            let r = read_igor(&b, "t.ibw", false).unwrap();
            let c = &r.workbook.sheets[0].columns[0];
            assert_eq!((c.designation, c.long_name.as_str()), (Designation::Label, "words"));
            assert_eq!(texts(&r, 0), ["Mary", "had", "a", "little", "lamb"]);
            assert!(r.warnings.is_empty());
        }
    }

    #[test]
    fn empty_strings_and_a_note_keep_the_rows_in_step() {
        let note = b"7 bytes";
        let b = v5_text_with("w", &[b"a", b"", b"bc"], note, false);
        let r = read_igor(&b, "t.ibw", false).unwrap();
        assert_eq!(texts(&r, 0), ["a", "", "bc"]);
        let empty = read_igor(&v5_text("e", &[], false), "e.ibw", false).unwrap();
        assert_eq!(empty.workbook.sheets[0].columns[0].len(), 0);
    }

    #[test]
    fn text_is_utf8_or_windows_1252() {
        let utf8 = v5_text_with("u", &["20 °C".as_bytes()], &[], false);
        assert_eq!(texts(&read_igor(&utf8, "u.ibw", false).unwrap(), 0), ["20 °C"]);
        let latin = v5_text_with("l", &[b"20 \xB0C"], &[], true);
        assert_eq!(texts(&read_igor(&latin, "l.ibw", false).unwrap(), 0), ["20 °C"]);
    }

    #[test]
    fn a_text_wave_between_numbers_keeps_the_order() {
        let record = |kind: u16, data: &[u8]| {
            let mut r = kind.to_le_bytes().to_vec();
            r.extend(0i16.to_le_bytes());
            r.extend((data.len() as i32).to_le_bytes());
            r.extend(data);
            r
        };
        let a: Vec<u8> = [1.0f64, 2.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut file = record(3, &v5("x", 4, &a, [2, 0, 0, 0], 1.0, 0.0, false));
        file.extend(record(3, &v5_text("names", &["p", "q"], false)));
        file.extend(record(3, &v5("y", 4, &a, [2, 0, 0, 0], 1.0, 0.0, false)));
        let r = read_igor(&file, "p.pxp", true).unwrap();
        let names: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["x", "names", "y"]);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn damaged_text_waves_are_errors_that_name_the_wave() {
        let good = v5_text("words", &["ab", "c"], false);
        let put = |b: &mut Vec<u8>, at: usize, v: i32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        let mut backwards = good.clone();
        // The ends of "ab" and "c" are 2 and 3 after the three bytes of text: make the first 1 and the second 0.
        put(&mut backwards, 387, 1);
        put(&mut backwards, 391, 0);
        let mut past_text = good.clone();
        put(&mut past_text, 387, 40);
        let mut sizes = good.clone();
        put(&mut sizes, 52, 12); // two strings need 8 bytes of positions
        let mut negative_note = good.clone();
        put(&mut negative_note, 12, -1);
        let mut huge = good.clone();
        put(&mut huge, 4, i32::MAX);
        let mut cut = good.clone();
        cut.truncate(cut.len() - 2);
        for (case, b) in [backwards, past_text, sizes, negative_note, huge, cut].iter().enumerate() {
            let e = read_igor(b, "t.ibw", false).unwrap_err().to_string();
            assert!(e.contains("words"), "case {case}: {e}");
        }
    }
}
