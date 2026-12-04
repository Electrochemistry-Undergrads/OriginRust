//! Classic NetCDF files (`.nc`: CDF-1, the 64-bit-offset CDF-2 and the 64-bit-data CDF-5) as workbooks (T649;
//! `docs/spec/import-netcdf.md`). The reading follows the public classic format; the workbook is laid out as Origin
//! 2016's NetCDF filter (`ImpNetCDF`) did for hand-made files.
//!
//! The file is big-endian: `CDF` and the version byte, the record count, then the dimensions (name and length, 0 for
//! the unlimited record dimension), the global attributes and the variables (name, dimension ids, attributes, type,
//! size and the offset of the data). A variable that does not use the record dimension is stored in one piece; the
//! record variables are interleaved record by record.
//!
//! As Origin: one sheet holding every one-dimensional variable, grouped by dimension (the last-defined dimension
//! first) and in the order defined within a dimension; a variable named as its dimension (a coordinate variable) is an
//! X column, the others Y. A column's long name is the variable's name, its units the `units` attribute (`None` when
//! there is none) and its comment the `long_name` attribute. A character variable is one text cell. Bytes read as
//! unsigned (Origin gave -2 as 254), `_FillValue` cells are empty, `scale_factor` and `add_offset` are not applied.
//! The sheet is named after the last column's variable. Variables of no or several dimensions are not imported.
//! NetCDF-4 files (HDF5 inside) are refused.

use crate::error::IoError;
use sheaf_core::ColumnId;
use sheaf_core::column::{Column, ColumnData, Designation, default_short_name};
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most values read per variable, and the most dimensions, attributes or variables in a list.
const MAX_VALUES: usize = 50_000_000;
const MAX_LIST: usize = 1_000_000;

/// Whether `bytes` start like a classic NetCDF file: `CDF` and version 1, 2 or 5.
pub fn looks_like_netcdf(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && &bytes[..3] == b"CDF" && matches!(bytes[3], 1 | 2 | 5)
}

/// Whether `bytes` start like an HDF5 file (NetCDF-4 is HDF5 inside).
pub fn looks_like_hdf5(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89HDF\r\n\x1a\n")
}

/// What a NetCDF file gave.
#[derive(Debug, Clone)]
pub struct NetcdfImport {
    pub workbook: Workbook,
    /// The global attributes as text, in file order.
    pub attributes: Vec<(String, String)>,
    /// The variables not imported, with their dimensions.
    pub skipped: Vec<String>,
    pub warnings: Vec<String>,
}

/// An attribute's value.
#[derive(Debug, Clone)]
enum Value {
    Text(String),
    Numbers(Vec<f64>),
}

impl Value {
    fn text(&self) -> String {
        match self {
            Value::Text(t) => t.clone(),
            Value::Numbers(v) => v.iter().map(f64::to_string).collect::<Vec<_>>().join(", "),
        }
    }
}

struct Var {
    name: String,
    dims: Vec<usize>,
    attrs: Vec<(String, Value)>,
    kind: u32,
    begin: u64,
}

impl Var {
    fn attr(&self, name: &str) -> Option<&Value> {
        self.attrs.iter().find(|a| a.0 == name).map(|a| &a.1)
    }
}

/// The bytes of one value of a type, or `None` for an unknown type.
fn type_size(kind: u32) -> Option<usize> {
    match kind {
        1 | 2 | 7 => Some(1),
        3 | 8 => Some(2),
        4 | 5 | 9 => Some(4),
        6 | 10 | 11 => Some(8),
        _ => None,
    }
}

/// One big-endian value (`b` is as long as the type's size; bytes unsigned, as Origin read them).
fn number(kind: u32, b: &[u8]) -> f64 {
    let a8 = |b: &[u8]| -> [u8; 8] { b.try_into().unwrap_or([0; 8]) };
    match kind {
        1 | 7 => f64::from(b[0]),
        2 => f64::from(b[0]),
        3 => f64::from(i16::from_be_bytes([b[0], b[1]])),
        8 => f64::from(u16::from_be_bytes([b[0], b[1]])),
        4 => f64::from(i32::from_be_bytes([b[0], b[1], b[2], b[3]])),
        9 => f64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])),
        5 => f64::from(f32::from_be_bytes([b[0], b[1], b[2], b[3]])),
        6 => f64::from_be_bytes(a8(b)),
        10 => i64::from_be_bytes(a8(b)) as f64,
        _ => u64::from_be_bytes(a8(b)) as f64,
    }
}

