//! Ivium potentiostat native files (`.idf`, `.ids`) as workbooks (T741; `docs/spec/import-ivium.md`). Origin 2026 has
//! an Ivium connector whose layout is not documented, so the workbook is Argos's own and nothing here is measured in
//! Origin.
//!
//! The file is Latin-1 text with NUL bytes in places, LF or CRLF. It holds `Key=value` lines and, for each data set,
//! a line `primary_data`, the column count, the row count and then the rows of numbers. With an impedance method the
//! columns are Z', Z'' (ohm) and frequency (Hz); otherwise time (s), current (A) and potential (V). The `osc_data`
//! blocks that may follow the rows are not read.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::collections::HashMap;
use std::path::Path;

/// The most rows read from one data set.
const MAX_ROWS: usize = 50_000_000;
/// The most columns a data set may claim; all known files have 3.
const MAX_COLUMNS: usize = 64;
/// The most characters of a sheet name.
const NAME_MAX: usize = 31;
/// The keys of the first data set that are reported in the import summary.
const META_KEYS: [&str; 4] = ["Method", "Technique", "Title", "starttime"];

/// What an Ivium file gave.
#[derive(Debug, Clone)]
pub struct IviumImport {
    pub workbook: Workbook,
    /// The first data set's method, technique, title and start time, and the number of sets if above 1.
    pub meta: Vec<(String, String)>,
    pub warnings: Vec<String>,
}

/// A line as Latin-1 text without control characters (tabs separate numbers, so they stay), trimmed.
fn clean(line: &[u8]) -> String {
    let text: String = line.iter().map(|&b| char::from(b)).filter(|c| *c == '\t' || !c.is_control()).collect();
    text.trim().to_string()
}

/// Whether `bytes` hold a data set: a line that says `primary_data`.
pub fn looks_like_ivium(bytes: &[u8]) -> bool {
    bytes.split(|b| *b == b'\n').any(|l| clean(l) == "primary_data")
}

/// Whether a line ends the rows of a data set.
fn ends_rows(line: &str) -> bool {
    line == "primary_data" || line == "osc_data" || line.contains('=')
}

/// A sheet name from `wanted`: brackets and parentheses replaced by `_` (as the text import does), at most 31
/// characters, and different from the names of `sheets` (`_2`, `_3`, ... are added).
fn sheet_name(wanted: &str, sheets: &[Worksheet]) -> String {
    let cleaned: String = wanted.chars().map(|c| if matches!(c, '[' | ']' | '(' | ')') { '_' } else { c }).collect();
    let cut = |max: usize| cleaned.trim().chars().take(max).collect::<String>().trim_end().to_string();
    let base = cut(NAME_MAX);
    let base = if base.is_empty() { format!("Data {}", sheets.len() + 1) } else { base };
    let taken = |n: &str| sheets.iter().any(|s| s.name.to_lowercase() == n.to_lowercase());
    let mut name = base.clone();
    let mut k = 2;
    while taken(&name) {
        let suffix = format!("_{k}");
        let start: String = base.chars().take(NAME_MAX - suffix.len()).collect();
        name = format!("{start}{suffix}");
        k += 1;
    }
    name
}

/// The columns of a data set from the file's columns, named after the method.
fn columns(values: Vec<Vec<f64>>, method: &str) -> Vec<Column> {
    let method = method.to_ascii_lowercase();
    // (column of the file, long name, units, designation), in the order of the sheet.
    let layout: Vec<(usize, String, &str, Designation)> = if values.len() != 3 {
        (0..values.len())
            .map(|i| (i, format!("Column {}", i + 1), "", if i == 0 { Designation::X } else { Designation::Y }))
            .collect()
    } else {
        let spec: [(usize, &str, &str); 3] = if method.starts_with("impedance") {
            [(0, "Z'", "ohm"), (1, "Z''", "ohm"), (2, "Frequency", "Hz")]
        } else if method.contains("voltammetry") || method.contains("sweep") {
            [(2, "Potential", "V"), (1, "Current", "A"), (0, "Time", "s")]
        } else {
            [(0, "Time", "s"), (1, "Current", "A"), (2, "Potential", "V")]
        };
        spec.iter()
            .enumerate()
            .map(|(at, &(from, name, units))| {
                (from, name.to_string(), units, if at == 0 { Designation::X } else { Designation::Y })
            })
            .collect()
    };
    let mut values: Vec<Option<Vec<f64>>> = values.into_iter().map(Some).collect();
    layout
        .into_iter()
        .enumerate()
        .map(|(at, (from, name, units, designation))| {
            let data = ColumnData::numeric(values[from].take().unwrap_or_default());
            let mut col = Column::new(ColumnId(at as u64 + 1), default_short_name(at), designation, data);
            col.long_name = name;
            col.units = units.to_string();
            col
        })
        .collect()
}

