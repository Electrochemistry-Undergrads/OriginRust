//! Bruker OPUS spectra as workbooks (T657; `docs/spec/import-opus.md`). The workbook is laid out as Origin 2016's
//! BRUKER OPUS filter (`impBRUKER`, its Origin C source `IWBRUKER.CPP`) did for hand-made files.
//!
//! An OPUS file is little-endian: the bytes 0A 0A FE FE, a version (double at 4), the directory's offset (int32 at
//! 12), its capacity (16) and its number of entries (20). Each directory entry is 12 bytes: the block type (uint32),
//! the block's length in 4-byte words and its offset. The type packs the data kind into bits 0-1 (real, imaginary or
//! amplitude), the channel into bits 2-3 (sample, reference or ratio), the parameter kind into bits 4-9 (1 = data
//! status parameters, others instrument, acquisition, FT, sample ...) and the data type into bits 10-16 (absorbance,
//! transmittance, single channel, interferogram ...). A spectrum is a data block of float32 values with a data
//! status block whose type is 16 more; that block's parameters (a 3-letter name and NUL, a type 0 int32, 1 double or
//! text, a size in 16-bit words, the value; up to END) give the point count NPT, the first and last X FXV and LXV,
//! a Y scale CSF and the units DXU and DYU.
//!
//! As Origin: one sheet named after the file, the book long name the file name; per spectrum (in the order of the
//! data status blocks) an X column from FXV to LXV in NPT even steps with DXU's unit name, and a Y column whose long
//! name is the data type ("Absorbance Spectrum"), units DYU's name ("Absorbance Units") and comment the channel
//! ("Ratio Data"), multiplied by CSF. Origin keeps every float of a padded block and leaves stray tabs after some
//! unit names; Argos reads NPT values and trims the names.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most points read per spectrum, and the most directory entries.
const MAX_POINTS: usize = 50_000_000;
const MAX_ENTRIES: usize = 10_000;

/// The data types of bits 10-16, as Origin names them.
const DATA_TYPES: [&str; 20] = [
    "Unknown Data",
    "Spectrum, Undefined Y-units",
    "Interferogram",
    "Phase Spectrum",
    "Absorbance Spectrum",
    "Transmittance Spectrum",
    "Kubelka-Munk Spectrum",
    "Trace (Intensity Over Time)",
    "gc File, Series of Interferograms",
    "gc File, Series of Spectra",
    "Raman Spectrum",
    "Emission Spectrum",
    "Reflectance Spectrum",
    "Directory Block",
    "Power Spectrum (from Phase Calculation)",
    "Log Reflectance (like Absorbance)",
    "ATR-Spectrum",
    "Photoacoustic Spectrum",
    "Result of Arithmetics, looks like TR",
    "Result of Arithmetics, looks like AB",
];

/// The channels of bits 2-3.
const CHANNELS: [&str; 4] = ["", "Sample Data", "Reference Data", "Ratio Data"];

/// DXU codes and the unit names Origin gives them.
const X_UNITS: [(&str, &str); 11] = [
    ("WN", "Wavenumber cm-1"),
    ("MI", "Micron"),
    ("NM", "Nanometers"),
    ("LGW", "log Wavenumber"),
    ("MIN", "Minutes"),
    ("PNT", "Points"),
    ("EV", "eV"),
    ("MM", "Millimeters"),
    ("CM", "Centimeters"),
    ("MIS", "msec"),
    ("MUS", "usec"),
];

/// DYU codes and the unit names Origin gives them.
const Y_UNITS: [(&str, &str); 15] = [
    ("CS", "Single Channel"),
    ("TR", "Transmittance [%]"),
    ("AB", "Absorbance Units"),
    ("KM", "Kubelka Munck"),
    ("LA", "Log Absorbance"),
    ("DR", "Diffuse Reflectance"),
    ("ABS", "Absorbance"),
    ("REF", "Reflectance"),
    ("TRA", "Transmittance"),
    ("RRK", "Re (Amplitude Reflectivity Coefficient)"),
    ("IRK", "Im (Amplitude Reflectivity Coefficient)"),
    ("RTK", "Re (Amplitude Transmission Coefficient)"),
    ("ITK", "Im (Amplitude Transmission Coefficient)"),
    ("DF1", "Re ( Dielectric Function )"),
    ("DF2", "Im ( Dielectric Function )"),
];

/// What an OPUS file gave.
#[derive(Debug, Clone)]
pub struct OpusImport {
    pub workbook: Workbook,
    /// Each spectrum read: its data type and channel ("Absorbance Spectrum (Ratio Data)").
    pub spectra: Vec<String>,
    pub warnings: Vec<String>,
}

/// A parameter value.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Int(i32),
    Real(f64),
    Text(String),
}

