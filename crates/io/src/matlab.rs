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
//! arrays, structures, objects, sparse arrays and arrays of more than two dimensions are left out with a warning.
//! Level 4 files (`save -v4`, Octave, scipy's `format='4'`; T653) are read as well: a 20-byte header per matrix (the
//! type `MOPTT`, rows, columns, the imaginary flag and the name's length, in the file's byte order), the name and the
//! numbers column by column, then the imaginary part when the flag is set (skipped); a sparse matrix is its triplets
//! (1-based row, column and value, the last row giving the size) laid out dense. MATLAB 7.3 files (HDF5 after the 128-byte header and a user block) are read through
//! [`crate::hdf5::format`] (T667): each dataset of the root group whose `MATLAB_class` is numeric, `logical` or
//! `char` is a variable, its HDF5 dimensions reversed (a MATLAB r x c array is stored as c rows of r values), in name
//! order, laid out as above.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::io::Read;
use std::path::Path;

/// The most values read per variable, and the most bytes a compressed element may grow to.
const MAX_VALUES: usize = 50_000_000;
const MAX_INFLATED: u64 = 2_000_000_000;
/// The most columns a level 4 file gives in all (T653): a sparse matrix of one row and 32000 columns costs about 50
/// bytes of file, so the columns and values of all the matrices are counted together.
const MAX_COLUMNS4: usize = 100_000;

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

/// The most fields read from one structure array (elements times fields) and the deepest nesting.
const MAX_FIELDS: usize = 10_000;
const MAX_DEPTH: usize = 8;

/// Reads a `miMATRIX` element's data: the variable's arrays, a structure's fields as `name.field` (`name(k).field`
/// in a structure array; T695), a cell array's elements as `name(i,j)` (T701). Arrays left out are named in
/// `warnings`.
fn arrays(o: Order, data: &[u8], name: Option<&str>, depth: usize, warnings: &mut Vec<String>) -> Vec<Variable> {
    let found = match structure(o, data, name, depth, warnings) {
        Ok(Some(fields)) => return fields,
        Ok(None) => match cell(o, data, name, depth, warnings) {
            Ok(Some(elements)) => return elements,
            Ok(None) => matrix(o, data, name).map(|v| vec![v]),
            Err(e) => Err(e),
        },
        Err(e) => Err(e),
    };
    found.unwrap_or_else(|e| {
        warnings.push(format!("not imported: {e}"));
        Vec::new()
    })
}

/// A cell array's elements in MATLAB's (column-major) order, each named by its index as Origin 2016's hierarchical
/// import names it (`c(1,2)`, measured T701; its plain import skips cell arrays); `None` when the array is not one.
fn cell(
    o: Order,
    data: &[u8],
    name: Option<&str>,
    depth: usize,
    warnings: &mut Vec<String>,
) -> Result<Option<Vec<Variable>>, String> {
    let bad = || "a cell array element ends early".to_string();
    let (_, flags, at) = o.element(data, 0).ok_or_else(bad)?;
    if o.u32(flags, 0).ok_or_else(bad)? & 0xFF != 1 {
        return Ok(None);
    }
    let (_, dims_raw, at) = o.element(data, at).ok_or_else(bad)?;
    let dims: Vec<usize> = o.numbers(5, dims_raw).ok_or_else(bad)?.iter().map(|d| *d as usize).collect();
    let (_, name_raw, mut at) = o.element(data, at).ok_or_else(bad)?;
    let own = String::from_utf8_lossy(name_raw).trim_end_matches('\0').to_string();
    let name = name.map_or(own, str::to_string);
    if depth >= MAX_DEPTH {
        return Err(format!("{name} nests cell arrays too deeply"));
    }
    let count = dims.iter().try_fold(1usize, |n, &d| n.checked_mul(d)).ok_or_else(bad)?;
    if count > MAX_FIELDS {
        return Err(format!("{name} has {count} cells"));
    }
    let rows = dims.first().copied().unwrap_or(1).max(1);
    let mut out = Vec::new();
    for k in 0..count {
        let (kind, sub, next) = o.element(data, at).ok_or_else(bad)?;
        at = next;
        if kind != MI_MATRIX {
            return Err(format!("{name} holds a cell that is not an array"));
        }
        let full = format!("{name}({},{})", k % rows + 1, k / rows + 1);
        out.extend(arrays(o, sub, Some(&full), depth + 1, warnings));
    }
    Ok(Some(out))
}

/// A structure's fields, in field order for each element (Origin 2016 skips structures in its plain import and reads
/// them in its hierarchical one, a field named "Data1.aa", measured); `None` when the array is not a structure.
fn structure(
    o: Order,
    data: &[u8],
    name: Option<&str>,
    depth: usize,
    warnings: &mut Vec<String>,
) -> Result<Option<Vec<Variable>>, String> {
    let bad = || "a structure element ends early".to_string();
    let (_, flags, at) = o.element(data, 0).ok_or_else(bad)?;
    if o.u32(flags, 0).ok_or_else(bad)? & 0xFF != 2 {
        return Ok(None);
    }
    let (_, dims_raw, at) = o.element(data, at).ok_or_else(bad)?;
    let dims: Vec<usize> = o.numbers(5, dims_raw).ok_or_else(bad)?.iter().map(|d| *d as usize).collect();
    let (_, name_raw, at) = o.element(data, at).ok_or_else(bad)?;
    let own = String::from_utf8_lossy(name_raw).trim_end_matches('\0').to_string();
    let name = name.map_or(own, str::to_string);
    if depth >= MAX_DEPTH {
        return Err(format!("{name} nests structures too deeply"));
    }
    let (_, width_raw, at) = o.element(data, at).ok_or_else(bad)?;
    let width = o.numbers(5, width_raw).and_then(|v| v.first().copied()).ok_or_else(bad)?.max(0.0) as usize;
    let (_, names_raw, mut at) = o.element(data, at).ok_or_else(bad)?;
    let fields: Vec<String> = if width == 0 {
        Vec::new()
    } else {
        names_raw.chunks(width).map(|c| String::from_utf8_lossy(c).trim_end_matches('\0').to_string()).collect()
    };
    let count = dims.iter().try_fold(1usize, |n, &d| n.checked_mul(d)).ok_or_else(bad)?;
    if count.saturating_mul(fields.len()) > MAX_FIELDS {
        return Err(format!("{name} has {count} elements of {} fields", fields.len()));
    }
    let mut out = Vec::new();
    for k in 0..count {
        for field in &fields {
            let (kind, sub, next) = o.element(data, at).ok_or_else(bad)?;
            at = next;
            if kind != MI_MATRIX {
                return Err(format!("{name}.{field} is not an array"));
            }
            let full = if count == 1 { format!("{name}.{field}") } else { format!("{name}({}).{field}", k + 1) };
            out.extend(arrays(o, sub, Some(&full), depth + 1, warnings));
        }
    }
    Ok(Some(out))
}

