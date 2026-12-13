//! Thermo Galactic SPC spectra (`.spc`) as workbooks (T648; `docs/spec/import-spc.md`). The reading follows the
//! public Galactic "new" SPC layout (version byte 0x4B, little-endian); the workbook is laid out as Origin 2016's
//! Thermo SPC filter (`ImpSPC`) did for hand-made files.
//!
//! A 512-byte header holds the flags (`TSPREC` 0x01 16-bit Y, `TMULTI` 0x04 several subfiles, `TXYXYS` 0x40 an X per
//! subfile, `TXVALS` 0x80 X values given), the version, the Y exponent (-128 for float Y), the point count, the first
//! and last X, the subfile count and the X, Y and Z type codes. With `TXVALS` alone the X values (float32) follow; then
//! each subfile is a 32-byte header (its exponent, index, Z value, point count ...) and its Y values (float32, or
//! integers times 2^exponent / 2^32, 2^16 for 16-bit), with its own X before them under `TXYXYS`.
//!
//! As Origin: one sheet named after the file. Evenly spaced X gives no X column but a sampling interval on each Y
//! column (first X, step (last - first) / (points - 1), named by the X type); given X values give an X column, and an
//! X per subfile gives X and Y pairs. Columns are named by the X and Y type codes (Origin's names, measured for every
//! code), the file's path is the Y columns' comment, and each subfile of a multi-file spectrum puts its Z value in the
//! Parameters row.

use crate::error::IoError;
use sheaf_core::ColumnId;
use sheaf_core::column::{Column, ColumnData, Designation, default_short_name};
use sheaf_core::sampling::SamplingInterval;
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

const TSPREC: u8 = 0x01;
const TMULTI: u8 = 0x04;
const TXYXYS: u8 = 0x40;
const TXVALS: u8 = 0x80;

/// The most points read per subfile, and the most subfiles.
const MAX_POINTS: usize = 50_000_000;
const MAX_SUBFILES: usize = 100_000;

/// Whether `bytes` start like a new-format SPC file: version byte 0x4B after the flags, and a whole header. This
/// alone is weak (a zip file's `PK` matches), so the import only tries it on `.spc` and `.cgm` files.
pub fn looks_like_spc(bytes: &[u8]) -> bool {
    bytes.len() >= 544 && bytes[1] == 0x4B
}

/// What an SPC file gave.
#[derive(Debug, Clone)]
pub struct SpcImport {
    pub workbook: Workbook,
    pub subfiles: usize,
    /// The X and Y type names.
    pub x_type: String,
    pub y_type: String,
    /// The header's comment.
    pub comment: String,
    pub warnings: Vec<String>,
}

/// Origin 2016's name and units for an X type code (measured for codes 0 to 30 and 255).
fn x_type(code: u8) -> (&'static str, &'static str) {
    match code {
        1 => ("Wavenumber", "cm-1"),
        2 => ("Microns", ""),
        3 => ("Nanometers", ""),
        4 => ("Seconds", ""),
        5 => ("Minutes", ""),
        6 => ("Hertz", ""),
        7 => ("Kilohertz", ""),
        8 => ("Megahertz", ""),
        9 => ("Mass", "M/z"),
        10 => ("Parts per Million", ""),
        11 => ("Days", ""),
        12 => ("Years", ""),
        13 => ("Raman Shift", "cm-1"),
        14 => ("eV", ""),
        16 => ("Diode Number", ""),
        17 => ("Channel", ""),
        18 => ("Degrees", ""),
        19 => ("Temperature", "F"),
        20 => ("Temperature", "C"),
        21 => ("Temperature", "K"),
        22 => ("Data Points", ""),
        23 => ("Milliseconds", ""),
        24 => ("Microseconds", ""),
        25 => ("Nanoseconds", ""),
        26 => ("Gigahertz", ""),
        27 => ("Centimeters", ""),
        28 => ("Meters", ""),
        29 => ("Millimeters", ""),
        30 => ("Hours", ""),
        255 => ("Double Igram", ""),
        _ => ("Arbitrary", ""),
    }
}

