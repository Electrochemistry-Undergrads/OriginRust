//! MATLAB `.mat` files (level 5: MATLAB 5 to 7.x, plain or compressed) as workbooks (T653;
//! `docs/spec/import-matlab.md`). The reading follows MathWorks' public MAT-file format; the workbook is laid out as
//! Origin 2016's Matlab filter (`ImpMatlab`) did for hand-made files.
//!
//! A 128-byte header (descriptive text starting `MATLAB`, a subsystem offset, version 0x0100 and `IM` for
//! little-endian or `MI` for big-endian) is followed by data elements: a tag (type and byte count, or a small element
//! of up to 4 bytes packed with its tag) and the data, padded to 8 bytes. A `miCOMPRESSED` element holds a zlib stream
//! of one element; a `miMATRIX` element holds the array flags (class, complex and logical bits), the dimensions, the
//! name and the real and imaginary parts, stored column by column.
//!
//! As Origin: one sheet named Sheet1 and no book long name; each variable, in file order, adds one column per matrix
//! column named `<variable> <j>` (a scalar one column, a 1 x 3 row three columns of one row); character arrays give
//! their character codes, complex arrays their real part; the first column of the sheet is X, the others Y. Cell
//! arrays, structures, objects, sparse arrays and arrays of more than two dimensions are left out with a warning;
//! MATLAB 7.3 files (HDF5 inside) and level 4 files are refused.

use crate::error::IoError;
use sheaf_core::ColumnId;
use sheaf_core::column::{Column, ColumnData, Designation, default_short_name};
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{WindowId, Workbook, Worksheet};
use std::io::Read;
use std::path::Path;

/// The most values read per variable, and the most bytes a compressed element may grow to.
const MAX_VALUES: usize = 50_000_000;
const MAX_INFLATED: u64 = 2_000_000_000;

const MI_COMPRESSED: u32 = 15;
const MI_MATRIX: u32 = 14;

/// What a MAT-file gave.
#[derive(Debug, Clone)]
pub struct MatlabImport {
    pub workbook: Workbook,
    /// The variables read, and the header text.
    pub variables: Vec<String>,
    pub header: String,
    pub warnings: Vec<String>,
}

/// Whether `bytes` start like a level 5 MAT-file: `MATLAB` text and the `IM`/`MI` byte-order mark.
pub fn looks_like_mat(bytes: &[u8]) -> bool {
    bytes.len() >= 128 && bytes.starts_with(b"MATLAB") && matches!(&bytes[126..128], b"IM" | b"MI")
}

#[derive(Clone, Copy)]
struct Order {
    big: bool,
}

impl Order {
    fn u32(self, b: &[u8], at: usize) -> Option<u32> {
        let x: [u8; 4] = b.get(at..at + 4)?.try_into().ok()?;
        Some(if self.big { u32::from_be_bytes(x) } else { u32::from_le_bytes(x) })
    }

    /// The numbers of a data element of type `kind`.
    fn numbers(self, kind: u32, data: &[u8]) -> Option<Vec<f64>> {
        let width = match kind {
            1 | 2 | 16 => 1,
            3 | 4 | 17 => 2,
            5 | 6 | 7 | 18 => 4,
            9 | 12 | 13 => 8,
            _ => return None,
        };
        if kind == 16 {
            // UTF-8 text: the characters' codes.
            return Some(String::from_utf8_lossy(data).chars().map(|c| f64::from(u32::from(c))).collect());
        }
        Some(
            data.chunks_exact(width)
                .map(|c| {
                    let mut x = [0u8; 8];
                    x[..width].copy_from_slice(c);
                    if self.big {
                        x[..width].reverse();
                    }
                    match kind {
                        1 => f64::from(x[0] as i8),
                        2 => f64::from(x[0]),
                        3 => f64::from(i16::from_le_bytes([x[0], x[1]])),
                        4 | 17 => f64::from(u16::from_le_bytes([x[0], x[1]])),
                        5 => f64::from(i32::from_le_bytes([x[0], x[1], x[2], x[3]])),
                        6 | 18 => f64::from(u32::from_le_bytes([x[0], x[1], x[2], x[3]])),
                        7 => f64::from(f32::from_le_bytes([x[0], x[1], x[2], x[3]])),
                        9 => f64::from_le_bytes(x),
                        12 => i64::from_le_bytes(x) as f64,
                        _ => u64::from_le_bytes(x) as f64,
                    }
                })
                .collect(),
        )
    }

