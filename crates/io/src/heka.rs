//! HEKA PatchMaster bundle files (`.dat`, version 9 pulse trees) as workbooks (T664; `docs/spec/import-heka.md`). The
//! workbook follows Origin 2016's HEKA filter (`impHEKA`, its Origin C `hekaFile.cpp` and native reader) on hand-made
//! files.
//!
//! A bundle starts `DAT2` and holds a 256-byte header: byte 52 is 1 for little-endian, and at 64 a table of 12 items
//! of 16 bytes (start, length, extension `.pul`, `.pgf`, `.dat` ...). The `.pul` item is a tree: the magic `eerT`
//! (`Tree` when byte-swapped), the number of levels and each level's record size, then the records depth first, each
//! followed by its number of children. The levels are Root (the version at 0), Group (label at 4), Series (label at
//! 4), Sweep and Trace: label 4, data offset 40 (from the file start), points 44, data kind 64 (bit 0: little-endian
//! samples), data format 70 (0 int16, 1 int32, 2 float32, 3 float64), scaler 72, zero 88, Y unit 96, X interval 104,
//! X start 112, X unit 120.
//!
//! Origin's default makes a project folder with a book per group (long name "1_Exp1") and a sheet per series
//! ("1_IV"). An Argos import is one book, so the book's long name is the file name and each series is a sheet named as
//! Origin names it ("<series>_<label>", with "<group>_" in front when the file has several groups). As Origin: a
//! column per trace of each sweep, the first named after the series ("IV") and the rest "IV_2", "IV_3" ... by column;
//! units the trace's Y unit, comment the trace label; values raw × scaler − zero; each column's sampling interval the
//! trace's X start and interval in its X unit. Origin reads every sample as int16 whatever the data format; Argos
//! reads the format the trace gives.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::sampling::SamplingInterval;
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most records in a tree, and samples per trace.
const MAX_RECORDS: usize = 1_000_000;
const MAX_POINTS: usize = 100_000_000;

/// What a HEKA file gave.
#[derive(Debug, Clone)]
pub struct HekaImport {
    pub workbook: Workbook,
    /// The pulse tree's version.
    pub version: i32,
    pub warnings: Vec<String>,
}

/// Whether `bytes` start like a HEKA bundle.
pub fn looks_like_heka(bytes: &[u8]) -> bool {
    bytes.starts_with(b"DAT2") || bytes.starts_with(b"2TAD")
}

#[derive(Clone, Copy)]
struct R<'a> {
    b: &'a [u8],
    big: bool,
}

impl R<'_> {
    fn arr<const N: usize>(&self, at: usize) -> Result<[u8; N], String> {
        let mut a: [u8; N] = self
            .b
            .get(at..at.saturating_add(N))
            .and_then(|s| s.try_into().ok())
            .ok_or_else(|| format!("the file ends early (at {at})"))?;
        if self.big {
            a.reverse();
        }
        Ok(a)
    }

    fn i32(&self, at: usize) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.arr(at)?))
    }

    fn i16(&self, at: usize) -> Result<i16, String> {
        Ok(i16::from_le_bytes(self.arr(at)?))
    }

    fn f64(&self, at: usize) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.arr(at)?))
    }

    /// Text of at most `n` bytes up to the first NUL.
    fn text(&self, at: usize, n: usize) -> String {
        let s = self.b.get(at..(at + n).min(self.b.len())).unwrap_or(&[]);
        let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        s[..end].iter().map(|&c| char::from(c)).collect::<String>().trim().to_string()
    }
}

struct Trace {
    label: String,
    values: Vec<f64>,
    unit: String,
    x_interval: f64,
    x_start: f64,
    x_unit: String,
}

struct Series {
    group: usize,
    index: usize,
    label: String,
    traces: Vec<Trace>,
}

