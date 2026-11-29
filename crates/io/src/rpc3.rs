//! MTS RPC III time-history files (`.rsp`, `.drv`, `.tim`, ...) as workbooks (T517; the RPC3 connector of Origin
//! 2026's Reliability and Survival Analysis app release, which is not in Origin 2016, so nothing here is measured in
//! Origin; `docs/spec/import-rpc3.md`).
//!
//! The file starts with header blocks of 512 bytes, each holding four 128-byte records: a keyword in the first 32
//! bytes and its value in the other 96, both ASCII padded with NUL (or spaces). The first records are `FORMAT`
//! (`BINARY_IEEE_LITTLE_END`, `BINARY_IEEE_BIG_END` or `BINARY`, read as little-endian), `NUM_HEADER_BLOCKS` and
//! `NUM_PARAMS`. The data follows the header blocks in groups: each group holds `PTS_PER_GROUP` values of the first
//! channel, then as many of the second and so on; every channel has `FRAMES * PTS_PER_FRAME` points (plus half a frame
//! with `HALF_FRAMES = 1`). `DATA_TYPE` `SHORT_INTEGER` stores 16-bit integers, `FLOATING_POINT` 32-bit floats; each
//! value is multiplied by its channel's `SCALE.CHAN_n` (1 when missing). `DELTA_T` is the time step;
//! `DESC.CHAN_n` and `UNITS.CHAN_n` name the channels.

use crate::error::IoError;
use sheaf_core::ColumnId;
use sheaf_core::column::{Column, ColumnData, Designation, default_short_name};
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{WindowId, Workbook, Worksheet};
use std::collections::HashMap;

/// The most points read per channel.
const MAX_POINTS: usize = 50_000_000;

/// Whether `bytes` start like an RPC III file: a `FORMAT` record whose value begins with `BINARY`.
pub fn looks_like_rpc3(bytes: &[u8]) -> bool {
    bytes.len() >= 512 && bytes.starts_with(b"FORMAT") && bytes[32..].starts_with(b"BINARY")
}

/// What an RPC III file gave.
#[derive(Debug, Clone)]
pub struct Rpc3Import {
    pub workbook: Workbook,
    /// The header records, in file order.
    pub header: Vec<(String, String)>,
    pub warnings: Vec<String>,
}

fn text(field: &[u8]) -> String {
    let end = field.iter().position(|b| *b == 0).unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).trim().to_string()
}