/// Reads a numeric `miMATRIX` element's data, named `name` when given; `Err` holds why it is left out.
fn matrix(o: Order, data: &[u8], name: Option<&str>) -> Result<Variable, String> {
    let bad = || "a matrix element ends early".to_string();
    let (_, flags, at) = o.element(data, 0).ok_or_else(bad)?;
    let f0 = o.u32(flags, 0).ok_or_else(bad)?;
    let class = f0 & 0xFF;
    let (_, dims_raw, at) = o.element(data, at).ok_or_else(bad)?;
    let dims: Vec<usize> = o.numbers(5, dims_raw).ok_or_else(bad)?.iter().map(|d| *d as usize).collect();
    let (_, name_raw, at) = o.element(data, at).ok_or_else(bad)?;
    let own = String::from_utf8_lossy(name_raw).trim_end_matches('\0').to_string();
    let name = name.map_or(own, str::to_string);
    let what = match class {
        1 => Some("a cell array"),
        2 => Some("a structure"),
        3 => Some("an object"),
        4..=15 => None,
        _ => Some("of an unknown class"),
    };
    if let Some(what) = what {
        return Err(format!("{name} is {what}"));
    }
    // More than two dimensions unless the extra ones are all 1 (a product could overflow on a damaged file).
    if dims.len() > 2 && !dims[2..].contains(&0) && dims[2..].iter().any(|&d| d > 1) {
        let d: Vec<String> = dims.iter().map(usize::to_string).collect();
        return Err(format!("{name} has {} dimensions ({})", dims.len(), d.join(" x ")));
    }
    let rows = dims.first().copied().unwrap_or(0);
    let cols = dims.get(1).copied().unwrap_or(1);
    if rows.saturating_mul(cols) > MAX_VALUES {
        return Err(format!("{name} has {rows} x {cols} values"));
    }
    if class == 5 {
        return sparse(o, data, at, name, rows, cols);
    }
    let (kind, real, _) = o.element(data, at).ok_or_else(bad)?;
    let values = o.numbers(kind, real).ok_or_else(|| format!("{name} has data type {kind}"))?;
    if values.len() < rows * cols {
        return Err(format!("{name} holds {} values for {rows} x {cols}", values.len()));
    }
    let columns = (0..cols).map(|j| values[j * rows..(j + 1) * rows].to_vec()).collect();
    Ok((name, columns))
}

/// A sparse array (compressed columns: row indices, column starts, then the nonzero values; the real part of a complex
/// one) laid out dense, the other cells 0, as Origin 2016's plain import gives it (`S 1`, `S 2` ..., measured T707).
fn sparse(o: Order, data: &[u8], at: usize, name: String, rows: usize, cols: usize) -> Result<Variable, String> {
    let bad = || format!("{name}: a sparse array element ends early");
    let (_, ir_raw, at) = o.element(data, at).ok_or_else(bad)?;
    let (_, jc_raw, at) = o.element(data, at).ok_or_else(bad)?;
    let (kind, pr_raw, _) = o.element(data, at).ok_or_else(bad)?;
    let ir = o.numbers(5, ir_raw).ok_or_else(bad)?;
    let jc = o.numbers(5, jc_raw).ok_or_else(bad)?;
    let pr = o.numbers(kind, pr_raw).ok_or_else(|| format!("{name} has data type {kind}"))?;
    let mut columns = vec![vec![0.0; rows]; cols];
    for (j, column) in columns.iter_mut().enumerate() {
        let (Some(&from), Some(&to)) = (jc.get(j), jc.get(j + 1)) else { break };
        for k in (from.max(0.0) as usize)..(to.max(0.0) as usize).min(ir.len()).min(pr.len()) {
            if let Some(cell) = column.get_mut(ir[k].max(0.0) as usize) {
                *cell = pr[k];
            }
        }
    }
    Ok((name, columns))
}

/// Reads the bytes of a MAT-file; `source` is its path.
pub fn read_matlab(bytes: &[u8], source: &str) -> Result<MatlabImport, IoError> {
    let file_name =
        Path::new(source).file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if bytes.len() >= 520 && bytes.starts_with(b"MATLAB 7.3") && bytes[512..].starts_with(b"\x89HDF") {
        return read_matlab73(bytes, source, &fail);
    }
    if !looks_like_mat(bytes) {
        let Some((variables, warnings)) = level4(bytes) else {
            return Err(fail("this is neither a level 4 nor a level 5 MAT-file (no MATLAB header)".into()));
        };
        return finish(variables, "Level 4 MAT-file".to_string(), warnings, source, &fail);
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
            let found = arrays(o, data, None, 0, &mut warnings);
            variables.extend(found.into_iter().filter(|v| !(v.1.is_empty() || v.1.iter().all(Vec::is_empty))));
        }
        at = next;
    }
    finish(variables, header, warnings, source, &fail)
}

