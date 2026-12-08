//! KaleidaGraph data files (`.qda`, `.qpc`) as workbooks (T661; `docs/spec/import-kgraph.md`). The workbook is laid
//! out as Origin 2016's KaleidaGraph filter (`impKG`, its Origin C source `kgraph.C`) did for hand-made files.
//!
//! The file is big-endian: the version (int16 at 0) and the number of columns (int16 at 2, 1 to 1000); at 512 the
//! row count of each column (int32 for versions above 8, else int16), then the type of each column (int16: 0 float,
//! 1 text, 2 date, 3 double, 4 long), then 40 bytes per column that are skipped. Then for each column: its values
//! (float32, float64 or int32; text as 6 bytes per row then 51-byte cells, 21-byte before version 12; dates as float32
//! days from 1899-12-30 before version 8, else float64 seconds from 1904-01-01), a 2-byte mask per row (not for text),
//! 8 format bytes (bit 2 of the last: time) and the 128-byte column name.
//!
//! As Origin: one sheet named after the file and the book long name the file name; a column per KaleidaGraph column,
//! the first X and the rest Y (the filter's XY designations), short names A, B ..., long name the column name; text
//! columns are text; dates are day numbers shown as long dates ("Friday, January 1, 1904"). Origin shows a date
//! column with the time bit as a time only (hh:mm:ss.##); Sheaf shows the date and the time.

use crate::error::IoError;
use sheaf_core::ColumnId;
use sheaf_core::column::{Column, ColumnData, Designation, default_short_name};
use sheaf_core::datetime::{DatePattern, TimePattern};
use sheaf_core::format::NumberFormat;
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most rows read per column.
const MAX_ROWS: usize = 50_000_000;

/// What a KaleidaGraph file gave.
#[derive(Debug, Clone)]
pub struct KgraphImport {
    pub workbook: Workbook,
    /// The file's version.
    pub version: i16,
    pub warnings: Vec<String>,
}