/// Origin 2016's name and units for a Y type code (measured for codes 0 to 26 and 128 to 131).
fn y_type(code: u8) -> (&'static str, &'static str) {
    match code {
        1 => ("Interferogram", ""),
        2 => ("Absorbance", ""),
        3 => ("Kubelka-Munk", ""),
        4 => ("Counts", ""),
        5 => ("Volts", ""),
        6 => ("Degrees", ""),
        7 => ("Milliamps", ""),
        8 => ("Millimeters", ""),
        9 => ("Millivolts", ""),
        10 => ("Log", "1/R"),
        11 => ("Percent", ""),
        12 => ("Intensity", ""),
        13 => ("Relative Intensity", ""),
        14 => ("Energy", ""),
        16 => ("Decibel", ""),
        17 => ("Abundance", ""),
        18 => ("Relative Abundance", ""),
        19 => ("Temperature", "F"),
        20 => ("Temperature", "C"),
        21 => ("Temperature", "K"),
        22 => ("Index of Refraction", ""),
        23 => ("Extinction Coeff.", ""),
        24 => ("Real", ""),
        25 => ("Imaginary", ""),
        26 => ("Complex", ""),
        128 => ("Transmission", ""),
        129 => ("Reflectance", ""),
        130 => ("Single Beam", ""),
        131 => ("Emission", ""),
        _ => ("Arbitrary", ""),
    }
}

/// Reads little-endian values from a cursor over the file.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.bytes.len());
        let Some(end) = end else {
            return Err(format!("the file ends at byte {} inside the data", self.bytes.len()));
        };
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn floats(&mut self, n: usize) -> Result<Vec<f64>, String> {
        let b = self.take(n.checked_mul(4).ok_or("too many points")?)?;
        Ok(b.as_chunks::<4>().0.iter().map(|c| f64::from(f32::from_le_bytes(*c))).collect())
    }

    /// `n` Y values with exponent `exp` (-128 for floats), 16-bit when `short`.
    fn ys(&mut self, n: usize, exp: i8, short: bool) -> Result<Vec<f64>, String> {
        if exp == -128 {
            return self.floats(n);
        }
        if short {
            let scale = 2f64.powi(i32::from(exp) - 16);
            let b = self.take(n.checked_mul(2).ok_or("too many points")?)?;
            return Ok(b.as_chunks::<2>().0.iter().map(|c| f64::from(i16::from_le_bytes(*c)) * scale).collect());
        }
        let scale = 2f64.powi(i32::from(exp) - 32);
        let b = self.take(n.checked_mul(4).ok_or("too many points")?)?;
        Ok(b.as_chunks::<4>().0.iter().map(|c| f64::from(i32::from_le_bytes(*c)) * scale).collect())
    }
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn f64_at(b: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(b[at..at + 8].try_into().unwrap_or([0; 8]))
}