/// The workbook of the variables read from a MAT-file (Origin's layout, see [`sheet`]).
fn finish(
    variables: Vec<Variable>,
    header: String,
    warnings: Vec<String>,
    source: &str,
    fail: &dyn Fn(String) -> IoError,
) -> Result<MatlabImport, IoError> {
    let sheet = sheet(&variables);
    if sheet.columns.is_empty() {
        // The reason comes with the warning: a file cut or refused in its only matrix says so (as MAT-file 7.3 does).
        let why = "the file has no numeric or character arrays to import";
        return Err(match warnings.first() {
            Some(first) => fail(format!("{why} ({first})")),
            None => fail(why.into()),
        });
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "matlab"));
    Ok(MatlabImport { workbook, variables: variables.into_iter().map(|v| v.0).collect(), header, warnings })
}

/// A level 4 matrix's header: the precision P (0 double, 1 single, 2 int32, 3 int16, 4 uint16, 5 uint8), the kind T
/// (0 numbers, 1 text, 2 sparse), rows, columns, whether an imaginary part follows, and the name's length with its NUL.
struct Header4 {
    precision: u32,
    kind: u32,
    rows: usize,
    cols: usize,
    imag: bool,
    name_len: usize,
}

/// The 20-byte level 4 header at `at` in the byte order `big`; `None` unless it is one of that order.
fn header4(bytes: &[u8], at: usize, big: bool) -> Option<Header4> {
    let int = |k: usize| -> Option<i32> {
        let x: [u8; 4] = bytes.get(at + 4 * k..at + 4 * k + 4)?.try_into().ok()?;
        Some(if big { i32::from_be_bytes(x) } else { i32::from_le_bytes(x) })
    };
    let ty = int(0)?;
    // MOPTT: M 0 (little-endian) or 1 (big-endian) as the byte order, O 0, P 0 to 5, T 0 to 2.
    if !(0..=4052).contains(&ty) || ty / 1000 != i32::from(big) || ty / 100 % 10 != 0 {
        return None;
    }
    let (precision, kind) = ((ty / 10 % 10) as u32, (ty % 10) as u32);
    if precision > 5 || kind > 2 {
        return None;
    }
    let (rows, cols, imag, name_len) = (int(1)?, int(2)?, int(3)?, int(4)?);
    if rows < 0 || cols < 0 || !matches!(imag, 0 | 1) || !(1..=256).contains(&name_len) {
        return None;
    }
    Some(Header4 {
        precision,
        kind,
        rows: rows as usize,
        cols: cols as usize,
        imag: imag == 1,
        name_len: name_len as usize,
    })
}

/// The bytes per number of a level 4 precision, and the [`Order::numbers`] kind that reads it.
fn precision4(precision: u32) -> (usize, u32) {
    match precision {
        0 => (8, 9),
        1 => (4, 7),
        2 => (4, 5),
        3 => (2, 3),
        4 => (2, 4),
        _ => (1, 2),
    }
}

/// The variables of a level 4 MAT-file (T653). The byte order is that of the first type, read little-endian: when it
/// is not in 0 to 4052, the file is big-endian. `None` when the first header is not a level 4 header; a later header
/// or matrix that does not fit ends the reading, with a warning, after the matrices before it.
fn level4(bytes: &[u8]) -> Option<(Vec<Variable>, Vec<String>)> {
    let first = i32::from_le_bytes(bytes.get(0..4)?.try_into().ok()?);
    let big = !(0..=4052).contains(&first);
    let o = Order { big };
    let mut variables: Vec<Variable> = Vec::new();
    let mut warnings = Vec::new();
    // The values and columns of the matrices read so far.
    let (mut cells, mut columns) = (0usize, 0usize);
    let mut at = 0;
    while at < bytes.len() {
        // A header cut short is the end of the file too; a first header that is not one is not a level 4 file.
        let Some(h) = header4(bytes, at, big) else {
            if at == 0 {
                return None;
            }
            warnings.push(format!("the file ends inside a matrix at byte {at}; the matrices before it are read"));
            break;
        };
        let name_at = at + 20;
        let Some(name_raw) = bytes.get(name_at..name_at + h.name_len) else {
            warnings.push(format!("the file ends inside a matrix at byte {at}; the matrices before it are read"));
            break;
        };
        let name = String::from_utf8_lossy(name_raw.split(|&b| b == 0).next().unwrap_or_default()).to_string();
        let (width, kind) = precision4(h.precision);
        let Some(count) = h.rows.checked_mul(h.cols).filter(|&n| n <= MAX_VALUES) else {
            warnings.push(format!("{name} has {} x {} values; the rest of the file is not read", h.rows, h.cols));
            break;
        };
        let data_at = name_at + h.name_len;
        let data_len = count * width;
        let next = data_at + data_len + if h.imag { data_len } else { 0 };
        let Some(values) = bytes.get(data_at..data_at + data_len).and_then(|real| o.numbers(kind, real)) else {
            warnings.push(format!("the file ends inside {name} at byte {at}; the matrices before it are read"));
            break;
        };
        if next > bytes.len() {
            warnings.push(format!("the file ends inside {name} at byte {at}; the matrices before it are read"));
            break;
        }
        if h.kind == 2 {
            match sparse4(&values, h.rows, h.cols, (cells, columns)) {
                Ok(dense) => {
                    cells += dense.iter().map(Vec::len).sum::<usize>();
                    columns += dense.len();
                    variables.push((name, dense));
                }
                Err(why) => warnings.push(format!("{name} is a sparse matrix that is not read: {why}")),
            }
        } else if h.rows > 0 && h.cols > 0 {
            if cells.saturating_add(values.len()) > MAX_VALUES || columns.saturating_add(h.cols) > MAX_COLUMNS4 {
                warnings.push(format!(
                    "{name} is not read: the file would hold more than {MAX_VALUES} values or {MAX_COLUMNS4} columns"
                ));
            } else {
                // Numbers, and text as its character codes, column by column.
                cells += values.len();
                columns += h.cols;
                variables.push((name, values.chunks(h.rows).map(<[f64]>::to_vec).collect()));
            }
        }
        at = next;
    }
    Some((variables, warnings))
}

