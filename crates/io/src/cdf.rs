//! NASA Common Data Format files (`.cdf`, version 3, single file) as workbooks (T670; `docs/spec/import-cdf.md`).
//! The layout is the one Origin 2016's CDF filter (`impCDF`) gave hand-made files.
//!
//! After two magic numbers (`CDF30001`, then `0000FFFF` for an uncompressed file, `CCCC0001` for a file compressed
//! as a whole) come internal records, each with
//! an 8-byte size and a 4-byte type, their fields big-endian: the CDF descriptor (the data encoding), the global
//! descriptor (heads of the rVariable, zVariable and attribute lists), a variable descriptor per variable (type,
//! element count, last record, dimensions, name, head of its index records), index records (VXR: first and last
//! record and the offset of a values record or of another index record) and values records (VVR), attribute
//! descriptors with their entries.
//!
//! As Origin: one sheet, a column per variable in file order (rVariables, then zVariables) with the variable's name
//! as long name and comment and its `UNITS` entry as units, the first column X and the others Y; the book's long
//! name is the file's path and the sheet is named after the last variable. Text variables are text columns; a
//! variable with dimensions gives one column of its values in stored order. GZIP and zero run-length compression
//! (whole file or per variable) are unpacked; Huffman is refused by name.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::borrow::Cow;
use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

/// The most values read.
const MAX_VALUES: usize = 50_000_000;
/// The most dimensions a CDF variable may have (the format's `CDF_MAX_DIMS`).
const MAX_DIMS: i32 = 10;
const CDF_CHAR: i32 = 51;
const CDF_UCHAR: i32 = 52;

/// Whether `bytes` start like a version 3 CDF file.
pub fn looks_like_cdf(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && bytes[..4] == [0xCD, 0xF3, 0x00, 0x01]
}

/// What a CDF file gave.
#[derive(Debug, Clone)]
pub struct CdfImport {
    pub workbook: Workbook,
    /// The variables and their record counts.
    pub header: Vec<(String, String)>,
    pub warnings: Vec<String>,
}

/// Reads big-endian record fields at absolute offsets.
struct Records<'a>(&'a [u8]);

impl Records<'_> {
    fn bytes(&self, at: u64, n: usize) -> Option<&[u8]> {
        let at = usize::try_from(at).ok()?;
        self.0.get(at..at.checked_add(n)?)
    }

    fn i32(&self, at: u64) -> Option<i32> {
        Some(i32::from_be_bytes(self.bytes(at, 4)?.try_into().ok()?))
    }

    fn i64(&self, at: u64) -> Option<i64> {
        Some(i64::from_be_bytes(self.bytes(at, 8)?.try_into().ok()?))
    }

    fn off(&self, at: u64) -> Option<u64> {
        u64::try_from(self.i64(at)?).ok()
    }

    /// The record type at `at` (after its 8-byte size).
    fn kind(&self, at: u64) -> Option<i32> {
        self.i32(at + 8)
    }

    fn name(&self, at: u64) -> Option<String> {
        let raw = self.bytes(at, 256)?;
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        Some(String::from_utf8_lossy(&raw[..end]).trim_end().to_string())
    }
}

/// The byte width of a CDF data type.
fn width(kind: i32) -> Option<usize> {
    match kind {
        1 | 11 | 41 | 51 | 52 => Some(1),
        2 | 12 => Some(2),
        4 | 14 | 21 | 44 => Some(4),
        8 | 22 | 31 | 33 | 45 => Some(8),
        32 => Some(16),
        _ => None,
    }
}

/// One value of a numeric type from `b` in the file's byte order.
fn number(kind: i32, b: &[u8], little: bool) -> f64 {
    macro_rules! read {
        ($t:ty) => {{
            let a = b.try_into().expect("width");
            if little { <$t>::from_le_bytes(a) } else { <$t>::from_be_bytes(a) }
        }};
    }
    match kind {
        1 => f64::from(b[0] as i8),
        11 | 41 => f64::from(b[0]),
        2 => f64::from(read!(i16)),
        12 => f64::from(read!(u16)),
        4 => f64::from(read!(i32)),
        14 => f64::from(read!(u32)),
        8 | 33 => read!(i64) as f64,
        21 | 44 => f64::from(read!(f32)),
        22 | 31 | 45 => read!(f64),
        32 => {
            let (s, ps) = b.split_at(8);
            let (s, ps): (f64, f64) = if little {
                (f64::from_le_bytes(s.try_into().expect("8")), f64::from_le_bytes(ps.try_into().expect("8")))
            } else {
                (f64::from_be_bytes(s.try_into().expect("8")), f64::from_be_bytes(ps.try_into().expect("8")))
            };
            s + ps * 1e-12
        }
        _ => f64::NAN,
    }
}