/// Reads the header, big-endian.
struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
    /// CDF-5: counts are 8 bytes.
    wide: bool,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.b.len()).ok_or("the header ends early")?;
        let out = &self.b[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, String> {
        let b = self.take(8)?;
        Ok(u64::from_be_bytes(b.try_into().unwrap_or([0; 8])))
    }

    fn count(&mut self) -> Result<usize, String> {
        let n = if self.wide { self.u64()? } else { u64::from(self.u32()?) };
        usize::try_from(n).map_err(|_| format!("a count of {n}"))
    }

    fn pad(&mut self, n: usize) -> Result<(), String> {
        self.take((4 - n % 4) % 4).map(|_| ())
    }

    fn name(&mut self) -> Result<String, String> {
        let n = self.count()?;
        let b = self.take(n)?;
        let s = String::from_utf8_lossy(b).into_owned();
        self.pad(n)?;
        Ok(s)
    }

    /// A list's tag and length; `None` for an absent list.
    fn list(&mut self, tag: u32) -> Result<usize, String> {
        let t = self.u32()?;
        let n = self.count()?;
        if t == 0 && n == 0 {
            return Ok(0);
        }
        if t != tag {
            return Err(format!("a list tag {t:#x} where {tag:#x} belongs"));
        }
        if n > MAX_LIST {
            return Err(format!("a list of {n} entries"));
        }
        Ok(n)
    }

    fn attrs(&mut self) -> Result<Vec<(String, Value)>, String> {
        let n = self.list(0x0C)?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let name = self.name()?;
            let kind = self.u32()?;
            let count = self.count()?;
            let size = type_size(kind).ok_or(format!("attribute {name} has type {kind}"))?;
            let len = count.checked_mul(size).ok_or("an attribute too long")?;
            let b = self.take(len)?;
            let value = if kind == 2 {
                Value::Text(String::from_utf8_lossy(b).trim_end_matches('\0').to_string())
            } else {
                Value::Numbers(b.chunks(size).map(|c| number(kind, c)).collect())
            };
            self.pad(len)?;
            out.push((name, value));
        }
        Ok(out)
    }
}