/// Reads the bytes of an Ivium file; `source` is its path, which titles the workbook.
pub fn read_ivium(bytes: &[u8], source: &str) -> Result<IviumImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let mut lines = bytes.split(|b| *b == b'\n').map(clean).peekable();
    // The latest value of each key since the previous data set.
    let mut keys: HashMap<String, String> = HashMap::new();
    let mut sheets: Vec<Worksheet> = Vec::new();
    let mut meta = Vec::new();
    let mut warnings = Vec::new();
    let mut oscillation = false;
    let mut set = 0usize;
    while let Some(line) = lines.next() {
        if line == "osc_data" {
            oscillation = true;
            continue;
        }
        if line != "primary_data" {
            if let Some((k, v)) = line.split_once('=') {
                keys.insert(k.trim().to_string(), v.trim().to_string());
            }
            continue;
        }
        set += 1;
        let here = std::mem::take(&mut keys);
        let mut count = || lines.next_if(|l| !ends_rows(l)).and_then(|l| l.parse::<usize>().ok());
        let (Some(ncols), Some(claimed)) = (count(), count()) else {
            warnings.push(format!("data set {set} has no column and row counts and is skipped"));
            continue;
        };
        if ncols == 0 || ncols > MAX_COLUMNS {
            warnings.push(format!("data set {set} says it has {ncols} columns and is skipped"));
            continue;
        }
        // Nothing is reserved from the claimed row count: the columns grow with the rows found.
        let mut values: Vec<Vec<f64>> = vec![Vec::new(); ncols];
        let mut rows = 0;
        let mut bad_rows = 0usize;
        while rows < claimed.min(MAX_ROWS) {
            let Some(row) = lines.next_if(|l| !ends_rows(l)) else { break };
            if row.is_empty() {
                continue;
            }
            let mut tokens = row.split_whitespace();
            let mut bad = false;
            for column in &mut values {
                let value = tokens.next().and_then(|t| t.parse::<f64>().ok());
                bad |= value.is_none();
                column.push(value.unwrap_or(f64::NAN));
            }
            bad |= tokens.next().is_some();
            bad_rows += usize::from(bad);
            rows += 1;
        }
        if rows == 0 {
            warnings.push(format!("data set {set} has no rows and is skipped"));
            continue;
        }
        if claimed > MAX_ROWS && rows == MAX_ROWS {
            warnings.push(format!("data set {set}: only the first {MAX_ROWS} rows are read"));
        } else if rows < claimed {
            warnings.push(format!("data set {set} says {claimed} rows but holds {rows}"));
        }
        if bad_rows > 0 {
            warnings.push(format!(
                "data set {set}: {bad_rows} row(s) do not hold {ncols} numbers; the bad cells are missing values"
            ));
        }
        if ncols != 3 {
            warnings.push(format!("data set {set} has {ncols} columns, not 3; they are not named by meaning"));
        }
        let value = |k: &str| here.get(k).map_or("", String::as_str);
        if sheets.is_empty() {
            meta = META_KEYS
                .iter()
                .filter(|k| !value(k).is_empty())
                .map(|k| (k.to_string(), value(k).to_string()))
                .collect();
        }
        let title = value("Title");
        let wanted = if title.is_empty() { stem.as_str() } else { title };
        let mut sheet = Worksheet::new(sheet_name(wanted, &sheets));
        sheet.columns = columns(values, value("Method"));
        sheets.push(sheet);
    }
    if sheets.is_empty() {
        let detail = "no primary_data block holds rows".to_string();
        return Err(IoError::NoData { source_name: file_name, detail });
    }
    if sheets.len() > 1 {
        meta.push(("Data sets".to_string(), sheets.len().to_string()));
    }
    if oscillation {
        warnings.push("oscillation data (osc_data) are not read".to_string());
    }
    // Column ids are unique within the book.
    for (i, col) in sheets.iter_mut().flat_map(|s| s.columns.iter_mut()).enumerate() {
        col.id = ColumnId(i as u64 + 1);
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name;
    workbook.sheets = sheets;
    workbook.source = Some(ImportSource::new(source, "ivium"));
    Ok(IviumImport { workbook, meta, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A header as Ivium writes it (a first line of NULs and `H`), then one data set.
    fn set(method: &str, title: &str, rows: &str, n: usize) -> String {
        format!(
            "starttime=01/02/2026 10:00:00\nMethod={method}\nTechnique=Constant E\nTitle={title}\n\
             Data Options.Area=1\n   primary_data   \n3\n{n}\n{rows}"
        )
    }

    fn read(text: &str) -> IviumImport {
        read_ivium(text.as_bytes(), "C:/data/cell.ids").unwrap()
    }

    fn col(r: &IviumImport, s: usize, c: usize) -> Vec<f64> {
        r.workbook.sheets[s].columns[c].numeric().unwrap().to_vec()
    }

    fn names(r: &IviumImport, s: usize) -> Vec<(String, String, Designation)> {
        let of = |c: &Column| (c.long_name.clone(), c.units.clone(), c.designation);
        r.workbook.sheets[s].columns.iter().map(of).collect()
    }

    fn named(spec: [(&str, &str); 3]) -> Vec<(String, String, Designation)> {
        let d = [Designation::X, Designation::Y, Designation::Y];
        spec.iter().zip(d).map(|((n, u), d)| (n.to_string(), u.to_string(), d)).collect()
    }

    #[test]
    fn impedance_with_nul_bytes() {
        let text = format!(
            "\0\0\0H\0\n{}\0\0\0\n\0\0\n",
            set("Impedance", "Test", "  100 \t-50 1.0E3\n200\t\t-20\0 1.0E2\n", 2)
        );
        assert!(looks_like_ivium(text.as_bytes()));
        let r = read(&text);
        assert_eq!(r.workbook.sheets[0].name, "Test");
        assert_eq!(names(&r, 0), named([("Z'", "ohm"), ("Z''", "ohm"), ("Frequency", "Hz")]));
        assert_eq!(col(&r, 0, 0), [100.0, 200.0]);
        assert_eq!(col(&r, 0, 1), [-50.0, -20.0]);
        assert_eq!(col(&r, 0, 2), [1000.0, 100.0]);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        let meta: Vec<&str> = r.meta.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(meta, META_KEYS);
    }

    #[test]
    fn voltammetry_with_crlf_puts_potential_first() {
        let text = set("CyclicVoltammetry", "CV", "0 1.0E-3 0.5\n1 2.0E-3 0.6\n", 2).replace('\n', "\r\n");
        let r = read(&text);
        assert_eq!(names(&r, 0), named([("Potential", "V"), ("Current", "A"), ("Time", "s")]));
        assert_eq!(col(&r, 0, 0), [0.5, 0.6]);
        assert_eq!(col(&r, 0, 1), [1e-3, 2e-3]);
        assert_eq!(col(&r, 0, 2), [0.0, 1.0]);
        // A linear sweep is read the same way; other methods keep time first.
        assert_eq!(names(&read(&set("LinearSweep", "L", "0 1 2\n", 1)), 0)[0].0, "Potential");
        let r = read(&set("ChronoAmperometry", "CA", "0 1 2\n", 1));
        assert_eq!(names(&r, 0), named([("Time", "s"), ("Current", "A"), ("Potential", "V")]));
    }

    #[test]
    fn two_sets_get_unique_names_and_keep_their_own_keys() {
        let text = format!(
            "{}{}Method=Impedance\nprimary_data\n3\n1\n7 8 9\n",
            set("Impedance", "Test", "1 2 3\n", 1),
            set("Impedance", "Test", "4 5 6\n", 1)
        );
        let r = read(&text);
        let sheets: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
        // The third set has no Title: the file's stem, not the earlier set's title.
        assert_eq!(sheets, ["Test", "Test_2", "cell"]);
        assert_eq!(col(&r, 1, 0), [4.0]);
        assert!(r.meta.contains(&("Data sets".to_string(), "3".to_string())));
        let long = "A title (long) that goes on and on and on";
        let r = read(&format!("{0}{0}", set("Impedance", long, "1 2 3\n", 1)));
        assert_eq!(r.workbook.sheets[0].name, "A title _long_ that goes on and");
        assert_eq!(r.workbook.sheets[1].name, "A title _long_ that goes on a_2");
    }

    #[test]
    fn short_blocks_and_bad_rows_warn() {
        // The first set stops early: the next set's keys end it.
        let text =
            format!("{}{}", set("Impedance", "A", "1 2 3\n\0\n", 5), set("Impedance", "B", "4 x 6\n7 8\n1 2 3 4\n", 3));
        let r = read(&text);
        assert_eq!(r.workbook.sheets.len(), 2);
        assert_eq!(col(&r, 0, 2), [3.0]);
        assert_eq!(r.workbook.sheets[1].name, "B");
        let y = col(&r, 1, 1);
        assert!(y[0].is_nan() && y[1..] == [8.0, 2.0], "{y:?}");
        assert!(col(&r, 1, 2)[1].is_nan());
        assert_eq!(r.warnings.len(), 2, "{:?}", r.warnings);
        assert!(r.warnings[0].contains("says 5 rows but holds 1"));
        assert!(r.warnings[1].contains("3 row(s)"));
    }

    #[test]
    fn huge_counts_empty_sets_and_other_column_counts() {
        let r = read(&set("Impedance", "H", "1 2 3\n", usize::MAX));
        assert_eq!(col(&r, 0, 0), [1.0]);
        assert!(r.warnings[0].contains("holds 1"));
        let empty = set("Impedance", "E", "", 0);
        assert!(read_ivium(empty.as_bytes(), "e.ids").is_err());
        let r = read(&format!("{}{empty}", set("Impedance", "H", "1 2 3\n", 1)));
        assert_eq!(r.workbook.sheets.len(), 1);
        assert!(r.warnings[0].contains("data set 2 has no rows"), "{:?}", r.warnings);
        let r = read("Method=Impedance\nprimary_data\n2\n2\n1 2\n3 4\n");
        assert_eq!(names(&r, 0)[0], ("Column 1".to_string(), String::new(), Designation::X));
        assert_eq!(names(&r, 0)[1], ("Column 2".to_string(), String::new(), Designation::Y));
        assert!(r.warnings[0].contains("2 columns"));
        assert!(read_ivium(b"primary_data\n1000000000\n1\n1\n", "w.ids").is_err());
        assert!(read_ivium(b"primary_data\n", "w.ids").is_err());
    }

    #[test]
    fn oscillation_data_are_not_read() {
        let text = format!(
            "{}osc_data\n29\n3\n32\n1 2 3\n4 5 6\n{}",
            set("Impedance", "A", "1 2 3\n", 1),
            set("Impedance", "B", "7 8 9\n", 1)
        );
        let r = read(&text);
        assert_eq!(r.workbook.sheets.len(), 2);
        assert_eq!(col(&r, 0, 0), [1.0]);
        assert_eq!(col(&r, 1, 0), [7.0]);
        assert_eq!(r.warnings, ["oscillation data (osc_data) are not read"]);
        assert!(!looks_like_ivium(b"x=1\nmy primary_data\n"));
    }
}
