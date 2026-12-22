//! Tektronix oscilloscope waveforms (`.isf`) as workbooks (T651; `docs/spec/import-isf.md`). The layout is the one
//! Origin 2016's ISF filter (`impISF`) gave hand-made files; the values follow the Tektronix waveform preamble,
//! because Origin reads the curve one byte early and always little-endian (its values were wrong for every file
//! tried).
//!
//! The file is an ASCII preamble of `KEY value` pairs separated by `;` (`:WFMPRE:BYT_NR 2;BIT_NR 16;ENCDG BIN;
//! BN_FMT RI;BYT_OR MSB;NR_PT 2500;WFID "...";PT_FMT Y;XINCR 4.0E-6;PT_OFF 0;XZERO -5.0E-3;XUNIT "s";YMULT 1.6E-4;
//! YZERO 0.0E0;YOFF 0.0E0;YUNIT "V";`), keys in long or short form (`BYT_NR` or `BYT_N`), then `:CURVE` and the
//! samples: a binary block `#<digits><length><bytes>` or, with `ENCDG ASC`, numbers separated by commas. A sample
//! is `(raw - YOFF) * YMULT + YZERO`; `BN_FMT RI` is signed, `RP` unsigned, `FP` floating point.
//!
//! As Origin: one sheet named after the file, an X column of `XZERO + i * XINCR` (Origin leaves `PT_OFF` out) with
//! `XUNIT` as units, and a Y column with `YUNIT` as units and `WFID` as comment; neither has a long name.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most points read.
const MAX_POINTS: usize = 50_000_000;

/// Where `:CURVE` (or `CURV`) starts in the first bytes, after a preamble that names the point count.
fn curve_at(bytes: &[u8]) -> Option<usize> {
    let head = &bytes[..bytes.len().min(4096)];
    let at = head.windows(4).position(|w| w.eq_ignore_ascii_case(b"CURV"))?;
    let pre = String::from_utf8_lossy(&head[..at]).to_ascii_uppercase();
    (pre.contains("NR_P") && pre.contains("BYT_N")).then_some(at)
}

/// Whether `bytes` start like a Tektronix waveform: a preamble with the point count and byte width, then `CURVE`.
pub fn looks_like_isf(bytes: &[u8]) -> bool {
    curve_at(bytes).is_some()
}

/// What an ISF file gave.
#[derive(Debug, Clone)]
pub struct IsfImport {
    pub workbook: Workbook,
    /// The preamble's pairs, keys as written.
    pub preamble: Vec<(String, String)>,
    pub warnings: Vec<String>,
}

/// The preamble's pairs: the last `:`-separated part of each `;` item is `KEY value`.
fn preamble(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut item = String::new();
    let mut quoted = false;
    let mut items = Vec::new();
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                item.push(c);
            }
            ';' if !quoted => items.push(std::mem::take(&mut item)),
            _ => item.push(c),
        }
    }
    items.push(item);
    for it in items {
        let it = it.trim();
        // The key is the word before the first space; a header prefix (`:WFMPRE:`) is dropped.
        let (key, value) = it.split_once(char::is_whitespace).unwrap_or((it, ""));
        let key = key.rsplit(':').next().unwrap_or(key);
        if key.is_empty() {
            continue;
        }
        out.push((key.to_string(), value.trim().trim_matches('"').to_string()));
    }
    out
}

/// A preamble value by the key's short form (`BYT_N` finds `BYT_NR` and `BYT_Nr`).
fn get<'a>(pairs: &'a [(String, String)], short: &str) -> Option<&'a str> {
    pairs.iter().find(|(k, _)| k.to_ascii_uppercase().starts_with(short)).map(|(_, v)| v.as_str())
}

