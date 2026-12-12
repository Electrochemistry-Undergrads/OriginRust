//! Axon Binary Format files (pCLAMP / Clampex `.abf`, ABF 1.x and 2.x) as workbooks (T663; `docs/spec/import-abf.md`).
//! The workbook is laid out as Origin 2016's pCLAMP filter (`imppClamp`, its Origin C in `pCLAMPImport.h`) did for
//! Origin's own pCLAMP samples; the bytes are read as Axon's published ABF layouts (Origin leaves that to Axon's DLL).
//!
//! ABF 1.x: a header that starts `ABF ` with the version (float32 at 4), the operation mode (8: 1 variable-length
//! events, 2 fixed-length events, 3 gap-free, 4 oscilloscope, 5 episodic), the sample count (10), sweeps (16), the data
//! block (40, in 512-byte blocks), the synch array (92, 96), the number format (100: 0 int16, 1 float32), the channel
//! count (120), the sample interval in µs (122, for all channels together), the synch time unit (130), samples per
//! sweep (138), the sweep start-to-start time (178), the ADC range and resolution (244, 252), the sampling sequence
//! (410), channel names (442, 10 bytes each) and units (602, 8 bytes) and per physical channel the programmable gain
//! (730), instrument scale and offset (922, 986), signal gain and offset (1050, 1114) and, from version 1.65, the
//! telegraph switch and additional gain (4512, 4576). ABF 2.x (`ABF2`) holds the same in sections (protocol, ADC,
//! strings, data, synch array) listed at 76.
//!
//! As Origin: one sheet Sheet1 and the book long name the file name. A gap-free file gives a column per channel
//! (short name Ch0, Ch1 ...; long name and comment the channel name; its units); other modes a column per channel and
//! sweep (Ep1, Ep2 ... or Ch0Ep1 with several channels; long name "<name> #ep<n>", comment the name). Each column's
//! sampling interval is the sweep's start time and the per-channel interval in ms, named Time. Values are scaled to
//! the channel's units: raw × range / resolution / (scale × signal gain × programmable gain × telegraph gain) +
//! instrument offset − signal offset. Origin's stimulus (DAC) and math columns are not made; pCLAMP files older than
//! ABF are refused.

use crate::error::IoError;
use sheaf_core::ColumnId;
use sheaf_core::column::{Column, ColumnData, Designation};
use sheaf_core::sampling::SamplingInterval;
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most samples read.
const MAX_SAMPLES: usize = 200_000_000;

/// What an ABF file gave.
#[derive(Debug, Clone)]
pub struct AbfImport {
    pub workbook: Workbook,
    /// The ABF version ("1.4", "2.0").
    pub version: String,
    /// The operation mode's name.
    pub mode: &'static str,
    pub warnings: Vec<String>,
}

/// Whether `bytes` start like an ABF file.
pub fn looks_like_abf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"ABF ") || bytes.starts_with(b"ABF2")
}

/// One analog input channel.
struct Channel {
    name: String,
    units: String,
    /// raw × scale + offset gives the value in the channel's units.
    scale: f32,
    offset: f32,
}

/// What both versions give.
struct Header {
    version: String,
    mode: i16,
    float_data: bool,
    /// The per-channel sample interval in µs.
    interval: f64,
    /// Sweeps as (start in ms, first sample, samples) over all channels interleaved.
    sweeps: Vec<(f64, usize, usize)>,
    channels: Vec<Channel>,
    data_start: usize,
    samples: usize,
}

fn le<const N: usize>(b: &[u8], at: usize) -> Result<[u8; N], String> {
    b.get(at..at + N).and_then(|s| s.try_into().ok()).ok_or_else(|| "the header ends early".to_string())
}

fn i16_at(b: &[u8], at: usize) -> Result<i16, String> {
    Ok(i16::from_le_bytes(le(b, at)?))
}

fn i32_at(b: &[u8], at: usize) -> Result<i32, String> {
    Ok(i32::from_le_bytes(le(b, at)?))
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(le(b, at)?))
}

fn f32_at(b: &[u8], at: usize) -> Result<f64, String> {
    Ok(f64::from(f32::from_le_bytes(le(b, at)?)))
}

fn text(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    b[..end].iter().map(|&c| char::from(c)).collect::<String>().trim().to_string()
}

/// The scale and offset of a channel from its gains, in single precision as Axon's reader (and Origin's float
/// columns) work.
fn scaling(range: f64, resolution: f64, gains: [f64; 4], inst_offset: f64, sig_offset: f64) -> (f32, f32) {
    let gain: f32 = gains.iter().map(|g| if *g == 0.0 { 1.0 } else { *g as f32 }).product();
    let res = if resolution == 0.0 { 32768.0 } else { resolution as f32 };
    (range as f32 / res / gain, inst_offset as f32 - sig_offset as f32)
}