/// Reads the bytes of an SPC file; `source` is its path, which names the sheet and is the columns' comment.
pub fn read_spc(bytes: &[u8], source: &str) -> Result<SpcImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if bytes.len() >= 2 && matches!(bytes[1], 0x4C | 0x4D) {
        return Err(fail(format!("SPC version {:#04x} (big-endian or old format) is not read; 0x4B is", bytes[1])));
    }
    if !looks_like_spc(bytes) {
        return Err(fail("this is not an SPC file (no version byte 0x4B and 512-byte header)".into()));
    }
    let flags = bytes[0];
    let exp = bytes[3] as i8;
    let npts = u32_at(bytes, 4) as usize;
    let (first, last) = (f64_at(bytes, 8), f64_at(bytes, 16));
    let multi = flags & TMULTI != 0;
    let xyxy = multi && flags & TXYXYS != 0;
    let nsub = if multi { u32_at(bytes, 24) as usize } else { 1 };
    let (x_name, x_units) = x_type(bytes[28]);
    let (y_name, y_units) = y_type(bytes[29]);
    let comment: String = {
        let raw = &bytes[88..218];
        let end = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
        String::from_utf8_lossy(&raw[..end]).trim().to_string()
    };
    if nsub == 0 || nsub > MAX_SUBFILES {
        return Err(fail(format!("{nsub} subfiles")));
    }
    if !xyxy && (npts == 0 || npts > MAX_POINTS) {
        return Err(fail(format!("{npts} points per subfile")));
    }
    let mut r = Reader { bytes, at: 512 };
    let what = |e: String| fail(e);
    let common_x = if flags & TXVALS != 0 && !xyxy { Some(r.floats(npts).map_err(what)?) } else { None };
    let mut sheet = Worksheet::new({
        let name: String = stem.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    let mut warnings = Vec::new();
    let push = |sheet: &mut Worksheet, designation, values: Vec<f64>, name: &str, units: &str| {
        let at = sheet.columns.len();
        let mut col =
            Column::new(ColumnId(at as u64 + 1), default_short_name(at), designation, ColumnData::numeric(values));
        col.long_name = name.to_string();
        col.units = units.to_string();
        sheet.columns.push(col);
        at
    };
    if let Some(xs) = &common_x {
        push(&mut sheet, Designation::X, xs.clone(), x_name, x_units);
    }
    for k in 0..nsub {
        let head = match r.take(32) {
            Ok(h) => h.to_vec(),
            Err(e) if k > 0 => {
                warnings.push(format!("only {k} of {nsub} subfiles were read: {e}"));
                break;
            }
            Err(e) => return Err(what(e)),
        };
        let sub_exp = head[1] as i8;
        let z = f64::from(f32::from_le_bytes([head[4], head[5], head[6], head[7]]));
        let n = if xyxy { u32_at(&head, 16) as usize } else { npts };
        if n > MAX_POINTS {
            return Err(what(format!("subfile {}: {n} points", k + 1)));
        }
        // A single spectrum takes the file's exponent (as Origin did); a subfile of several its own.
        let e = if multi && exp != -128 { sub_exp } else { exp };
        let own_x = if xyxy { Some(r.floats(n).map_err(what)?) } else { None };
        let ys = r.ys(n, e, flags & TSPREC != 0).map_err(what)?;
        if let Some(xs) = own_x {
            push(&mut sheet, Designation::X, xs, x_name, x_units);
        }
        let at = push(&mut sheet, Designation::Y, ys, y_name, y_units);
        let col = &mut sheet.columns[at];
        col.comments = source.to_string();
        if multi {
            col.params.insert("Parameters".to_string(), z.to_string());
        }
        if common_x.is_none() && !xyxy {
            let inc = if n > 1 { (last - first) / (n - 1) as f64 } else { 1.0 };
            col.sampling =
                Some(SamplingInterval { x0: first, inc, long_name: x_name.to_string(), units: x_units.to_string() });
        }
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "spc"));
    Ok(SpcImport {
        workbook,
        subfiles: nsub,
        x_type: x_name.to_string(),
        y_type: y_name.to_string(),
        comment,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 512-byte header.
    fn header(flags: u8, exp: i8, npts: u32, first: f64, last: f64, nsub: u32, types: (u8, u8)) -> Vec<u8> {
        let mut h = vec![0u8; 512];
        h[0] = flags;
        h[1] = 0x4B;
        h[3] = exp as u8;
        h[4..8].copy_from_slice(&npts.to_le_bytes());
        h[8..16].copy_from_slice(&first.to_le_bytes());
        h[16..24].copy_from_slice(&last.to_le_bytes());
        h[24..28].copy_from_slice(&nsub.to_le_bytes());
        h[28] = types.0;
        h[29] = types.1;
        h[88..97].copy_from_slice(b"hand made");
        h
    }

    /// A 32-byte subfile header.
    fn sub(exp: i8, npts: u32, z: f32) -> Vec<u8> {
        let mut s = vec![0u8; 32];
        s[1] = exp as u8;
        s[4..8].copy_from_slice(&z.to_le_bytes());
        s[16..20].copy_from_slice(&npts.to_le_bytes());
        s
    }

    fn f32s(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn values(r: &SpcImport, c: usize) -> Vec<f64> {
        r.workbook.sheets[0].columns[c].numeric().unwrap().to_vec()
    }

    #[test]
    fn an_even_spectrum_has_a_sampling_interval_as_origin_gave() {
        // Origin 2016: one Absorbance column, interval from 100 in steps of 100 named Wavenumber in cm-1.
        let mut b = header(0, -128, 4, 100.0, 400.0, 1, (1, 2));
        b.extend(sub(-128, 0, 0.0));
        b.extend(f32s(&[0.5, 1.5, -2.0, 4.25]));
        let r = read_spc(&b, "C:/spectra/a.spc").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "a");
        assert_eq!(s.columns.len(), 1);
        assert_eq!(values(&r, 0), [0.5, 1.5, -2.0, 4.25]);
        let c = &s.columns[0];
        assert_eq!((c.long_name.as_str(), c.comments.as_str()), ("Absorbance", "C:/spectra/a.spc"));
        let i = c.sampling.as_ref().unwrap();
        assert_eq!((i.x0, i.inc, i.long_name.as_str(), i.units.as_str()), (100.0, 100.0, "Wavenumber", "cm-1"));
        assert!(c.params.is_empty());
        assert_eq!(r.comment, "hand made");
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn each_subfile_of_a_multi_file_spectrum_scales_by_its_own_exponent() {
        // Origin 2016 (measured T713): file exponent 0, subfiles 8 and 16 gave 1, 3 and 256, 768; file exponent 8,
        // subfiles 0 and 8 gave 0.00390625, 0.01171875 and 1, 3.
        let v: Vec<u8> = [1i32 << 24, 3 << 24].iter().flat_map(|x| x.to_le_bytes()).collect();
        for (file, subs, want) in
            [(0i8, [8i8, 16], [[1.0, 3.0], [256.0, 768.0]]), (8, [0, 8], [[1.0 / 256.0, 3.0 / 256.0], [1.0, 3.0]])]
        {
            let mut b = header(0x04, file, 2, 0.0, 1.0, 2, (1, 2));
            for (k, e) in subs.iter().enumerate() {
                b.extend(sub(*e, 0, k as f32));
                b.extend(&v);
            }
            let r = read_spc(&b, "m.spc").unwrap();
            assert_eq!(values(&r, 0), want[0]);
            assert_eq!(values(&r, 1), want[1]);
        }
    }

    #[test]
    fn integer_y_values_scale_by_the_file_exponent() {
        // As Origin: 32-bit v * 2^8 / 2^32; 16-bit v * 2^16 / 2^16; a single spectrum uses the file's exponent (0),
        // not its subfile's (8).
        let mut b = header(0, 8, 3, 0.0, 2.0, 1, (0, 0));
        b.extend(sub(8, 0, 0.0));
        b.extend([1i32 << 24, 1 << 25, -(1 << 23)].iter().flat_map(|v| v.to_le_bytes()));
        assert_eq!(values(&read_spc(&b, "b.spc").unwrap(), 0), [1.0, 2.0, -0.5]);
        let mut b = header(TSPREC, 16, 3, 0.0, 1.0, 1, (0, 0));
        b.extend(sub(16, 0, 0.0));
        b.extend([7i16, -7, 300].iter().flat_map(|v| v.to_le_bytes()));
        assert_eq!(values(&read_spc(&b, "e.spc").unwrap(), 0), [7.0, -7.0, 300.0]);
        let mut b = header(0, 0, 2, 0.0, 1.0, 1, (0, 0));
        b.extend(sub(8, 0, 0.0));
        b.extend([1i32 << 24, 3 << 24].iter().flat_map(|v| v.to_le_bytes()));
        assert_eq!(values(&read_spc(&b, "f.spc").unwrap(), 0), [0.00390625, 0.01171875]);
    }

    #[test]
    fn given_x_values_make_an_x_column() {
        let mut b = header(TXVALS, -128, 4, 1.0, 8.0, 1, (1, 2));
        b.extend(f32s(&[1.0, 2.0, 4.0, 8.0]));
        b.extend(sub(-128, 0, 0.0));
        b.extend(f32s(&[10.0, 20.0, 30.0, 40.0]));
        let r = read_spc(&b, "c.spc").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.columns[0].designation, Designation::X);
        assert_eq!((s.columns[0].long_name.as_str(), s.columns[0].units.as_str()), ("Wavenumber", "cm-1"));
        assert_eq!(values(&r, 0), [1.0, 2.0, 4.0, 8.0]);
        assert_eq!(values(&r, 1), [10.0, 20.0, 30.0, 40.0]);
        assert!(s.columns[1].sampling.is_none());
    }

    #[test]
    fn several_subfiles_give_a_column_each_with_their_z() {
        // As Origin: two Absorbance columns with the subfiles' Z values (5, 7.5) in the Parameters row.
        let mut b = header(TMULTI, -128, 2, 0.0, 1.0, 2, (0, 2));
        b.extend(sub(-128, 0, 5.0));
        b.extend(f32s(&[1.0, 2.0]));
        b.extend(sub(-128, 0, 7.5));
        b.extend(f32s(&[3.0, 4.0]));
        let r = read_spc(&b, "h.spc").unwrap();
        assert_eq!(r.subfiles, 2);
        assert_eq!(values(&r, 1), [3.0, 4.0]);
        let s = &r.workbook.sheets[0];
        assert_eq!(s.columns[1].params["Parameters"], "7.5");
        assert_eq!(s.columns[0].sampling.as_ref().unwrap().inc, 1.0);
        // An X per subfile: X and Y pairs (Nanometers, Counts), each as long as its subfile.
        let mut b = header(TMULTI | TXYXYS | TXVALS, -128, 0, 0.0, 0.0, 2, (3, 4));
        b.extend(sub(-128, 2, 0.0));
        b.extend(f32s(&[1.0, 2.0, 10.0, 20.0]));
        b.extend(sub(-128, 3, 1.0));
        b.extend(f32s(&[5.0, 6.0, 7.0, 50.0, 60.0, 70.0]));
        let r = read_spc(&b, "g.spc").unwrap();
        let names: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["Nanometers", "Counts", "Nanometers", "Counts"]);
        assert_eq!(values(&r, 1), [10.0, 20.0]);
        assert_eq!(values(&r, 2), [5.0, 6.0, 7.0]);
    }

    #[test]
    fn type_names_and_files_that_cannot_be_read() {
        assert_eq!(x_type(13), ("Raman Shift", "cm-1"));
        assert_eq!(x_type(15), ("Arbitrary", ""));
        assert_eq!(y_type(10), ("Log", "1/R"));
        assert_eq!(y_type(131), ("Emission", ""));
        let mut old = vec![0u8; 600];
        old[1] = 0x4D;
        assert!(read_spc(&old, "old.spc").unwrap_err().to_string().contains("0x4d"));
        let mut b = header(0, -128, 4, 0.0, 1.0, 1, (0, 0));
        b.extend(sub(-128, 0, 0.0));
        b.extend(f32s(&[1.0, 2.0]));
        assert!(read_spc(&b, "short.spc").unwrap_err().to_string().contains("ends at byte"));
        // A multi-file spectrum cut short keeps the subfiles read.
        let mut b = header(TMULTI, -128, 1, 0.0, 0.0, 3, (0, 0));
        b.extend(sub(-128, 0, 0.0));
        b.extend(f32s(&[1.0]));
        let r = read_spc(&b, "cut.spc").unwrap();
        assert_eq!(r.workbook.sheets[0].columns.len(), 1);
        assert!(r.warnings[0].contains("only 1 of 3"), "{:?}", r.warnings);
        assert!(!looks_like_spc(b"RIFF....WAVE"));
    }
}
