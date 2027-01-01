//! SPSS system files (`.sav`) as workbooks (T659; `docs/spec/import-spss.md`). The layout is the one Origin 2016's
//! SPSS filter (`impSPSS`) gave hand-made files.
//!
//! A file starts with a 176-byte header (`$FL2`, the product, the layout code 2 that also tells the byte order, the
//! case size in 8-byte units, the compression, the case count and the compression bias), then dictionary records
//! (2 a variable and its string continuations, 3 and 4 value labels, 6 documents, 7 extensions) up to the 999
//! terminator, then the cases: 8-byte units of numbers or space-padded text, either as they are or as bytecode (codes
//! 1 to 251 are `code - bias`, 253 an 8-byte unit that follows the block, 254 eight spaces, 255 the system-missing
//! value, 252 the end).
//!
//! A zlib-compressed file (`$FL3`, compression 2, T659) has the same dictionary; its cases are bytecode inside zlib
//! blocks that a trailer lists. The blocks inflate to one stream that is read as the bytecode of an uncompressed-bytecode file.
//!
//! A string longer than 255 bytes is stored as several string variables (segments); extension record 7, subtype 14,
//! gives its true width (T659), and the segments are read as one text column.
//!
//! As Origin: one sheet named after the file, a column per variable in order with the variable's label (not its name)
//! as long name, the first column X and the others Y; string variables are text columns; the system-missing value is
//! an empty cell.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use flate2::read::ZlibDecoder;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

const HEADER: usize = 176;
/// The most cells read.
const MAX_CELLS: usize = 50_000_000;
/// The `layout` of a book (T659) from a file whose very long strings were joined, one column each.
const JOINED: &str = "joined";
/// The `layout` of a book from a file with no very long string. A book without a layout was saved before the joining.
const VARIABLES: &str = "variables";

/// Whether `bytes` start like an SPSS system file (`$FL2`, or `$FL3` when zlib-compressed).
pub fn looks_like_sav(bytes: &[u8]) -> bool {
    bytes.len() >= HEADER && (bytes.starts_with(b"$FL2") || bytes.starts_with(b"$FL3"))
}

/// What an SPSS file gave.
#[derive(Debug, Clone)]
pub struct SavImport {
    pub workbook: Workbook,
    /// The file label, the variables and the cases.
    pub header: Vec<(String, String)>,
    pub warnings: Vec<String>,
}

/// A variable: its name, label and width (0 numeric, else the string's bytes and its 8-byte units).
struct Variable {
    name: String,
    label: String,
    width: usize,
}

impl Variable {
    fn units(&self) -> usize {
        if self.width == 0 { 1 } else { self.width.div_ceil(8) }
    }
}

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

    fn i32(&mut self) -> Option<i32> {
        let mut a: [u8; 4] = self.take(4)?.try_into().ok()?;
        if self.big {
            a.reverse();
        }
        Some(i32::from_le_bytes(a))
    }

    fn f64_of(&self, unit: &[u8]) -> f64 {
        let mut a: [u8; 8] = unit.try_into().expect("8 bytes");
        if self.big {
            a.reverse();
        }
        f64::from_le_bytes(a)
    }

    fn i64(&mut self) -> Option<i64> {
        let mut a: [u8; 8] = self.take(8)?.try_into().ok()?;
        if self.big {
            a.reverse();
        }
        Some(i64::from_le_bytes(a))
    }

    fn f64(&mut self) -> Option<f64> {
        let unit = self.take(8)?;
        Some(self.f64_of(unit))
    }

    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.i32()?).ok()
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_end_matches([' ', '\0']).to_string()
}

