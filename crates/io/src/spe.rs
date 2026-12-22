//! Princeton Instruments / WinView spectra and images (`.spe`, version 2 and 3) as workbooks (T654;
//! `docs/spec/import-spe.md`). The layout is the one Origin 2016's SPE filter (`ImpSPE`) gave hand-made files.
//!
//! A 4100-byte little-endian header holds, among much else, the width (`xdim`, u16 at 42), the data type (i16 at
//! 108: 0 float, 1 int32, 2 int16, 3 uint16, 8 uint32), the height (`ydim`, u16 at 656), the frame count (i32 at
//! 1446) and the file version (float at 1992). The data follows at 4100, frame by frame, row by row; a version 3 file
//! has an XML footer after it.
//!
//! As Origin: one sheet named after the file and a Y column of the values, with no X column, long name, units or
//! comment (the header's wavelength calibration is not applied). Origin refuses a file of several rows or frames;
//! Argos reads it as one column per row of each frame, named `Frame f Row r`.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The header's size, and the most values read.
const HEADER: usize = 4100;
const MAX_VALUES: usize = 50_000_000;
const MAX_COLUMNS: usize = 100_000;

/// What an SPE file gave.
#[derive(Debug, Clone)]
pub struct SpeImport {
    pub workbook: Workbook,
    /// Width, height, frames, data type name and version.
    pub header: Vec<(String, String)>,
    pub warnings: Vec<String>,
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

/// Reads the bytes of an SPE file; `source` is its path, which names the sheet.
pub fn read_spe(bytes: &[u8], source: &str) -> Result<SpeImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if bytes.len() < HEADER {
        return Err(fail(format!("the file is {} bytes, shorter than the {HEADER}-byte SPE header", bytes.len())));
    }
    let xdim = usize::from(u16_at(bytes, 42));
    let ydim = usize::from(u16_at(bytes, 656)).max(1);
    let frames = i32::from_le_bytes([bytes[1446], bytes[1447], bytes[1448], bytes[1449]]).max(1) as usize;
    let kind = i16::from_le_bytes([bytes[108], bytes[109]]);
    let version = f32::from_le_bytes([bytes[1992], bytes[1993], bytes[1994], bytes[1995]]);
    let (width, kind_name) = match kind {
        0 => (4, "float"),
        1 => (4, "int32"),
        2 => (2, "int16"),
        3 => (2, "uint16"),
        8 => (4, "uint32"),
        k => return Err(fail(format!("data type {k} is not read (float, int32, int16, uint16 and uint32 are)"))),
    };
    if xdim == 0 {
        return Err(fail("the width (xdim) is 0".into()));
    }
    let strips = ydim.saturating_mul(frames);
    if strips > MAX_COLUMNS || strips.saturating_mul(xdim) > MAX_VALUES {
        return Err(fail(format!("{xdim} x {ydim} x {frames} values")));
    }
    let mut warnings = Vec::new();
    let available = (bytes.len() - HEADER) / (xdim * width);
    // A version 3 file's XML footer follows the data; it is not counted as rows.
    let strips_read = strips.min(available);
    if strips_read < strips {
        warnings.push(format!("the file holds {strips_read} of {strips} rows of data"));
    }
    if strips_read == 0 {
        return Err(fail("the file holds no data after its header".into()));
    }
    let value = |at: usize| -> f64 {
        let b = &bytes[at..at + width];
        match kind {
            0 => f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            1 => f64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            2 => f64::from(i16::from_le_bytes([b[0], b[1]])),
            3 => f64::from(u16::from_le_bytes([b[0], b[1]])),
            _ => f64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        }
    };
    let mut sheet = Worksheet::new({
        let name: String = stem.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    for s in 0..strips_read {
        let base = HEADER + s * xdim * width;
        let values = (0..xdim).map(|i| value(base + i * width)).collect();
        let at = sheet.columns.len();
        let mut col =
            Column::new(ColumnId(at as u64 + 1), default_short_name(at), Designation::Y, ColumnData::numeric(values));
        if strips > 1 {
            col.long_name = format!("Frame {} Row {}", s / ydim + 1, s % ydim + 1);
        }
        sheet.columns.push(col);
    }
    let header = vec![
        ("Width".to_string(), xdim.to_string()),
        ("Height".to_string(), ydim.to_string()),
        ("Frames".to_string(), frames.to_string()),
        ("Data type".to_string(), kind_name.to_string()),
        ("Version".to_string(), format!("{version}")),
    ];
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "spe"));
    Ok(SpeImport { workbook, header, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(xdim: u16, ydim: u16, frames: i32, kind: i16, data: &[u8]) -> Vec<u8> {
        let mut h = vec![0u8; HEADER];
        h[42..44].copy_from_slice(&xdim.to_le_bytes());
        h[108..110].copy_from_slice(&kind.to_le_bytes());
        h[656..658].copy_from_slice(&ydim.to_le_bytes());
        h[1446..1450].copy_from_slice(&frames.to_le_bytes());
        h[1992..1996].copy_from_slice(&2.5f32.to_le_bytes());
        h.extend(data);
        h
    }

    fn values(r: &SpeImport, c: usize) -> Vec<f64> {
        r.workbook.sheets[0].columns[c].numeric().unwrap().to_vec()
    }

    #[test]
    fn a_strip_as_origin_read_it() {
        // Origin 2016: a sheet named a with one Y column 1.5, -2, 4.25, 8 and no names.
        let data: Vec<u8> = [1.5f32, -2.0, 4.25, 8.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let r = read_spe(&file(4, 1, 1, 0, &data), "C:/ccd/a.spe").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "a");
        assert_eq!(s.columns.len(), 1);
        assert_eq!(values(&r, 0), [1.5, -2.0, 4.25, 8.0]);
        let c = &s.columns[0];
        assert_eq!((c.designation, c.long_name.as_str(), c.units.as_str()), (Designation::Y, "", ""));
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn integer_types() {
        // As Origin read b.spe (uint16 7, 300, 65535) and d.spe (int32 70000, -3, 9).
        let d: Vec<u8> = [7u16, 300, 65535].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(values(&read_spe(&file(3, 1, 1, 3, &d), "b.spe").unwrap(), 0), [7.0, 300.0, 65535.0]);
        let d: Vec<u8> = [70000i32, -3, 9].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(values(&read_spe(&file(3, 1, 1, 1, &d), "d.spe").unwrap(), 0), [70000.0, -3.0, 9.0]);
        let d: Vec<u8> = [-5i16, 5].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(values(&read_spe(&file(2, 1, 1, 2, &d), "e.spe").unwrap(), 0), [-5.0, 5.0]);
        let d: Vec<u8> = [4_000_000_000u32].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(values(&read_spe(&file(1, 1, 1, 8, &d), "f.spe").unwrap(), 0), [4e9]);
    }

    #[test]
    fn rows_and_frames_give_a_column_each() {
        // Origin refuses this 2 x 2, 2-frame file; Argos gives Frame 1 Row 1 ... Frame 2 Row 2.
        let d: Vec<u8> = [1i16, 2, 3, 4, 5, 6, 7, -8].iter().flat_map(|v| v.to_le_bytes()).collect();
        let r = read_spe(&file(2, 2, 2, 2, &d), "c.spe").unwrap();
        let names: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["Frame 1 Row 1", "Frame 1 Row 2", "Frame 2 Row 1", "Frame 2 Row 2"]);
        assert_eq!(values(&r, 3), [7.0, -8.0]);
        // A file cut inside the second frame keeps the whole rows it holds.
        let r = read_spe(&file(2, 2, 2, 2, &d[..12]), "cut.spe").unwrap();
        assert_eq!(r.workbook.sheets[0].columns.len(), 3);
        assert!(r.warnings[0].contains("3 of 4 rows"), "{:?}", r.warnings);
    }

    #[test]
    fn files_that_are_not_read_say_why() {
        assert!(read_spe(&[0; 100], "short.spe").unwrap_err().to_string().contains("shorter"));
        assert!(read_spe(&file(2, 1, 1, 5, &[0; 8]), "t.spe").unwrap_err().to_string().contains("data type 5"));
        assert!(read_spe(&file(0, 1, 1, 0, &[]), "z.spe").unwrap_err().to_string().contains("width"));
        assert!(read_spe(&file(2, 1, 1, 0, &[]), "e.spe").unwrap_err().to_string().contains("no data"));
    }
}
