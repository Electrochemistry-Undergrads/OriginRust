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
//! refuses EDF+ files; Argos reads them, and the timed annotations of their `EDF Annotations` (and BDF+'s
//! `BDF Annotations`) signals become a second sheet `Annotations` (onset, duration, text; Argos's own layout, not
//! measured in Origin). A file with only annotations, such as a hypnogram with a record duration of 0, opens with
//! that sheet alone.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::datetime;
use argos_core::datetime::{DatePattern, TimePattern};
use argos_core::format::NumberFormat;
use argos_core::sampling::SamplingInterval;
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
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

/// One timed annotation (EDF+ TAL text): its onset and duration in seconds from the recording's start.
#[derive(Debug, Clone, PartialEq)]
pub struct Annotation {
    pub onset: f64,
    pub duration: Option<f64>,
    pub text: String,
}

/// Reads the time-stamped annotations (TALs) of one record's annotation samples. Entries are separated by byte 0x00;
/// in each, the time stamp (`+onset`, then 0x15 and the duration when there is one) comes first and each text
/// follows its 0x14 mark. Returns the onset of the record's first entry when that entry has no text (the
/// time-keeping entry, which gives the record's start), the annotations, and how many entries were left out or
/// read incompletely (a bad time stamp or duration, or no end mark).
fn tals(raw: &[u8]) -> (Option<f64>, Vec<Annotation>, usize) {
    let finite = |s: &[u8]| std::str::from_utf8(s).ok().and_then(|t| t.parse::<f64>().ok()).filter(|v| v.is_finite());
    let mut start = None;
    let mut out = Vec::new();
    let mut bad = 0;
    for (n, entry) in raw.split(|b| *b == 0).filter(|e| !e.is_empty()).enumerate() {
        // An entry counts once as damaged, however many of its parts are.
        let mut damaged = false;
        let mut parts = entry.split(|b| *b == 0x14);
        let stamp = parts.next().unwrap_or_default();
        let mut texts: Vec<String> = parts.map(|t| String::from_utf8_lossy(t).into_owned()).collect();
        // The piece after the final mark is empty; without that mark the last text is cut short, so it is kept and counted.
        if entry.ends_with(&[0x14]) {
            texts.pop();
        } else {
            damaged = true;
        }
        let (onset_bytes, duration_bytes) = match stamp.iter().position(|b| *b == 0x15) {
            Some(i) => (&stamp[..i], Some(&stamp[i + 1..])),
            None => (stamp, None),
        };
        let duration = match duration_bytes {
            None => None,
            Some(d) => match finite(d).filter(|v| *v >= 0.0) {
                Some(v) => Some(v),
                None => {
                    damaged = true;
                    None
                }
            },
        };
        let onset = finite(onset_bytes);
        bad += usize::from(damaged || onset.is_none());
        let Some(onset) = onset else { continue };
        if n == 0 && texts.first().is_some_and(String::is_empty) {
            start = Some(onset);
        }
        out.extend(texts.into_iter().filter(|t| !t.is_empty()).map(|text| Annotation { onset, duration, text }));
    }
    (start, out, bad)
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
    let duration_field = number(bytes, 244, 8).filter(|d| *d >= 0.0);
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
    let too_large = || fail("the signals are too large for the file".into());
    let record_samples = signals.iter().try_fold(0usize, |a, s| a.checked_add(s.samples)).ok_or_else(too_large)?;
    let record_bytes = record_samples.checked_mul(width).ok_or_else(too_large)?;
    if record_bytes == 0 {
        return Err(fail("the signals hold no samples".into()));
    }
    let header_size = 256 * (ns + 1);
    let available =
        bytes.len().checked_sub(header_size).ok_or_else(|| fail("the file is shorter than its header".into()))?
            / record_bytes;
    let mut warnings = Vec::new();
    let records = match number(bytes, 236, 8) {
        Some(n) if n >= 0.0 && (n as usize) <= available => n as usize,
        Some(n) if n >= 0.0 => {
            warnings.push(format!("the header says {n} data records but the file holds {available}"));
            available
        }
        _ => available,
    };
    let is_annotation = |s: &Signal| (plus && s.label == "EDF Annotations") || s.label == "BDF Annotations";
    let mut offsets = Vec::with_capacity(ns);
    let mut next = 0;
    for s in &signals {
        offsets.push(next);
        next += s.samples;
    }
    // The timed annotations of every annotation signal; the first one's time-keeping entries give each record's start.
    let mut annotations = Vec::new();
    let mut starts: Vec<Option<f64>> = vec![None; records];
    let mut bad_entries = 0;
    let mut first_annotation = true;
    for (i, s) in signals.iter().enumerate() {
        if !is_annotation(s) || s.samples == 0 {
            continue;
        }
        for (r, start_of_record) in starts.iter_mut().enumerate() {
            let base = header_size + r * record_bytes + offsets[i] * width;
            let raw = bytes.get(base..base + s.samples * width).unwrap_or_default();
            let (st, found, bad) = tals(raw);
            if first_annotation {
                *start_of_record = st;
            }
            annotations.extend(found);
            bad_entries += bad;
        }
        first_annotation = false;
    }
    if bad_entries > 0 {
        warnings.push(format!("{bad_entries} annotation entries are malformed; the readable parts are kept"));
    }
    let has_data = signals.iter().any(|s| s.samples > 0 && !is_annotation(s));
    let duration = match duration_field {
        Some(d) if d > 0.0 => d,
        _ if has_data => return Err(fail("no record duration".into())),
        _ => 0.0,
    };
    // EDF+D and BDF+D with data: the record starts give the true times. Without any start the gaps cannot be seen,
    // so the warning stays; with starts but no gap the uniform sampling intervals are right and nothing is said.
    let edf_d = (reserved.starts_with("EDF+D") || reserved.starts_with("BDF+D")) && has_data;
    let mut gap_times = None;
    let first_start = starts.first().copied().flatten();
    if let Some(t0) = first_start {
        let mut t = t0;
        let mut times = Vec::with_capacity(records);
        for (r, st) in starts.iter().enumerate() {
            t = if r == 0 { t0 } else { st.unwrap_or(t + duration) };
            times.push(t);
        }
        let gaps = times.iter().enumerate().any(|(r, t)| (t - (t0 + r as f64 * duration)).abs() > 1e-6);
        if edf_d && gaps {
            gap_times = Some(times);
        }
    }
    if edf_d {
        if first_start.is_none() {
            warnings.push("an EDF+D recording may have gaps; the time runs on without them".to_string());
        } else if gap_times.is_some() {
            warnings.push("the recording has gaps; its times are in a Time column".to_string());
        }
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
    // The kind of each column, for Re-Import (`ImportSource::layout`).
    let mut kinds = String::new();
    let mut last_samples = None;
    for (i, s) in signals.iter().enumerate() {
        if is_annotation(s) || s.samples == 0 {
            continue;
        }
        let offset = offsets[i];
        let n = s.samples.saturating_mul(records);
        if n > MAX_SAMPLES {
            return Err(fail(format!("signal {} has {n} samples", s.label)));
        }
        // With gaps, a Time column (date numbers) before each change of samples per record; the data columns follow it.
        if let Some(times) = gap_times.as_ref().filter(|_| last_samples != Some(s.samples)) {
            let mut xs = Vec::with_capacity(n);
            for t in times {
                for k in 0..s.samples {
                    xs.push(x0 + (*t + k as f64 * duration / s.samples as f64) / 86_400.0);
                }
            }
            let at = sheet.columns.len();
            let mut time =
                Column::new(ColumnId(at as u64 + 1), default_short_name(at), Designation::X, ColumnData::numeric(xs));
            time.long_name = "Time".to_string();
            time.format = NumberFormat::DateTime(DatePattern::default(), TimePattern::HmsMs);
            sheet.columns.push(time);
            kinds.push('T');
            last_samples = Some(s.samples);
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
        // With gaps the times are in the Time column, so the sampling is left out.
        if gap_times.is_none() {
            let inc = if n > 1 { ((x0 + total / 86_400.0) - x0) / (n - 1) as f64 } else { duration / 86_400.0 };
            col.sampling = Some(SamplingInterval { x0, inc, long_name: s.label.clone(), units: s.dim.clone() });
        }
        sheet.columns.push(col);
        kinds.push('S');
    }
    let signal_sheet = !sheet.columns.is_empty();
    if !signal_sheet && annotations.is_empty() {
        return Err(fail("the file has no signals with samples".into()));
    }
    let annotation_count = annotations.len();
    let (mut sheets, mut layout) = (Vec::new(), Vec::new());
    // The annotations sheet is named after the signals' sheet only when that does not already take the name.
    let annotation_name =
        if signal_sheet && sheet.name.eq_ignore_ascii_case("Annotations") { "Annotations2" } else { "Annotations" };
    if signal_sheet {
        sheets.push(sheet);
        layout.push(kinds);
    }
    if !annotations.is_empty() {
        annotations.sort_by(|a, b| a.onset.total_cmp(&b.onset));
        let mut ann = Worksheet::new(annotation_name);
        let mut onset = Column::new(
            ColumnId(1),
            default_short_name(0),
            Designation::X,
            ColumnData::numeric(annotations.iter().map(|a| a.onset).collect()),
        );
        onset.long_name = "Onset".to_string();
        onset.units = "s".to_string();
        let mut duration_col = Column::new(
            ColumnId(2),
            default_short_name(1),
            Designation::Y,
            ColumnData::numeric(annotations.iter().map(|a| a.duration.unwrap_or(f64::NAN)).collect()),
        );
        duration_col.long_name = "Duration".to_string();
        duration_col.units = "s".to_string();
        let mut text = Column::new(
            ColumnId(3),
            default_short_name(2),
            Designation::Y,
            ColumnData::text(annotations.into_iter().map(|a| a.text).collect()),
        );
        text.long_name = "Text".to_string();
        ann.columns = vec![onset, duration_col, text];
        layout.push("A".repeat(ann.columns.len()));
        sheets.push(ann);
    }
    let mut header = vec![
        ("Patient".to_string(), field(bytes, 8, 80)),
        ("Recording".to_string(), field(bytes, 88, 80)),
        ("Start".to_string(), format!("{} {}", field(bytes, 168, 8), field(bytes, 176, 8))),
        ("Data records".to_string(), records.to_string()),
        ("Record duration".to_string(), format!("{duration} s")),
    ];
    if annotation_count > 0 {
        header.push(("Annotations".to_string(), annotation_count.to_string()));
    }
    header.push((
        "Format".to_string(),
        if plus {
            reserved.chars().take(5).collect()
        } else if bdf {
            "BDF".into()
        } else {
            "EDF".into()
        },
    ));
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = sheets;
    workbook.source = Some(ImportSource { layout, ..ImportSource::new(source, "edf") });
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

    /// One record of an annotation signal: `text` packed into 16-bit (or 24-bit) samples, zero-padded to `samples`.
    fn tal_samples(text: &[u8], samples: usize, bdf: bool) -> Vec<i64> {
        let width = if bdf { 3 } else { 2 };
        let mut b = text.to_vec();
        b.resize(samples * width, 0);
        b.chunks(width)
            .map(|c| {
                if bdf {
                    i64::from(i32::from_le_bytes([c[0], c[1], c[2], 0]))
                } else {
                    i64::from(i16::from_le_bytes([c[0], c[1]]))
                }
            })
            .collect()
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
        // Origin refuses EDF+; Argos reads the signals and leaves out the annotation channel.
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
    fn edf_plus_annotations_become_a_sheet() {
        let bytes = file(
            &[
                S {
                    label: "ECG",
                    dim: "mV",
                    p: (-5.0, 5.0),
                    d: (-32768, 32767),
                    records: vec![vec![1, 2, 3], vec![4, 5, 6]],
                },
                S {
                    label: "EDF Annotations",
                    dim: "",
                    p: (-1.0, 1.0),
                    d: (-32768, 32767),
                    records: vec![
                        tal_samples(b"+0\x14\x14\0+0.5\x152\x14Spike\x14\0", 40, false),
                        tal_samples(b"+1\x14\x14\0+1.25\x14Lights off\x14\0", 40, false),
                    ],
                },
            ],
            "1",
            "EDF+C",
            false,
        );
        let r = read_edf(&bytes, "plus.edf").unwrap();
        assert_eq!(r.workbook.sheets.len(), 2);
        assert_eq!(r.workbook.sheets[0].columns.len(), 1);
        let ann = &r.workbook.sheets[1];
        assert_eq!(ann.name, "Annotations");
        assert!(close(ann.columns[0].numeric().unwrap(), &[0.5, 1.25]));
        let dur = ann.columns[1].numeric().unwrap();
        assert_eq!(dur[0], 2.0);
        assert!(dur[1].is_nan());
        assert_eq!(ann.columns[2].text().unwrap(), ["Spike", "Lights off"].map(String::from).as_slice());
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(r.header.iter().find(|h| h.0 == "Annotations").unwrap().1, "2");
        assert_eq!(r.header.last().unwrap().1, "EDF+C");
    }

    #[test]
    fn annotation_only_file_opens() {
        // A hypnogram: one annotation signal and a record duration of 0 (today this failed to import).
        let bytes = file(
            &[S {
                label: "EDF Annotations",
                dim: "",
                p: (-1.0, 1.0),
                d: (-32768, 32767),
                records: vec![
                    tal_samples(b"+0\x14\x14\0+4.5\x1530\x14Stage 2\x14\0", 24, false),
                    tal_samples(b"+30\x14\x14\0+60\x1530\x14Stage 3\x14\0", 24, false),
                ],
            }],
            "0",
            "EDF+C",
            false,
        );
        let r = read_edf(&bytes, "hyp.edf").unwrap();
        assert_eq!(r.workbook.sheets.len(), 1);
        let ann = &r.workbook.sheets[0];
        assert_eq!(ann.name, "Annotations");
        assert!(close(ann.columns[0].numeric().unwrap(), &[4.5, 60.0]));
        assert!(close(ann.columns[1].numeric().unwrap(), &[30.0, 30.0]));
        assert_eq!(ann.columns[2].text().unwrap(), ["Stage 2", "Stage 3"].map(String::from).as_slice());
        assert_eq!(r.header.last().unwrap().1, "EDF+C");
    }

    #[test]
    fn bdf_plus_annotations() {
        let bytes = file(
            &[
                S { label: "Ch1", dim: "uV", p: (-1000.0, 1000.0), d: (-8388608, 8388607), records: vec![vec![1, 2]] },
                S {
                    label: "BDF Annotations",
                    dim: "",
                    p: (-1.0, 1.0),
                    d: (-8388608, 8388607),
                    records: vec![tal_samples(b"+1.5\x14Cue\x14\0", 16, true)],
                },
            ],
            "1",
            "BDF+C",
            true,
        );
        let r = read_edf(&bytes, "b.bdf").unwrap();
        assert_eq!(r.workbook.sheets.len(), 2);
        let ann = &r.workbook.sheets[1];
        assert!(close(ann.columns[0].numeric().unwrap(), &[1.5]));
        assert_eq!(ann.columns[2].text().unwrap(), ["Cue"].map(String::from).as_slice());
        assert_eq!(r.header.last().unwrap().1, "BDF+C");
    }

    #[test]
    fn tal_entries() {
        // Two texts after one time stamp give two annotations; a time-keeping entry gives the record's start.
        let (start, found, bad) = tals(b"+2\x14Alpha\x14Beta\x14\0");
        assert_eq!((start, bad), (None, 0));
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].onset, found[1].text.as_str()), (2.0, "Beta"));
        assert_eq!(tals(b"+7\x14\x14\0"), (Some(7.0), Vec::new(), 0));
        // Damaged entries: a bad time stamp is left out, a bad duration is dropped, a missing end mark is counted.
        assert_eq!(tals(b"+x\x14Bad\x14\0").1.len(), 0);
        assert_eq!(tals(b"+x\x14Bad\x14\0").2, 1);
        let (_, found, bad) = tals(b"+5\x15-3\x14A\x14\0");
        assert_eq!((found[0].duration, bad), (None, 1));
        let (_, found, bad) = tals(b"+5\x14no end");
        assert_eq!((found[0].text.as_str(), bad), ("no end", 1));
        assert_eq!(tals(b"+inf\x14A\x14\0").1.len(), 0);
        assert_eq!(tals(b"").1.len(), 0);
        // An entry with neither an end mark nor a readable time stamp is one damaged entry, not two.
        assert_eq!(tals(b"junk").2, 1);
        assert_eq!(tals(b"junk\0+x\x15y\x14Z").2, 2);
    }

    #[test]
    fn damaged_files_give_errors_not_panics() {
        let base = file(
            &[
                S {
                    label: "ECG",
                    dim: "mV",
                    p: (-5.0, 5.0),
                    d: (-32768, 32767),
                    records: vec![vec![1, 2], vec![3, 4]],
                },
                S {
                    label: "EDF Annotations",
                    dim: "",
                    p: (-1.0, 1.0),
                    d: (-32768, 32767),
                    records: vec![tal_samples(b"+0\x14\x14\0", 8, false), tal_samples(b"+1\x14no end", 8, false)],
                },
            ],
            "1",
            "EDF+C",
            false,
        );
        assert!(read_edf(&base, "ok.edf").unwrap().warnings.iter().any(|w| w.contains("malformed")));
        // Samples per record of the ECG field at 256 + 216 * signals: 1e19 overflows the record size.
        let mut huge = base.clone();
        huge[688..696].copy_from_slice(&pad("1e19", 8));
        assert!(read_edf(&huge, "huge.edf").is_err());
        // A file cut short of its header.
        assert!(read_edf(&base[..600], "short.edf").is_err());
        // A record count of -1 means as many records as the file holds.
        let mut neg = base.clone();
        neg[236..244].copy_from_slice(&pad("-1", 8));
        assert_eq!(read_edf(&neg, "neg.edf").unwrap().header[3].1, "2");
        // A record duration of 0 with data is still an error.
        let mut zero = base.clone();
        zero[244..252].copy_from_slice(&pad("0", 8));
        assert!(read_edf(&zero, "zero.edf").is_err());
    }

    /// Two 1 s records of ECG (2 samples each), Temp (4 each) and annotations; the second record's time stamp is `second`.
    fn d_file(second: &[u8]) -> Vec<u8> {
        file(
            &[
                S {
                    label: "ECG",
                    dim: "mV",
                    p: (-5.0, 5.0),
                    d: (-32768, 32767),
                    records: vec![vec![1, 2], vec![3, 4]],
                },
                S {
                    label: "Temp",
                    dim: "degC",
                    p: (30.0, 40.0),
                    d: (0, 1000),
                    records: vec![vec![0, 250, 500, 1000], vec![100, 200, 300, 400]],
                },
                S {
                    label: "EDF Annotations",
                    dim: "",
                    p: (-1.0, 1.0),
                    d: (-32768, 32767),
                    records: vec![tal_samples(b"+0\x14\x14\0", 10, false), tal_samples(second, 10, false)],
                },
            ],
            "1",
            "EDF+D",
            false,
        )
    }

    #[test]
    fn edf_d_gaps_get_their_true_times() {
        // The second record starts at 10 s, so there is a gap after the first second.
        let gapped = read_edf(&d_file(b"+10\x14\x14\0"), "gaps.edf").unwrap();
        let s = &gapped.workbook.sheets[0];
        let designations: Vec<Designation> = s.columns.iter().map(|c| c.designation).collect();
        assert_eq!(designations, [Designation::X, Designation::Y, Designation::X, Designation::Y]);
        assert_eq!(s.columns[0].long_name, "Time");
        assert!(matches!(s.columns[0].format, NumberFormat::DateTime(..)));
        let x = values(&gapped, 0);
        assert!((x[0] - 2461378.4309027777).abs() < 1e-8, "{}", x[0]);
        let secs: Vec<f64> = x.iter().map(|v| (v - x[0]) * 86_400.0).collect();
        assert_eq!(secs.len(), 4);
        assert!((values(&gapped, 2)[0] - 2461378.4309027777).abs() < 1e-8);
        assert!(secs.iter().zip([0.0, 0.5, 10.0, 10.5]).all(|(a, b)| (a - b).abs() < 1e-3), "{secs:?}");
        let temp_secs: Vec<f64> = values(&gapped, 2).iter().map(|v| (v - x[0]) * 86_400.0).collect();
        assert!(
            temp_secs.iter().zip([0.0, 0.25, 0.5, 0.75, 10.0, 10.25, 10.5, 10.75]).all(|(a, b)| (a - b).abs() < 1e-3)
        );
        // The values are those of the recording without the gap; their columns have no sampling interval.
        let plain = read_edf(&d_file(b"+1\x14\x14\0"), "plain.edf").unwrap();
        assert!(close(&values(&gapped, 1), &values(&plain, 0)));
        assert!(close(&values(&gapped, 3), &values(&plain, 1)));
        assert!(s.columns[1].sampling.is_none() && s.columns[3].sampling.is_none());
        assert!(gapped.warnings.iter().any(|w| w.contains("Time column")), "{:?}", gapped.warnings);
        // Times that go backwards are read as they are.
        assert!(read_edf(&d_file(b"-1\x14\x14\0"), "back.edf").is_ok());
    }

    #[test]
    fn a_book_is_not_filled_from_a_file_of_the_other_gap_layout() {
        // A book read from a recording without gaps has no Time column; from one with a gap it has two. Filled by
        // position, the other layout would put dates into the signal columns, so the re-import is refused.
        let shape = |p: &argos_core::Project, book| -> Vec<(String, Option<Vec<f64>>)> {
            let sheet = &p.workbook(book).unwrap().sheets[0];
            sheet.columns.iter().map(|c| (c.long_name.clone(), c.numeric().map(<[f64]>::to_vec))).collect()
        };
        let mut project = argos_core::Project::new();
        let book = project.adopt_workbook(read_edf(&d_file(b"+1\x14\x14\0"), "rec.edf").unwrap().workbook);
        let before = shape(&project, book);
        assert_eq!(before.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["ECG", "Temp"]);
        let gapped = read_edf(&d_file(b"+10\x14\x14\0"), "rec.edf").unwrap().workbook;
        assert!(project.replace_book_data(book, &gapped).is_err());
        assert_eq!(shape(&project, book), before);
        // And the other way: a book with its Time columns, read from a recording without gaps.
        let book = project.adopt_workbook(gapped);
        let before = shape(&project, book);
        assert_eq!(before.len(), 4);
        let plain = read_edf(&d_file(b"+1\x14\x14\0"), "rec.edf").unwrap().workbook;
        assert!(project.replace_book_data(book, &plain).is_err());
        assert_eq!(shape(&project, book), before);
        // A file of the same layout is still read into the book.
        let later = read_edf(&d_file(b"+12\x14\x14\0"), "rec.edf").unwrap().workbook;
        assert!(project.replace_book_data(book, &later).is_ok());
        assert_ne!(shape(&project, book), before);
    }

    #[test]
    fn a_changed_designation_does_not_change_the_gap_layout() {
        let read = |second: &[u8]| read_edf(&d_file(second), "rec.edf").unwrap().workbook;
        let (plain, gapped) = (read(b"+1\x14\x14\0"), read(b"+10\x14\x14\0"));
        let mut project = argos_core::Project::new();
        // One signal against the other: the same file is still read, the one with a gap still refused.
        let book = project.adopt_workbook(plain.clone());
        project.workbook_mut(book).unwrap().sheets[0].columns[0].designation = Designation::X;
        project.replace_book_data(book, &plain).unwrap();
        assert!(project.replace_book_data(book, &gapped).is_err());
        // The places of the Time columns are saved with the project.
        let saved = serde_json::to_string(&project).unwrap();
        let mut project: argos_core::Project = serde_json::from_str(&saved).unwrap();
        project.replace_book_data(book, &plain).unwrap();
        // Time columns that are no longer X, or no longer called Time.
        let book = project.adopt_workbook(gapped.clone());
        for column in &mut project.workbook_mut(book).unwrap().sheets[0].columns {
            column.designation = Designation::Y;
            column.long_name = "Mine".to_string();
        }
        let saved = serde_json::to_string(&project).unwrap();
        let mut project: argos_core::Project = serde_json::from_str(&saved).unwrap();
        assert!(project.replace_book_data(book, &plain).is_err());
        project.replace_book_data(book, &gapped).unwrap();
    }

    #[test]
    fn a_book_is_not_filled_from_a_file_with_its_time_columns_elsewhere() {
        // ECG and Temp with the same samples per record share one Time column; with different ones each has its own.
        let signal = |label, records| S { label, dim: "mV", p: (-5.0, 5.0), d: (-32768, 32767), records };
        let starts = vec![tal_samples(b"+0\x14\x14\0", 10, false), tal_samples(b"+10\x14\x14\0", 10, false)];
        let signals = [
            signal("ECG", vec![vec![1, 2], vec![3, 4]]),
            signal("Temp", vec![vec![5, 6], vec![7, 8]]),
            signal("EDF Annotations", starts),
        ];
        let one = read_edf(&file(&signals, "1", "EDF+D", false), "rec.edf").unwrap().workbook;
        let two = read_edf(&d_file(b"+10\x14\x14\0"), "rec.edf").unwrap().workbook;
        assert_eq!((one.sheets[0].columns.len(), two.sheets[0].columns.len()), (3, 4));
        for (mine, other) in [(&one, &two), (&two, &one)] {
            let mut project = argos_core::Project::new();
            let book = project.adopt_workbook(mine.clone());
            let before = project.workbook(book).unwrap().clone();
            assert!(project.replace_book_data(book, other).is_err());
            assert_eq!(project.workbook(book).unwrap(), &before);
            project.replace_book_data(book, mine).unwrap();
        }
    }

    /// The files written to disk under one name, one after the other, and read again as Re-Import does.
    struct Disk(std::path::PathBuf);

    impl Disk {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("argos-edf-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            Self(folder.join("rec.edf"))
        }

        /// A book of the file `bytes` without the columns `unticked` of its first sheet.
        fn book(&self, project: &mut argos_core::Project, bytes: &[u8], unticked: &[usize]) -> WindowId {
            std::fs::write(&self.0, bytes).unwrap();
            let (chi, ascii) = Default::default();
            let mut read = crate::import_file(&self.0, crate::ImportKind::Auto, &chi, &ascii).unwrap();
            if !unticked.is_empty() {
                crate::apply_import_column_selection(&mut read, &[(0, unticked.to_vec())].into()).unwrap();
            }
            project.adopt_workbook(read.workbook)
        }

        fn again(&self, project: &mut argos_core::Project, book: WindowId, bytes: &[u8]) -> bool {
            std::fs::write(&self.0, bytes).unwrap();
            let before = project.workbook(book).unwrap().clone();
            let source = before.source.as_ref().unwrap();
            let fresh = crate::import_file_again(&self.0, crate::ImportKind::Auto, source).unwrap();
            let read = project.replace_book_data(book, &fresh.workbook);
            if let Err(e) = &read {
                assert!(matches!(e, argos_core::project::ProjectError::ReimportGapsChanged(_)), "{e}");
                assert_eq!(project.workbook(book).unwrap(), &before);
            }
            read.is_ok()
        }
    }

    impl Drop for Disk {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    /// `n` signals of one sampling rate and annotations; the second record's entries are `second`.
    fn one_rate(n: usize, second: &[u8]) -> Vec<u8> {
        let signal = |label, records| S { label, dim: "mV", p: (-5.0, 5.0), d: (-32768, 32767), records };
        let mut signals = vec![
            signal("ECG", vec![vec![1, 2], vec![3, 4]]),
            signal("Temp", vec![vec![5, 6], vec![7, 8]]),
            signal("Flow", vec![vec![9, 10], vec![11, 12]]),
        ];
        signals.truncate(n);
        let starts = vec![tal_samples(b"+0\x14\x14\0", 20, false), tal_samples(second, 20, false)];
        signals.push(signal("EDF Annotations", starts));
        file(&signals, "1", "EDF+D", false)
    }

    const NO_GAP: &[u8] = b"+1\x14\x14\0";
    const GAP: &[u8] = b"+10\x14\x14\0";

    #[test]
    fn unticked_columns_do_not_hide_another_gap_layout() {
        let disk = Disk::new("unticked");
        let long_names = |p: &argos_core::Project, book| -> Vec<String> {
            p.workbook(book).unwrap().sheets[0].columns.iter().map(|c| c.long_name.clone()).collect()
        };
        // ECG unticked: with a gap the first column is Time, so leaving out the first would keep ECG.
        for (plain, gapped) in [
            (one_rate(2, NO_GAP), one_rate(2, GAP)),
            // ECG, Time, Temp are left: the Time column stands beyond the book's only one.
            (d_file(NO_GAP), d_file(GAP)),
        ] {
            let mut project = argos_core::Project::new();
            let book = disk.book(&mut project, &plain, &[0]);
            assert_eq!(long_names(&project, book), ["Temp"]);
            assert!(!disk.again(&mut project, book, &gapped));
            assert!(disk.again(&mut project, book, &plain));
            assert!(!disk.again(&mut project, book, &gapped));
            // Also from a saved project, and from one saved before the layout was recorded.
            let saved = serde_json::to_string(&project).unwrap();
            let mut project: argos_core::Project = serde_json::from_str(&saved).unwrap();
            assert!(!disk.again(&mut project, book, &gapped));
            project.workbook_mut(book).unwrap().source.as_mut().unwrap().layout.clear();
            assert!(!serde_json::to_string(&project).unwrap().contains("\"layout\":[\"S"));
            assert!(!disk.again(&mut project, book, &gapped));
            assert!(disk.again(&mut project, book, &plain));
            assert_eq!(long_names(&project, book), ["Temp"]);
        }
        // Time unticked in a book with a gap: without one the first column is ECG, and Temp would go into it.
        let (plain, gapped) = (one_rate(2, NO_GAP), one_rate(2, GAP));
        let mut project = argos_core::Project::new();
        let book = disk.book(&mut project, &gapped, &[0]);
        assert_eq!(long_names(&project, book), ["ECG", "Temp"]);
        assert!(!disk.again(&mut project, book, &plain));
        assert!(disk.again(&mut project, book, &gapped));
        assert!(!disk.again(&mut project, book, &plain));
        assert_eq!(long_names(&project, book), ["ECG", "Temp"]);
    }

    #[test]
    fn signals_are_not_filled_from_annotations() {
        let disk = Disk::new("annotations");
        let note = |start: &str| format!("{start}\x14\x14\0+0.5\x14Spike\x14\0").into_bytes();
        let only = one_rate(0, &note("+1"));
        let (plain, gapped) = (one_rate(2, NO_GAP), one_rate(2, GAP));
        let mut project = argos_core::Project::new();
        // Both the first Time column and Onset are X, and stand first.
        for signals in [&plain, &gapped] {
            let book = disk.book(&mut project, signals, &[]);
            assert!(!disk.again(&mut project, book, &only));
            assert!(disk.again(&mut project, book, signals));
            let book = disk.book(&mut project, &only, &[]);
            assert!(!disk.again(&mut project, book, signals));
            assert!(disk.again(&mut project, book, &only));
        }
        // Annotations that appear or vanish beside the signals refuse nothing, and may come back.
        for (without, with) in [(plain, one_rate(2, &note("+1"))), (gapped, one_rate(2, &note("+10")))] {
            let book = disk.book(&mut project, &without, &[]);
            assert!(disk.again(&mut project, book, &with));
            assert!(disk.again(&mut project, book, &without));
            let book = disk.book(&mut project, &with, &[]);
            assert!(disk.again(&mut project, book, &without));
            assert!(disk.again(&mut project, book, &with));
            let notes = &project.workbook(book).unwrap().sheets[1];
            assert_eq!(notes.columns[2].text().unwrap(), ["Spike".to_string()].as_slice());
        }
    }

    #[test]
    fn edf_d_without_gaps_keeps_intervals() {
        let plain = read_edf(&d_file(b"+1\x14\x14\0"), "plain.edf").unwrap();
        let s = &plain.workbook.sheets[0];
        assert_eq!(s.columns.len(), 2);
        assert!(s.columns.iter().all(|c| c.sampling.is_some()));
        assert!(plain.warnings.is_empty(), "{:?}", plain.warnings);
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