/// Reads the bytes of an RPC III file; `file_name` titles the workbook.
pub fn read_rpc3(bytes: &[u8], file_name: &str) -> Result<Rpc3Import, IoError> {
    let fail = |detail: String| IoError::NoData { source_name: file_name.to_string(), detail };
    if !looks_like_rpc3(bytes) {
        return Err(fail("this is not an RPC III file (no FORMAT record)".into()));
    }
    // The first header block tells how many there are and how many records hold parameters.
    let record = |i: usize| -> Option<(String, String)> {
        let at = i * 128;
        let r = bytes.get(at..at + 128)?;
        Some((text(&r[..32]), text(&r[32..])))
    };
    let mut header = Vec::new();
    let mut map: HashMap<String, String> = HashMap::new();
    let first: Vec<(String, String)> = (0..3).filter_map(record).collect();
    for (k, v) in &first {
        map.insert(k.clone(), v.clone());
    }
    let blocks: usize = map
        .get("NUM_HEADER_BLOCKS")
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| fail("the NUM_HEADER_BLOCKS record is missing".into()))?;
    let params: usize = map.get("NUM_PARAMS").and_then(|v| v.parse().ok()).unwrap_or(blocks * 4);
    if blocks == 0 || blocks * 512 > bytes.len() {
        return Err(fail(format!("the file is shorter than its {blocks} header blocks")));
    }
    for i in 0..params.min(blocks * 4) {
        let Some((k, v)) = record(i) else { break };
        if k.is_empty() {
            continue;
        }
        map.insert(k.clone(), v.clone());
        header.push((k, v));
    }
    let get = |k: &str| map.get(k).map(String::as_str);
    let number = |k: &str| -> Result<usize, IoError> {
        get(k).and_then(|v| v.parse().ok()).ok_or_else(|| fail(format!("the {k} record is missing or not a number")))
    };
    let format = get("FORMAT").unwrap_or("BINARY").to_ascii_uppercase();
    let big = format.contains("BIG_END");
    let channels = number("CHANNELS")?;
    let per_frame = number("PTS_PER_FRAME")?;
    let per_group = number("PTS_PER_GROUP")?;
    let frames = number("FRAMES")?;
    if channels == 0 || per_frame == 0 || per_group == 0 {
        return Err(fail("CHANNELS, PTS_PER_FRAME and PTS_PER_GROUP must be above 0".into()));
    }
    let half = get("HALF_FRAMES").is_some_and(|v| v.trim() == "1");
    let mut points = frames * per_frame + if half { per_frame / 2 } else { 0 };
    let dt: f64 = get("DELTA_T").and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let data_type = get("DATA_TYPE").unwrap_or("SHORT_INTEGER").to_ascii_uppercase();
    let width = match data_type.as_str() {
        "SHORT_INTEGER" => 2,
        "FLOATING_POINT" => 4,
        other => return Err(fail(format!("the data type {other} is not read (SHORT_INTEGER or FLOATING_POINT)"))),
    };
    let mut warnings = Vec::new();
    let data = &bytes[blocks * 512..];
    let groups = points.div_ceil(per_group);
    let stride = per_group * channels * width;
    let available = data.len().div_ceil(stride);
    if available < groups {
        // A short file: keep the complete groups.
        let kept = (data.len() / stride) * per_group;
        warnings.push(format!("the file holds {kept} of the {points} points of each channel; the rest is left out"));
        points = kept;
    }
    if points > MAX_POINTS {
        return Err(fail(format!("{points} points per channel are more than {MAX_POINTS}")));
    }
    let value = |at: usize| -> f64 {
        let b = &data[at..at + width];
        match (width, big) {
            (2, false) => f64::from(i16::from_le_bytes([b[0], b[1]])),
            (2, true) => f64::from(i16::from_be_bytes([b[0], b[1]])),
            (_, false) => f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            (_, true) => f64::from(f32::from_be_bytes([b[0], b[1], b[2], b[3]])),
        }
    };
    let mut sheet = Worksheet::new("Data");
    let time = (0..points).map(|i| i as f64 * dt).collect();
    let mut col = Column::new(ColumnId(1), default_short_name(0), Designation::X, ColumnData::numeric(time));
    col.long_name = "Time".into();
    col.units = get("UNITS.TIME").unwrap_or("s").to_string();
    sheet.columns.push(col);
    for ch in 0..channels {
        let n = ch + 1;
        let scale: f64 = get(&format!("SCALE.CHAN_{n}")).and_then(|v| v.parse().ok()).unwrap_or(1.0);
        let values: Vec<f64> = (0..points)
            .map(|i| {
                let (g, j) = (i / per_group, i % per_group);
                value(g * stride + (ch * per_group + j) * width) * scale
            })
            .collect();
        let index = sheet.columns.len();
        let mut col = Column::new(
            ColumnId(index as u64 + 1),
            default_short_name(index),
            Designation::Y,
            ColumnData::numeric(values),
        );
        col.long_name =
            get(&format!("DESC.CHAN_{n}")).filter(|d| !d.is_empty()).map_or(format!("Channel {n}"), str::to_string);
        col.units = get(&format!("UNITS.CHAN_{n}")).unwrap_or("").to_string();
        col.comments = format!("RPC III channel {n}, scale {scale}");
        sheet.columns.push(col);
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.to_string();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource { path: file_name.to_string(), importer: "rpc3".to_string() });
    Ok(Rpc3Import { workbook, header, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An RPC III file from header records and the raw data bytes.
    fn file(records: &[(&str, &str)], data: &[u8]) -> Vec<u8> {
        let blocks = (records.len() + 3).div_ceil(4).max(1);
        let mut all: Vec<(String, String)> = vec![
            (
                "FORMAT".into(),
                records.iter().find(|r| r.0 == "FORMAT").map_or("BINARY_IEEE_LITTLE_END", |r| r.1).into(),
            ),
            ("NUM_HEADER_BLOCKS".into(), blocks.to_string()),
            ("NUM_PARAMS".into(), (records.iter().filter(|r| r.0 != "FORMAT").count() + 3).to_string()),
        ];
        all.extend(records.iter().filter(|r| r.0 != "FORMAT").map(|(k, v)| (k.to_string(), v.to_string())));
        let mut out = vec![0u8; blocks * 512];
        for (i, (k, v)) in all.iter().enumerate() {
            out[i * 128..i * 128 + k.len()].copy_from_slice(k.as_bytes());
            out[i * 128 + 32..i * 128 + 32 + v.len()].copy_from_slice(v.as_bytes());
        }
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn short_integer_channels_come_out_scaled_in_group_order() {
        // 2 channels, 2 frames of 3 points, groups of 4: group 1 = ch1 p0..3, ch2 p0..3; group 2 = ch1 p4..5 (+pad).
        let ch1 = [1i16, 2, 3, 4, 5, 6, 0, 0];
        let ch2 = [10i16, 20, 30, 40, 50, 60, 0, 0];
        let mut data = Vec::new();
        for g in 0..2 {
            for ch in [&ch1, &ch2] {
                for v in &ch[g * 4..g * 4 + 4] {
                    data.extend_from_slice(&v.to_le_bytes());
                }
            }
        }
        let bytes = file(
            &[
                ("CHANNELS", "2"),
                ("DELTA_T", "0.5"),
                ("PTS_PER_FRAME", "3"),
                ("PTS_PER_GROUP", "4"),
                ("FRAMES", "2"),
                ("DATA_TYPE", "SHORT_INTEGER"),
                ("SCALE.CHAN_1", "0.1"),
                ("DESC.CHAN_1", "Load"),
                ("UNITS.CHAN_1", "kN"),
                ("SCALE.CHAN_2", "2"),
            ],
            &data,
        );
        assert!(looks_like_rpc3(&bytes));
        let r = read_rpc3(&bytes, "test.rsp").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.columns.len(), 3);
        assert_eq!(s.columns[0].numeric().unwrap(), [0.0, 0.5, 1.0, 1.5, 2.0, 2.5]);
        let load = s.columns[1].numeric().unwrap();
        for (a, b) in load.iter().zip([0.1, 0.2, 0.3, 0.4, 0.5, 0.6]) {
            assert!((a - b).abs() < 1e-12, "{load:?}");
        }
        assert_eq!((s.columns[1].long_name.as_str(), s.columns[1].units.as_str()), ("Load", "kN"));
        assert_eq!(s.columns[2].numeric().unwrap(), [20.0, 40.0, 60.0, 80.0, 100.0, 120.0]);
        assert_eq!(s.columns[2].long_name, "Channel 2");
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn big_endian_floats_and_short_files() {
        let vals = [1.5f32, -2.25, 3.0, 4.75];
        let data: Vec<u8> = vals.iter().flat_map(|v| v.to_be_bytes()).collect();
        let records = [
            ("FORMAT", "BINARY_IEEE_BIG_END"),
            ("CHANNELS", "1"),
            ("PTS_PER_FRAME", "2"),
            ("PTS_PER_GROUP", "2"),
            ("FRAMES", "2"),
            ("DATA_TYPE", "FLOATING_POINT"),
        ];
        let r = read_rpc3(&file(&records, &data), "f.rsp").unwrap();
        assert_eq!(r.workbook.sheets[0].columns[1].numeric().unwrap(), [1.5, -2.25, 3.0, 4.75]);
        // Only the first group is in the file.
        let r = read_rpc3(&file(&records, &data[..8]), "f.rsp").unwrap();
        assert_eq!(r.workbook.sheets[0].columns[1].numeric().unwrap(), [1.5, -2.25]);
        assert!(r.warnings[0].contains("2 of the 4 points"));
        assert!(read_rpc3(b"x,y\n1,2\n", "t.csv").is_err());
        let bad = [
            ("CHANNELS", "1"),
            ("PTS_PER_FRAME", "2"),
            ("PTS_PER_GROUP", "2"),
            ("FRAMES", "1"),
            ("DATA_TYPE", "DOUBLE"),
        ];
        assert!(read_rpc3(&file(&bad, &[0; 16]), "b.rsp").is_err());
    }
}