/// The cases of a zlib-compressed file (`$FL3`, T659). Three 8-byte integers after the dictionary give the zlib header's
/// offset, the trailer's offset and its length. The trailer (bias, zero, block size, block count, then per block the
/// plain offset, the file offset, the plain size and the packed size, all 8 or 4 bytes as given) lists the blocks; they
/// inflate in order to the bytecode stream. A block must inflate to exactly its plain size, and the packed blocks
/// together cannot be longer than the file: entries that name the same bytes again and again would take for ever.
fn zlib_cases(
    bytes: &[u8],
    dictionary_end: usize,
    big: bool,
    fail: &dyn Fn(String) -> IoError,
) -> Result<Vec<u8>, IoError> {
    let bad = || fail("the compressed cases are cut short or damaged".into());
    let mut c = Cursor { b: bytes, at: dictionary_end, big };
    let _zlib_header = c.i64().ok_or_else(bad)?;
    let trailer_at = c.i64().ok_or_else(bad)?;
    let trailer_len = c.i64().ok_or_else(bad)?;
    let trailer = usize::try_from(trailer_at)
        .ok()
        .zip(usize::try_from(trailer_len).ok())
        .and_then(|(at, len)| bytes.get(at..at.checked_add(len)?))
        .ok_or_else(bad)?;
    let mut t = Cursor { b: trailer, at: 0, big };
    let _bias = t.i64().ok_or_else(bad)?;
    let _zero = t.i64().ok_or_else(bad)?;
    let _block_size = t.i32().ok_or_else(bad)?;
    let blocks = t.count().ok_or_else(bad)?;
    let mut out = Vec::new();
    let mut packed_total = 0usize;
    for n in 0..blocks {
        let _plain_at = t.i64().ok_or_else(bad)?;
        let file_at = t.i64().ok_or_else(bad)?;
        let plain = t.count().ok_or_else(bad)?;
        let packed = t.count().ok_or_else(bad)?;
        if out.len().saturating_add(plain) > MAX_CELLS * 8 {
            return Err(fail(format!("more than {MAX_CELLS} values")));
        }
        packed_total = packed_total.saturating_add(packed);
        if packed_total > bytes.len() {
            return Err(bad());
        }
        let packed_bytes =
            usize::try_from(file_at).ok().and_then(|at| bytes.get(at..at.checked_add(packed)?)).ok_or_else(bad)?;
        // One byte more than announced, so that a block that unpacks to more is seen.
        let mut piece = Vec::new();
        let damaged = || fail(format!("compressed block {n} is damaged"));
        ZlibDecoder::new(packed_bytes).take(plain as u64 + 1).read_to_end(&mut piece).map_err(|_| damaged())?;
        if piece.len() != plain {
            return Err(damaged());
        }
        out.extend_from_slice(&piece);
    }
    Ok(out)
}

/// The very long strings of extension record 7, subtype 14: `NAME=WIDTH` pieces (WIDTH in decimal, NUL padded) separated
/// by tabs. Only widths over 255 are kept; a piece that does not parse is ignored.
fn very_long_widths(data: &[u8]) -> Vec<(String, usize)> {
    data.split(|&b| b == b'\t')
        .filter_map(|piece| {
            let piece: Vec<u8> = piece.iter().copied().filter(|&b| b != 0).collect();
            let text = String::from_utf8_lossy(&piece);
            let (name, width) = text.trim().split_once('=')?;
            let width: usize = width.trim().parse().ok()?;
            (width > 255).then(|| (name.trim().to_string(), width))
        })
        .collect()
}

/// How many variables, from the first of `vars`, hold a string of `width` bytes: a very long string takes
/// `width.div_ceil(252)` segments, as SPSS writes them (readstat's writer and the files it reads: 300 bytes are a 255
/// and a 48 segment, 510 bytes a 255, a 255 and a 6 segment). `None` when the variables run out or one is not a string.
fn segments(vars: &[Variable], width: usize) -> Option<usize> {
    let count = width.div_ceil(252);
    vars.get(..count)?.iter().all(|v| v.width > 0).then_some(count)
}