/// A level 4 sparse matrix: its triplets, a k x 3 matrix of 1-based row, column and value whose last row is (rows,
/// columns, 0), laid out dense with zeros. `values` is the k x `cols` matrix, column by column. `used` are the cells and
/// columns of the matrices read before it: the sparse one is refused when it would pass the limits (T653).
fn sparse4(values: &[f64], k: usize, cols: usize, used: (usize, usize)) -> Result<Vec<Vec<f64>>, String> {
    if cols < 3 {
        return Err(format!("it has {cols} columns, not 3"));
    }
    if k == 0 {
        return Err("it has no rows".to_string());
    }
    let (m, n) = (values[k - 1], values[2 * k - 1]);
    if !(m.is_finite() && n.is_finite() && m >= 0.0 && n >= 0.0) {
        return Err("its size is damaged".to_string());
    }
    let (m, n) = (m as usize, n as usize);
    if m > MAX_VALUES || n > 32_000 || m.saturating_mul(n) > MAX_VALUES {
        return Err(format!("it is {m} x {n}"));
    }
    if used.0.saturating_add(m * n) > MAX_VALUES || used.1.saturating_add(n) > MAX_COLUMNS4 {
        return Err(format!("it would take the file past {MAX_VALUES} values or {MAX_COLUMNS4} columns"));
    }
    let mut columns = vec![vec![0.0; m]; n];
    for r in 0..k - 1 {
        let (row, col, v) = (values[r] as usize, values[k + r] as usize, values[2 * k + r]);
        if (1..=m).contains(&row) && (1..=n).contains(&col) {
            columns[col - 1][row - 1] = v;
        }
    }
    Ok(columns)
}

/// Lays out variables (name, columns) as Origin did for level 5 files: a column per matrix column, the first X.
fn sheet(variables: &[(String, Vec<Vec<f64>>)]) -> Worksheet {
    let mut sheet = Worksheet::new("Sheet1");
    for (name, columns) in variables {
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
    sheet
}

/// A MATLAB 7.3 file: the root group's datasets with a numeric, logical or char `MATLAB_class`.
fn read_matlab73(bytes: &[u8], source: &str, fail: &dyn Fn(String) -> IoError) -> Result<MatlabImport, IoError> {
    use crate::hdf5::format::File;
    let header = String::from_utf8_lossy(&bytes[..116]).trim_end_matches(['\0', ' ']).to_string();
    let (file, root) = File::open(bytes).map_err(|e| fail(format!("this MATLAB 7.3 file could not be read: {e}")))?;
    let mut warnings = Vec::new();
    let mut variables: Vec<(String, Vec<Vec<f64>>)> = Vec::new();
    let links = file.group_links(root).map_err(fail)?;
    variables73(&file, links, "", 0, true, &mut variables, &mut warnings);
    let sheet = sheet(&variables);
    if sheet.columns.is_empty() {
        let why = warnings.first().cloned().unwrap_or_else(|| "the file has no numeric or character arrays".into());
        return Err(fail(why));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "matlab"));
    Ok(MatlabImport { workbook, variables: variables.into_iter().map(|v| v.0).collect(), header, warnings })
}