    /// The element at `at`: its type, data and where the next one starts.
    fn element(self, b: &[u8], at: usize) -> Option<(u32, &[u8], usize)> {
        let t = self.u32(b, at)?;
        if t >> 16 != 0 {
            let n = (t >> 16) as usize;
            if n > 4 {
                return None;
            }
            return Some((t & 0xFFFF, b.get(at + 4..at + 4 + n)?, at + 8));
        }
        let n = self.u32(b, at + 4)? as usize;
        let data = b.get(at + 8..at.checked_add(8)?.checked_add(n)?)?;
        let next = at + 8 + if t == MI_COMPRESSED { n } else { n.div_ceil(8) * 8 };
        Some((t, data, next))
    }
}

/// A variable's columns: its name and the values of each matrix column.
type Variable = (String, Vec<Vec<f64>>);

/// Reads a `miMATRIX` element's data; `Err` holds why the variable is left out.
fn matrix(o: Order, data: &[u8]) -> Result<Variable, String> {
    let bad = || "a matrix element ends early".to_string();
    let (_, flags, at) = o.element(data, 0).ok_or_else(bad)?;
    let f0 = o.u32(flags, 0).ok_or_else(bad)?;
    let class = f0 & 0xFF;
    let (_, dims_raw, at) = o.element(data, at).ok_or_else(bad)?;
    let dims: Vec<usize> = o.numbers(5, dims_raw).ok_or_else(bad)?.iter().map(|d| *d as usize).collect();
    let (_, name_raw, at) = o.element(data, at).ok_or_else(bad)?;
    let name = String::from_utf8_lossy(name_raw).trim_end_matches('\0').to_string();
    let what = match class {
        1 => Some("a cell array"),
        2 => Some("a structure"),
        3 => Some("an object"),
        5 => Some("a sparse array"),
        4 | 6..=15 => None,
        _ => Some("of an unknown class"),
    };
    if let Some(what) = what {
        return Err(format!("{name} is {what}"));
    }
    if dims.len() > 2 && dims[2..].iter().product::<usize>() > 1 {
        let d: Vec<String> = dims.iter().map(usize::to_string).collect();
        return Err(format!("{name} has {} dimensions ({})", dims.len(), d.join(" x ")));
    }
    let rows = dims.first().copied().unwrap_or(0);
    let cols = dims.get(1).copied().unwrap_or(1);
    if rows.saturating_mul(cols) > MAX_VALUES {
        return Err(format!("{name} has {rows} x {cols} values"));
    }
    let (kind, real, _) = o.element(data, at).ok_or_else(bad)?;
    let values = o.numbers(kind, real).ok_or_else(|| format!("{name} has data type {kind}"))?;
    if values.len() < rows * cols {
        return Err(format!("{name} holds {} values for {rows} x {cols}", values.len()));
    }
    let columns = (0..cols).map(|j| values[j * rows..(j + 1) * rows].to_vec()).collect();
    Ok((name, columns))
}

