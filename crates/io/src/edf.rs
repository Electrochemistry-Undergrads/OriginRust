//! EDF and BDF biosignal recordings (`.edf`, `.bdf`, `.rec`) as workbooks (T650; `docs/spec/import-edf.md`). The
//! reading follows the public European Data Format; the workbook is laid out as Origin 2016's EDF filter (`ImpEDF`)
//! did for hand-made files.
//!
//! A 256-byte ASCII header (version `0`, or `\xFFBIOSEMI` for BDF; patient, recording, start date `dd.mm.yy` and
//! time `hh.mm.ss`, header size, a reserved field that starts `EDF+` in EDF+ files, the number of data records, the
//! record duration in seconds and the number of signals) is followed by 256 bytes per signal (label, transducer,
//! physical dimension, physical and digital minimum and maximum, prefiltering, samples per record). Each data record
//! then holds every signal's samples in turn: 16-bit (EDF) or 24-bit (BDF) little-endian integers.
//!
//! As Origin: one sheet named after the file, a Y column per signal with the label as long name, the physical
//! dimension as units and the rate (`2 Hz`) as comment. Samples scale as Origin scaled them,
//! `(d - trunc((dmax + dmin) / 2)) * (pmax - pmin) / (dmax - dmin) + (pmax + pmin) / 2` (the EDF standard's
//! `(d - dmin) * gain + pmin` differs by under a step). Each column has a sampling interval starting at the
//! recording's start as a date number, in steps of the whole duration / (samples - 1) days (taken from the start and end date numbers, as Origin did, so
//! it carries their rounding), named by the label. Origin
//! refuses EDF+ files; Sheaf reads them and leaves out their `EDF Annotations` signals.

use crate::error::IoError;
use sheaf_core::ColumnId;
use sheaf_core::column::{Column, ColumnData, Designation, default_short_name};
use sheaf_core::datetime;
use sheaf_core::sampling::SamplingInterval;
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most samples read per signal, and the most signals.
const MAX_SAMPLES: usize = 50_000_000;
const MAX_SIGNALS: usize = 4096;

fn field(bytes: &[u8], at: usize, len: usize) -> String {
    bytes.get(at..at + len).map_or(String::new(), |b| String::from_utf8_lossy(b).trim().to_string())
}