/// Unpacks one compressed block to exactly `size` bytes: GZIP (kind 5; zlib data is read too) or zero run-length
/// (kind 1). Huffman (kinds 2 and 3) is refused. Nothing is reserved from `size`, which comes from the file.
fn unpack(kind: i32, data: &[u8], size: usize) -> Result<Vec<u8>, String> {
    if size > MAX_VALUES * 8 {
        return Err("a compressed block would unpack to too much data".into());
    }
    let mut out = Vec::new();
    match kind {
        5 => {
            // one byte more than announced, so that a longer block shows
            let limit = size as u64 + 1;
            let read = if data.starts_with(&[0x1F, 0x8B]) {
                flate2::read::GzDecoder::new(data).take(limit).read_to_end(&mut out)
            } else {
                flate2::read::ZlibDecoder::new(data).take(limit).read_to_end(&mut out)
            };
            read.map_err(|e| format!("the GZIP data is damaged ({e})"))?;
        }
        1 => {
            let mut i = 0;
            while i < data.len() && out.len() <= size {
                if data[i] != 0 {
                    out.push(data[i]);
                    i += 1;
                } else {
                    let Some(&count) = data.get(i + 1) else {
                        return Err("the run-length data is cut short".into());
                    };
                    out.resize(out.len() + usize::from(count) + 1, 0);
                    i += 2;
                }
            }
        }
        2 | 3 => return Err("Huffman compression is not read".into()),
        _ => return Err(format!("compression type {kind} is not read")),
    }
    if out.len() != size {
        return Err(format!("the data unpacks to {} bytes, not the {size} announced", out.len()));
    }
    Ok(out)
}

/// The compression type of the CPR record (kind 11) at `cpr`.
fn method(r: &Records, cpr: u64) -> Option<i32> {
    if r.kind(cpr)? != 11 {
        return None;
    }
    r.i32(cpr + 12)
}

/// The plain file inside one compressed as a whole (second magic number `CCCC0001`): the CCR record at 8 holds the
/// compressed file after its 8 magic bytes, and the CPR record it points to gives the method.
fn decompress_file(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let r = Records(bytes);
    let damaged = "the compressed file is damaged";
    if r.kind(8) != Some(10) {
        return Err(damaged.into());
    }
    let ccr_size = r.i64(8).and_then(|v| u64::try_from(v).ok()).ok_or(damaged)?;
    let cpr = r.off(8 + 12).ok_or(damaged)?;
    let plain_size = r.i64(8 + 20).and_then(|v| usize::try_from(v).ok()).ok_or(damaged)?;
    let end = 8u64.checked_add(ccr_size).filter(|&e| e >= 40 && e <= bytes.len() as u64).ok_or(damaged)?;
    let method = method(&r, cpr).ok_or("the compressed file's compression record is missing")?;
    let body = unpack(method, &bytes[40..end as usize], plain_size)?;
    let mut plain = vec![0xCD, 0xF3, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xFF];
    plain.extend_from_slice(&body);
    Ok(plain)
}

/// The values of a compressed variable's block of `records` records (the CVVR at `at`), `size` bytes each.
fn compressed_values(
    r: &Records,
    at: u64,
    method: Option<i32>,
    records: usize,
    size: usize,
) -> Result<Vec<u8>, String> {
    let method = method.ok_or("the compression record is missing")?;
    let total = records.checked_mul(size).ok_or("the values are too many")?;
    let csize = r.i64(at + 16).and_then(|v| usize::try_from(v).ok()).ok_or("the compressed record is cut short")?;
    let data = r.bytes(at + 24, csize).ok_or("the compressed record is cut short")?;
    unpack(method, data, total)
}

/// The values in one record of a variable with `count` dimensions, `size` giving each one's size: `None` for a count
/// outside the format's limits, a size that is cut off or not positive, or a product that overflows.
fn values_per_record(count: i32, size: impl Fn(u64) -> Option<i32>) -> Option<usize> {
    if !(0..=MAX_DIMS).contains(&count) {
        return None;
    }
    (0..count as u64).try_fold(1usize, |all, k| {
        let size = usize::try_from(size(k)?).ok().filter(|&s| s > 0)?;
        all.checked_mul(size)
    })
}

struct Variable {
    name: String,
    kind: i32,
    elems: usize,
    records: usize,
    values: Option<Vec<f64>>,
    texts: Option<Vec<String>>,
    number: i32,
    z: bool,
}

