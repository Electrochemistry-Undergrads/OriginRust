//! WAV sound files as workbooks (T647; `docs/spec/import-wav.md`). The layout is the one Origin 2016's Sound (WAV)
//! filter (`ImpWAV`) gave hand-made files: one sheet named after the file, one column per channel holding the raw
//! sample values, named after the file (`name` for one channel, `name-Left` and `name-Right` for two), the file's path
//! as the comment, and a sampling interval from 0 in steps of 1/rate named Time in second, so plots run over time
//! with no X column.
//!
//! The file is RIFF: `RIFF`, a size, `WAVE`, then chunks (an id, a little-endian size, the bytes, padded to an even
//! length). `fmt ` holds the format tag (1 integer PCM, 3 IEEE float, 0xFFFE extensible, whose sub-format's first two
//! bytes are the tag), the channels, the sample rate, the block size and the bits per sample; `data` holds the frames,
//! one sample per channel each. Origin reads 8, 16 and 32-bit PCM of one or two channels (8-bit values unsigned, 0 to
//! 255) and refuses 24-bit, float and more channels; Argos reads those too.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::sampling::SamplingInterval;
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most frames read.
const MAX_FRAMES: usize = 50_000_000;

/// Whether `bytes` start like a WAV file: `RIFF`, a size and `WAVE`.
pub fn looks_like_wav(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
}

