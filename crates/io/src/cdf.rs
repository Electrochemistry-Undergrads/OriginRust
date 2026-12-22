//! NASA Common Data Format files (`.cdf`, version 3, single file, uncompressed) as workbooks (T670;
//! `docs/spec/import-cdf.md`). The layout is the one Origin 2016's CDF filter (`impCDF`) gave hand-made files.
//!
//! After two magic numbers (`CDF30001`, then `0000FFFF` for an uncompressed file) come internal records, each with
//! an 8-byte size and a 4-byte type, their fields big-endian: the CDF descriptor (the data encoding), the global
//! descriptor (heads of the rVariable, zVariable and attribute lists), a variable descriptor per variable (type,
//! element count, last record, dimensions, name, head of its index records), index records (VXR: first and last
//! record and the offset of a values record or of another index record) and values records (VVR), attribute
//! descriptors with their entries.
//!
//! As Origin: one sheet, a column per variable in file order (rVariables, then zVariables) with the variable's name
//! as long name and comment and its `UNITS` entry as units, the first column X and the others Y; the book's long
//! name is the file's path and the sheet is named after the last variable. Text variables are text columns; a
//! variable with dimensions gives one column of its values in stored order.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most values read.
const MAX_VALUES: usize = 50_000_000;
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
    if bytes[4..8] != [0x00, 0x00, 0xFF, 0xFF] {
        return Err(fail("compressed CDF files are not read".into()));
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
    for (head, z) in [(rvdr, false), (zvdr, true)] {
        let mut at = head;
        let mut seen = 0;
        while at != 0 {
            seen += 1;
            if seen > 100_000 {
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
            let dims = if z {
                let n = r.i32(at + 340).ok_or_else(bad)?;
                (0..n.max(0) as u64).map(|k| r.i32(at + 344 + 4 * k).unwrap_or(1)).product::<i32>()
            } else if r_num_dims > 0 {
                // rVariables share the global dimensions; DimVarys after the name tells which vary.
                let sizes: Vec<i32> = (0..r_num_dims as u64).map(|k| r.i32(gdr + 84 + 4 * k).unwrap_or(1)).collect();
                sizes
                    .iter()
                    .enumerate()
                    .map(|(k, &s)| if r.i32(at + 340 + 4 * k as u64).unwrap_or(0) != 0 { s } else { 1 })
                    .product()
            } else {
                1
            };
            at = next;
            // Origin 2016 puts a variable with dimensions in one column, its values in stored order (2 records
            // of 3 gave 6 rows).
            let per_record = usize::try_from(dims).unwrap_or(1).max(1);
            let text = kind == CDF_CHAR || kind == CDF_UCHAR;
            let Some(w) = width(kind) else {
                warnings.push(format!("variable {name} has data type {kind}, which is not read"));
                continue;
            };
            let records = if vflags & 1 == 0 { 1 } else { usize::try_from(max_rec + 1).unwrap_or(0) };
            total += records.saturating_mul(per_record);
            if total > MAX_VALUES {
                return Err(fail(format!("more than {MAX_VALUES} values")));
            }
            let item = if text { w * elems } else { w };
            let size = item * per_record;
            let mut cells: Vec<Option<&[u8]>> = vec![None; records];
            // Walk the index records, nested ones too.
            let mut stack = vec![vxr];
            let mut steps = 0;
            while let Some(x) = stack.pop() {
                steps += 1;
                if x == 0 || steps > 100_000 {
                    continue;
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
                                    for (k, rec) in (first..=last).enumerate() {
                                        let Some(slot) = usize::try_from(rec).ok().and_then(|i| cells.get_mut(i))
                                        else {
                                            continue;
                                        };
                                        *slot = r.bytes(off + 12 + (k * size) as u64, size);
                                    }
                                }
                                6 => stack.push(off),
                                13 => return Err(fail(format!("variable {name} is compressed, which is not read"))),
                                _ => return Err(bad()),
                            }
                        }
                    }
                    _ => return Err(bad()),
                }
            }
            // Each record's bytes split into its values; a record no index covers is missing.
            let items =
                cells.iter().flat_map(|c| (0..per_record).map(move |k| c.map(|b| &b[k * item..(k + 1) * item])));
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
    let mut seen = 0;
    while at != 0 && seen < 100_000 {
        seen += 1;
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
                while e != 0 && steps < 100_000 {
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
}