fn number(bytes: &[u8], at: usize, len: usize) -> Option<f64> {
    field(bytes, at, len).parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Whether `bytes` start like an EDF or BDF file: the version field and a header size that fits the signal count.
pub fn looks_like_edf(bytes: &[u8]) -> bool {
    if bytes.len() < 512 || !(bytes.starts_with(b"0       ") || bytes.starts_with(b"\xffBIOSEMI")) {
        return false;
    }
    let ns = number(bytes, 252, 4).unwrap_or(0.0);
    let size = number(bytes, 184, 8).unwrap_or(0.0);
    ns >= 1.0 && size == 256.0 * (ns + 1.0)
}

/// What an EDF or BDF file gave.
#[derive(Debug, Clone)]
pub struct EdfImport {
    pub workbook: Workbook,
    /// Header facts: patient, recording, start, records, record duration, format.
    pub header: Vec<(String, String)>,
    pub warnings: Vec<String>,
}

/// The start date and time as a date number (`dd.mm.yy`, years 85-99 are 1985-1999 and 00-84 2000-2084).
fn start(date: &str, time: &str) -> Option<f64> {
    let nums = |s: &str| -> Option<Vec<u32>> { s.split(['.', ':']).map(|p| p.trim().parse().ok()).collect() };
    let d = nums(date)?;
    let t = nums(time)?;
    if d.len() != 3 || t.len() != 3 {
        return None;
    }
    let year = i64::from(d[2]) + if d[2] >= 85 { 1900 } else { 2000 };
    Some(datetime::date_value(year, d[1], d[0])? + datetime::time_value(t[0], t[1], f64::from(t[2]))?)
}

/// Reads the bytes of an EDF or BDF file; `source` is its path, which names the sheet.
pub fn read_edf(bytes: &[u8], source: &str) -> Result<EdfImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if !looks_like_edf(bytes) {
        return Err(fail("this is not an EDF or BDF file (no version field and matching header size)".into()));
    }
    let bdf = bytes[0] == 0xff;
    let width = if bdf { 3 } else { 2 };
    let ns = number(bytes, 252, 4).unwrap_or(0.0) as usize;
    if ns > MAX_SIGNALS {
        return Err(fail(format!("{ns} signals")));
    }
    let reserved = field(bytes, 192, 44);
    let plus = reserved.starts_with("EDF+") || reserved.starts_with("BDF+");
    let duration = number(bytes, 244, 8).filter(|d| *d > 0.0).ok_or_else(|| fail("no record duration".into()))?;
    let sig = |offset: usize, len: usize, i: usize| field(bytes, 256 + offset * ns + len * i, len);
    let num = |offset: usize, i: usize| number(bytes, 256 + offset * ns + 8 * i, 8);
    struct Signal {
        label: String,
        dim: String,
        samples: usize,
        gain: f64,
        mid_d: i64,
        mid_p: f64,
    }
    let mut signals = Vec::with_capacity(ns);
    for i in 0..ns {
        let label = sig(0, 16, i);
        let (pmin, pmax) = (num(104, i).unwrap_or(0.0), num(112, i).unwrap_or(1.0));
        let (dmin, dmax) = (num(120, i).unwrap_or(0.0), num(128, i).unwrap_or(1.0));
        let samples = num(216, i).unwrap_or(0.0).max(0.0) as usize;
        let gain = if dmax != dmin { (pmax - pmin) / (dmax - dmin) } else { 1.0 };
        // Origin's centre: the digital mid-point truncated toward zero.
        let mid_d = (dmax as i64 + dmin as i64) / 2;
        signals.push(Signal { label, dim: sig(96, 8, i), samples, gain, mid_d, mid_p: (pmax + pmin) / 2.0 });
    }
    let record_samples: usize = signals.iter().map(|s| s.samples).sum();
    let record_bytes = record_samples * width;
    if record_bytes == 0 {
        return Err(fail("the signals hold no samples".into()));
    }
    let header_size = 256 * (ns + 1);
    let available = (bytes.len() - header_size) / record_bytes;
    let mut warnings = Vec::new();
    let records = match number(bytes, 236, 8) {
        Some(n) if n >= 0.0 && (n as usize) <= available => n as usize,
        Some(n) if n >= 0.0 => {
            warnings.push(format!("the header says {n} data records but the file holds {available}"));
            available
        }
        _ => available,
    };
    if reserved.starts_with("EDF+D") || reserved.starts_with("BDF+D") {
        warnings.push("an EDF+D recording may have gaps; the time runs on without them".to_string());
    }
    let x0 = start(&field(bytes, 168, 8), &field(bytes, 176, 8)).unwrap_or_else(|| {
        warnings.push("the start date or time cannot be read; the time starts at 0".to_string());
        0.0
    });
    let total = records as f64 * duration;
    let mut sheet = Worksheet::new({
        let name: String = stem.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    let mut first_sample = 0;
    for s in &signals {
        let offset = first_sample;
        first_sample += s.samples;
        if (plus && s.label == "EDF Annotations") || s.label == "BDF Annotations" || s.samples == 0 {
            continue;
        }
        let n = s.samples * records;
        if n > MAX_SAMPLES {
            return Err(fail(format!("signal {} has {n} samples", s.label)));
        }
        let mut values = Vec::with_capacity(n);
        for r in 0..records {
            let base = header_size + r * record_bytes + offset * width;
            for k in 0..s.samples {
                let at = base + k * width;
                let d = if bdf {
                    i64::from(i32::from_le_bytes([0, bytes[at], bytes[at + 1], bytes[at + 2]]) >> 8)
                } else {
                    i64::from(i16::from_le_bytes([bytes[at], bytes[at + 1]]))
                };
                values.push((d - s.mid_d) as f64 * s.gain + s.mid_p);
            }
        }
        let at = sheet.columns.len();
        let mut col =
            Column::new(ColumnId(at as u64 + 1), default_short_name(at), Designation::Y, ColumnData::numeric(values));
        col.long_name = s.label.clone();
        col.units = s.dim.clone();
        col.comments = format!("{} Hz", s.samples as f64 / duration);
        // As Origin: the step between the start and end date numbers (so it carries their rounding), over n - 1.
        let inc = if n > 1 { ((x0 + total / 86_400.0) - x0) / (n - 1) as f64 } else { duration / 86_400.0 };
        col.sampling = Some(SamplingInterval { x0, inc, long_name: s.label.clone(), units: s.dim.clone() });
        sheet.columns.push(col);
    }
    if sheet.columns.is_empty() {
        return Err(fail("the file has no signals with samples".into()));
    }
    let header = vec![
        ("Patient".to_string(), field(bytes, 8, 80)),
        ("Recording".to_string(), field(bytes, 88, 80)),
        ("Start".to_string(), format!("{} {}", field(bytes, 168, 8), field(bytes, 176, 8))),
        ("Data records".to_string(), records.to_string()),
        ("Record duration".to_string(), format!("{duration} s")),
        (
            "Format".to_string(),
            if plus {
                reserved.chars().take(5).collect()
            } else if bdf {
                "BDF".into()
            } else {
                "EDF".into()
            },
        ),
    ];
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "edf"));
    Ok(EdfImport { workbook, header, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test signal: label, dimension, physical and digital range, samples per record, samples per record.
    struct S {
        label: &'static str,
        dim: &'static str,
        p: (f64, f64),
        d: (i64, i64),
        records: Vec<Vec<i64>>,
    }

    fn pad(s: &str, n: usize) -> Vec<u8> {
        let mut b = s.as_bytes().to_vec();
        b.resize(n, b' ');
        b
    }

    fn file(signals: &[S], duration: &str, reserved: &str, bdf: bool) -> Vec<u8> {
        let ns = signals.len();
        let records = signals[0].records.len();
        let mut h = if bdf { b"\xffBIOSEMI".to_vec() } else { pad("0", 8) };
        h.extend(pad("X X X hand", 80));
        h.extend(pad("Startdate 04-DEC-2026", 80));
        h.extend(pad("04.12.26", 8));
        h.extend(pad("10.20.30", 8));
        h.extend(pad(&(256 * (ns + 1)).to_string(), 8));
        h.extend(pad(reserved, 44));
        h.extend(pad(&records.to_string(), 8));
        h.extend(pad(duration, 8));
        h.extend(pad(&ns.to_string(), 4));
        let text = |f: &dyn Fn(&S) -> String, n: usize, h: &mut Vec<u8>| {
            for s in signals {
                h.extend(pad(&f(s), n));
            }
        };
        text(&|s: &S| s.label.into(), 16, &mut h);
        text(&|_: &S| "AgAgCl".into(), 80, &mut h);
        text(&|s: &S| s.dim.into(), 8, &mut h);
        text(&|s: &S| s.p.0.to_string(), 8, &mut h);
        text(&|s: &S| s.p.1.to_string(), 8, &mut h);
        text(&|s: &S| s.d.0.to_string(), 8, &mut h);
        text(&|s: &S| s.d.1.to_string(), 8, &mut h);
        text(&|_: &S| "HP:0.1Hz".into(), 80, &mut h);
        text(&|s: &S| s.records[0].len().to_string(), 8, &mut h);
        text(&|_: &S| String::new(), 32, &mut h);
        for r in 0..records {
            for s in signals {
                for v in &s.records[r] {
                    if bdf {
                        h.extend(&(*v as i32).to_le_bytes()[..3]);
                    } else {
                        h.extend((*v as i16).to_le_bytes());
                    }
                }
            }
        }
        h
    }

    fn values(r: &EdfImport, c: usize) -> Vec<f64> {
        r.workbook.sheets[0].columns[c].numeric().unwrap().to_vec()
    }

    fn close(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    #[test]
    fn two_signals_as_origin_read_them() {
        // Origin 2016 gave EEG 0, 99.9756, -100.0244, 50.0122 (no half-step offset) and Temp 30, 32.5 ... 34,
        // comments 2 Hz and 4 Hz, intervals from 2026-12-04 10:20:30 in steps of 2 s / 3 and 2 s / 7.
        let bytes = file(
            &[
                S {
                    label: "EEG Fp1",
                    dim: "uV",
                    p: (-100.0, 100.0),
                    d: (-2048, 2047),
                    records: vec![vec![0, 2047], vec![-2048, 1024]],
                },
                S {
                    label: "Temp",
                    dim: "degC",
                    p: (30.0, 40.0),
                    d: (0, 1000),
                    records: vec![vec![0, 250, 500, 1000], vec![100, 200, 300, 400]],
                },
            ],
            "1",
            "",
            false,
        );
        assert!(looks_like_edf(&bytes));
        let r = read_edf(&bytes, "C:/eeg/a.edf").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "a");
        assert!(close(&values(&r, 0), &[0.0, 99.975_579_975_579_98, -100.024_420_024_420_02, 50.012_210_012_210_01]));
        assert!(close(&values(&r, 1), &[30.0, 32.5, 35.0, 40.0, 31.0, 32.0, 33.0, 34.0]));
        let c = &s.columns[0];
        assert_eq!((c.long_name.as_str(), c.units.as_str(), c.comments.as_str()), ("EEG Fp1", "uV", "2 Hz"));
        assert_eq!(s.columns[1].comments, "4 Hz");
        let i = c.sampling.as_ref().unwrap();
        assert!((i.x0 - 2461378.4309027777).abs() < 1e-9, "{}", i.x0);
        assert!((i.inc - 7.71600753068924E-06).abs() < 1e-15);
        assert!((s.columns[1].sampling.as_ref().unwrap().inc - 3.3068603702953884E-06).abs() < 1e-15);
        assert_eq!(i.long_name, "EEG Fp1");
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn bdf_and_half_second_records() {
        // Origin: BDF -8388608 as -1000.0000596; a 0.5 s record of 3 ECG samples in steps of 0.25 s.
        let bytes = file(
            &[S {
                label: "Ch1",
                dim: "uV",
                p: (-1000.0, 1000.0),
                d: (-8388608, 8388607),
                records: vec![vec![-8388608, 8388607]],
            }],
            "1",
            "",
            true,
        );
        let r = read_edf(&bytes, "c.bdf").unwrap();
        assert!(close(&values(&r, 0), &[-1_000.000_059_604_648, 999.999_940_395_351_6]));
        let bytes = file(
            &[S { label: "ECG", dim: "mV", p: (-5.0, 5.0), d: (-32768, 32767), records: vec![vec![-32768, 0, 32767]] }],
            "0.5",
            "",
            false,
        );
        let r = read_edf(&bytes, "b2.edf").unwrap();
        assert!(close(&values(&r, 0), &[-5.0000762951094835, 0.0, 4.9999237048905165]));
        assert!(
            (r.workbook.sheets[0].columns[0].sampling.as_ref().unwrap().inc - 2.8936192393302917E-06).abs() < 1e-15
        );
        assert_eq!(r.workbook.sheets[0].columns[0].comments, "6 Hz");
    }

    #[test]
    fn edf_plus_leaves_out_annotations() {
        // Origin refuses EDF+; Sheaf reads the signals and leaves out the annotation channel.
        let bytes = file(
            &[
                S { label: "ECG", dim: "mV", p: (-5.0, 5.0), d: (-32768, 32767), records: vec![vec![1, 2, 3]] },
                S { label: "EDF Annotations", dim: "", p: (-1.0, 1.0), d: (-32768, 32767), records: vec![vec![0; 6]] },
            ],
            "1",
            "EDF+D",
            false,
        );
        let r = read_edf(&bytes, "plus.edf").unwrap();
        assert_eq!(r.workbook.sheets[0].columns.len(), 1);
        assert!(r.warnings.iter().any(|w| w.contains("EDF+D")), "{:?}", r.warnings);
        assert_eq!(r.header.last().unwrap().1, "EDF+D");
    }

    #[test]
    fn short_files_and_others() {
        let mut bytes = file(
            &[S { label: "A", dim: "V", p: (0.0, 1.0), d: (0, 1), records: vec![vec![0, 1], vec![1, 0]] }],
            "1",
            "",
            false,
        );
        bytes.truncate(bytes.len() - 2);
        let r = read_edf(&bytes, "cut.edf").unwrap();
        assert_eq!(values(&r, 0).len(), 2);
        assert!(r.warnings[0].contains("2 data records but the file holds 1"), "{:?}", r.warnings);
        assert!(!looks_like_edf(b"0       but not an edf file at all"));
        assert!(read_edf(&[b' '; 600], "x.edf").is_err());
    }
}