/// What a WAV file gave.
#[derive(Debug, Clone)]
pub struct WavImport {
    pub workbook: Workbook,
    pub channels: usize,
    pub rate: u32,
    /// The bits per sample, and whether the samples are floats.
    pub bits: u16,
    pub float: bool,
    pub warnings: Vec<String>,
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// One sample of `width` bytes.
fn sample(b: &[u8], float: bool) -> f64 {
    match (b.len(), float) {
        (1, _) => f64::from(b[0]),
        (2, _) => f64::from(i16::from_le_bytes([b[0], b[1]])),
        (3, _) => f64::from(i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8),
        (4, false) => f64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        (4, true) => f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        _ => f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
    }
}

/// Reads the bytes of a WAV file; `source` is its path, which names the sheet and columns.
pub fn read_wav(bytes: &[u8], source: &str) -> Result<WavImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if !looks_like_wav(bytes) {
        return Err(fail("this is not a WAV file (no RIFF WAVE header)".into()));
    }
    let mut warnings = Vec::new();
    let mut format: Option<&[u8]> = None;
    let mut data: Option<&[u8]> = None;
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32_at(bytes, at + 4) as usize;
        let start = at + 8;
        let end = start.saturating_add(size).min(bytes.len());
        if id == b"fmt " {
            format = Some(&bytes[start..end]);
        } else if id == b"data" {
            if start.saturating_add(size) > bytes.len() {
                warnings.push(format!("the data chunk says {size} bytes but the file holds {}", end - start));
            }
            data = Some(&bytes[start..end]);
            if format.is_some() {
                break;
            }
        }
        at = start.saturating_add(size).saturating_add(size & 1);
    }
    let Some(fmt) = format.filter(|f| f.len() >= 16) else {
        return Err(fail("the file has no fmt chunk".into()));
    };
    let Some(data) = data else {
        return Err(fail("the file has no data chunk".into()));
    };
    let mut tag = u16_at(fmt, 0);
    let channels = usize::from(u16_at(fmt, 2));
    let rate = u32_at(fmt, 4);
    let block = usize::from(u16_at(fmt, 12));
    let bits = u16_at(fmt, 14);
    if tag == 0xFFFE && fmt.len() >= 26 {
        tag = u16_at(fmt, 24);
    }
    let width = usize::from(bits).div_ceil(8);
    let float = tag == 3;
    let readable = match tag {
        1 => (1..=4).contains(&width),
        3 => width == 4 || width == 8,
        _ => false,
    };
    if !readable {
        return Err(fail(format!("format tag {tag} with {bits} bits per sample is not read (PCM and float are)")));
    }
    if channels == 0 || rate == 0 {
        return Err(fail(format!("{channels} channels at {rate} samples per second")));
    }
    let block = if block >= channels * width { block } else { channels * width };
    let frames = data.len() / block;
    if frames > MAX_FRAMES {
        return Err(fail(format!("{frames} frames are more than {MAX_FRAMES}")));
    }
    if data.len() % block != 0 {
        warnings.push(format!("{} bytes after the last whole frame were not read", data.len() % block));
    }
    let mut sheet = Worksheet::new({
        let name: String = stem.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    for ch in 0..channels {
        let values: Vec<f64> =
            (0..frames).map(|f| sample(&data[f * block + ch * width..f * block + (ch + 1) * width], float)).collect();
        let mut col =
            Column::new(ColumnId(ch as u64 + 1), default_short_name(ch), Designation::Y, ColumnData::numeric(values));
        col.long_name = match (channels, ch) {
            (1, _) => stem.clone(),
            (2, 0) => format!("{stem}-Left"),
            (2, _) => format!("{stem}-Right"),
            _ => format!("{stem}-Channel {}", ch + 1),
        };
        col.comments = source.to_string();
        col.sampling = Some(SamplingInterval {
            x0: 0.0,
            inc: 1.0 / f64::from(rate),
            long_name: "Time".to_string(),
            units: "second".to_string(),
        });
        sheet.columns.push(col);
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "wav"));
    Ok(WavImport { workbook, channels, rate, bits, float, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAV file of `tag`, `channels`, `rate` and `bits`, with `data` as its samples and an optional extra chunk.
    fn file(tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8], extra: bool) -> Vec<u8> {
        let block = channels * bits.div_ceil(8);
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&tag.to_le_bytes());
        fmt.extend_from_slice(&channels.to_le_bytes());
        fmt.extend_from_slice(&rate.to_le_bytes());
        fmt.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
        fmt.extend_from_slice(&block.to_le_bytes());
        fmt.extend_from_slice(&bits.to_le_bytes());
        let mut body = b"WAVE".to_vec();
        body.extend_from_slice(b"fmt ");
        body.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        body.extend_from_slice(&fmt);
        if extra {
            body.extend_from_slice(b"LIST\x05\x00\x00\x00INFOx\x00");
        }
        body.extend_from_slice(b"data");
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(data);
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    fn values(r: &WavImport, c: usize) -> Vec<f64> {
        r.workbook.sheets[0].columns[c].numeric().unwrap().to_vec()
    }

    #[test]
    fn stereo_16_bit_reads_as_origin_did() {
        // Origin 2016 gave this file's samples as they are, in columns s16-Left and s16-Right, with the interval
        // 0, 1/8000 named Time in second.
        let samples: Vec<u8> = [0i16, -1, 1000, -1001, 32767, -32768, -32768, 32767, 16384, -16385]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let r = read_wav(&file(1, 2, 8000, 16, &samples, false), "C:/data/s16.wav").unwrap();
        assert_eq!(values(&r, 0), [0.0, 1000.0, 32767.0, -32768.0, 16384.0]);
        assert_eq!(values(&r, 1), [-1.0, -1001.0, -32768.0, 32767.0, -16385.0]);
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "s16");
        assert_eq!(s.columns[0].long_name, "s16-Left");
        assert_eq!(s.columns[1].long_name, "s16-Right");
        assert_eq!(s.columns[1].comments, "C:/data/s16.wav");
        assert!(s.columns.iter().all(|c| c.designation == Designation::Y));
        let interval = s.columns[0].sampling.as_ref().unwrap();
        assert_eq!((interval.x0, interval.inc), (0.0, 0.000125));
        assert_eq!((interval.long_name.as_str(), interval.units.as_str()), ("Time", "second"));
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn eight_and_thirty_two_bit_and_a_list_chunk() {
        // As Origin: 8-bit values unsigned (0 to 255), one channel named after the file; 32-bit as they are.
        let r = read_wav(&file(1, 1, 100, 8, &[128, 0, 255, 192], true), "u8.wav").unwrap();
        assert_eq!(values(&r, 0), [128.0, 0.0, 255.0, 192.0]);
        assert_eq!(r.workbook.sheets[0].columns[0].long_name, "u8");
        let samples: Vec<u8> = [1i32, i32::MIN].iter().flat_map(|v| v.to_le_bytes()).collect();
        let r = read_wav(&file(1, 1, 1000, 32, &samples, false), "s32.wav").unwrap();
        assert_eq!(values(&r, 0), [1.0, -2147483648.0]);
    }

    #[test]
    fn what_origin_refuses_is_read() {
        // 24-bit, float and three channels, which Origin 2016 does not import.
        let s24: Vec<u8> = [0i32, 8388607, -8388608, -1].iter().flat_map(|v| v.to_le_bytes()[..3].to_vec()).collect();
        assert_eq!(
            values(&read_wav(&file(1, 1, 1000, 24, &s24, false), "a.wav").unwrap(), 0),
            [0.0, 8388607.0, -8388608.0, -1.0]
        );
        let f32s: Vec<u8> = [0.5f32, -0.25, 1.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let r = read_wav(&file(3, 1, 1000, 32, &f32s, false), "f.wav").unwrap();
        assert_eq!(values(&r, 0), [0.5, -0.25, 1.0]);
        assert!(r.float);
        let tri: Vec<u8> = [1i16, 2, 3, 4, 5, 6].iter().flat_map(|v| v.to_le_bytes()).collect();
        let r = read_wav(&file(1, 3, 50, 16, &tri, false), "tri.wav").unwrap();
        assert_eq!(values(&r, 2), [3.0, 6.0]);
        assert_eq!(r.workbook.sheets[0].columns[2].long_name, "tri-Channel 3");
    }

    #[test]
    fn extensible_and_broken_files() {
        // WAVE_FORMAT_EXTENSIBLE: the sub-format's first two bytes give the tag.
        let mut bytes = file(0xFFFE, 1, 1000, 16, &[1, 0, 2, 0, 3], false);
        let fmt_at = 20;
        let mut ext = bytes[fmt_at..fmt_at + 16].to_vec();
        ext.extend_from_slice(&22u16.to_le_bytes());
        ext.extend_from_slice(&16u16.to_le_bytes());
        ext.extend_from_slice(&4u32.to_le_bytes());
        ext.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
        bytes.splice(fmt_at..fmt_at + 16, ext);
        bytes[16..20].copy_from_slice(&40u32.to_le_bytes());
        let r = read_wav(&bytes, "x.wav").unwrap();
        assert_eq!(values(&r, 0), [1.0, 2.0]);
        assert!(r.warnings.iter().any(|w| w.contains("1 bytes after")), "{:?}", r.warnings);
        let e = read_wav(&file(2, 1, 1000, 4, &[0, 0], false), "adpcm.wav").unwrap_err().to_string();
        assert!(e.contains("format tag 2"), "{e}");
        assert!(read_wav(b"RIFF\0\0\0\0WAVE", "e.wav").unwrap_err().to_string().contains("no fmt chunk"));
        assert!(!looks_like_wav(b"RIFF\0\0\0\0AVI "));
    }
}