/// A big-endian reader that fails past the end.
struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let s = self.b.get(self.at..self.at.saturating_add(n)).ok_or("the file ends early")?;
        self.at += n;
        Ok(s)
    }

    fn i16(&mut self) -> Result<i16, String> {
        let s = self.take(2)?;
        Ok(i16::from_be_bytes([s[0], s[1]]))
    }

    fn i32(&mut self) -> Result<i32, String> {
        let s = self.take(4)?;
        Ok(i32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn f32s(&mut self, n: usize) -> Result<Vec<f64>, String> {
        Ok(self.take(n * 4)?.as_chunks::<4>().0.iter().map(|&c| f64::from(f32::from_be_bytes(c))).collect())
    }

    fn f64s(&mut self, n: usize) -> Result<Vec<f64>, String> {
        Ok(self.take(n * 8)?.as_chunks::<8>().0.iter().map(|&c| f64::from_be_bytes(c)).collect())
    }
}

/// Text up to the first NUL.
fn c_text(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim_end().to_string()
}

/// Reads a KaleidaGraph data file; `source` is its path (it names the sheet and the book).
pub fn read_kgraph(bytes: &[u8], source: &str) -> Result<KgraphImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    let mut r = Reader { b: bytes, at: 0 };
    let head = (|| -> Result<(i16, Vec<usize>, Vec<i16>), String> {
        let version = r.i16()?;
        let count = r.i16()?;
        if !(1..=1000).contains(&count) {
            return Err(format!("{count} columns (KaleidaGraph has 1 to 1000)"));
        }
        let count = count as usize;
        r.at = 512;
        let mut rows = Vec::with_capacity(count);
        for _ in 0..count {
            let n = if version > 8 { i64::from(r.i32()?) } else { i64::from(r.i16()?) };
            if n < 0 || n as usize > MAX_ROWS {
                return Err(format!("a column of {n} rows"));
            }
            rows.push(n as usize);
        }
        let types = (0..count).map(|_| r.i16()).collect::<Result<Vec<_>, _>>()?;
        r.at += 40 * count;
        Ok((version, rows, types))
    })();
    let (version, rows, types) = head.map_err(|e| fail(format!("this is not a KaleidaGraph data file: {e}")))?;
    let mut columns = Vec::new();
    for (i, (&n, &kind)) in rows.iter().zip(&types).enumerate() {
        let column = (|| -> Result<Column, String> {
            let data = match kind {
                0 => ColumnData::numeric(r.f32s(n)?),
                3 => ColumnData::numeric(r.f64s(n)?),
                4 => ColumnData::numeric((0..n).map(|_| r.i32().map(f64::from)).collect::<Result<_, _>>()?),
                2 if version < 8 => ColumnData::numeric(r.f32s(n)?.into_iter().map(|d| d + 2_415_018.0).collect()),
                2 => ColumnData::numeric(r.f64s(n)?.into_iter().map(|s| s / 86_400.0 + 2_416_480.0).collect()),
                1 => {
                    r.take(6 * n)?;
                    let width = if version > 11 { 51 } else { 21 };
                    ColumnData::text((0..n).map(|_| r.take(width).map(c_text)).collect::<Result<_, _>>()?)
                }
                k => return Err(format!("column {} has the unknown type {k}", i + 1)),
            };
            if kind != 1 {
                r.take(2 * n)?;
            }
            let extra = r.take(8)?;
            let name = c_text(r.take(128)?);
            let designation = if i == 0 { Designation::X } else { Designation::Y };
            let mut c = Column::new(ColumnId(i as u64 + 1), default_short_name(i), designation, data);
            c.long_name = name;
            if kind == 2 {
                c.format = if extra[7] & 4 != 0 {
                    NumberFormat::DateTime(DatePattern::default(), TimePattern::HmsCs)
                } else {
                    NumberFormat::Date(DatePattern::LongDate)
                };
            }
            Ok(c)
        })()
        .map_err(fail)?;
        columns.push(column);
    }
    let mut sheet = Worksheet::new({
        let name: String = stem.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    sheet.columns = columns;
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "kgraph"));
    Ok(KgraphImport { workbook, version, warnings: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    enum Data<'a> {
        Float(&'a [f32]),
        Double(&'a [f64]),
        Long(&'a [i32]),
        Text(&'a [&'a str]),
        Date(&'a [f64]),
    }

    /// A KaleidaGraph file of (data, name, time bit) columns, padded as the hand-made files were.
    fn kg(version: i16, cols: &[(Data, &str, bool)]) -> Vec<u8> {
        let mut b = version.to_be_bytes().to_vec();
        b.extend((cols.len() as i16).to_be_bytes());
        b.resize(512, 0);
        let len = |d: &Data| match d {
            Data::Float(v) => v.len(),
            Data::Double(v) | Data::Date(v) => v.len(),
            Data::Long(v) => v.len(),
            Data::Text(v) => v.len(),
        };
        for (d, _, _) in cols {
            if version > 8 { b.extend((len(d) as i32).to_be_bytes()) } else { b.extend((len(d) as i16).to_be_bytes()) }
        }
        for (d, _, _) in cols {
            let t: i16 = match d {
                Data::Float(_) => 0,
                Data::Text(_) => 1,
                Data::Date(_) => 2,
                Data::Double(_) => 3,
                Data::Long(_) => 4,
            };
            b.extend(t.to_be_bytes());
        }
        b.extend(vec![0; 40 * cols.len()]);
        for (d, name, time) in cols {
            match d {
                Data::Float(v) => v.iter().for_each(|x| b.extend(x.to_be_bytes())),
                Data::Double(v) => v.iter().for_each(|x| b.extend(x.to_be_bytes())),
                Data::Long(v) => v.iter().for_each(|x| b.extend(x.to_be_bytes())),
                Data::Date(v) if version < 8 => v.iter().for_each(|x| b.extend((*x as f32).to_be_bytes())),
                Data::Date(v) => v.iter().for_each(|x| b.extend(x.to_be_bytes())),
                Data::Text(v) => {
                    b.extend(vec![0; 6 * v.len()]);
                    let width = if version > 11 { 51 } else { 21 };
                    for s in *v {
                        let mut cell = s.as_bytes().to_vec();
                        cell.resize(width, 0);
                        b.extend(cell);
                    }
                }
            }
            if !matches!(d, Data::Text(_)) {
                b.extend(vec![0; 2 * len(d)]);
            }
            b.extend([12, 0, 0, 0, 3, 0, 0, if *time { 4 } else { 0 }]);
            let mut n = name.as_bytes().to_vec();
            n.resize(128, 0);
            b.extend(n);
        }
        b.resize(b.len().max(1100), 0);
        b
    }

    #[test]
    fn a_version_12_file_as_origin_lays_it_out() {
        // Origin 2016 gave a.qpc a sheet "a" (book long name a.qpc), A X and B-E Y named Time, Value, Count, Label,
        // When; the date column 2416480, 2416846.5, 2416480.0416666665 as long dates.
        let f = kg(
            12,
            &[
                (Data::Float(&[1.5, 2.5, -3.0]), "Time", false),
                (Data::Double(&[10.25, 20.5, 30.75]), "Value", false),
                (Data::Long(&[7, -8, 9]), "Count", false),
                (Data::Text(&["alpha", "beta", "gamma"]), "Label", false),
                (Data::Date(&[0.0, 86_400.0 * 366.5, 3600.0]), "When", false),
            ],
        );
        let r = read_kgraph(&f, "C:/data/a.qpc").unwrap();
        assert_eq!(r.version, 12);
        assert_eq!(r.workbook.long_name, "a.qpc");
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "a");
        let names: Vec<&str> = s.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["Time", "Value", "Count", "Label", "When"]);
        assert_eq!(s.columns[0].designation, Designation::X);
        assert!(s.columns[1..].iter().all(|c| c.designation == Designation::Y));
        assert_eq!(s.columns[0].numeric().unwrap(), [1.5, 2.5, -3.0]);
        assert_eq!(s.columns[1].numeric().unwrap(), [10.25, 20.5, 30.75]);
        assert_eq!(s.columns[2].numeric().unwrap(), [7.0, -8.0, 9.0]);
        assert_eq!(s.columns[3].text().unwrap(), ["alpha", "beta", "gamma"]);
        assert_eq!(s.columns[4].numeric().unwrap(), [2_416_480.0, 2_416_846.5, 2_416_480.0 + 1.0 / 24.0]);
        assert_eq!(s.columns[4].format, NumberFormat::Date(DatePattern::LongDate));
    }

    #[test]
    fn an_old_file_with_short_counts_float_days_and_a_time_bit() {
        // b.qda (version 5): 2-byte row counts, 21-byte text, float days from 1899-12-30 (Origin: 2415018,
        // 2415019.25) shown with the time.
        let f = kg(
            5,
            &[
                (Data::Float(&[1.0, 2.0, 3.0]), "x", false),
                (Data::Date(&[0.0, 1.25]), "Day", true),
                (Data::Text(&["one", "two"]), "Name", false),
            ],
        );
        let r = read_kgraph(&f, "b.qda").unwrap();
        let s = &r.workbook.sheets[0];
        assert_eq!(s.columns[1].numeric().unwrap(), [2_415_018.0, 2_415_019.25]);
        assert_eq!(s.columns[1].format, NumberFormat::DateTime(DatePattern::default(), TimePattern::HmsCs));
        assert_eq!(s.columns[2].text().unwrap(), ["one", "two"]);
        assert_eq!(s.columns[2].long_name, "Name");
    }

    #[test]
    fn refusals() {
        assert!(read_kgraph(&[0, 12, 0, 0], "z.qda").is_err());
        let e = read_kgraph(&[0, 12, 0x10, 0], "big.qda").unwrap_err().to_string();
        assert!(e.contains("4096 columns"), "{e}");
        let mut f = kg(12, &[(Data::Float(&[1.0, 2.0]), "x", false)]);
        f.truncate(600);
        assert!(read_kgraph(&f, "short.qda").is_err());
    }
}