/// Reads the bytes of a NetCDF file; `source` is its path, which titles the workbook.
pub fn read_netcdf(bytes: &[u8], source: &str) -> Result<NetcdfImport, IoError> {
    let file_name =
        Path::new(source).file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if looks_like_hdf5(bytes) {
        return Err(fail("this is a NetCDF-4 (HDF5) file; only classic NetCDF (CDF-1, CDF-2, CDF-5) is read".into()));
    }
    if !looks_like_netcdf(bytes) {
        return Err(fail("this is not a classic NetCDF file (no CDF header)".into()));
    }
    let version = bytes[3];
    let mut c = Cursor { b: bytes, at: 4, wide: version == 5 };
    let header = |c: &mut Cursor| -> Result<_, String> {
        let numrecs = if version == 5 { c.u64()? } else { u64::from(c.u32()?) };
        let n = c.list(0x0A)?;
        let mut dims = Vec::with_capacity(n);
        for _ in 0..n {
            let name = c.name()?;
            dims.push((name, c.count()?));
        }
        let globals = c.attrs()?;
        let n = c.list(0x0B)?;
        let mut vars = Vec::with_capacity(n);
        for _ in 0..n {
            let name = c.name()?;
            let nd = c.count()?;
            if nd > 1024 {
                return Err(format!("variable {name} has {nd} dimensions"));
            }
            let mut ids = Vec::with_capacity(nd);
            for _ in 0..nd {
                let id = c.count()?;
                if id >= dims.len() {
                    return Err(format!("variable {name} uses dimension {id}, which is not defined"));
                }
                ids.push(id);
            }
            let attrs = c.attrs()?;
            let kind = c.u32()?;
            let _vsize = c.count()?;
            let begin = if version == 1 { u64::from(c.u32()?) } else { c.u64()? };
            if type_size(kind).is_none() {
                return Err(format!("variable {name} has type {kind}"));
            }
            vars.push(Var { name, dims: ids, attrs, kind, begin });
        }
        Ok((numrecs, dims, globals, vars))
    };
    let (numrecs, dims, globals, vars) = header(&mut c).map_err(fail)?;
    let mut warnings = Vec::new();
    let is_record = |v: &Var| v.dims.first().is_some_and(|d| dims[*d].1 == 0);
    // One record holds every record variable's values for it, each padded to 4 bytes, unless there is only one.
    let per_record = |v: &Var| -> usize {
        v.dims[1..].iter().map(|d| dims[*d].1).product::<usize>() * type_size(v.kind).unwrap_or(1)
    };
    let record_vars: Vec<&Var> = vars.iter().filter(|v| is_record(v)).collect();
    let recsize: usize = if record_vars.len() == 1 {
        per_record(record_vars[0])
    } else {
        record_vars.iter().map(|v| per_record(v).div_ceil(4) * 4).sum()
    };
    let numrecs = if numrecs == u64::from(u32::MAX) || numrecs == u64::MAX {
        // Streaming: as many records as the file holds.
        let first = record_vars.iter().map(|v| v.begin as usize).min().unwrap_or(bytes.len());
        bytes.len().saturating_sub(first).checked_div(recsize).unwrap_or(0)
    } else {
        numrecs as usize
    };
    let mut order: Vec<(usize, usize)> =
        vars.iter().enumerate().filter(|(_, v)| v.dims.len() == 1).map(|(i, v)| (v.dims[0], i)).collect();
    order.sort_by_key(|&(d, i)| (std::cmp::Reverse(d), i));
    let skipped: Vec<String> = vars
        .iter()
        .filter(|v| v.dims.len() != 1)
        .map(|v| {
            let names: Vec<&str> = v.dims.iter().map(|d| dims[*d].0.as_str()).collect();
            format!("{} ({})", v.name, names.join(", "))
        })
        .collect();
    if !skipped.is_empty() {
        warnings.push(format!(
            "{} variables with no or several dimensions were not imported: {}",
            skipped.len(),
            skipped.join("; ")
        ));
    }
    let mut sheet = Worksheet::new("Sheet1");
    for (_, i) in order {
        let v = &vars[i];
        let size = type_size(v.kind).unwrap_or(1);
        let record = is_record(v);
        let n = if record { numrecs } else { dims[v.dims[0]].1 };
        if n > MAX_VALUES {
            return Err(fail(format!("variable {} has {n} values", v.name)));
        }
        let step = if record { recsize } else { size };
        let mut raw: Vec<&[u8]> = Vec::with_capacity(n);
        for k in 0..n {
            let at = (v.begin as usize).saturating_add(k.saturating_mul(step));
            match bytes.get(at..at.saturating_add(size)) {
                Some(b) => raw.push(b),
                None => {
                    warnings.push(format!("variable {}: the file ends after {k} of {n} values", v.name));
                    break;
                }
            }
        }
        let data = if v.kind == 2 {
            let text: Vec<u8> = raw.iter().map(|b| b[0]).collect();
            ColumnData::text(vec![String::from_utf8_lossy(&text).trim_end_matches('\0').to_string()])
        } else {
            let fill = match v.attr("_FillValue") {
                Some(Value::Numbers(f)) => f.first().copied(),
                _ => None,
            };
            ColumnData::numeric(
                raw.iter().map(|b| number(v.kind, b)).map(|x| if fill == Some(x) { f64::NAN } else { x }).collect(),
            )
        };
        let at = sheet.columns.len();
        let designation = if v.name == dims[v.dims[0]].0 { Designation::X } else { Designation::Y };
        let mut col = Column::new(ColumnId(at as u64 + 1), default_short_name(at), designation, data);
        col.long_name = v.name.clone();
        col.units = v.attr("units").map_or_else(|| "None".to_string(), Value::text);
        col.comments = v.attr("long_name").map(Value::text).unwrap_or_default();
        sheet.columns.push(col);
        let name: String = v.name.chars().take(31).collect();
        if !name.trim().is_empty() {
            sheet.name = name;
        }
    }
    if sheet.columns.is_empty() {
        return Err(fail("the file has no one-dimensional variables (only those are imported)".into()));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = source.to_string();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "netcdf"));
    let attributes = globals.iter().map(|(k, v)| (k.clone(), v.text())).collect();
    Ok(NetcdfImport { workbook, attributes, skipped, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An attribute for the test writer: text, or numbers of a type with their big-endian bytes.
    enum Att {
        Text(&'static str),
        Num(u32, usize, Vec<u8>),
    }

    /// A variable for the test writer; `data` is big-endian, every record's values one after another.
    struct V {
        name: &'static str,
        dims: Vec<u64>,
        atts: Vec<(&'static str, Att)>,
        kind: u32,
        data: Vec<u8>,
        record: bool,
    }

    fn count(out: &mut Vec<u8>, wide: bool, n: u64) {
        if wide {
            out.extend(n.to_be_bytes());
        } else {
            out.extend((n as u32).to_be_bytes());
        }
    }

    fn pad(out: &mut Vec<u8>) {
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
    }

    fn name(out: &mut Vec<u8>, wide: bool, s: &str) {
        count(out, wide, s.len() as u64);
        out.extend(s.as_bytes());
        pad(out);
    }

    fn atts(out: &mut Vec<u8>, wide: bool, list: &[(&str, Att)]) {
        if list.is_empty() {
            out.extend(0u32.to_be_bytes());
            count(out, wide, 0);
            return;
        }
        out.extend(0x0Cu32.to_be_bytes());
        count(out, wide, list.len() as u64);
        for (n, a) in list {
            name(out, wide, n);
            match a {
                Att::Text(t) => {
                    out.extend(2u32.to_be_bytes());
                    count(out, wide, t.len() as u64);
                    out.extend(t.as_bytes());
                }
                Att::Num(kind, len, b) => {
                    out.extend(kind.to_be_bytes());
                    count(out, wide, *len as u64);
                    out.extend(b);
                }
            }
            pad(out);
        }
    }

    /// A classic NetCDF file.
    fn file(version: u8, numrecs: u64, dims: &[(&str, u64)], globals: &[(&str, Att)], vars: &[V]) -> Vec<u8> {
        let wide = version == 5;
        let mut out = b"CDF".to_vec();
        out.push(version);
        if wide {
            out.extend(numrecs.to_be_bytes());
        } else {
            out.extend((numrecs as u32).to_be_bytes());
        }
        out.extend(0x0Au32.to_be_bytes());
        count(&mut out, wide, dims.len() as u64);
        for (n, len) in dims {
            name(&mut out, wide, n);
            count(&mut out, wide, *len);
        }
        atts(&mut out, wide, globals);
        out.extend(0x0Bu32.to_be_bytes());
        count(&mut out, wide, vars.len() as u64);
        let per_record = |v: &V| if v.record { v.data.len() / numrecs.max(1) as usize } else { v.data.len() };
        let mut begins = Vec::new();
        for v in vars {
            name(&mut out, wide, v.name);
            count(&mut out, wide, v.dims.len() as u64);
            for d in &v.dims {
                count(&mut out, wide, *d);
            }
            atts(&mut out, wide, &v.atts);
            out.extend(v.kind.to_be_bytes());
            count(&mut out, wide, per_record(v).div_ceil(4) as u64 * 4);
            begins.push(out.len());
            if version == 1 {
                out.extend(0u32.to_be_bytes());
            } else {
                out.extend(0u64.to_be_bytes());
            }
        }
        let set = |out: &mut Vec<u8>, k: usize, at: usize| {
            if version == 1 {
                out[begins[k]..begins[k] + 4].copy_from_slice(&(at as u32).to_be_bytes());
            } else {
                out[begins[k]..begins[k] + 8].copy_from_slice(&(at as u64).to_be_bytes());
            }
        };
        for (k, v) in vars.iter().enumerate().filter(|(_, v)| !v.record) {
            let at = out.len();
            set(&mut out, k, at);
            out.extend(&v.data);
            pad(&mut out);
        }
        let records: Vec<(usize, &V)> = vars.iter().enumerate().filter(|(_, v)| v.record).collect();
        let start = out.len();
        let mut offset = 0;
        for (k, v) in &records {
            set(&mut out, *k, start + offset);
            offset += if records.len() == 1 { per_record(v) } else { per_record(v).div_ceil(4) * 4 };
        }
        for r in 0..numrecs as usize {
            for (_, v) in &records {
                let n = per_record(v);
                out.extend(&v.data[r * n..(r + 1) * n]);
                if records.len() > 1 {
                    pad(&mut out);
                }
            }
        }
        out
    }

    fn be<T: Copy, const N: usize>(values: &[T], f: impl Fn(T) -> [u8; N]) -> Vec<u8> {
        values.iter().flat_map(|v| f(*v)).collect()
    }

    fn values(r: &NetcdfImport, c: usize) -> Vec<f64> {
        r.workbook.sheets[0].columns[c].numeric().unwrap().to_vec()
    }

    #[test]
    fn a_coordinate_and_a_data_variable_as_origin_laid_them_out() {
        let bytes = file(
            1,
            0,
            &[("x", 4)],
            &[("title", Att::Text("hand made"))],
            &[
                V {
                    name: "x",
                    dims: vec![0],
                    atts: vec![("units", Att::Text("cm")), ("long_name", Att::Text("position"))],
                    kind: 6,
                    data: be(&[1.0f64, 2.0, 4.0, 8.0], f64::to_be_bytes),
                    record: false,
                },
                V {
                    name: "volt",
                    dims: vec![0],
                    atts: vec![("units", Att::Text("V"))],
                    kind: 5,
                    data: be(&[0.5f32, 1.5, -2.0, 4.25], f32::to_be_bytes),
                    record: false,
                },
            ],
        );
        assert!(looks_like_netcdf(&bytes));
        let r = read_netcdf(&bytes, "C:/data/n1.nc").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "volt");
        assert_eq!(values(&r, 0), [1.0, 2.0, 4.0, 8.0]);
        assert_eq!(values(&r, 1), [0.5, 1.5, -2.0, 4.25]);
        let x = &s.columns[0];
        assert_eq!(x.designation, Designation::X);
        assert_eq!((x.long_name.as_str(), x.units.as_str(), x.comments.as_str()), ("x", "cm", "position"));
        assert_eq!((s.columns[1].designation, s.columns[1].units.as_str()), (Designation::Y, "V"));
        assert_eq!(r.workbook.long_name, "C:/data/n1.nc");
        assert_eq!(r.attributes, [("title".to_string(), "hand made".to_string())]);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn records_dimensions_text_and_skipped_variables() {
        // As Origin gave n2.nc: site (text abc), lat (X), time (X), the sheet named time; temp (3-D) not imported.
        let bytes = file(
            2,
            2,
            &[("time", 0), ("lat", 2), ("lon", 3)],
            &[],
            &[
                V {
                    name: "time",
                    dims: vec![0],
                    atts: vec![],
                    kind: 4,
                    data: be(&[10i32, 20], i32::to_be_bytes),
                    record: true,
                },
                V {
                    name: "temp",
                    dims: vec![0, 1, 2],
                    atts: vec![("units", Att::Text("K"))],
                    kind: 3,
                    data: be(&(0..12).collect::<Vec<i16>>(), i16::to_be_bytes),
                    record: true,
                },
                V {
                    name: "lat",
                    dims: vec![1],
                    atts: vec![],
                    kind: 5,
                    data: be(&[45f32, 46.0], f32::to_be_bytes),
                    record: false,
                },
                V { name: "site", dims: vec![2], atts: vec![], kind: 2, data: b"abc".to_vec(), record: false },
            ],
        );
        let r = read_netcdf(&bytes, "n2.nc").unwrap();
        let s = &r.workbook.sheets[0];
        let names: Vec<&str> = s.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["site", "lat", "time"]);
        assert_eq!(s.name, "time");
        assert_eq!(s.columns[0].data, ColumnData::text(vec!["abc".to_string()]));
        assert_eq!(values(&r, 1), [45.0, 46.0]);
        assert_eq!(values(&r, 2), [10.0, 20.0]);
        assert_eq!(s.columns[1].designation, Designation::X);
        assert_eq!(s.columns[1].units, "None");
        assert_eq!(r.skipped, ["temp (time, lat, lon)"]);
        assert!(r.warnings[0].contains("temp"), "{:?}", r.warnings);
    }

    #[test]
    fn bytes_are_unsigned_and_fill_values_empty() {
        // Origin: v [2, 4, empty] with no scale applied; w's byte -2 as 254.
        let bytes = file(
            1,
            0,
            &[("d", 3)],
            &[],
            &[
                V {
                    name: "v",
                    dims: vec![0],
                    atts: vec![
                        ("scale_factor", Att::Num(6, 1, 0.5f64.to_be_bytes().to_vec())),
                        ("_FillValue", Att::Num(3, 1, (-1i16).to_be_bytes().to_vec())),
                        ("long_name", Att::Text("Vee")),
                    ],
                    kind: 3,
                    data: be(&[2i16, 4, -1], i16::to_be_bytes),
                    record: false,
                },
                V { name: "w", dims: vec![0], atts: vec![], kind: 1, data: vec![1, 0xFE, 3], record: false },
            ],
        );
        let r = read_netcdf(&bytes, "n8.nc").unwrap();
        let v = values(&r, 0);
        assert_eq!(&v[..2], [2.0, 4.0]);
        assert!(v[2].is_nan());
        assert_eq!(values(&r, 1), [1.0, 254.0, 3.0]);
        assert_eq!(r.workbook.sheets[0].columns[0].comments, "Vee");
    }

    #[test]
    fn the_64_bit_forms_and_definition_order() {
        // CDF-5 counts and offsets are 8 bytes; within a dimension the columns keep the defined order (c, b, a).
        for version in [2, 5] {
            let var = |name: &'static str, v: f64| V {
                name,
                dims: vec![0],
                atts: vec![],
                kind: 6,
                data: be(&[v, v + 1.0], f64::to_be_bytes),
                record: false,
            };
            let bytes = file(version, 0, &[("d", 2)], &[], &[var("c", 7.0), var("b", 4.0), var("a", 1.0)]);
            let r = read_netcdf(&bytes, "n4.nc").unwrap();
            let names: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect();
            assert_eq!(names, ["c", "b", "a"], "version {version}");
            assert_eq!(values(&r, 2), [1.0, 2.0]);
            assert_eq!(r.workbook.sheets[0].name, "a");
        }
    }

    #[test]
    fn files_that_cannot_be_read_say_why() {
        let e = read_netcdf(b"\x89HDF\r\n\x1a\n........", "four.nc").unwrap_err().to_string();
        assert!(e.contains("NetCDF-4"), "{e}");
        let bytes = file(
            1,
            0,
            &[("d", 2), ("e", 2)],
            &[],
            &[V {
                name: "m",
                dims: vec![0, 1],
                atts: vec![],
                kind: 5,
                data: be(&[1f32, 2.0, 3.0, 4.0], f32::to_be_bytes),
                record: false,
            }],
        );
        let e = read_netcdf(&bytes, "m.nc").unwrap_err().to_string();
        assert!(e.contains("no one-dimensional"), "{e}");
        let mut cut = file(
            1,
            0,
            &[("d", 3)],
            &[],
            &[V {
                name: "a",
                dims: vec![0],
                atts: vec![],
                kind: 6,
                data: be(&[1.0f64, 2.0, 3.0], f64::to_be_bytes),
                record: false,
            }],
        );
        cut.truncate(cut.len() - 8);
        let r = read_netcdf(&cut, "cut.nc").unwrap();
        assert_eq!(values(&r, 0), [1.0, 2.0]);
        assert!(r.warnings[0].contains("ends after 2 of 3"), "{:?}", r.warnings);
        assert!(read_netcdf(b"CDF\x01\0\0", "short.nc").is_err());
        assert!(!looks_like_netcdf(b"CDF\x03\0\0\0\0"));
    }
}