/// Sweeps from a synch array (start, length) or, without one, of equal length one after the other.
#[allow(clippy::too_many_arguments)]
fn sweeps(
    b: &[u8],
    synch: Option<(usize, usize)>,
    synch_unit: f64,
    mode: i16,
    count: usize,
    per_sweep: usize,
    start_to_start: f64,
    samples: usize,
    sample_us: f64,
) -> Result<Vec<(f64, usize, usize)>, String> {
    if mode == 3 {
        return Ok(vec![(0.0, 0, samples)]);
    }
    let mut out = Vec::new();
    let mut first = 0;
    if let Some((at, n)) = synch.filter(|s| s.1 > 0) {
        for i in 0..n {
            let start = f64::from(i32_at(b, at + 8 * i)?);
            let len = i32_at(b, at + 8 * i + 4)?.max(0) as usize;
            let us = if synch_unit == 0.0 { start * sample_us } else { start * synch_unit };
            out.push((us / 1000.0, first, len));
            first += len;
        }
    } else {
        let per = if per_sweep == 0 { samples / count.max(1) } else { per_sweep };
        for i in 0..count.max(1) {
            let ms = if start_to_start > 0.0 {
                i as f64 * start_to_start * 1000.0
            } else {
                (i * per) as f64 * sample_us / 1000.0
            };
            out.push((ms, first, per));
            first += per;
        }
    }
    Ok(out)
}

fn header_v1(b: &[u8]) -> Result<Header, String> {
    let version = f32_at(b, 4)?;
    let mode = i16_at(b, 8)?;
    let samples = i32_at(b, 10)?.max(0) as usize;
    let count = i32_at(b, 16)?.max(0) as usize;
    let data_start = i32_at(b, 40)?.max(0) as usize * 512;
    let synch = (i32_at(b, 92)?.max(0) as usize * 512, i32_at(b, 96)?.max(0) as usize);
    let float_data = i16_at(b, 100)? == 1;
    let n = i16_at(b, 120)?.clamp(1, 16) as usize;
    let sample_us = f32_at(b, 122)?;
    let synch_unit = f32_at(b, 130)?;
    let per_sweep = i32_at(b, 138)?.max(0) as usize;
    let start_to_start = f32_at(b, 178)?;
    let (range, resolution) = (f32_at(b, 244)?, f64::from(i32_at(b, 252)?));
    let telegraph = version >= 1.65 && b.len() >= 6144;
    let mut channels = Vec::with_capacity(n);
    for i in 0..n {
        let p = i16_at(b, 410 + 2 * i)?.clamp(0, 15) as usize;
        let add = if telegraph && i16_at(b, 4512 + 2 * p)? != 0 { f32_at(b, 4576 + 4 * p)? } else { 1.0 };
        let gains = [f32_at(b, 922 + 4 * p)?, f32_at(b, 1050 + 4 * p)?, f32_at(b, 730 + 4 * p)?, add];
        let (scale, offset) = scaling(range, resolution, gains, f32_at(b, 986 + 4 * p)?, f32_at(b, 1114 + 4 * p)?);
        let name = text(b.get(442 + 10 * p..452 + 10 * p).ok_or("the header ends early")?);
        let units = text(b.get(602 + 8 * p..610 + 8 * p).ok_or("the header ends early")?);
        channels.push(Channel { name, units, scale, offset });
    }
    let sweeps = sweeps(b, Some(synch), synch_unit, mode, count, per_sweep, start_to_start, samples, sample_us)?;
    Ok(Header {
        version: format!("{}", (version * 100.0).round() / 100.0),
        mode,
        float_data,
        interval: sample_us * n as f64,
        sweeps,
        channels,
        data_start,
        samples,
    })
}

/// A section of an ABF 2 file: (byte start, entry size, entries).
fn section(b: &[u8], k: usize) -> Result<(usize, usize, usize), String> {
    let at = 76 + 16 * k;
    let n = i64::from_le_bytes(le(b, at + 8)?).max(0) as usize;
    Ok((u32_at(b, at)? as usize * 512, u32_at(b, at + 4)? as usize, n))
}