/// The variables of a MATLAB 7.3 group's links (sorted by name when `sort`; a cell array's elements keep MATLAB's
/// order), named `prefix` + the link's name.
fn variables73(
    file: &crate::hdf5::format::File,
    mut links: Vec<crate::hdf5::format::Link>,
    prefix: &str,
    depth: usize,
    sort: bool,
    variables: &mut Vec<Variable>,
    warnings: &mut Vec<String>,
) {
    use crate::hdf5::format::Values;
    if sort {
        links.sort_by(|a, b| a.name.cmp(&b.name));
    }
    for link in links.into_iter().filter(|l| !l.name.starts_with('#')) {
        let name = format!("{prefix}{}", link.name);
        let d = match file.dataset_at(link.addr, &name) {
            Ok(Some(d)) => d,
            Ok(None) => {
                // A group: a structure's fields (MATLAB_class "struct") as name.field, as level 5 structures (T701).
                let attrs = file.object_attributes(link.addr).unwrap_or_default();
                let class = attrs.iter().find(|(k, _)| k == "MATLAB_class").map_or("", |(_, v)| v.as_str());
                match (class, file.group_links(link.addr)) {
                    ("struct", Ok(fields)) if depth < MAX_DEPTH => {
                        variables73(file, fields, &format!("{name}."), depth + 1, true, variables, warnings);
                    }
                    _ => warnings.push(format!("not imported: {name} is a structure or object")),
                }
                continue;
            }
            Err(e) => {
                warnings.push(format!("not imported: {name}: {e}"));
                continue;
            }
        };
        let class = d.attrs.iter().find(|(k, _)| k == "MATLAB_class").map_or("", |(_, v)| v.as_str());
        // A cell array: references (into #refs#) to its elements, each named by its index, `c(1,2)`, as Origin
        // 2016's hierarchical import names them (measured T707); HDF5 [c, r] is MATLAB's r x c, column-major.
        if class == "cell" && matches!(d.dtype, crate::hdf5::format::Dtype::Ref(_)) && depth < MAX_DEPTH {
            let Values::Numbers(refs) = &d.values else { continue };
            let rows = match d.dims.as_slice() {
                [_, r] => (*r).max(1),
                _ => 1,
            };
            let elements = refs
                .iter()
                .enumerate()
                .map(|(k, &addr)| crate::hdf5::format::Link {
                    name: format!("{name}({},{})", k % rows + 1, k / rows + 1),
                    addr: addr as u64,
                    order: None,
                })
                .collect();
            variables73(file, elements, "", depth + 1, false, variables, warnings);
            continue;
        }
        let numeric = matches!(
            class,
            "double"
                | "single"
                | "int8"
                | "uint8"
                | "int16"
                | "uint16"
                | "int32"
                | "uint32"
                | "int64"
                | "uint64"
                | "logical"
                | "char"
        );
        if !numeric {
            warnings.push(format!("not imported: {name} is a {} array", if class.is_empty() { "?" } else { class }));
            continue;
        }
        if d.attrs.iter().any(|(k, _)| k == "MATLAB_empty") {
            continue;
        }
        let Values::Numbers(v) = d.values else {
            warnings.push(format!("not imported: {name} has values that are not numbers"));
            continue;
        };
        // HDF5 [c, r] row-major is MATLAB's r x c column-major: column j is the j-th run of r values.
        let (rows, cols) = match d.dims.as_slice() {
            [] => (1, 1),
            [r] => (*r, 1),
            [c, r] => (*r, *c),
            dims => {
                let shown: Vec<String> = dims.iter().rev().map(usize::to_string).collect();
                warnings.push(format!("not imported: {name} has {} dimensions ({})", dims.len(), shown.join(" x ")));
                continue;
            }
        };
        let columns: Vec<Vec<f64>> = (0..cols).map(|j| v[j * rows..((j + 1) * rows).min(v.len())].to_vec()).collect();
        if columns.iter().any(|c| !c.is_empty()) {
            variables.push((name, columns));
        }
    }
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
        // An object and a 3-D array are left out with a warning.
        let mut b = header(false);
        b.extend(mat(3, 0, &[1, 1], "c", 9, &[]));
        b.extend(mat(6, 0, &[1, 1, 2], "d3", 9, &f64s(&[1.0, 2.0])));
        b.extend(mat(6, 0, &[1, 1], "ok", 9, &f64s(&[5.0])));
        let r = read_matlab(&b, "mixed.mat").unwrap();
        assert_eq!(names(&r), ["ok 1"]);
        assert!(r.warnings.iter().any(|w| w.contains("c is an object")), "{:?}", r.warnings);
        assert!(r.warnings.iter().any(|w| w.contains("d3 has 3 dimensions (1 x 1 x 2)")), "{:?}", r.warnings);
    }

    /// A structure element: class 2, dimensions, name, field name width, field names, then each element's fields.
    fn structure(dims: &[i32], name: &str, fields: &[&str], values: &[Vec<u8>]) -> Vec<u8> {
        let mut body = el(6, &[2u32.to_le_bytes(), 0u32.to_le_bytes()].concat());
        body.extend(el(5, &dims.iter().flat_map(|d| d.to_le_bytes()).collect::<Vec<u8>>()));
        body.extend(el(1, name.as_bytes()));
        body.extend(el(5, &32i32.to_le_bytes()));
        let mut names = Vec::new();
        for f in fields {
            let mut n = f.as_bytes().to_vec();
            n.resize(32, 0);
            names.extend(n);
        }
        body.extend(el(1, &names));
        for v in values {
            body.extend(v);
        }
        el(MI_MATRIX, &body)
    }

    #[test]
    fn structures_give_their_fields_named_as_origin() {
        // As Origin 2016's own Matdata_Struct.mat (Data1: aa uint8 1 x 3, bb 3 x 2), which Origin's hierarchical
        // import reads as "Data1.aa" and "Data1.bb" (its plain import skips structures; T695). A nested structure
        // and a structure array name their fields "s.in.x" and "arr(2).v"; an object field is left out.
        let mut b = header(false);
        let aa = mat(9, 0, &[1, 3], "", 2, &[1, 2, 3]);
        let bb = mat(6, 0, &[3, 2], "", 9, &f64s(&[1.0, 2.0, 3.0, 0.1, 0.21, 2.05]));
        b.extend(structure(&[1, 1], "Data1", &["aa", "bb"], &[aa, bb]));
        let inner = structure(&[1, 1], "", &["x"], &[mat(6, 0, &[1, 1], "", 9, &f64s(&[7.0]))]);
        let cell = mat(3, 0, &[1, 1], "", 9, &[]);
        b.extend(structure(&[1, 1], "s", &["in", "c"], &[inner, cell]));
        let v1 = mat(6, 0, &[1, 1], "", 9, &f64s(&[10.0]));
        let v2 = mat(6, 0, &[1, 1], "", 9, &f64s(&[20.0]));
        b.extend(structure(&[1, 2], "arr", &["v"], &[v1, v2]));
        let r = read_matlab(&b, "Matdata_Struct.mat").unwrap();
        assert_eq!(
            names(&r),
            [
                "Data1.aa 1",
                "Data1.aa 2",
                "Data1.aa 3",
                "Data1.bb 1",
                "Data1.bb 2",
                "s.in.x 1",
                "arr(1).v 1",
                "arr(2).v 1"
            ]
        );
        assert_eq!(values(&r, 2), [3.0]);
        assert_eq!(values(&r, 4), [0.1, 0.21, 2.05]);
        assert_eq!(values(&r, 5), [7.0]);
        assert_eq!(values(&r, 7), [20.0]);
        assert!(r.warnings.iter().any(|w| w.contains("s.c is an object")), "{:?}", r.warnings);
    }

    #[test]
    fn cell_arrays_give_their_elements_named_by_index() {
        // As Origin 2016's hierarchical import names them (c(1,1), c(1,2) ...; its plain import skips cell arrays,
        // measured T701): elements in column-major order, nested cells and structures by path.
        let mut b = header(false);
        let e1 = mat(6, 0, &[1, 2], "", 9, &f64s(&[1.0, 2.0]));
        let e2 = mat(6, 0, &[1, 1], "", 9, &f64s(&[3.0]));
        let inner = {
            let mut body = el(6, &[1u32.to_le_bytes(), 0u32.to_le_bytes()].concat());
            body.extend(el(5, &[1i32, 1].iter().flat_map(|d| d.to_le_bytes()).collect::<Vec<u8>>()));
            body.extend(el(1, b""));
            body.extend(mat(6, 0, &[1, 1], "", 9, &f64s(&[42.0])));
            el(MI_MATRIX, &body)
        };
        let mut body = el(6, &[1u32.to_le_bytes(), 0u32.to_le_bytes()].concat());
        body.extend(el(5, &[2i32, 2].iter().flat_map(|d| d.to_le_bytes()).collect::<Vec<u8>>()));
        body.extend(el(1, b"c"));
        // A 2 x 2 cell: (1,1), (2,1), (1,2), (2,2) in the file; (2,2) is empty and gives nothing.
        body.extend(e1);
        body.extend(e2);
        body.extend(inner);
        body.extend(mat(6, 0, &[0, 0], "", 9, &[]));
        b.extend(el(MI_MATRIX, &body));
        let r = read_matlab(&b, "c.mat").unwrap();
        assert_eq!(names(&r), ["c(1,1) 1", "c(1,1) 2", "c(2,1) 1", "c(1,2)(1,1) 1"]);
        assert_eq!(values(&r, 1), [2.0]);
        assert_eq!(values(&r, 3), [42.0]);
    }

    #[test]
    fn a_sparse_array_is_laid_out_dense() {
        // As Origin 2016's plain import (measured T707 on scipy's [[1, 0, 2], [0, 0, 3]]): S 1, S 2, S 3, zeros
        // filled in. Compressed columns: row indices, column starts, nonzero values.
        let mut b = header(false);
        let mut body = el(6, &[5u32.to_le_bytes(), 3u32.to_le_bytes()].concat());
        body.extend(el(5, &[2i32, 3].iter().flat_map(|d| d.to_le_bytes()).collect::<Vec<u8>>()));
        body.extend(el(1, b"S"));
        body.extend(el(5, &[0i32, 0, 1].iter().flat_map(|d| d.to_le_bytes()).collect::<Vec<u8>>()));
        body.extend(el(5, &[0i32, 1, 1, 3].iter().flat_map(|d| d.to_le_bytes()).collect::<Vec<u8>>()));
        body.extend(el(9, &f64s(&[1.0, 2.0, 3.0])));
        b.extend(el(MI_MATRIX, &body));
        let r = read_matlab(&b, "sp.mat").unwrap();
        assert_eq!(names(&r), ["S 1", "S 2", "S 3"]);
        assert_eq!(values(&r, 0), [1.0, 0.0]);
        assert_eq!(values(&r, 1), [0.0, 0.0]);
        assert_eq!(values(&r, 2), [2.0, 3.0]);
    }

    /// A level 4 matrix: its type (MOPTT), rows, columns, name, real numbers and (when given) imaginary numbers, in the
    /// byte order `big` (the numbers are given as their bytes).
    fn v4(big: bool, ty: i32, rows: i32, cols: i32, name: &str, real: &[u8], imag: Option<&[u8]>) -> Vec<u8> {
        let int = |x: i32| if big { x.to_be_bytes() } else { x.to_le_bytes() };
        let mut out = [ty, rows, cols, i32::from(imag.is_some()), name.len() as i32 + 1]
            .iter()
            .flat_map(|&x| int(x))
            .collect::<Vec<u8>>();
        out.extend(name.as_bytes());
        out.push(0);
        out.extend(real);
        out.extend(imag.unwrap_or_default());
        out
    }

    fn i16s(v: &[i16], big: bool) -> Vec<u8> {
        v.iter().flat_map(|x| if big { x.to_be_bytes() } else { x.to_le_bytes() }).collect()
    }

    #[test]
    fn level_4_matrices_lay_out_as_level_5_ones() {
        // x: 3 x 1 doubles; m: 2 x 2 int16 (column by column); both little-endian.
        let mut b = v4(false, 0, 3, 1, "x", &f64s(&[1.5, 2.5, 3.5]), None);
        b.extend(v4(false, 30, 2, 2, "m", &i16s(&[1, 3, 2, 4], false), None));
        let r = read_matlab(&b, "v4.mat").unwrap();
        assert_eq!(names(&r), ["x 1", "m 1", "m 2"]);
        assert_eq!(values(&r, 0), [1.5, 2.5, 3.5]);
        assert_eq!((values(&r, 1), values(&r, 2)), (vec![1.0, 3.0], vec![2.0, 4.0]));
        assert_eq!(r.header, "Level 4 MAT-file");
        // The same file big-endian (type 1000 for doubles, 1030 for int16).
        let mut b = v4(
            true,
            1000,
            3,
            1,
            "x",
            &f64s(&[1.5, 2.5, 3.5])
                .chunks(8)
                .flat_map(|c| c.iter().rev().copied().collect::<Vec<u8>>())
                .collect::<Vec<u8>>(),
            None,
        );
        b.extend(v4(true, 1030, 2, 2, "m", &i16s(&[1, 3, 2, 4], true), None));
        let r = read_matlab(&b, "v4.mat").unwrap();
        assert_eq!(names(&r), ["x 1", "m 1", "m 2"]);
        assert_eq!((values(&r, 0), values(&r, 2)), (vec![1.5, 2.5, 3.5], vec![2.0, 4.0]));
    }

    #[test]
    fn level_4_text_is_character_codes_and_complex_parts_are_skipped() {
        // t: 'abc' as uint8 (type 51) and as doubles (type 1), one row of three columns.
        let mut b = v4(false, 51, 1, 3, "t", b"abc", None);
        b.extend(v4(false, 1, 1, 3, "d", &f64s(&[97.0, 98.0, 99.0]), None));
        let r = read_matlab(&b, "text.mat").unwrap();
        assert_eq!(names(&r), ["t 1", "t 2", "t 3", "d 1", "d 2", "d 3"]);
        assert_eq!(values(&r, 2), [99.0]);
        assert_eq!(values(&r, 3), [97.0]);
        // c: 2 x 1 complex (real 1, 3; imaginary 2, 4) keeps the real part; the matrix after it is read.
        let mut b = v4(false, 0, 2, 1, "c", &f64s(&[1.0, 3.0]), Some(&f64s(&[2.0, 4.0])));
        b.extend(v4(false, 0, 1, 2, "after", &f64s(&[9.0, 10.0]), None));
        let r = read_matlab(&b, "complex.mat").unwrap();
        assert_eq!(names(&r), ["c 1", "after 1", "after 2"]);
        assert_eq!((values(&r, 0), values(&r, 1), values(&r, 2)), (vec![1.0, 3.0], vec![9.0], vec![10.0]));
    }

    #[test]
    fn level_4_sparse_matrices_are_laid_out_dense() {
        // s: 2 x 2 with (2, 1) = 6 and (1, 2) = 5. The triplets are a 3 x 3 matrix (column by column) whose last row
        // is (2, 2, 0): rows [2, 1, 2], columns [1, 2, 2], values [6, 5, 0].
        let triplets = f64s(&[2.0, 1.0, 2.0, 1.0, 2.0, 2.0, 6.0, 5.0, 0.0]);
        let r = read_matlab(&v4(false, 2, 3, 3, "s", &triplets, None), "sparse.mat").unwrap();
        assert_eq!(names(&r), ["s 1", "s 2"]);
        assert_eq!((values(&r, 0), values(&r, 1)), (vec![0.0, 6.0], vec![5.0, 0.0]));
        // A size that is not plausible (a damaged file) is left out with a warning, and nothing is allocated for it.
        let damaged = f64s(&[2.0, 1.0, 1e15, 1.0, 2.0, 0.0, 6.0, 5.0, 0.0]);
        let mut b = v4(false, 2, 3, 3, "s", &damaged, None);
        b.extend(v4(false, 0, 1, 1, "x", &f64s(&[4.0]), None));
        let r = read_matlab(&b, "sparse.mat").unwrap();
        assert_eq!(names(&r), ["x 1"]);
        assert!(r.warnings.iter().any(|w| w.contains("s is a sparse matrix that is not read")), "{:?}", r.warnings);
    }

    #[test]
    fn a_level_4_file_cut_in_a_matrix_keeps_the_matrices_before() {
        let mut b = v4(false, 0, 2, 1, "x", &f64s(&[1.0, 2.0]), None);
        let second = v4(false, 0, 3, 1, "y", &f64s(&[4.0, 5.0, 6.0]), None);
        b.extend(&second[..second.len() - 8]);
        let r = read_matlab(&b, "cut.mat").unwrap();
        assert_eq!(names(&r), ["x 1"]);
        assert!(r.warnings.iter().any(|w| w.contains("ends inside")), "{:?}", r.warnings);
    }

    #[test]
    fn level_4_sparse_matrices_share_one_limit_of_columns() {
        // Four sparse matrices of 1 x 30000 (48 bytes of file each): the fourth would pass the 100000 columns of the file.
        let triplets = f64s(&[1.0, 1.0, 1.0, 30000.0, 5.0, 0.0]);
        let mut b = Vec::new();
        for name in ["a", "b", "c", "d"] {
            b.extend(v4(false, 2, 2, 3, name, &triplets, None));
        }
        let r = read_matlab(&b, "many.mat").unwrap();
        assert_eq!(r.variables, ["a", "b", "c"]);
        assert_eq!(r.workbook.sheets[0].columns.len(), 90_000);
        assert!(r.warnings.iter().any(|w| w.contains("d is a sparse matrix that is not read")), "{:?}", r.warnings);
    }

    #[test]
    fn a_level_4_file_cut_inside_the_next_header_keeps_the_matrices_before() {
        let first = v4(false, 0, 2, 1, "x", &f64s(&[1.0, 2.0]), None);
        let second = v4(false, 0, 1, 1, "m", &f64s(&[4.0]), None);
        for cut in 1..20 {
            let mut b = first.clone();
            b.extend(&second[..cut]);
            let r = read_matlab(&b, "cut.mat").unwrap();
            assert_eq!(names(&r), ["x 1"], "cut at {cut}");
            assert!(r.warnings.iter().any(|w| w.contains("ends inside")), "cut at {cut}: {:?}", r.warnings);
        }
    }

    #[test]
    fn a_level_4_file_cut_in_its_only_matrix_says_why() {
        let full = v4(false, 0, 3, 1, "x", &f64s(&[1.0, 2.0, 3.0]), None);
        let e = read_matlab(&full[..full.len() - 8], "cut.mat").unwrap_err().to_string();
        assert!(e.contains("ends inside"), "{e}");
    }

    #[test]
    fn files_that_are_not_read_say_why() {
        let mut v73 = b"MATLAB 7.3 MAT-file".to_vec();
        v73.resize(512, b' ');
        v73.extend(b"\x89HDF\r\n\x1a\n");
        assert!(read_matlab(&v73, "new.mat").unwrap_err().to_string().contains("MATLAB 7.3"));
        assert!(read_matlab(&[0u8; 200], "v4.mat").unwrap_err().to_string().contains("level 4"));
        let mut b = header(false);
        b.extend(mat(1, 0, &[1, 1], "c", 9, &[]));
        assert!(read_matlab(&b, "cells.mat").unwrap_err().to_string().contains("no numeric"));
    }
}