/// Reads the bytes of a MAT-file; `source` is its path.
pub fn read_matlab(bytes: &[u8], source: &str) -> Result<MatlabImport, IoError> {
    let file_name =
        Path::new(source).file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if bytes.len() >= 520 && bytes.starts_with(b"MATLAB 7.3") && bytes[512..].starts_with(b"\x89HDF") {
        return Err(fail("this is a MATLAB 7.3 file (HDF5 inside); levels 5 to 7.x are read".into()));
    }
    if !looks_like_mat(bytes) {
        return Err(fail("this is not a level 5 MAT-file (no MATLAB header); level 4 files are not read".into()));
    }
    let o = Order { big: &bytes[126..128] == b"MI" };
    let header = String::from_utf8_lossy(&bytes[..116]).trim_end_matches(['\0', ' ']).to_string();
    let mut warnings = Vec::new();
    let mut variables: Vec<Variable> = Vec::new();
    let mut at = 128;
    while at + 8 <= bytes.len() {
        let Some((kind, data, next)) = o.element(bytes, at) else {
            warnings.push(format!("the file ends inside an element at byte {at}"));
            break;
        };
        let inflated;
        let (kind, data) = if kind == MI_COMPRESSED {
            let mut out = Vec::new();
            let z = flate2::read::ZlibDecoder::new(data);
            if let Err(e) = z.take(MAX_INFLATED).read_to_end(&mut out) {
                warnings.push(format!("a compressed element at byte {at} cannot be read: {e}"));
                at = next;
                continue;
            }
            inflated = out;
            match o.element(&inflated, 0) {
                Some((k, d, _)) => (k, d),
                None => {
                    warnings.push(format!("a compressed element at byte {at} is empty"));
                    at = next;
                    continue;
                }
            }
        } else {
            (kind, data)
        };
        if kind == MI_MATRIX {
            match matrix(o, data) {
                Ok(v) if v.1.iter().all(Vec::is_empty) || v.1.is_empty() => {}
                Ok(v) => variables.push(v),
                Err(e) => warnings.push(format!("not imported: {e}")),
            }
        }
        at = next;
    }
    let mut sheet = Worksheet::new("Sheet1");
    for (name, columns) in &variables {
        for (j, values) in columns.iter().enumerate() {
            let at = sheet.columns.len();
            let designation = if at == 0 { Designation::X } else { Designation::Y };
            let mut col = Column::new(
                ColumnId(at as u64 + 1),
                default_short_name(at),
                designation,
                ColumnData::numeric(values.clone()),
            );
            col.long_name = format!("{name} {}", j + 1);
            sheet.columns.push(col);
        }
    }
    if sheet.columns.is_empty() {
        return Err(fail("the file has no numeric or character arrays to import".into()));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "matlab"));
    Ok(MatlabImport { workbook, variables: variables.into_iter().map(|v| v.0).collect(), header, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn header(big: bool) -> Vec<u8> {
        let mut h = b"MATLAB 5.0 MAT-file, made by hand".to_vec();
        h.resize(116, b' ');
        h.extend([0u8; 8]);
        if big {
            h.extend([0x01, 0x00]);
            h.extend(b"MI");
        } else {
            h.extend([0x00, 0x01]);
            h.extend(b"IM");
        }
        h
    }

    /// A data element, padded to 8 bytes.
    fn el(kind: u32, data: &[u8]) -> Vec<u8> {
        let mut out = kind.to_le_bytes().to_vec();
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        while !out.len().is_multiple_of(8) {
            out.push(0);
        }
        out
    }

    /// A matrix element of a class, flags, dimensions, name and real part (type and bytes).
    fn mat(class: u32, flags: u32, dims: &[i32], name: &str, kind: u32, real: &[u8]) -> Vec<u8> {
        let mut body = el(6, &[(class | flags).to_le_bytes(), 0u32.to_le_bytes()].concat());
        body.extend(el(5, &dims.iter().flat_map(|d| d.to_le_bytes()).collect::<Vec<u8>>()));
        body.extend(el(1, name.as_bytes()));
        body.extend(el(kind, real));
        el(MI_MATRIX, &body)
    }

    fn compressed(element: &[u8]) -> Vec<u8> {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(element).unwrap();
        let data = z.finish().unwrap();
        let mut out = MI_COMPRESSED.to_le_bytes().to_vec();
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    fn f64s(v: &[f64]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn values(r: &MatlabImport, c: usize) -> Vec<f64> {
        r.workbook.sheets[0].columns[c].numeric().unwrap().to_vec()
    }

    fn names(r: &MatlabImport) -> Vec<&str> {
        r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect()
    }

    #[test]
    fn a_row_and_a_column_as_origin_laid_them_out() {
        // Origin 2016 gave a.mat (t 1 x 3, y 3 x 1) as t 1, t 2, t 3 of one row and y 1 of three rows, t 1 the X.
        let mut b = header(false);
        b.extend(mat(6, 0, &[1, 3], "t", 9, &f64s(&[1.0, 2.0, 3.0])));
        b.extend(mat(6, 0, &[3, 1], "y", 9, &f64s(&[0.5, 1.5, -2.0])));
        assert!(looks_like_mat(&b));
        let r = read_matlab(&b, "a.mat").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "Sheet1");
        assert!(r.workbook.long_name.is_empty());
        assert_eq!(names(&r), ["t 1", "t 2", "t 3", "y 1"]);
        assert_eq!(values(&r, 2), [3.0]);
        assert_eq!(values(&r, 3), [0.5, 1.5, -2.0]);
        assert_eq!(s.columns[0].designation, Designation::X);
        assert!(s.columns[1..].iter().all(|c| c.designation == Designation::Y));
        assert_eq!(r.variables, ["t", "y"]);
        assert!(r.header.starts_with("MATLAB 5.0"));
    }

    #[test]
    fn compressed_integers_scalars_text_and_complex() {
        // As Origin read b.mat and c.mat: m (int16 2 x 3) as m 1..m 3, s as s 1, name 'abc' as codes 97 98 99,
        // a complex z as its real part.
        let mut b = header(false);
        let m: Vec<u8> = [1i16, 4, 2, 5, 3, 6].iter().flat_map(|v| v.to_le_bytes()).collect();
        b.extend(compressed(&mat(10, 0, &[2, 3], "m", 3, &m)));
        b.extend(compressed(&mat(6, 0, &[1, 1], "s", 9, &f64s(&[7.5]))));
        b.extend(compressed(&mat(4, 0, &[1, 3], "name", 16, b"abc")));
        let mut z = mat(6, 0x800, &[1, 2], "z", 9, &f64s(&[1.0, 3.0]));
        // The imaginary part follows the real one inside the matrix element.
        let imag = el(9, &f64s(&[2.0, -1.0]));
        let body_len = z.len() - 8 + imag.len();
        z.extend(imag);
        z[4..8].copy_from_slice(&(body_len as u32).to_le_bytes());
        b.extend(z);
        let r = read_matlab(&b, "b.mat").unwrap();
        assert_eq!(names(&r), ["m 1", "m 2", "m 3", "s 1", "name 1", "name 2", "name 3", "z 1", "z 2"]);
        assert_eq!(values(&r, 0), [1.0, 4.0]);
        assert_eq!(values(&r, 2), [3.0, 6.0]);
        assert_eq!(values(&r, 3), [7.5]);
        assert_eq!(values(&r, 6), [99.0]);
        assert_eq!(values(&r, 8), [3.0]);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn big_endian_small_elements_and_left_out_variables() {
        // A big-endian file whose name is a small element (4 bytes or fewer packed with the tag).
        let mut b = header(true);
        let be = |x: u32| x.to_be_bytes();
        let mut body = Vec::new();
        body.extend(be(6));
        body.extend(be(8));
        body.extend(be(13));
        body.extend(be(0));
        body.extend(be(5));
        body.extend(be(8));
        body.extend(2i32.to_be_bytes());
        body.extend(1i32.to_be_bytes());
        body.extend(be((1 << 16) | 1));
        body.extend(b"u\0\0\0");
        body.extend(be(6));
        body.extend(be(8));
        body.extend(70000u32.to_be_bytes());
        body.extend(3u32.to_be_bytes());
        b.extend(be(MI_MATRIX));
        b.extend(be(body.len() as u32));
        b.extend(body);
        let r = read_matlab(&b, "be.mat").unwrap();
        assert_eq!(names(&r), ["u 1"]);
        assert_eq!(values(&r, 0), [70000.0, 3.0]);
        // A cell array and a 3-D array are left out with a warning.
        let mut b = header(false);
        b.extend(mat(1, 0, &[1, 1], "c", 9, &[]));
        b.extend(mat(6, 0, &[1, 1, 2], "d3", 9, &f64s(&[1.0, 2.0])));
        b.extend(mat(6, 0, &[1, 1], "ok", 9, &f64s(&[5.0])));
        let r = read_matlab(&b, "mixed.mat").unwrap();
        assert_eq!(names(&r), ["ok 1"]);
        assert!(r.warnings.iter().any(|w| w.contains("c is a cell array")), "{:?}", r.warnings);
        assert!(r.warnings.iter().any(|w| w.contains("d3 has 3 dimensions (1 x 1 x 2)")), "{:?}", r.warnings);
    }

    #[test]
    fn files_that_are_not_read_say_why() {
        let mut v73 = b"MATLAB 7.3 MAT-file".to_vec();
        v73.resize(512, b' ');
        v73.extend(b"\x89HDF\r\n\x1a\n");
        assert!(read_matlab(&v73, "new.mat").unwrap_err().to_string().contains("7.3"));
        assert!(read_matlab(&[0u8; 200], "v4.mat").unwrap_err().to_string().contains("level 4"));
        let mut b = header(false);
        b.extend(mat(1, 0, &[1, 1], "c", 9, &[]));
        assert!(read_matlab(&b, "cells.mat").unwrap_err().to_string().contains("no numeric"));
    }
}