fn header_v2(b: &[u8]) -> Result<Header, String> {
    let v = le::<4>(b, 4)?;
    let version = format!("{}.{}", v[3], v[2]);
    let count = u32_at(b, 12)? as usize;
    let float_data = i16_at(b, 30)? == 1;
    let (proto, _, _) = section(b, 0)?;
    let (adc, adc_size, n) = section(b, 1)?;
    let (strings_at, strings_size, _) = section(b, 10)?;
    let (data_at, _, samples) = section(b, 11)?;
    let (synch_at, _, synch_n) = section(b, 15)?;
    let mode = i16_at(b, proto)?;
    let interval = f32_at(b, proto + 2)?;
    let synch_unit = f32_at(b, proto + 14)?;
    let per_sweep = i32_at(b, proto + 22)?.max(0) as usize;
    let start_to_start = f32_at(b, proto + 62)?;
    let (range, resolution) = (f32_at(b, proto + 110)?, f64::from(i32_at(b, proto + 118)?));
    // The strings: names after the creator's name, separated by NULs.
    let raw = b.get(strings_at..strings_at + strings_size).unwrap_or(&[]);
    let lower: Vec<u8> = raw.to_ascii_lowercase();
    let start = ["clampex", "clampfit", "axoscope", "patchxpress"]
        .iter()
        .filter_map(|k| lower.windows(k.len()).position(|w| w == k.as_bytes()))
        .min()
        .unwrap_or(0);
    let strings: Vec<String> = raw[start..].split(|&c| c == 0).map(text).collect();
    let string = |i: i32| if i <= 0 { String::new() } else { strings.get(i as usize).cloned().unwrap_or_default() };
    let n = n.clamp(1, 16);
    let mut channels = Vec::with_capacity(n);
    for i in 0..n {
        let a = adc + adc_size * i;
        let add = if i16_at(b, a + 2)? != 0 { f32_at(b, a + 6)? } else { 1.0 };
        let gains = [f32_at(b, a + 40)?, f32_at(b, a + 48)?, f32_at(b, a + 28)?, add];
        let (scale, offset) = scaling(range, resolution, gains, f32_at(b, a + 44)?, f32_at(b, a + 52)?);
        channels.push(Channel { name: string(i32_at(b, a + 74)?), units: string(i32_at(b, a + 78)?), scale, offset });
    }
    let sample_us = interval / n as f64;
    let synch = Some((synch_at, synch_n));
    let sweeps = sweeps(b, synch, synch_unit, mode, count, per_sweep, start_to_start, samples, sample_us)?;
    Ok(Header { version, mode, float_data, interval, sweeps, channels, data_start: data_at, samples })
}

/// Reads an ABF file; `source` is its path (its file name titles the book).
pub fn read_abf(bytes: &[u8], source: &str) -> Result<AbfImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    let h = if bytes.starts_with(b"ABF2") {
        header_v2(bytes)
    } else if bytes.starts_with(b"ABF ") {
        header_v1(bytes)
    } else {
        Err("this is not an ABF file (pCLAMP files older than ABF are not read)".to_string())
    }
    .map_err(fail)?;
    if h.samples > MAX_SAMPLES {
        return Err(fail(format!("{} samples", h.samples)));
    }
    let width = if h.float_data { 4 } else { 2 };
    let raw = |i: usize| -> Option<f64> {
        let at = h.data_start + i * width;
        let s = bytes.get(at..at + width)?;
        Some(if h.float_data {
            f64::from(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        } else {
            f64::from(i16::from_le_bytes([s[0], s[1]]))
        })
    };
    let n = h.channels.len();
    let mut warnings = Vec::new();
    let gap_free = h.mode == 3;
    let mut columns = Vec::new();
    for (c, ch) in h.channels.iter().enumerate() {
        for (s, &(start, first, len)) in h.sweeps.iter().enumerate() {
            let rows = len / n;
            // Capacity from the bytes present, not from a count a damaged header may give (T690).
            let mut values = Vec::with_capacity(rows.min(bytes.len() / width));
            for r in 0..rows {
                match raw(first + r * n + c) {
                    Some(v) if h.float_data => values.push(v),
                    Some(v) => values.push(f64::from(v as f32 * ch.scale + ch.offset)),
                    None => break,
                }
            }
            if values.len() < rows && c == 0 {
                warnings.push(format!("sweep {} is cut short by the end of the file", s + 1));
            }
            let short = match (gap_free, n) {
                (true, _) => format!("Ch{c}"),
                (false, 1) => format!("Ep{}", s + 1),
                (false, _) => format!("Ch{c}Ep{}", s + 1),
            };
            let mut col =
                Column::new(ColumnId(columns.len() as u64 + 1), short, Designation::Y, ColumnData::numeric(values));
            col.long_name =
                if gap_free { ch.name.clone() } else { format!("{} #ep{}", ch.name, s + 1).trim().to_string() };
            col.units = ch.units.clone();
            col.comments = ch.name.clone();
            col.sampling = Some(SamplingInterval {
                x0: start,
                inc: h.interval / 1000.0,
                long_name: "Time".to_string(),
                units: "ms".to_string(),
            });
            columns.push(col);
        }
    }
    if columns.iter().all(|c| c.numeric().is_none_or(<[f64]>::is_empty)) {
        return Err(fail("the file holds no samples".into()));
    }
    let mode = match h.mode {
        1 => "variable-length events",
        2 => "fixed-length events",
        3 => "gap-free",
        4 => "high-speed oscilloscope",
        5 => "episodic",
        _ => "unknown",
    };
    let mut sheet = Worksheet::new("Sheet1");
    sheet.columns = columns;
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "abf"));
    Ok(AbfImport { workbook, version: h.version, mode, warnings })
}

#[cfg(test)]
mod tests;