/// Reads the bytes of an ISF file; `source` is its path, which names the sheet.
pub fn read_isf(bytes: &[u8], source: &str) -> Result<IsfImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    let Some(at) = curve_at(bytes) else {
        return Err(fail("this is not a Tektronix waveform (no preamble and CURVE)".into()));
    };
    let pairs = preamble(&String::from_utf8_lossy(&bytes[..at]));
    let num = |short: &str, default: f64| get(&pairs, short).and_then(|v| v.parse::<f64>().ok()).unwrap_or(default);
    let width = num("BYT_N", 1.0) as usize;
    let points = num("NR_P", 0.0).max(0.0) as usize;
    if points > MAX_POINTS {
        return Err(fail(format!("{points} points")));
    }
    let format = get(&pairs, "BN_F").unwrap_or("RI").to_ascii_uppercase();
    let big = !get(&pairs, "BYT_O").is_some_and(|v| v.eq_ignore_ascii_case("LSB"));
    let ascii = get(&pairs, "ENC").is_some_and(|v| v.to_ascii_uppercase().starts_with("ASC"));
    let (ymult, yzero, yoff) = (num("YMU", 1.0), num("YZE", 0.0), num("YOF", 0.0));
    let (xincr, xzero) = (num("XIN", 1.0), num("XZE", 0.0));
    let mut warnings = Vec::new();
    // Skip `CURVE` (or `CURV`) and the space after it.
    let mut p = at + 4;
    while p < bytes.len() && (bytes[p].is_ascii_alphabetic() || bytes[p] == b' ') {
        p += 1;
    }
    let raw: Vec<f64> = if ascii {
        let text = String::from_utf8_lossy(&bytes[p..]);
        text.split([',', '\n', '\r', ' '])
            .filter(|t| !t.trim().is_empty())
            .map(|t| t.trim().parse().unwrap_or(f64::NAN))
            .collect()
    } else {
        if bytes.get(p) != Some(&b'#') {
            return Err(fail("the curve is not a binary block (#...)".into()));
        }
        let digits = bytes.get(p + 1).and_then(|d| (*d as char).to_digit(10)).unwrap_or(0) as usize;
        let len_text = bytes.get(p + 2..p + 2 + digits).map(String::from_utf8_lossy).unwrap_or_default();
        let start = p + 2 + digits;
        // `#0` is an indefinite block: the rest of the file.
        let len = if digits == 0 { bytes.len() - start.min(bytes.len()) } else { len_text.parse().unwrap_or(0) };
        let end = start.saturating_add(len).min(bytes.len());
        if start + len > bytes.len() {
            warnings.push(format!("the curve says {len} bytes but the file holds {}", end.saturating_sub(start)));
        }
        let data = bytes.get(start..end).unwrap_or(&[]);
        if !matches!((format.as_str(), width), ("RI" | "RP", 1 | 2 | 4) | ("FP", 4 | 8)) {
            return Err(fail(format!("BN_FMT {format} with BYT_NR {width} is not read")));
        }
        data.chunks_exact(width)
            .map(|c| {
                let mut b = [0u8; 8];
                b[..width].copy_from_slice(c);
                if big {
                    b[..width].reverse();
                }
                match (format.as_str(), width) {
                    ("RI", 1) => f64::from(b[0] as i8),
                    ("RP", 1) => f64::from(b[0]),
                    ("RI", 2) => f64::from(i16::from_le_bytes([b[0], b[1]])),
                    ("RP", 2) => f64::from(u16::from_le_bytes([b[0], b[1]])),
                    ("RI", 4) => f64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])),
                    ("RP", 4) => f64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
                    ("FP", 4) => f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
                    _ => f64::from_le_bytes(b),
                }
            })
            .collect()
    };
    let mut raw = raw;
    if points > 0 && raw.len() > points {
        raw.truncate(points);
    } else if points > 0 && raw.len() < points {
        warnings.push(format!("NR_PT says {points} points but the curve holds {}", raw.len()));
    }
    if raw.is_empty() {
        return Err(fail("the curve holds no points".into()));
    }
    let ys: Vec<f64> = raw.iter().map(|r| (r - yoff) * ymult + yzero).collect();
    let xs: Vec<f64> = (0..ys.len()).map(|i| xzero + i as f64 * xincr).collect();
    let mut sheet = Worksheet::new({
        let name: String = stem.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    let mut x = Column::new(ColumnId(1), default_short_name(0), Designation::X, ColumnData::numeric(xs));
    x.units = get(&pairs, "XUN").unwrap_or("").to_string();
    let mut y = Column::new(ColumnId(2), default_short_name(1), Designation::Y, ColumnData::numeric(ys));
    y.units = get(&pairs, "YUN").unwrap_or("").to_string();
    y.comments = get(&pairs, "WFI").unwrap_or("").to_string();
    sheet.columns = vec![x, y];
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "isf"));
    Ok(IsfImport { workbook, preamble: pairs, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(preamble: &str, data: &[u8]) -> Vec<u8> {
        let len = data.len().to_string();
        let mut out = format!("{preamble}:CURVE #{}{len}", len.len()).into_bytes();
        out.extend(data);
        out.push(b'\n');
        out
    }

    fn values(r: &IsfImport, c: usize) -> Vec<f64> {
        r.workbook.sheets[0].columns[c].numeric().unwrap().to_vec()
    }

    #[test]
    fn a_16_bit_big_endian_waveform() {
        // The layout as Origin 2016 gave a.isf (X -2e-6 in steps of 1e-6 in s, Y in V with WFID as comment); the
        // values as the preamble says, (raw - 10) * 0.01 + 0.5 (Origin read 0.96, 0.5, -1.06, 327.18).
        let pre = ":WFMPRE:BYT_NR 2;BIT_NR 16;ENCDG BIN;BN_FMT RI;BYT_OR MSB;NR_PT 4;WFID \"Ch1, DC coupling; 4 points\";\
                   PT_FMT Y;XINCR 1.0E-6;PT_OFF 0;XZERO -2.0E-6;XUNIT \"s\";YMULT 1.0E-2;YZERO 5.0E-1;YOFF 1.0E1;YUNIT \"V\";";
        let data: Vec<u8> = [10i16, 110, -90, 32767].iter().flat_map(|v| v.to_be_bytes()).collect();
        let bytes = file(pre, &data);
        assert!(looks_like_isf(&bytes));
        let r = read_isf(&bytes, "C:/scope/a.isf").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "a");
        let x = values(&r, 0);
        assert!((x[0] + 2e-6).abs() < 1e-18 && (x[3] - 1e-6).abs() < 1e-18);
        let y = values(&r, 1);
        assert!(y.iter().zip([0.5, 1.5, -0.5, 328.07]).all(|(a, b)| (a - b).abs() < 1e-9), "{y:?}");
        assert_eq!((s.columns[0].units.as_str(), s.columns[1].units.as_str()), ("s", "V"));
        assert_eq!(s.columns[1].comments, "Ch1, DC coupling; 4 points");
        assert!(s.columns.iter().all(|c| c.long_name.is_empty()));
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn short_keys_bytes_little_endian_and_ascii() {
        // No :WFMPRE: prefix, 8-bit; PT_OFF is left out of X as Origin did.
        let pre = "BYT_N 1;BIT_N 8;ENC BIN;BN_F RI;BYT_O LSB;NR_P 3;WFI \"Ch2\";PT_F Y;XIN 2.0E-7;PT_O 1;XZE 0.0E0;\
                   XUN \"s\";YMU 4.0E-3;YZE 0.0E0;YOF 0.0E0;YUN \"V\";";
        let r = read_isf(&file(pre, &[1, 0xFE, 127]), "b.isf").unwrap();
        let y = values(&r, 1);
        assert!(y.iter().zip([0.004, -0.008, 0.508]).all(|(a, b)| (a - b).abs() < 1e-12), "{y:?}");
        assert!((values(&r, 0)[1] - 2e-7).abs() < 1e-20);
        // 16-bit little-endian unsigned and 4-byte floats.
        let pre = ":WFMPRE:BYT_NR 2;BN_FMT RP;BYT_OR LSB;NR_PT 2;YMULT 1;YOFF 0;YZERO 0;XINCR 1;XZERO 1;";
        let data: Vec<u8> = [65535u16, 300].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(values(&read_isf(&file(pre, &data), "c.isf").unwrap(), 1), [65535.0, 300.0]);
        let pre = ":WFMPRE:BYT_NR 4;BN_FMT FP;BYT_OR MSB;NR_PT 2;YMULT 2;YOFF 0;YZERO 0;";
        let data: Vec<u8> = [0.25f32, -1.0].iter().flat_map(|v| v.to_be_bytes()).collect();
        assert_eq!(values(&read_isf(&file(pre, &data), "f.isf").unwrap(), 1), [0.5, -2.0]);
        let ascii = b":WFMPRE:BYT_NR 1;ENCDG ASCII;NR_PT 3;YMULT 0.5;YOFF 1;YZERO 0;:CURVE 3,5,-1\n";
        assert_eq!(values(&read_isf(ascii, "t.isf").unwrap(), 1), [1.0, 2.0, -1.0]);
    }

    #[test]
    fn short_curves_and_other_files() {
        let pre = ":WFMPRE:BYT_NR 2;BN_FMT RI;BYT_OR MSB;NR_PT 4;YMULT 1;YOFF 0;YZERO 0;";
        let mut bytes = file(pre, &[0, 1, 0, 2, 0, 3, 0, 4]);
        bytes.truncate(bytes.len() - 5);
        let r = read_isf(&bytes, "cut.isf").unwrap();
        assert_eq!(values(&r, 1), [1.0, 2.0]);
        assert!(r.warnings.iter().any(|w| w.contains("NR_PT says 4")), "{:?}", r.warnings);
        assert!(!looks_like_isf(b"x,y\n1,2\nCURVE"));
        assert!(read_isf(b":WFMPRE:BYT_NR 3;BN_FMT RI;NR_PT 1;:CURVE #13abc", "w.isf").is_err());
    }
}