/// Walks the tree from the record at `at` of `level`, returning the position after its subtree.
#[allow(clippy::too_many_arguments)]
fn walk(
    r: R,
    data: R,
    sizes: &[usize],
    level: usize,
    mut at: usize,
    path: &mut [usize; 3],
    series: &mut Vec<Series>,
    count: &mut usize,
) -> Result<usize, String> {
    *count += 1;
    if *count > MAX_RECORDS {
        return Err("the pulse tree has too many records".into());
    }
    let rec = at;
    at += sizes[level];
    let children = r.i32(at)?.max(0) as usize;
    at += 4;
    match level {
        1 => {
            path[0] += 1;
            path[1] = 0;
        }
        2 => {
            path[1] += 1;
            series.push(Series { group: path[0], index: path[1], label: r.text(rec + 4, 32), traces: Vec::new() });
        }
        4 => {
            let points = r.i32(rec + 44)?.max(0) as usize;
            if points > MAX_POINTS {
                return Err(format!("a trace of {points} points"));
            }
            let offset = r.i32(rec + 40)?.max(0) as usize;
            let kind = r.i16(rec + 64)?;
            let format = r.b.get(rec + 70).copied().unwrap_or(0);
            let (scaler, zero) = (r.f64(rec + 72)?, r.f64(rec + 88)?);
            let samples = R { b: data.b, big: kind & 1 == 0 };
            let width = match format {
                0 => 2,
                1 | 2 => 4,
                3 => 8,
                f => return Err(format!("trace data format {f} is not read")),
            };
            // Capacity from the bytes present, not from a count a damaged record may give (T690).
            let mut values = Vec::with_capacity(points.min(data.b.len() / width));
            for i in 0..points {
                let p = offset + i * width;
                let raw = match format {
                    0 => f64::from(i16::from_le_bytes(samples.arr(p)?)),
                    1 => f64::from(i32::from_le_bytes(samples.arr(p)?)),
                    2 => f64::from(f32::from_le_bytes(samples.arr(p)?)),
                    _ => f64::from_le_bytes(samples.arr(p)?),
                };
                values.push(raw * scaler - zero);
            }
            let trace = Trace {
                label: r.text(rec + 4, 32),
                values,
                unit: r.text(rec + 96, 8),
                x_interval: r.f64(rec + 104)?,
                x_start: r.f64(rec + 112)?,
                x_unit: r.text(rec + 120, 8),
            };
            if let Some(s) = series.last_mut() {
                s.traces.push(trace);
            }
        }
        _ => {}
    }
    if level + 1 < sizes.len() {
        for _ in 0..children {
            at = walk(r, data, sizes, level + 1, at, path, series, count)?;
        }
    }
    Ok(at)
}

/// Reads a HEKA bundle; `source` is its path (its file name titles the book).
pub fn read_heka(bytes: &[u8], source: &str) -> Result<HekaImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if !looks_like_heka(bytes) {
        return Err(fail(
            "this is not a HEKA bundle (it does not start with DAT2; older files keep the tree in a separate .pul file, which is not read)"
                .into(),
        ));
    }
    let (version, series) = (|| -> Result<(i32, Vec<Series>), String> {
        let head = R { b: bytes, big: bytes.get(52) == Some(&0) };
        let mut pul = None;
        for i in 0..12 {
            let at = 64 + 16 * i;
            if bytes.get(at + 8..at + 13) == Some(b".pul\0") {
                pul = Some(head.i32(at)?.max(0) as usize);
            }
        }
        let start = pul.ok_or("the bundle has no .pul item")?;
        let magic = bytes.get(start..start + 4).ok_or("the .pul item is past the end of the file")?;
        let big = match magic {
            b"eerT" => false,
            b"Tree" => true,
            _ => return Err("the .pul item is not a tree".into()),
        };
        let r = R { b: bytes, big };
        let levels = r.i32(start + 4)?;
        if !(1..=10).contains(&levels) {
            return Err(format!("the tree claims {levels} levels"));
        }
        let sizes: Vec<usize> = (0..levels as usize)
            .map(|i| r.i32(start + 8 + 4 * i).map(|s| s.max(0) as usize))
            .collect::<Result<_, _>>()?;
        if sizes.len() != 5 {
            return Err(format!("a pulse tree of {} levels is not read (version 9 has 5)", sizes.len()));
        }
        let root = start + 8 + 4 * sizes.len();
        let version = i32::from(r.i16(root)?);
        if version != 9 {
            return Err(format!("pulse tree version {version} is not read (only 9)"));
        }
        let mut series = Vec::new();
        walk(r, head, &sizes, 0, root, &mut [0; 3], &mut series, &mut 0)?;
        Ok((version, series))
    })()
    .map_err(fail)?;
    let groups = series.iter().map(|s| s.group).max().unwrap_or(0);
    let mut sheets = Vec::new();
    for s in series.into_iter().filter(|s| !s.traces.is_empty()) {
        let name = if groups > 1 {
            format!("{}_{}_{}", s.group, s.index, s.label)
        } else {
            format!("{}_{}", s.index, s.label)
        };
        let mut sheet = Worksheet::new(name.chars().take(31).collect::<String>());
        for (i, t) in s.traces.into_iter().enumerate() {
            let mut c = Column::new(
                ColumnId(i as u64 + 1),
                default_short_name(i),
                Designation::Y,
                ColumnData::numeric(t.values),
            );
            c.long_name = if i == 0 { s.label.clone() } else { format!("{}_{}", s.label, i + 1) };
            c.units = t.unit;
            c.comments = t.label;
            c.sampling =
                Some(SamplingInterval { x0: t.x_start, inc: t.x_interval, long_name: String::new(), units: t.x_unit });
            sheet.columns.push(c);
        }
        sheets.push(sheet);
    }
    if sheets.is_empty() {
        return Err(fail("the file holds no traces".into()));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = sheets;
    workbook.source = Some(ImportSource::new(source, "heka"));
    Ok(HekaImport { workbook, version, warnings: Vec::new() })
}

#[cfg(test)]
mod tests;