impl Value {
    fn number(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(f64::from(*i)),
            Value::Real(r) => Some(*r),
            Value::Text(_) => None,
        }
    }
}

/// Whether `bytes` start with OPUS's four magic bytes.
pub fn looks_like_opus(bytes: &[u8]) -> bool {
    bytes.len() >= 24 && bytes[..4] == [0x0A, 0x0A, 0xFE, 0xFE]
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// The parameters of a parameter block, up to END.
fn parameters(block: &[u8]) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 8 <= block.len() {
        let name = &block[at..at + 3];
        if name[0] == 0 || name.eq_ignore_ascii_case(b"END") {
            break;
        }
        let kind = i16::from_le_bytes([block[at + 4], block[at + 5]]);
        let size = usize::from(u16::from_le_bytes([block[at + 6], block[at + 7]])) * 2;
        let Some(v) = block.get(at + 8..at + 8 + size) else { break };
        let value = match kind {
            0 if v.len() >= 4 => Value::Int(i32::from_le_bytes([v[0], v[1], v[2], v[3]])),
            1 if v.len() >= 8 => Value::Real(f64::from_le_bytes([v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]])),
            _ => {
                let end = v.iter().position(|&c| c == 0).unwrap_or(v.len());
                Value::Text(String::from_utf8_lossy(&v[..end]).trim().to_string())
            }
        };
        out.push((String::from_utf8_lossy(name).into_owned(), value));
        at += 8 + size;
    }
    out
}

fn get<'a>(params: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    params.iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

/// The unit name of a DXU or DYU code, empty when unknown (as Origin).
fn unit(table: &[(&str, &str)], params: &[(String, Value)], name: &str) -> String {
    match get(params, name) {
        Some(Value::Text(code)) => {
            table.iter().find(|(c, _)| c.eq_ignore_ascii_case(code)).map_or("", |(_, n)| n).to_string()
        }
        _ => String::new(),
    }
}