/// Reads the bytes of a CDF file; `source` is its path.
pub fn read_cdf(bytes: &[u8], source: &str) -> Result<CdfImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if !looks_like_cdf(bytes) {
        return Err(fail("the file is not a version 3 CDF file (magic number CDF30001)".into()));
    }
    if bytes[4..8] == [0xCC, 0xCC, 0x00, 0x01] {
        let plain = decompress_file(bytes).map_err(fail)?;
        return read_cdf(&plain, source);
    }
    if bytes[4..8] != [0x00, 0x00, 0xFF, 0xFF] {
        return Err(fail("this CDF file's second magic number is not one that is read".into()));
    }
    let r = Records(bytes);
    let bad = || fail("the file's records are cut short or damaged".into());
    // The CDF descriptor at 8: GDR offset at +12, encoding at +28, flags at +32.
    if r.kind(8).ok_or_else(bad)? != 1 {
        return Err(bad());
    }
    let gdr = r.off(8 + 12).ok_or_else(bad)?;
    let encoding = r.i32(8 + 28).ok_or_else(bad)?;
    let flags = r.i32(8 + 32).ok_or_else(bad)?;
    if flags & 2 == 0 {
        return Err(fail("multi-file CDF sets are not read".into()));
    }
    let little = match encoding {
        4 | 6 | 13 | 14 | 16 => true,
        1 | 2 | 5 | 7 | 9 | 10 | 11 | 12 | 17 => false,
        e => return Err(fail(format!("data encoding {e} (VAX floating point) is not read"))),
    };
    if r.kind(gdr).ok_or_else(bad)? != 2 {
        return Err(bad());
    }
    let rvdr = r.off(gdr + 12).ok_or_else(bad)?;
    let zvdr = r.off(gdr + 20).ok_or_else(bad)?;
    let adr = r.off(gdr + 28).ok_or_else(bad)?;
    let r_num_dims = r.i32(gdr + 56).ok_or_else(bad)?;
    let mut warnings = Vec::new();
    let mut variables = Vec::new();
    let mut total = 0usize;
    // Each compressed block belongs to one index entry, and plain text fits in the file: damage that uses the same
    // bytes again and again would fill the memory from a small file.
    let mut blocks: HashSet<u64> = HashSet::new();
    let mut plain_text = 0usize;
    for (head, z) in [(rvdr, false), (zvdr, true)] {
        let mut at = head;
        let mut seen = HashSet::new();
        while at != 0 {
            if !seen.insert(at) || seen.len() > 100_000 {
                return Err(bad());
            }
            if r.kind(at).ok_or_else(bad)? != if z { 8 } else { 3 } {
                return Err(bad());
            }
            let next = r.off(at + 12).ok_or_else(bad)?;
            let kind = r.i32(at + 20).ok_or_else(bad)?;
            let max_rec = r.i32(at + 24).ok_or_else(bad)?;
            let vxr = r.off(at + 28).ok_or_else(bad)?;
            let vflags = r.i32(at + 44).ok_or_else(bad)?;
            let elems = usize::try_from(r.i32(at + 64).ok_or_else(bad)?).unwrap_or(1).max(1);
            let num = r.i32(at + 68).ok_or_else(bad)?;
            let name = r.name(at + 84).ok_or_else(bad)?;
            // Origin 2016 puts a variable with dimensions in one column, its values in stored order (2 records
            // of 3 gave 6 rows).
            let per_record = if z {
                let count = r.i32(at + 340).ok_or_else(bad)?;
                values_per_record(count, |k| r.i32(at + 344 + 4 * k))
            } else {
                // rVariables share the global dimensions; DimVarys after the name tells which vary.
                values_per_record(r_num_dims, |k| match r.i32(at + 340 + 4 * k)? {
                    0 => Some(1),
                    _ => r.i32(gdr + 84 + 4 * k),
                })
            };
            let bad_dims = || fail(format!("variable {name} has damaged dimensions"));
            let per_record = per_record.ok_or_else(bad_dims)?;
            // The compression record of a compressed variable (flag 4); its values are in CVVR blocks.
            let var_method = if vflags & 4 != 0 { r.off(at + 72).and_then(|cpr| method(&r, cpr)) } else { None };
            at = next;
            let text = kind == CDF_CHAR || kind == CDF_UCHAR;
            let Some(w) = width(kind) else {
                warnings.push(format!("variable {name} has data type {kind}, which is not read"));
                continue;
            };
            let records = if vflags & 1 == 0 { 1 } else { usize::try_from(i64::from(max_rec) + 1).unwrap_or(0) };
            total = total.saturating_add(records.saturating_mul(per_record));
            if total > MAX_VALUES {
                return Err(fail(format!("more than {MAX_VALUES} values")));
            }
            let item = if text { w * elems } else { w };
            let size = item.checked_mul(per_record).ok_or_else(bad_dims)?;
            let mut cells: Vec<Option<Cow<[u8]>>> = vec![None; records];
            // Walk the index records, nested ones too.
            // An index record met twice is a loop (damage): an error, so that a block is unpacked once.
            let damaged = |why: &str| fail(format!("variable {name} has a damaged index: {why}"));
            let mut stack = vec![vxr];
            let mut seen: HashSet<u64> = HashSet::new();
            // the bytes unpacked from compressed blocks, at most the variable's own size
            let mut unpacked = 0usize;
            let mut steps = 0;
            while let Some(x) = stack.pop() {
                steps += 1;
                if x == 0 {
                    continue;
                }
                if steps > 100_000 {
                    return Err(damaged("the index has too many records"));
                }
                if !seen.insert(x) {
                    return Err(damaged("an index record is repeated"));
                }
                match r.kind(x).ok_or_else(bad)? {
                    6 => {
                        stack.push(r.off(x + 12).ok_or_else(bad)?);
                        let n = r.i32(x + 20).ok_or_else(bad)?.max(0) as u64;
                        let used = r.i32(x + 24).ok_or_else(bad)?.max(0) as u64;
                        for e in 0..used.min(n) {
                            let first = r.i32(x + 28 + 4 * e).ok_or_else(bad)?;
                            let last = r.i32(x + 28 + 4 * n + 4 * e).ok_or_else(bad)?;
                            let off = r.off(x + 28 + 8 * n + 8 * e).ok_or_else(bad)?;
                            match r.kind(off).ok_or_else(bad)? {
                                7 => {
                                    // only the variable's own records: the entry may name many more
                                    let end = (i64::from(last) + 1).min(records as i64);
                                    for rec in i64::from(first.max(0))..end {
                                        let k = (rec - i64::from(first)) as u64;
                                        let at = k.checked_mul(size as u64).and_then(|b| b.checked_add(off + 12));
                                        cells[rec as usize] = at.and_then(|at| r.bytes(at, size)).map(Cow::Borrowed);
                                    }
                                }
                                6 => stack.push(off),
                                13 => {
                                    // the records first to last in one block, unpacked to their values; the range
                                    // must lie within the variable's records, and the blocks may not unpack to more
                                    // than the records hold, before anything is unpacked
                                    if first < 0 || last < first || i64::from(last) >= records as i64 {
                                        return Err(damaged("a block's records are outside the variable"));
                                    }
                                    let n = (last - first) as usize + 1;
                                    unpacked = unpacked.saturating_add(n.saturating_mul(size));
                                    if unpacked > records.saturating_mul(size) {
                                        return Err(damaged("the blocks hold more than the variable's records"));
                                    }
                                    if !blocks.insert(off) {
                                        return Err(damaged("a compressed block is used twice"));
                                    }
                                    let plain = compressed_values(&r, off, var_method, n, size)
                                        .map_err(|e| fail(format!("variable {name} is compressed: {e}")))?;
                                    for (k, rec) in (first..=last).enumerate() {
                                        let Some(slot) = usize::try_from(rec).ok().and_then(|i| cells.get_mut(i))
                                        else {
                                            continue;
                                        };
                                        *slot = Some(Cow::Owned(plain[k * size..(k + 1) * size].to_vec()));
                                    }
                                }
                                _ => return Err(bad()),
                            }
                        }
                    }
                    _ => return Err(bad()),
                }
            }
            if text {
                let plain = cells.iter().flatten().filter(|c| matches!(c, Cow::Borrowed(_)));
                plain_text = plain.fold(plain_text, |sum, c| sum.saturating_add(c.len()));
                if plain_text > bytes.len() {
                    return Err(damaged("its texts use the same bytes more than once"));
                }
            }
            // Each record's bytes split into its values; a record no index covers is missing.
            let items = cells
                .iter()
                .flat_map(|c| (0..per_record).map(move |k| c.as_deref().map(|b| &b[k * item..(k + 1) * item])));
            let (values, texts) = if text {
                let t = items
                    .map(|c| {
                        c.map(|b| {
                            let end = b.iter().position(|&x| x == 0).unwrap_or(b.len());
                            String::from_utf8_lossy(&b[..end]).trim_end().to_string()
                        })
                        .unwrap_or_default()
                    })
                    .collect();
                (None, Some(t))
            } else {
                (Some(items.map(|c| c.map_or(f64::NAN, |b| number(kind, b, little))).collect()), None)
            };
            variables.push(Variable { name, kind, elems, records, values, texts, number: num, z });
        }
    }
    if variables.is_empty() {
        return Err(fail("the file has no variable that is read".into()));
    }
    // Variable attributes: UNITS gives the units.
    let mut units: Vec<(bool, i32, String)> = Vec::new();
    let mut at = adr;
    // A loop in the lists ends at its first repeat; the first entry of a variable counts.
    let mut seen = HashSet::new();
    let mut seen_entries = HashSet::new();
    while at != 0 && seen.len() < 100_000 && seen.insert(at) {
        if r.kind(at).ok_or_else(bad)? != 4 {
            return Err(bad());
        }
        let next = r.off(at + 12).ok_or_else(bad)?;
        let scope = r.i32(at + 28).ok_or_else(bad)?;
        let name = r.name(at + 68).ok_or_else(bad)?;
        if (scope == 2 || scope == 4) && name.eq_ignore_ascii_case("UNITS") {
            for (head, z) in [(r.off(at + 20).ok_or_else(bad)?, false), (r.off(at + 48).ok_or_else(bad)?, true)] {
                let mut e = head;
                let mut steps = 0;
                while e != 0 && steps < 100_000 && seen_entries.insert((z, e)) {
                    steps += 1;
                    let enext = r.off(e + 12).ok_or_else(bad)?;
                    let kind = r.i32(e + 24).ok_or_else(bad)?;
                    let num = r.i32(e + 28).ok_or_else(bad)?;
                    let n = usize::try_from(r.i32(e + 32).ok_or_else(bad)?).unwrap_or(0);
                    if kind == CDF_CHAR || kind == CDF_UCHAR {
                        let raw = r.bytes(e + 56, n).ok_or_else(bad)?;
                        let end = raw.iter().position(|&x| x == 0).unwrap_or(raw.len());
                        units.push((z, num, String::from_utf8_lossy(&raw[..end]).trim_end().to_string()));
                    }
                    e = enext;
                }
            }
        }
        at = next;
    }
    let mut sheet = Worksheet::new({
        let last = &variables.last().expect("one variable").name;
        let name: String = last.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    let mut header = Vec::new();
    for v in &variables {
        let data = match (&v.values, &v.texts) {
            (Some(n), _) => ColumnData::numeric(n.clone()),
            (_, Some(t)) => ColumnData::text(t.clone()),
            _ => continue,
        };
        let at = sheet.columns.len();
        let designation = if at == 0 { Designation::X } else { Designation::Y };
        let mut col = Column::new(ColumnId(at as u64 + 1), default_short_name(at), designation, data);
        col.long_name = v.name.clone();
        col.comments = v.name.clone();
        col.units = units.iter().find(|(z, n, _)| *z == v.z && *n == v.number).map(|u| u.2.clone()).unwrap_or_default();
        sheet.columns.push(col);
        let what = if v.elems > 1 {
            format!("{} records, {} characters", v.records, v.elems)
        } else {
            format!("{} records", v.records)
        };
        header.push((v.name.clone(), format!("{what}, type {}", v.kind)));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = source.to_string();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "cdf"));
    Ok(CdfImport { workbook, header, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    // Hand-made files (crates/io/tests/fixtures/cdf_probe_make.py, from the published internal format) that Origin 2016 read.
    const A: &[u8] = include_bytes!("../tests/fixtures/cdf_probe_a.cdf");
    const B: &[u8] = include_bytes!("../tests/fixtures/cdf_probe_b.cdf");
    const C: &[u8] = include_bytes!("../tests/fixtures/cdf_probe_c.cdf");

    fn numbers(c: &Column) -> Vec<f64> {
        c.numeric().unwrap().to_vec()
    }

    #[test]
    fn a_file_as_origin_read_it() {
        // Origin 2016: book long name the path, sheet "count" (the last variable), A(X) time [s], B(Y) volt [V],
        // C(Y) count of 3 rows; long name and comment the variable name; FIELDNAM is not used.
        let r = read_cdf(A, "C:/lab/a.cdf").unwrap();
        assert_eq!(r.workbook.long_name, "C:/lab/a.cdf");
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "count");
        let cols: Vec<(&str, &str, &str)> =
            s.columns.iter().map(|c| (c.long_name.as_str(), c.units.as_str(), c.comments.as_str())).collect();
        assert_eq!(cols, [("time", "s", "time"), ("volt", "V", "volt"), ("count", "", "count")]);
        assert_eq!((s.columns[0].designation, s.columns[1].designation), (Designation::X, Designation::Y));
        assert_eq!(numbers(&s.columns[0]), [0.0, 0.5, 1.0, 1.5]);
        assert_eq!(numbers(&s.columns[1]), [1.25, -2.5, 3.0, 4.75]);
        assert_eq!(numbers(&s.columns[2]), [7.0, -3.0, 70000.0]);
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn single_and_double_floats() {
        let r = read_cdf(B, "b.cdf").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "y");
        assert_eq!((numbers(&s.columns[0]), numbers(&s.columns[1])), (vec![0.5, 1.5], vec![10.0, 20.0]));
    }

    #[test]
    fn a_variable_with_dimensions_is_one_column_in_stored_order() {
        // Origin 2016 (c.cdf): vec of 3 values a record over 2 records gave one column 1 to 6 next to t (1, 2).
        let r = read_cdf(C, "c.cdf").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "vec");
        assert_eq!(numbers(&s.columns[0]), [1.0, 2.0]);
        assert_eq!(numbers(&s.columns[1]), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn files_that_are_not_read_say_why() {
        assert!(read_cdf(b"not a cdf file", "x.cdf").unwrap_err().to_string().contains("CDF30001"));
        let mut c = A.to_vec();
        c[4..8].copy_from_slice(&[0xCC, 0xCC, 0x00, 0x01]);
        assert!(read_cdf(&c, "c.cdf").unwrap_err().to_string().contains("compressed"));
        let mut v = A.to_vec();
        v[8 + 28..8 + 32].copy_from_slice(&3i32.to_be_bytes());
        assert!(read_cdf(&v, "v.cdf").unwrap_err().to_string().contains("VAX"));
        assert!(read_cdf(&A[..400], "cut.cdf").is_err());
    }

    /// A CPR record (28 bytes) of `method` with one parameter, as cdflib writes it.
    fn cpr(method: i32, level: i32) -> Vec<u8> {
        let mut c = 28i64.to_be_bytes().to_vec();
        for word in [11i32, method, 0, 1, level] {
            c.extend_from_slice(&word.to_be_bytes());
        }
        c
    }

    /// A file compressed as a whole: magic, the CCR (announcing `announced` bytes after the magic numbers, its CPR
    /// after it), the packed data, the CPR.
    fn whole_file(announced: i64, method: i32, packed: &[u8]) -> Vec<u8> {
        let ccr_size = 32 + packed.len();
        let mut f = vec![0xCD, 0xF3, 0x00, 0x01, 0xCC, 0xCC, 0x00, 0x01];
        f.extend_from_slice(&(ccr_size as i64).to_be_bytes());
        f.extend_from_slice(&10i32.to_be_bytes());
        f.extend_from_slice(&((8 + ccr_size) as i64).to_be_bytes());
        f.extend_from_slice(&announced.to_be_bytes());
        f.extend_from_slice(&0i32.to_be_bytes());
        f.extend_from_slice(packed);
        f.extend(cpr(method, 6));
        f
    }

    fn whole_file_of_a(method: i32, packed: &[u8]) -> Vec<u8> {
        whole_file((A.len() - 8) as i64, method, packed)
    }

    fn gzip(data: &[u8]) -> Vec<u8> {
        let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(data).unwrap();
        z.finish().unwrap()
    }

    /// Zero run-length encoding as the CDF format has it: a 0 and a count c for c + 1 zeros.
    fn rle(data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < data.len() {
            if data[i] != 0 {
                out.push(data[i]);
                i += 1;
            } else {
                let run = data[i..].iter().take(256).take_while(|&&b| b == 0).count();
                out.extend_from_slice(&[0, (run - 1) as u8]);
                i += run;
            }
        }
        out
    }

    /// The bytes of volt's values in A (its VVR at 1224, 4 doubles).
    const VOLT: std::ops::Range<usize> = 1236..1268;

    /// A with volt's values in one compressed block (a CVVR of `packed` and the CPR of `method`) instead of its VVR:
    /// volt's flags get 4, its CPR offset and its index entry point at the new records.
    fn with_compressed_volt(method: i32, packed: &[u8]) -> Vec<u8> {
        let mut f = A.to_vec();
        let cvvr = f.len();
        let cpr_at = cvvr + 24 + packed.len();
        f.extend_from_slice(&((24 + packed.len()) as i64).to_be_bytes());
        f.extend_from_slice(&13i32.to_be_bytes());
        f.extend_from_slice(&0i32.to_be_bytes());
        f.extend_from_slice(&(packed.len() as i64).to_be_bytes());
        f.extend_from_slice(packed);
        f.extend(cpr(method, 6));
        // volt's VDR at 836 (flags at +44, CPR offset at +72), its VXR at 1180 (entry offset at 1216)
        f[836 + 44..836 + 48].copy_from_slice(&5i32.to_be_bytes());
        f[836 + 72..836 + 80].copy_from_slice(&(cpr_at as i64).to_be_bytes());
        f[1216..1224].copy_from_slice(&(cvvr as i64).to_be_bytes());
        f
    }

    /// The columns of an import as (name, numbers).
    fn columns(r: &CdfImport) -> Vec<(String, Vec<f64>)> {
        r.workbook.sheets[0].columns.iter().map(|c| (c.long_name.clone(), numbers(c))).collect()
    }

    fn volt_is_as_in_a() -> Vec<f64> {
        vec![1.25, -2.5, 3.0, 4.75]
    }

    #[test]
    fn a_whole_file_compressed_with_gzip_or_run_length_reads_as_the_plain_file() {
        let plain = read_cdf(A, "a.cdf").unwrap();
        let gz = read_cdf(&whole_file_of_a(5, &gzip(&A[8..])), "a.cdf").unwrap();
        assert_eq!(columns(&gz), columns(&plain));
        assert_eq!(numbers(&gz.workbook.sheets[0].columns[1]), volt_is_as_in_a());
        let z = read_cdf(&whole_file_of_a(1, &rle(&A[8..])), "a.cdf").unwrap();
        assert_eq!(columns(&z), columns(&plain));
        assert!(z.warnings.is_empty());
    }

    #[test]
    fn a_compressed_variable_reads_its_values() {
        let gz = read_cdf(&with_compressed_volt(5, &gzip(&A[VOLT])), "v.cdf").unwrap();
        let s = &gz.workbook.sheets[0];
        assert_eq!(numbers(&s.columns[1]), volt_is_as_in_a());
        assert_eq!(numbers(&s.columns[0]), [0.0, 0.5, 1.0, 1.5]);
        let z = read_cdf(&with_compressed_volt(1, &rle(&A[VOLT])), "v.cdf").unwrap();
        assert_eq!(columns(&z), columns(&gz));
    }

    #[test]
    fn huffman_is_refused_by_name() {
        let whole = read_cdf(&whole_file_of_a(2, &[1, 2, 3]), "h.cdf").unwrap_err().to_string();
        assert!(whole.contains("Huffman"), "{whole}");
        let var = read_cdf(&with_compressed_volt(3, &[1, 2, 3]), "h.cdf").unwrap_err().to_string();
        assert!(var.contains("Huffman") && var.contains("volt"), "{var}");
    }

    #[test]
    fn cut_or_wrong_compressed_data_is_an_error_not_a_panic() {
        let gz = gzip(&A[8..]);
        assert!(read_cdf(&whole_file_of_a(5, &gz[..gz.len() / 2]), "cut.cdf").is_err());
        let vz = gzip(&A[VOLT]);
        let cut = read_cdf(&with_compressed_volt(5, &vz[..vz.len() - 4]), "cut.cdf").unwrap_err().to_string();
        assert!(cut.contains("volt is compressed: ") && cut.contains("damaged"), "{cut}");
        let not = read_cdf(&with_compressed_volt(5, b"not gzip at all"), "bad.cdf").unwrap_err().to_string();
        assert!(not.contains("volt is compressed: "), "{not}");
        let whole = read_cdf(&whole_file_of_a(5, &gz[..gz.len() / 2]), "cut.cdf").unwrap_err().to_string();
        assert!(whole.contains("damaged"), "{whole}");
    }

    #[test]
    fn blocks_that_unpack_to_other_than_they_announce_are_refused() {
        // announced one byte less than the data holds, and more than a block may hold
        let gz = gzip(&A[8..]);
        let short = read_cdf(&whole_file((A.len() - 9) as i64, 5, &gz), "s.cdf").unwrap_err().to_string();
        assert!(short.contains("unpacks to"), "{short}");
        let z = rle(&A[8..]);
        assert!(read_cdf(&whole_file((A.len() - 9) as i64, 1, &z), "s.cdf").is_err());
        let huge = read_cdf(&whole_file(i64::MAX, 5, &gz), "h.cdf").unwrap_err().to_string();
        assert!(huge.contains("too much"), "{huge}");
        // a run-length block of 64 KiB of zeros, announced as 32 bytes
        let bomb = rle(&vec![0u8; 65536]);
        assert!(read_cdf(&whole_file(32, 1, &bomb), "b.cdf").is_err());
    }

    #[test]
    fn offsets_outside_the_file_and_loops_in_the_records_are_errors() {
        let mut f = whole_file_of_a(5, &gzip(&A[8..]));
        f[20..28].copy_from_slice(&(1i64 << 40).to_be_bytes());
        let msg = read_cdf(&f, "o.cdf").unwrap_err().to_string();
        assert!(msg.contains("compression record is missing"), "{msg}");
        let mut v = with_compressed_volt(5, &gzip(&A[VOLT]));
        v[836 + 72..836 + 80].copy_from_slice(&(1i64 << 40).to_be_bytes());
        assert!(read_cdf(&v, "o.cdf").unwrap_err().to_string().contains("volt"));
        // volt's index record points to itself as its next: a loop is damage, refused at the second visit
        let mut l = A.to_vec();
        l[1180 + 12..1180 + 20].copy_from_slice(&1180i64.to_be_bytes());
        let msg = read_cdf(&l, "l.cdf").unwrap_err().to_string();
        assert!(msg.contains("damaged") && msg.contains("volt"), "{msg}");
    }

    /// A VXR record (kind 6) with one entry for records `first` to `last` at `block`, appended to `f`; its offset.
    fn push_vxr(f: &mut Vec<u8>, first: i32, last: i32, block: u64) -> u64 {
        let at = f.len() as u64;
        f.extend_from_slice(&44i64.to_be_bytes());
        f.extend_from_slice(&6i32.to_be_bytes());
        f.extend_from_slice(&0i64.to_be_bytes());
        f.extend_from_slice(&1i32.to_be_bytes());
        f.extend_from_slice(&1i32.to_be_bytes());
        f.extend_from_slice(&first.to_be_bytes());
        f.extend_from_slice(&last.to_be_bytes());
        f.extend_from_slice(&(block as i64).to_be_bytes());
        at
    }

    #[test]
    fn a_loop_through_a_compressed_block_is_an_error_not_a_repeated_unpack() {
        // volt's index record (at 1180) points to itself as its next: refused at the second visit
        let mut v = with_compressed_volt(5, &gzip(&A[VOLT]));
        v[1180 + 12..1180 + 20].copy_from_slice(&1180i64.to_be_bytes());
        let msg = read_cdf(&v, "loop.cdf").unwrap_err().to_string();
        assert!(msg.contains("damaged") && msg.contains("volt"), "{msg}");
    }

    #[test]
    fn a_block_outside_the_variables_records_is_refused_before_unpacking() {
        // volt's one entry (its index record's first entry, at 1180 + 28 + 4 for its last record)
        let mut v = with_compressed_volt(5, &gzip(&A[VOLT]));
        v[1180 + 28 + 4..1180 + 28 + 8].copy_from_slice(&49_999_999i32.to_be_bytes());
        let msg = read_cdf(&v, "far.cdf").unwrap_err().to_string();
        assert!(msg.contains("damaged") && msg.contains("outside"), "{msg}");
    }

    #[test]
    fn blocks_that_hold_more_than_the_variables_records_are_refused() {
        // a second index entry, in a record that follows volt's, for the same block: 2 x 4 records, 4 held
        let mut v = with_compressed_volt(5, &gzip(&A[VOLT]));
        let extra = push_vxr(&mut v, 0, 3, A.len() as u64);
        v[1180 + 12..1180 + 20].copy_from_slice(&(extra as i64).to_be_bytes());
        let msg = read_cdf(&v, "twice.cdf").unwrap_err().to_string();
        assert!(msg.contains("damaged") && msg.contains("more than"), "{msg}");
    }

    #[test]
    fn a_compressed_block_used_twice_is_refused() {
        // the same block for records 0 to 1 and 2 to 3: within volt's size, but a small file could repeat it for ever
        let mut v = with_compressed_volt(5, &gzip(&A[1236..1252]));
        let extra = push_vxr(&mut v, 2, 3, A.len() as u64);
        put32(&mut v, 1180 + 32, 1);
        put64(&mut v, 1180 + 12, extra);
        let msg = read_cdf(&v, "twice.cdf").unwrap_err().to_string();
        assert!(msg.contains("damaged") && msg.contains("used twice"), "{msg}");
    }

    fn put32(f: &mut [u8], at: usize, v: i32) {
        f[at..at + 4].copy_from_slice(&v.to_be_bytes());
    }

    fn put64(f: &mut [u8], at: usize, v: u64) {
        f[at..at + 8].copy_from_slice(&v.to_be_bytes());
    }

    /// C with vec as its only variable, a zVariable or an rVariable, of `count` dimensions of `sizes`. Its descriptor
    /// (at 820 in C) and the global one (at 320) are copied to the end, where the sizes have room.
    fn vec_with_dims(z: bool, count: i32, sizes: &[i32]) -> Vec<u8> {
        let words = |v: &[i32]| v.iter().flat_map(|s| s.to_be_bytes()).collect::<Vec<u8>>();
        let mut f = C.to_vec();
        let vdr = f.len();
        f.extend_from_within(820..820 + 340);
        if z {
            f.extend(words(&[count]));
            f.extend(words(sizes));
        } else {
            put32(&mut f, vdr + 8, 3);
            f.extend(words(&vec![-1; sizes.len()])); // every dimension varies
        }
        let gdr = f.len();
        f.extend_from_within(320..404);
        put64(&mut f, gdr + 12, if z { 0 } else { vdr as u64 });
        put64(&mut f, gdr + 20, if z { vdr as u64 } else { 0 });
        if !z {
            put32(&mut f, gdr + 56, count);
            f.extend(words(sizes));
        }
        put64(&mut f, 8 + 12, gdr as u64);
        f
    }

    #[test]
    fn dimensions_of_z_and_r_variables_are_read() {
        for z in [true, false] {
            for sizes in [&[3][..], &[1, 3], &[1, 1, 1, 1, 1, 1, 1, 1, 1, 3]] {
                let r = read_cdf(&vec_with_dims(z, sizes.len() as i32, sizes), "d.cdf").unwrap();
                assert_eq!(columns(&r), [("vec".to_string(), vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0])]);
            }
        }
    }

    #[test]
    fn damaged_dimension_counts_and_sizes_are_errors() {
        for z in [true, false] {
            let error = |count, sizes: &[i32]| {
                let r = read_cdf(&vec_with_dims(z, count, sizes), "d.cdf");
                r.expect_err(&format!("z {z}, {count} dimensions of {sizes:?}")).to_string()
            };
            for (count, sizes) in [(11, &[1; 11][..]), (-1, &[]), (1, &[0]), (1, &[-3]), (10, &[i32::MAX; 10])] {
                let msg = error(count, sizes);
                assert!(msg.contains("vec has damaged dimensions"), "{msg}");
            }
            // 2^32 values a record: more than is read
            let msg = error(2, &[65536, 65536]);
            assert!(msg.contains("more than 50000000 values"), "{msg}");
            // last, because a reader that believes this count takes very long
            let msg = error(i32::MAX, &[3]);
            assert!(msg.contains("vec has damaged dimensions"), "{msg}");
        }
    }

    #[test]
    fn the_highest_record_number_is_an_error() {
        let mut f = A.to_vec();
        put32(&mut f, 836 + 24, i32::MAX); // volt's last record
        let msg = read_cdf(&f, "m.cdf").unwrap_err().to_string();
        assert!(msg.contains("more than 50000000 values"), "{msg}");
    }

    #[test]
    fn an_index_entry_far_past_the_records_is_read_quickly() {
        let mut f = A.to_vec();
        put32(&mut f, 1180 + 32, i32::MAX); // the last record of volt's index entry
        let start = std::time::Instant::now();
        let r = read_cdf(&f, "far.cdf").unwrap();
        assert_eq!(columns(&r)[1].1, volt_is_as_in_a());
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    }

    #[test]
    fn texts_that_share_their_bytes_are_refused() {
        // volt as text of 1300 characters, its 4 records all at the same place of a file of about 2700 bytes
        let mut f = A.to_vec();
        put32(&mut f, 836 + 20, CDF_CHAR);
        put32(&mut f, 836 + 64, 1300);
        let mut next = 0;
        for rec in 0..4 {
            let at = push_vxr(&mut f, rec, rec, 1224);
            put64(&mut f, at as usize + 12, next);
            next = at;
        }
        put64(&mut f, 836 + 28, next);
        let msg = read_cdf(&f, "t.cdf").unwrap_err().to_string();
        assert!(msg.contains("volt has a damaged index") && msg.contains("same bytes"), "{msg}");
    }

    #[test]
    fn a_loop_of_unit_entries_ends_at_its_first_repeat() {
        // the entry with "V" is UNITS' last: pointed to itself it repeats for ever
        let mut f = A.to_vec();
        let entry = f.len() - 57;
        put64(&mut f, entry + 12, entry as u64);
        let r = read_cdf(&f, "u.cdf").unwrap();
        assert_eq!(r.workbook.sheets[0].columns[1].units, "V");
    }

    #[test]
    fn zlib_blocks_are_read_as_well() {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&A[VOLT]).unwrap();
        let packed = z.finish().unwrap();
        assert_eq!(unpack(5, &packed, 32).unwrap(), &A[VOLT]);
        assert!(unpack(5, &packed, 31).is_err());
    }
}