#[cfg(test)]
mod tests73 {
    use super::*;
    use crate::hdf5::test_writer::{T, W};

    /// A MATLAB 7.3 file: the 512-byte header and user block, then HDF5 with the given root datasets.
    fn mat73(build: impl FnOnce(&mut W) -> Vec<(&'static str, u64)>) -> Vec<u8> {
        let mut w = W::new();
        let children = build(&mut w);
        let root = w.group(children);
        let mut f =
            b"MATLAB 7.3 MAT-file, Platform: GLNXA64, Created on: Tue Dec  8 06:00:00 2026 HDF5 schema 1.00 .".to_vec();
        f.resize(512, b' ');
        f.extend(w.finish_v0(root));
        f
    }

    #[test]
    fn a_73_file_lays_out_as_level_5() {
        // y = [1 2 3; 4 5 6] (2 x 3 double) is stored as HDF5 [3, 2]: 1 4 2 5 3 6; t = 1:3 (1 x 3) as [3, 1];
        // s = 'hi' as uint16 codes; a cell array is left out.
        let f = mat73(|w| {
            let cls = |c: &str| W::attr_text("MATLAB_class", c);
            let y = w.contiguous(T::F8, &[3, 2], &[1.0, 4.0, 2.0, 5.0, 3.0, 6.0], vec![cls("double")]);
            let t = w.contiguous(T::F8, &[3, 1], &[1.0, 2.0, 3.0], vec![cls("double")]);
            let s = w.contiguous(T::I2, &[2, 1], &[104.0, 105.0], vec![cls("char")]);
            let c = w.contiguous(T::F8, &[1, 1], &[0.0], vec![cls("cell")]);
            vec![("y", y), ("t", t), ("s", s), ("c", c)]
        });
        let r = read_matlab(&f, "new.mat").unwrap();
        assert!(r.header.starts_with("MATLAB 7.3 MAT-file"));
        assert_eq!(r.variables, ["s", "t", "y"]);
        let cols = &r.workbook.sheets[0].columns;
        let names: Vec<&str> = cols.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["s 1", "s 2", "t 1", "t 2", "t 3", "y 1", "y 2", "y 3"]);
        assert_eq!(cols[0].designation, Designation::X);
        assert_eq!(cols[0].numeric().unwrap(), [104.0]);
        assert_eq!(cols[4].numeric().unwrap(), [3.0]);
        assert_eq!(cols[5].numeric().unwrap(), [1.0, 4.0]);
        assert_eq!(cols[7].numeric().unwrap(), [3.0, 6.0]);
        assert!(r.warnings.iter().any(|w| w.contains("c is a cell array")), "{:?}", r.warnings);
    }