/// Reads the bytes of an SPSS system file; `source` is its path.
pub fn read_sav(bytes: &[u8], source: &str) -> Result<SavImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if !looks_like_sav(bytes) {
        return Err(fail("the file does not start with an SPSS system-file header ($FL2 or $FL3)".into()));
    }
    let zlib = bytes.starts_with(b"$FL3");
    let layout = i32::from_le_bytes(bytes[64..68].try_into().expect("4 bytes"));
    let big = match layout {
        2 | 3 => false,
        _ if layout.swap_bytes() == 2 || layout.swap_bytes() == 3 => true,
        _ => return Err(fail(format!("layout code {layout} is not 2 or 3"))),
    };
    let mut c = Cursor { b: bytes, at: 68, big };
    let bad = || fail("the dictionary is cut short or damaged".into());
    let _case_units = c.i32().ok_or_else(bad)?;
    let compression = c.i32().ok_or_else(bad)?;
    let _weight = c.i32().ok_or_else(bad)?;
    let n_cases = c.i32().ok_or_else(bad)?;
    let bias = c.f64().ok_or_else(bad)?;
    let label = text(&bytes[109..173]);
    if compression > 1 && !(compression == 2 && zlib) {
        return Err(fail(format!("compression {compression} is not read")));
    }
    c.at = HEADER;
    let mut variables: Vec<Variable> = Vec::new();
    // The true widths of the very long strings (extension record 7, subtype 14), by the first segment's name.
    let mut very_long: HashMap<String, usize> = HashMap::new();
    loop {
        match c.i32().ok_or_else(bad)? {
            2 => {
                let width = c.i32().ok_or_else(bad)?;
                let has_label = c.i32().ok_or_else(bad)?;
                let missing = c.i32().ok_or_else(bad)?;
                c.take(8).ok_or_else(bad)?;
                let name = text(c.take(8).ok_or_else(bad)?);
                let mut label = String::new();
                if has_label == 1 {
                    let n = c.count().ok_or_else(bad)?;
                    label = text(c.take(n).ok_or_else(bad)?);
                    c.take(n.next_multiple_of(4) - n).ok_or_else(bad)?;
                }
                c.take(8 * missing.unsigned_abs() as usize).ok_or_else(bad)?;
                if width >= 0 {
                    variables.push(Variable { name, label, width: width as usize });
                }
            }
            3 => {
                let n = c.count().ok_or_else(bad)?;
                for _ in 0..n {
                    c.take(8).ok_or_else(bad)?;
                    let len = usize::from(c.take(1).ok_or_else(bad)?[0]);
                    c.take((len + 1).next_multiple_of(8) - 1).ok_or_else(bad)?;
                }
                if c.i32().ok_or_else(bad)? != 4 {
                    return Err(bad());
                }
                let n = c.count().ok_or_else(bad)?;
                c.take(4 * n).ok_or_else(bad)?;
            }
            6 => {
                let n = c.count().ok_or_else(bad)?;
                c.take(80 * n).ok_or_else(bad)?;
            }
            7 => {
                let subtype = c.i32().ok_or_else(bad)?;
                let size = c.count().ok_or_else(bad)?;
                let n = c.count().ok_or_else(bad)?;
                let data = c.take(size.checked_mul(n).ok_or_else(bad)?).ok_or_else(bad)?;
                if subtype == 14 {
                    for (name, width) in very_long_widths(data) {
                        very_long.entry(name.to_ascii_uppercase()).or_insert(width);
                    }
                }
            }
            999 => {
                c.take(4).ok_or_else(bad)?;
                break;
            }
            t => return Err(fail(format!("dictionary record type {t} is unknown"))),
        }
    }
    if variables.is_empty() {
        return Err(fail("the file has no variables".into()));
    }
    let units_per_case: usize = variables.iter().map(Variable::units).sum();
    let mut warnings = Vec::new();
    // The columns: (first variable, number of segments, width). A very long string is its segments in a row.
    let mut groups: Vec<(usize, usize, usize)> = Vec::new();
    let mut v = 0;
    while v < variables.len() {
        let long = very_long.get(&variables[v].name.to_ascii_uppercase()).copied();
        if let Some(width) = long.filter(|_| variables[v].width > 0) {
            match segments(&variables[v..], width) {
                Some(count) => {
                    groups.push((v, count, width));
                    v += count;
                    continue;
                }
                None => warnings.push(format!(
                    "the very long string {} ({width} bytes) has missing segments; it is read as its first segment",
                    variables[v].name
                )),
            }
        }
        groups.push((v, 1, variables[v].width));
        v += 1;
    }
    let offsets: Vec<usize> = variables
        .iter()
        .scan(0, |at, v| {
            let o = *at;
            *at += v.units();
            Some(o)
        })
        .collect();
    // The 8-byte units of the cases, in order; `None` is the system-missing value.
    let mut units: Vec<Option<[u8; 8]>> = Vec::new();
    let limit = if n_cases >= 0 { n_cases as usize * units_per_case } else { usize::MAX };
    let sysmis = |unit: [u8; 8]| -> Option<[u8; 8]> {
        let v = c.f64_of(&unit);
        (v != -f64::MAX).then_some(unit)
    };
    let body: Cow<[u8]> =
        if compression == 2 { Cow::Owned(zlib_cases(bytes, c.at, big, &fail)?) } else { Cow::Borrowed(&bytes[c.at..]) };
    let mut d = Cursor { b: &body, at: 0, big };
    if compression == 0 {
        while units.len() < limit {
            let Some(unit) = d.take(8) else { break };
            units.push(sysmis(unit.try_into().expect("8 bytes")));
        }
    } else {
        'blocks: while units.len() < limit {
            let Some(ops) = d.take(8) else { break };
            for &op in ops {
                if units.len() >= limit {
                    break 'blocks;
                }
                match op {
                    0 => {}
                    252 => break 'blocks,
                    253 => {
                        let Some(unit) = d.take(8) else { break 'blocks };
                        units.push(sysmis(unit.try_into().expect("8 bytes")));
                    }
                    254 => units.push(Some(*b"        ")),
                    255 => units.push(None),
                    code => {
                        let v = f64::from(code) - bias;
                        let mut a = v.to_le_bytes();
                        if big {
                            a.reverse();
                        }
                        units.push(Some(a));
                    }
                }
            }
            if units.len() > MAX_CELLS {
                return Err(fail(format!("more than {MAX_CELLS} values")));
            }
        }
    }
    let cases = units.len() / units_per_case;
    if n_cases >= 0 && cases < n_cases as usize {
        warnings.push(format!("the file holds {cases} of {n_cases} cases"));
    }
    let mut sheet = Worksheet::new({
        let name: String = stem.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    for &(first, count, width) in &groups {
        let v = &variables[first];
        let data = if v.width == 0 {
            ColumnData::numeric(
                (0..cases)
                    .map(|k| units[k * units_per_case + offsets[first]].map_or(f64::NAN, |b| c.f64_of(&b)))
                    .collect(),
            )
        } else {
            ColumnData::text(
                (0..cases)
                    .map(|k| {
                        let mut raw: Vec<u8> = Vec::new();
                        for j in first..first + count {
                            // A segment holds its first 255 bytes (its 256th byte is padding); a string that is not
                            // segmented is kept whole.
                            let keep = if count == 1 { width } else { variables[j].width.min(255) };
                            let at = k * units_per_case + offsets[j];
                            let units = &units[at..at + variables[j].units()];
                            raw.extend(units.iter().flat_map(|b| b.unwrap_or(*b"        ")).take(keep));
                        }
                        raw.truncate(width);
                        text(&raw)
                    })
                    .collect(),
            )
        };
        let at = sheet.columns.len();
        let designation = if at == 0 { Designation::X } else { Designation::Y };
        let mut col = Column::new(ColumnId(at as u64 + 1), default_short_name(at), designation, data);
        col.long_name = v.label.clone();
        sheet.columns.push(col);
    }
    let names: Vec<&str> = groups.iter().map(|&(first, _, _)| variables[first].name.as_str()).collect();
    let header = vec![
        ("File label".to_string(), label),
        ("Variables".to_string(), names.join(", ")),
        ("Cases".to_string(), cases.to_string()),
    ];
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    let mut import_source = ImportSource::new(source, "spss");
    let layout = if groups.iter().any(|g| g.1 > 1) { JOINED } else { VARIABLES };
    import_source.layout = vec![layout.to_string()];
    workbook.source = Some(import_source);
    Ok(SavImport { workbook, header, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSMIS: f64 = -f64::MAX;

    fn header(units: i32, cases: i32, compressed: i32) -> Vec<u8> {
        let mut h = b"$FL2".to_vec();
        h.extend(format!("{:<60}", "@(#) SPSS DATA FILE test").as_bytes());
        for x in [2, units, compressed, 0, cases] {
            h.extend(x.to_le_bytes());
        }
        h.extend(100f64.to_le_bytes());
        h.extend(b"07 Dec 2612:00:00");
        h.extend(format!("{:<64}", "bench file").as_bytes());
        h.extend([0u8; 3]);
        h
    }

    fn var(name: &str, width: i32, label: Option<&str>) -> Vec<u8> {
        let mut v = Vec::new();
        for x in [2i32, width, i32::from(label.is_some()), 0, 0x050802, 0x050802] {
            v.extend(x.to_le_bytes());
        }
        v.extend(format!("{name:<8}").as_bytes());
        if let Some(l) = label {
            v.extend((l.len() as i32).to_le_bytes());
            v.extend(l.as_bytes());
            v.extend(vec![b' '; l.len().next_multiple_of(4) - l.len()]);
        }
        for _ in 1..(width.max(0) as usize).div_ceil(8).max(1) {
            for x in [2i32, -1, 0, 0, 0, 0] {
                v.extend(x.to_le_bytes());
            }
            v.extend(b"        ");
        }
        v
    }

    fn end() -> Vec<u8> {
        [999i32.to_le_bytes(), 0i32.to_le_bytes()].concat()
    }

    fn numbers(c: &Column) -> Vec<f64> {
        c.numeric().unwrap().to_vec()
    }

    #[test]
    fn a_file_as_origin_read_it() {
        // Origin 2016 (scratch/t659 a.sav): sheet a; A(X) "Time in s", B(Y) without a name, C(Y) text "Sample name";
        // the system-missing value is empty.
        let mut f = header(3, 3, 0);
        f.extend(var("TIME", 0, Some("Time in s")));
        f.extend(var("VOLT", 0, None));
        f.extend(var("NAME", 8, Some("Sample name")));
        f.extend(end());
        for (t, v, n) in [(0.0, 1.25, "alpha"), (0.5, SYSMIS, "beta"), (1.0, 3.0, "gamma")] {
            f.extend(f64::to_le_bytes(t));
            f.extend(f64::to_le_bytes(v));
            f.extend(format!("{n:<8}").as_bytes());
        }
        let r = read_sav(&f, "C:/lab/a.sav").unwrap();
        assert_eq!(r.workbook.long_name, "a.sav");
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "a");
        let longs: Vec<&str> = s.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(longs, ["Time in s", "", "Sample name"]);
        assert_eq!(s.columns[0].designation, Designation::X);
        assert_eq!(numbers(&s.columns[0]), [0.0, 0.5, 1.0]);
        let v = numbers(&s.columns[1]);
        assert!(v[0] == 1.25 && v[1].is_nan() && v[2] == 3.0);
        assert_eq!(s.columns[2].data.text_cell(1), Some("beta"));
        assert!(r.header[1].1.contains("VOLT") && r.warnings.is_empty());
    }

    #[test]
    fn long_strings_and_compressed_cases() {
        // b.sav: a 12-byte string over two units.
        let mut f = header(3, 2, 0);
        f.extend(var("ID", 0, None));
        f.extend(var("LONGTEXT", 12, None));
        f.extend(end());
        for (i, t) in [(1.0, "twelve chars"), (2.0, "short")] {
            f.extend(f64::to_le_bytes(i));
            f.extend(format!("{t:<16}").as_bytes());
        }
        let r = read_sav(&f, "b.sav").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(
            (s.columns[1].data.text_cell(0), s.columns[1].data.text_cell(1)),
            (Some("twelve chars"), Some("short"))
        );
        // Bytecode: 1 and 2 as codes, 3.75 raw, the system-missing value; strings raw or eight spaces; then the end.
        let mut f = header(2, 4, 1);
        f.extend(var("X", 0, None));
        f.extend(var("S", 8, None));
        let names = b"X=TimeAxis\tS=LabelText";
        for x in [7, 13, 1, names.len() as i32] {
            f.extend(x.to_le_bytes());
        }
        f.extend(names);
        f.extend(end());
        f.extend([101, 253, 102, 254, 253, 253, 255, 253]);
        f.extend(b"ab      ");
        f.extend(3.75f64.to_le_bytes());
        f.extend(b"cd      ");
        f.extend(b"ef      ");
        f.extend([252, 0, 0, 0, 0, 0, 0, 0]);
        let r = read_sav(&f, "c.sav").unwrap();
        let s = &r.workbook.sheets[0];
        let x = numbers(&s.columns[0]);
        assert_eq!(&x[..3], [1.0, 2.0, 3.75]);
        assert!(x[3].is_nan());
        assert_eq!(s.columns[1].data.text_cell(0), Some("ab"));
        assert_eq!(s.columns[1].data.text_cell(3), Some("ef"));
        assert!(s.columns.iter().all(|c| c.long_name.is_empty()), "long names are not used, as Origin");
    }

    #[test]
    fn value_labels_and_documents_are_skipped() {
        let mut f = header(1, 1, 0);
        f.extend(var("G", 0, None));
        f.extend(3i32.to_le_bytes());
        f.extend(1i32.to_le_bytes());
        f.extend(1f64.to_le_bytes());
        f.push(3);
        f.extend(b"one    ");
        f.extend(4i32.to_le_bytes());
        f.extend(1i32.to_le_bytes());
        f.extend(1i32.to_le_bytes());
        f.extend(6i32.to_le_bytes());
        f.extend(1i32.to_le_bytes());
        f.extend([b' '; 80]);
        f.extend(end());
        f.extend(1f64.to_le_bytes());
        assert_eq!(numbers(&read_sav(&f, "g.sav").unwrap().workbook.sheets[0].columns[0]), [1.0]);
    }

    /// The dictionary (with a compression code) and the bytecode cases of `long_strings_and_compressed_cases`'s
    /// second file.
    fn bytecode_parts(compression: i32) -> (Vec<u8>, Vec<u8>) {
        let mut dict = header(2, 4, compression);
        dict.extend(var("X", 0, None));
        dict.extend(var("S", 8, None));
        let names = b"X=TimeAxis\tS=LabelText";
        for x in [7, 13, 1, names.len() as i32] {
            dict.extend(x.to_le_bytes());
        }
        dict.extend(names);
        dict.extend(end());
        let mut body = vec![101, 253, 102, 254, 253, 253, 255, 253];
        body.extend(b"ab      ");
        body.extend(3.75f64.to_le_bytes());
        body.extend(b"cd      ");
        body.extend(b"ef      ");
        body.extend([252, 0, 0, 0, 0, 0, 0, 0]);
        (dict, body)
    }

    /// A zlib-compressed file ($FL3, compression 2) of `dict` and the cases `body` cut into two zlib blocks at
    /// `split`. After the dictionary: the zlib header (its offset, the trailer's offset and length), then the blocks,
    /// then the trailer (bias, zero, block size, block count, and per block the plain offset, the file offset, the
    /// plain size and the packed size).
    fn zsav(dict: &[u8], body: &[u8], split: usize) -> Vec<u8> {
        use std::io::Write;
        let mut f = dict.to_vec();
        f[..4].copy_from_slice(b"$FL3");
        let parts = [&body[..split], &body[split..]];
        let packed: Vec<Vec<u8>> = parts
            .iter()
            .map(|p| {
                let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
                z.write_all(p).unwrap();
                z.finish().unwrap()
            })
            .collect();
        let header_at = f.len();
        let first_block = header_at + 24;
        let trailer_at = first_block + packed.iter().map(Vec::len).sum::<usize>();
        let trailer_len = 24 + 24 * packed.len();
        for x in [header_at, trailer_at, trailer_len] {
            f.extend((x as i64).to_le_bytes());
        }
        for z in &packed {
            f.extend(z);
        }
        f.extend(100i64.to_le_bytes());
        f.extend(0i64.to_le_bytes());
        f.extend(0x3ff000i32.to_le_bytes());
        f.extend((packed.len() as i32).to_le_bytes());
        let (mut plain_at, mut file_at) = (0i64, first_block as i64);
        for (z, p) in packed.iter().zip(parts) {
            f.extend(plain_at.to_le_bytes());
            f.extend(file_at.to_le_bytes());
            f.extend((p.len() as i32).to_le_bytes());
            f.extend((z.len() as i32).to_le_bytes());
            plain_at += p.len() as i64;
            file_at += z.len() as i64;
        }
        f
    }

    /// The values of the workbook read from `bytes`: X, then S for each case.
    fn cells_of(bytes: &[u8]) -> (Vec<u64>, Vec<Option<String>>) {
        let r = read_sav(bytes, "z.sav").unwrap();
        let s = &r.workbook.sheets[0];
        let x = numbers(&s.columns[0]).iter().map(|v| v.to_bits()).collect();
        let t = (0..4).map(|i| s.columns[1].data.text_cell(i).map(str::to_string)).collect();
        (x, t)
    }

    #[test]
    fn zlib_compressed_cases_read_as_the_uncompressed_bytecode() {
        let (plain_dict, body) = bytecode_parts(1);
        let want = cells_of(&[plain_dict, body.clone()].concat());
        assert_eq!((want.1[0].as_deref(), want.1[3].as_deref()), (Some("ab"), Some("ef")));
        let (dict, body) = bytecode_parts(2);
        // Any split of the cases into two blocks gives the same cells, also a split inside a code's 8-byte unit.
        for split in 1..body.len() {
            assert_eq!(cells_of(&zsav(&dict, &body, split)), want, "split at {split}");
        }
        // A file with compression 2 but the $FL2 magic is refused.
        let mut fl2 = zsav(&dict, &body, 5);
        fl2[..4].copy_from_slice(b"$FL2");
        assert!(read_sav(&fl2, "z.sav").unwrap_err().to_string().contains("compression 2 is not read"));
    }

    #[test]
    fn damaged_zlib_files_are_errors() {
        let (dict, body) = bytecode_parts(2);
        let good = zsav(&dict, &body, 13);
        let at = dict.len();
        let trailer_at = i64::from_le_bytes(good[at + 8..at + 16].try_into().unwrap()) as usize;
        let mut past_end = good.clone();
        past_end[at + 8..at + 16].copy_from_slice(&(good.len() as i64 + 100).to_le_bytes());
        assert!(read_sav(&past_end, "z.sav").unwrap_err().to_string().contains("cut short or damaged"));
        let mut flipped = good.clone();
        flipped[at + 24 + 6] ^= 0xff;
        assert!(read_sav(&flipped, "z.sav").unwrap_err().to_string().contains("compressed block 0 is damaged"));
        // The first block announces 5 plain bytes fewer than it holds (plain size at entry + 16).
        let mut short = good.clone();
        short[trailer_at + 40..trailer_at + 44].copy_from_slice(&5i32.to_le_bytes());
        assert!(read_sav(&short, "z.sav").unwrap_err().to_string().contains("compressed block 0 is damaged"));
        // A huge block count does not allocate: the entries are missing.
        let mut huge = good.clone();
        huge[trailer_at + 20..trailer_at + 24].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(read_sav(&huge, "z.sav").unwrap_err().to_string().contains("cut short or damaged"));
        // A cut file, in the trailer, is an error too.
        assert!(read_sav(&good[..good.len() - 3], "z.sav").is_err());
    }

    #[test]
    fn zlib_blocks_that_name_the_same_bytes_are_refused() {
        let (dict, mut body) = bytecode_parts(2);
        // Cases that do not compress, so that the first block is more than half of the file.
        let mut x = 1u32;
        body.extend((0..4_000).map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 24) as u8
        }));
        let mut f = zsav(&dict, &body, body.len() - 1);
        assert!(read_sav(&f, "z.sav").is_ok());
        // The second entry (48 bytes into the trailer, which ends the file) takes the place and sizes of the first.
        let entries = f.len() - 48;
        let packed = i32::from_le_bytes(f[entries + 20..entries + 24].try_into().unwrap()) as usize;
        assert!(packed > f.len() / 2);
        f.copy_within(entries + 8..entries + 24, entries + 32);
        assert!(read_sav(&f, "z.sav").unwrap_err().to_string().contains("cut short or damaged"));
    }

    /// Extension record 7 with `data` (size 1 per byte, one item).
    fn extension(subtype: i32, data: &[u8]) -> Vec<u8> {
        let mut r = 7i32.to_le_bytes().to_vec();
        for x in [subtype, 1, data.len() as i32] {
            r.extend(x.to_le_bytes());
        }
        r.extend(data);
        r
    }

    /// A file with ID (number), LONGS (width 255, label `Note`), LONGS0 (width 48) and TAIL (number): the segments of a
    /// 300-byte string, with `record` before the end of the dictionary, and two cases, the first a 300-character string
    /// and the second `short`.
    fn long_string_file(record: Option<Vec<u8>>) -> Vec<u8> {
        let mut f = header(40, 2, 0);
        f.extend(var("ID", 0, None));
        f.extend(var("LONGS", 255, Some("Note")));
        f.extend(var("LONGS0", 48, None));
        f.extend(var("TAIL", 0, None));
        if let Some(r) = record {
            f.extend(r);
        }
        f.extend(end());
        let long: String = (0..300).map(|i| char::from(b'A' + (i % 26) as u8)).collect();
        for (id, text, tail) in [(1.0, long.as_str(), 42.5), (2.0, "short", -1.0)] {
            let bytes = text.as_bytes();
            f.extend(f64::to_le_bytes(id));
            // The first segment: 255 bytes and one padding byte (a '#' that must not be read).
            let first = &bytes[..bytes.len().min(255)];
            f.extend(first);
            f.extend(vec![b' '; 255 - first.len()]);
            f.push(b'#');
            // The second segment: the rest, padded to its width 48.
            let rest = bytes.get(255..).unwrap_or(b"");
            f.extend(rest);
            f.extend(vec![b' '; 48 - rest.len()]);
            f.extend(f64::to_le_bytes(tail));
        }
        f
    }

    #[test]
    fn a_very_long_string_is_one_text_column() {
        let record = extension(14, b"LONGS=00300\0\t");
        let r = read_sav(&long_string_file(Some(record)), "long.sav").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.columns.len(), 3, "ID, the long string, TAIL");
        let long: String = (0..300).map(|i| char::from(b'A' + (i % 26) as u8)).collect();
        assert_eq!(s.columns[1].data.text_cell(0), Some(long.as_str()));
        assert_eq!(s.columns[1].data.text_cell(1), Some("short"));
        assert_eq!(s.columns[1].long_name, "Note");
        assert_eq!(numbers(&s.columns[0]), [1.0, 2.0]);
        assert_eq!(numbers(&s.columns[2]), [42.5, -1.0]);
        assert_eq!(r.header[1].1, "ID, LONGS, TAIL", "the segments are listed by their first name");
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        // Without the record the segments are read as they are, as before.
        let r = read_sav(&long_string_file(None), "long.sav").unwrap();
        assert_eq!(r.workbook.sheets[0].columns.len(), 4);
        // A string whose segments the file does not hold is read as its first segment, with a warning.
        let r = read_sav(&long_string_file(Some(extension(14, b"LONGS=00600\0\t"))), "long.sav").unwrap();
        assert_eq!(r.workbook.sheets[0].columns.len(), 4);
        assert!(r.warnings[0].contains("LONGS"), "{:?}", r.warnings);
    }

    #[test]
    fn a_very_long_string_is_found_among_many_entries() {
        // Many entries of other names come before the one of LONGS: each variable is looked up by its name.
        let mut data: Vec<u8> = (0..2_000).flat_map(|i| format!("OTHER{i}=00300\t").into_bytes()).collect();
        data.extend(b"LONGS=00300\0\t");
        let r = read_sav(&long_string_file(Some(extension(14, &data))), "long.sav").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.columns.len(), 3);
        assert_eq!(s.columns[1].data.text_cell(1), Some("short"));
    }

    /// A file with ID, NOTE (a string of 200 bytes) and TAIL, and one case.
    fn short_string_file() -> Vec<u8> {
        let mut f = header(27, 1, 0);
        f.extend(var("ID", 0, None));
        f.extend(var("NOTE", 200, Some("Note")));
        f.extend(var("TAIL", 0, None));
        f.extend(end());
        f.extend(7f64.to_le_bytes());
        f.extend(format!("{:<200}", "brief").into_bytes());
        f.extend(8f64.to_le_bytes());
        f
    }

    #[test]
    fn a_book_reimports_a_file_whose_string_became_longer_or_shorter_than_255_bytes() {
        let long = read_sav(&long_string_file(Some(extension(14, b"LONGS=00300\0\t"))), "s.sav").unwrap().workbook;
        let short = read_sav(&short_string_file(), "s.sav").unwrap().workbook;
        let check = |made_from: &Workbook, fresh: &Workbook, note: &str, tail: f64| {
            let mut project = argos_core::Project::new();
            let book = project.adopt_workbook(made_from.clone());
            project.replace_book_data(book, fresh).unwrap();
            let sheet = &project.workbook(book).unwrap().sheets[0];
            assert_eq!(sheet.columns.len(), 3);
            assert!(sheet.columns[1].data.text_cell(0).unwrap().starts_with(note));
            assert_eq!(numbers(&sheet.columns[2])[0], tail);
        };
        check(&short, &long, "ABCDEF", 42.5);
        check(&long, &short, "brief", 8.0);
    }

    #[test]
    fn a_book_saved_before_the_joining_is_refused_a_file_with_very_long_strings() {
        let joined = read_sav(&long_string_file(Some(extension(14, b"LONGS=00300\0\t"))), "long.sav").unwrap().workbook;
        assert_eq!(joined.source.as_ref().unwrap().layout, ["joined"]);
        let plain = read_sav(&long_string_file(None), "long.sav").unwrap().workbook;
        assert_eq!(plain.source.as_ref().unwrap().layout, ["variables"]);
        let mut project = argos_core::Project::new();
        // The book of an earlier version: a column for each segment, no layout. The joined file would fill them by
        // position.
        let old = project.adopt_workbook(plain.clone());
        project.workbook_mut(old).unwrap().source.as_mut().unwrap().layout.clear();
        let e = project.replace_book_data(old, &joined).map(|_| ()).unwrap_err();
        assert!(matches!(e, argos_core::project::ProjectError::ReimportLongStrings(_)), "{e}");
        assert!(e.to_string().contains("sheet 'long'") && e.to_string().contains("255 bytes"), "{e}");
        assert_eq!(project.workbook(old).unwrap().sheets[0].columns.len(), 4);
        // A file without very long strings is read as before, and the book gets its layout.
        project.replace_book_data(old, &plain).unwrap();
        assert_eq!(project.workbook(old).unwrap().source.as_ref().unwrap().layout, ["variables"]);
        let new = project.adopt_workbook(joined.clone());
        project.replace_book_data(new, &joined).unwrap();
    }

    #[test]
    fn files_that_are_not_read_say_why() {
        assert!(read_sav(b"$FL3 zlib", "z.sav").unwrap_err().to_string().contains("$FL3"));
        assert!(read_sav(&[b'x'; 200], "x.sav").unwrap_err().to_string().contains("$FL2"));
        let mut f = header(1, 1, 0);
        f.extend(end());
        assert!(read_sav(&f, "n.sav").unwrap_err().to_string().contains("no variables"));
        let mut f = header(1, 1, 0);
        f.extend(var("A", 0, None));
        f.extend(5i32.to_le_bytes());
        assert!(read_sav(&f, "u.sav").unwrap_err().to_string().contains("type 5"));
    }
}