/// Reads an OPUS file; `source` is its path (it names the sheet and the book).
pub fn read_opus(bytes: &[u8], source: &str) -> Result<OpusImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if !looks_like_opus(bytes) {
        return Err(fail("this is not a Bruker OPUS file (it does not start with 0A 0A FE FE)".into()));
    }
    let first = u32_at(bytes, 12).unwrap_or(0) as usize;
    let count = u32_at(bytes, 20).unwrap_or(0) as usize;
    if count > MAX_ENTRIES {
        return Err(fail(format!("the directory claims {count} blocks")));
    }
    // (type, block bytes) for every entry that lies inside the file.
    let mut blocks: Vec<(u32, &[u8])> = Vec::new();
    for i in 0..count {
        let at = first + 12 * i;
        let (Some(kind), Some(len), Some(off)) = (u32_at(bytes, at), u32_at(bytes, at + 4), u32_at(bytes, at + 8))
        else {
            return Err(fail("the directory runs past the end of the file".into()));
        };
        let (off, len) = (off as usize, (len as usize).saturating_mul(4));
        match bytes.get(off..off.saturating_add(len)) {
            Some(b) => blocks.push((kind, b)),
            None => return Err(fail(format!("block {i} runs past the end of the file"))),
        }
    }
    let mut warnings = Vec::new();
    let mut spectra = Vec::new();
    let mut columns = Vec::new();
    for &(kind, status) in &blocks {
        if (kind >> 4) & 0x3F != 1 {
            continue;
        }
        let data_kind = kind - 16;
        let params = parameters(status);
        let data_type = DATA_TYPES.get(((data_kind >> 10) & 0x7F) as usize).copied().unwrap_or(DATA_TYPES[0]);
        let channel = CHANNELS[((data_kind >> 2) & 3) as usize];
        let num = |n: &str| get(&params, n).and_then(Value::number);
        let (Some(npt), Some(fxv), Some(lxv)) = (num("NPT"), num("FXV"), num("LXV")) else {
            warnings.push(format!("a {data_type} has no NPT, FXV or LXV and is left out"));
            continue;
        };
        let npt = npt.max(0.0) as usize;
        if npt > MAX_POINTS {
            return Err(fail(format!("{npt} points")));
        }
        let csf = num("CSF").filter(|c| c.is_finite()).unwrap_or(1.0);
        for &(_, data) in blocks.iter().filter(|(k, _)| *k == data_kind) {
            let mut ys: Vec<f64> =
                data.as_chunks::<4>().0.iter().map(|&c| f64::from(f32::from_le_bytes(c)) * csf).collect();
            if ys.len() < npt {
                warnings.push(format!("NPT says {npt} points but the {data_type} holds {}", ys.len()));
            }
            ys.truncate(npt);
            let step = if npt > 1 { (lxv - fxv) / (npt - 1) as f64 } else { 0.0 };
            let xs: Vec<f64> = (0..ys.len()).map(|i| fxv + i as f64 * step).collect();
            let n = columns.len();
            let mut x =
                Column::new(ColumnId(n as u64 + 1), default_short_name(n), Designation::X, ColumnData::numeric(xs));
            x.units = unit(&X_UNITS, &params, "DXU");
            let mut y =
                Column::new(ColumnId(n as u64 + 2), default_short_name(n + 1), Designation::Y, ColumnData::numeric(ys));
            y.long_name = data_type.to_string();
            y.units = unit(&Y_UNITS, &params, "DYU");
            y.comments = channel.to_string();
            columns.push(x);
            columns.push(y);
            spectra.push(if channel.is_empty() { data_type.to_string() } else { format!("{data_type} ({channel})") });
        }
    }
    if columns.is_empty() {
        let why = warnings.first().cloned().unwrap_or_else(|| "the file holds no spectrum".to_string());
        return Err(fail(why));
    }
    let mut sheet = Worksheet::new({
        let name: String = stem.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    sheet.columns = columns;
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "opus"));
    Ok(OpusImport { workbook, spectra, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn par(name: &str, kind: i16, value: &Value) -> Vec<u8> {
        let data = match value {
            Value::Int(i) => i.to_le_bytes().to_vec(),
            Value::Real(r) => r.to_le_bytes().to_vec(),
            Value::Text(t) => {
                let mut d = t.as_bytes().to_vec();
                d.push(0);
                if d.len() % 2 == 1 {
                    d.push(0);
                }
                d
            }
        };
        let mut out = name.as_bytes().to_vec();
        out.push(0);
        out.extend(kind.to_le_bytes());
        out.extend(((data.len() / 2) as i16).to_le_bytes());
        out.extend(data);
        out
    }

    /// A data status block.
    fn status(npt: i32, fxv: f64, lxv: f64, csf: f64, dxu: &str, dyu: Option<&str>) -> Vec<u8> {
        let mut out = par("DPF", 0, &Value::Int(1));
        out.extend(par("NPT", 0, &Value::Int(npt)));
        out.extend(par("FXV", 1, &Value::Real(fxv)));
        out.extend(par("LXV", 1, &Value::Real(lxv)));
        out.extend(par("CSF", 1, &Value::Real(csf)));
        out.extend(par("DXU", 3, &Value::Text(dxu.into())));
        if let Some(d) = dyu {
            out.extend(par("DYU", 3, &Value::Text(d.into())));
        }
        out.extend(par("DAT", 2, &Value::Text("07/12/2026".into())));
        out.extend(b"END\0\0\0\0\0");
        out
    }

    fn floats(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|f| f.to_le_bytes()).collect()
    }

    /// An OPUS file of the given blocks (type, bytes), after a directory entry for the directory.
    fn opus(blocks: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let n = blocks.len() + 1;
        let cap = n + 2;
        let off = 24 + 12 * cap;
        let mut dir = vec![(0x3400u32, (cap * 3) as u32, 24u32)];
        let mut body: Vec<u8> = Vec::new();
        for (t, data) in blocks {
            dir.push((*t, (data.len() / 4) as u32, (off + body.len()) as u32));
            body.extend(data);
        }
        let mut out = vec![0x0A, 0x0A, 0xFE, 0xFE];
        out.extend(920622.0f64.to_le_bytes());
        out.extend(24u32.to_le_bytes());
        out.extend((cap as u32).to_le_bytes());
        out.extend((n as u32).to_le_bytes());
        for (t, l, o) in dir {
            out.extend(t.to_le_bytes());
            out.extend(l.to_le_bytes());
            out.extend(o.to_le_bytes());
        }
        out.resize(24 + 12 * cap, 0);
        out.extend(body);
        out
    }

    fn col(r: &OpusImport, c: usize) -> &Column {
        &r.workbook.sheets[0].columns[c]
    }

    #[test]
    fn an_absorbance_spectrum_as_origin_lays_it_out() {
        // Origin 2016 gave a.0 one sheet "a", book long name "a.0", X 4000..3997 in "Wavenumber cm-1" and Y
        // "Absorbance Spectrum" in "Absorbance Units" with the comment "Ratio Data"; the parameter blocks around it
        // (instrument, sample) add nothing.
        let mut inst = par("INS", 2, &Value::Text("TENSOR 27".into()));
        inst.extend(b"END\0\0\0\0\0");
        let f = opus(&[
            (0x20, inst),
            (0x101F, status(4, 4000.0, 3997.0, 1.0, "WN", Some("AB"))),
            (0x100F, floats(&[0.5, 1.25, -0.25, 2.0])),
        ]);
        let r = read_opus(&f, "C:/data/a.0").unwrap();
        assert_eq!(r.workbook.long_name, "a.0");
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "a");
        assert_eq!(s.columns.len(), 2);
        assert_eq!((col(&r, 0).short_name.as_str(), col(&r, 0).designation), ("A", Designation::X));
        assert_eq!(col(&r, 0).numeric().unwrap(), [4000.0, 3999.0, 3998.0, 3997.0]);
        assert_eq!(col(&r, 0).units, "Wavenumber cm-1");
        assert!(col(&r, 0).long_name.is_empty());
        let y = col(&r, 1);
        assert_eq!((y.short_name.as_str(), y.designation), ("B", Designation::Y));
        assert_eq!(y.numeric().unwrap(), [0.5, 1.25, -0.25, 2.0]);
        assert_eq!(
            (y.long_name.as_str(), y.units.as_str(), y.comments.as_str()),
            ("Absorbance Spectrum", "Absorbance Units", "Ratio Data")
        );
        assert_eq!(r.spectra, ["Absorbance Spectrum (Ratio Data)"]);
    }

    #[test]
    fn two_spectra_scaled_by_csf() {
        // b.0: a single channel scaled by CSF 2 (Origin: 2, 4, 6) and a transmittance spectrum, in directory order.
        let f = opus(&[
            (0x0417, status(3, 400.0, 600.0, 2.0, "WN", Some("CS"))),
            (0x0407, floats(&[1.0, 2.0, 3.0])),
            (0x141F, status(3, 400.0, 600.0, 1.0, "WN", Some("TR"))),
            (0x140F, floats(&[90.0, 80.0, 70.0])),
        ]);
        let r = read_opus(&f, "b.0").unwrap();
        assert_eq!(r.workbook.sheets[0].columns.len(), 4);
        assert_eq!(col(&r, 0).numeric().unwrap(), [400.0, 500.0, 600.0]);
        let y = col(&r, 1);
        assert_eq!(y.numeric().unwrap(), [2.0, 4.0, 6.0]);
        assert_eq!(
            (y.long_name.as_str(), y.units.as_str(), y.comments.as_str()),
            ("Spectrum, Undefined Y-units", "Single Channel", "Sample Data")
        );
        let y = col(&r, 3);
        assert_eq!(
            (y.long_name.as_str(), y.units.as_str(), y.comments.as_str()),
            ("Transmittance Spectrum", "Transmittance [%]", "Ratio Data")
        );
        assert_eq!(y.numeric().unwrap(), [90.0, 80.0, 70.0]);
    }

    #[test]
    fn padding_unknown_units_and_trimmed_names() {
        // c.0: NPT 3 in a 4-float block (Origin keeps the 4th value, 99); microns; DYU ABS, which Origin names
        // "Absorbance" plus a tab.
        let f =
            opus(&[(0x101F, status(3, 2.5, 25.0, 1.0, "MI", Some("ABS"))), (0x100F, floats(&[1.0, 2.0, 3.0, 99.0]))]);
        let r = read_opus(&f, "c.0").unwrap();
        assert_eq!(col(&r, 0).numeric().unwrap(), [2.5, 13.75, 25.0]);
        assert_eq!(col(&r, 0).units, "Micron");
        assert_eq!(col(&r, 1).numeric().unwrap(), [1.0, 2.0, 3.0]);
        assert_eq!(col(&r, 1).units, "Absorbance");
        // d.0: an unknown DXU and no DYU give no units.
        let f = opus(&[(0x101F, status(3, 1.0, 3.0, 1.0, "XX", None)), (0x100F, floats(&[4.0, 5.0, 6.0]))]);
        let r = read_opus(&f, "d.0").unwrap();
        assert!(col(&r, 0).units.is_empty() && col(&r, 1).units.is_empty());
    }

    #[test]
    fn refusals() {
        assert!(!looks_like_opus(b"plain text, not an OPUS file"));
        assert!(read_opus(b"plain text, not an OPUS file at all", "x.0").is_err());
        // A file with only parameter blocks has no spectrum.
        let mut inst = par("INS", 2, &Value::Text("TENSOR 27".into()));
        inst.extend(b"END\0\0\0\0\0");
        let e = read_opus(&opus(&[(0x20, inst)]), "p.0").unwrap_err().to_string();
        assert!(e.contains("no spectrum"), "{e}");
        // A block past the end of the file.
        let mut f = opus(&[(0x101F, status(3, 1.0, 3.0, 1.0, "WN", None)), (0x100F, floats(&[4.0, 5.0, 6.0]))]);
        f.truncate(f.len() - 4);
        assert!(read_opus(&f, "t.0").is_err());
    }
}