    #[test]
    fn a_73_cell_array_gives_its_elements() {
        // A cell is a dataset of object references into #refs#, MATLAB_class "cell": elements named c(1,1),
        // c(1,2) as Origin 2016's hierarchical import names them (measured T707), in MATLAB's order.
        let f = mat73(|w| {
            let cls = |c: &str| W::attr_text("MATLAB_class", c);
            let a = w.contiguous(T::F8, &[3, 1], &[1.0, 2.0, 3.0], vec![cls("double")]);
            let b = w.contiguous(T::F8, &[1, 2], &[10.0, 20.0], vec![cls("double")]);
            let refs = w.group(vec![("a", a), ("b", b)]).0;
            let c = w.contiguous(T::Ref, &[2, 1], &[a as f64, b as f64], vec![cls("cell")]);
            vec![("#refs#", refs), ("c", c)]
        });
        let r = read_matlab(&f, "c73.mat").unwrap();
        let cols = &r.workbook.sheets[0].columns;
        let names: Vec<&str> = cols.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["c(1,1) 1", "c(1,1) 2", "c(1,1) 3", "c(1,2) 1"]);
        assert_eq!(cols[3].numeric().unwrap(), [10.0, 20.0]);
    }

    #[test]
    fn a_73_structure_gives_its_fields() {
        // A structure is a group whose MATLAB_class is "struct": its fields named "st.x" as Origin 2016's
        // hierarchical import names them (measured, T701).
        let f = mat73(|w| {
            let cls = |c: &str| W::attr_text("MATLAB_class", c);
            let x = w.contiguous(T::F8, &[3, 1], &[1.0, 2.0, 3.0], vec![cls("double")]);
            let n = w.contiguous(T::F8, &[1, 2], &[10.0, 20.0], vec![cls("double")]);
            let st = w.group_with(vec![("x", x), ("n", n)], vec![cls("struct")]).0;
            let v = w.contiguous(T::F8, &[1, 2], &[5.0, 6.0], vec![cls("double")]);
            vec![("st", st), ("v", v)]
        });
        let r = read_matlab(&f, "s73.mat").unwrap();
        let cols = &r.workbook.sheets[0].columns;
        let names: Vec<&str> = cols.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["st.n 1", "st.x 1", "st.x 2", "st.x 3", "v 1"]);
        assert_eq!(cols[0].numeric().unwrap(), [10.0, 20.0]);
        assert_eq!(cols[3].numeric().unwrap(), [3.0]);
    }
}
