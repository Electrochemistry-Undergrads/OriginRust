//! VAMAS surface-analysis spectra (.vms/.vamas). See docs/spec/import-vamas.md for format provenance.
//! Each block becomes a sheet. Values, units and kinetic/binding energy orientation are kept as stored.

use crate::IoError;
use sheaf_core::column::{Column, ColumnData, Designation, default_short_name};
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{ColumnId, WindowId, Workbook, Worksheet};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const MAGIC: &str = "VAMAS Surface Chemical Analysis Standard Data Transfer Format 1988 May 4";
const MAX_VALUES: usize = 50_000_000;
const MAX_ITEMS: usize = 100_000;
type Fields = Vec<(String, String)>;

#[derive(Debug, Clone)]
pub struct VamasImport {
    pub workbook: Workbook,
    pub header: Fields,
    pub warnings: Vec<String>,
}

/// Match the format identifier, including text encodings accepted by the other text importers.
pub fn looks_like_vamas(bytes: &[u8]) -> bool {
    if let Some(rest) = bytes.strip_prefix(&[0xff, 0xfe]) {
        let signature: Vec<u8> = MAGIC.encode_utf16().flat_map(u16::to_le_bytes).collect();
        return rest.starts_with(&signature);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xfe, 0xff]) {
        let signature: Vec<u8> = MAGIC.encode_utf16().flat_map(u16::to_be_bytes).collect();
        return rest.starts_with(&signature);
    }
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    bytes.split(|&b| b == b'\n' || b == b'\r').next().is_some_and(|line| line.trim_ascii() == MAGIC.as_bytes())
}

struct Reader<'a> {
    lines: Vec<&'a str>,
    at: usize,
    name: &'a str,
    remaining: usize,
}

impl Reader<'_> {
    fn fail(&self, detail: impl AsRef<str>) -> IoError {
        IoError::NoData {
            source_name: self.name.to_string(),
            detail: format!("VAMAS line {}: {}", self.at + 1, detail.as_ref()),
        }
    }

    fn line(&mut self, field: &str) -> Result<String, IoError> {
        let line = self.lines.get(self.at).ok_or_else(|| self.fail(format!("missing {field}")))?;
        self.at += 1;
        self.remaining = self.remaining.saturating_sub(line.len() + 1);
        Ok(line.trim().to_string())
    }

    fn count(&mut self, field: &str, limit: usize) -> Result<usize, IoError> {
        let s = self.line(field)?;
        s.parse::<usize>()
            .ok()
            .filter(|&n| n <= limit)
            .ok_or_else(|| self.fail(format!("invalid {field}: {s:?} (limit {limit})")))
    }

    fn fields(&mut self, labels: &[&str]) -> Result<Fields, IoError> {
        labels.iter().map(|&label| Ok((label.to_string(), self.line(label)?))).collect()
    }

    fn comments(&mut self) -> Result<String, IoError> {
        let n = self.count("comment line count", MAX_ITEMS)?;
        (0..n).map(|_| self.line("comment")).collect::<Result<Vec<_>, _>>().map(|v| v.join("\n"))
    }

    fn number(&self, text: &str, field: &str) -> Result<f64, IoError> {
        // Accept scientific notation, including Fortran D exponents written by instrument exporters.
        text.replace(['D', 'd'], "E")
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| self.fail(format!("invalid {field}: {text:?}")))
    }
}

struct Layout {
    mode: String,
    regular: bool,
    variables: Fields,
    future_block: usize,
    included: [bool; 40],
}

// The standard's 40 optional parameter groups are independent. Retaining each group's fields lets later
// blocks inherit from the first block, including counts and labels, without guessing line offsets.
fn group(r: &mut Reader<'_>, index: usize, layout: &Layout, technique: &str) -> Result<Fields, IoError> {
    let depth = matches!(layout.mode.as_str(), "SDP" | "MAPDP");
    let map = matches!(layout.mode.as_str(), "MAP" | "MAPDP");
    let labels: &[&str] = match index {
        0 => &["Year"],
        1 => &["Month"],
        2 => &["Day"],
        3 => &["Hour"],
        4 => &["Minute"],
        5 => &["Second"],
        6 => &["GMT offset"],
        7 => return Ok(vec![("Comments".into(), r.comments()?)]),
        8 => &["Technique"],
        9 if map => &["Map X", "Map Y"],
        10 => {
            return layout
                .variables
                .iter()
                .map(|(label, unit)| Ok((format!("{label} ({unit})"), r.line("experimental variable value")?)))
                .collect();
        }
        11 => &["Analysis source"],
        12 if depth => &["Sputtering atomic number", "Sputtering atom count", "Sputtering charge"],
        13 => &["Source energy (eV)"],
        14 => &["Source power"],
        15 => &["Source width X", "Source width Y"],
        16 if map => &["Field of view X", "Field of view Y"],
        18 => &["Source incidence angle"],
        19 => &["Source azimuth"],
        20 => &["Analyser mode"],
        21 => &["Pass energy or retard ratio"],
        22 if technique == "AES diff" => &["Differential width"],
        23 => &["Lens magnification"],
        24 => &["Work function (eV)"],
        25 => &["Target bias"],
        26 => &["Analysis width X", "Analysis width Y"],
        27 => &["Takeoff polar angle", "Takeoff azimuth"],
        28 => &["Species"],
        29 => &["Transition", "Particle charge"],
        30 if layout.regular => &["Abscissa label", "Abscissa unit", "Abscissa start", "Abscissa increment"],
        31 => {
            let n = r.count("corresponding variable count", 1024)?;
            if n < if layout.regular { 1 } else { 2 } {
                return Err(r.fail("a spectrum must contain an X axis and at least one signal variable"));
            }
            let mut out = vec![("Corresponding variables".into(), n.to_string())];
            for _ in 0..n {
                out.extend(r.fields(&["Variable label", "Variable unit"])?);
            }
            return Ok(out);
        }
        32 => &["Signal mode"],
        33 => &["Collection time (s)"],
        34 => &["Scans"],
        35 => &["Time correction"],
        36 if depth => &[
            "Sputter source energy",
            "Sputter beam current",
            "Sputter width X",
            "Sputter width Y",
            "Sputter incidence angle",
            "Sputter azimuth",
            "Sputter mode",
        ],
        37 => &["Sample tilt polar", "Sample tilt azimuth"],
        38 => &["Sample rotation"],
        39 => {
            let n = r.count("additional parameter count", MAX_ITEMS)?;
            let mut out = Vec::new();
            for _ in 0..n {
                let label = r.line("additional parameter label")?;
                let unit = r.line("additional parameter unit")?;
                out.push((format!("{label} ({unit})"), r.line("additional parameter value")?));
            }
            return Ok(out);
        }
        _ => &[],
    };
    r.fields(labels)
}

/// Read a VAMAS experiment into one sheet per spectrum, with every corresponding signal variable.
pub fn read_vamas(bytes: &[u8], name: &str) -> Result<VamasImport, IoError> {
    let text = crate::decode_text(bytes, Path::new(name))?;
    let lines: Vec<_> = text.lines().collect();
    let remaining = lines.iter().map(|s| s.len() + 1).sum();
    let mut r = Reader { lines, at: 0, name, remaining };
    if r.line("format identifier")? != MAGIC {
        return Err(r.fail("not a VAMAS surface-analysis file (missing format identifier)"));
    }
    let mut header = r.fields(&["Institution", "Instrument", "Operator", "Experiment"])?;
    header.push(("Comments".into(), r.comments()?));
    let mode = r.line("experiment mode")?;
    if !matches!(mode.as_str(), "NORM" | "SDP" | "MAP" | "MAPDP") {
        return Err(r.fail(format!("unsupported experiment mode {mode:?}; supported: NORM, SDP, MAP, MAPDP")));
    }
    let scan = r.line("scan mode")?;
    if !matches!(scan.as_str(), "REGULAR" | "IRREGULAR") {
        return Err(r.fail(format!("unsupported scan mode {scan:?}; supported: REGULAR, IRREGULAR")));
    }
    header.push(("Experiment mode".into(), mode.clone()));
    header.push(("Scan mode".into(), scan.clone()));
    let regions = r.count("spectral regions", MAX_ITEMS)?;
    header.push(("Spectral regions".into(), regions.to_string()));
    if matches!(mode.as_str(), "MAP" | "MAPDP") {
        header.extend(r.fields(&["Analysis positions", "Map X count", "Map Y count"])?);
    }
    let n = r.count("experimental variable count", MAX_ITEMS)?;
    let mut variables = Vec::new();
    for _ in 0..n {
        variables.push((r.line("experimental variable label")?, r.line("experimental variable unit")?));
    }
    let list = r.line("inclusion/exclusion count")?;
    let list = list
        .parse::<i32>()
        .ok()
        .filter(|n| n.unsigned_abs() <= 40)
        .ok_or_else(|| r.fail("invalid inclusion/exclusion count (expected -40 to 40)"))?;
    let mut included = [list <= 0; 40];
    let mut seen = [false; 40];
    for _ in 0..list.unsigned_abs() {
        let id = r.count("parameter group", 40)?;
        if id == 0 || seen[id - 1] {
            return Err(r.fail("parameter group IDs must be unique and in 1..40"));
        }
        seen[id - 1] = true;
        included[id - 1] = list > 0;
    }
    let manual = r.count("manual parameter count", 40)?;
    for _ in 0..manual {
        if r.count("manual parameter ID", 40)? == 0 {
            return Err(r.fail("manual parameter IDs must be in 1..40"));
        }
    }
    let future_exp = r.count("future experiment entry count", MAX_ITEMS)?;
    let future_block = r.count("future block entry count", MAX_ITEMS)?;
    for i in 0..future_exp {
        header.push((format!("Future experiment entry {}", i + 1), r.line("future experiment entry")?));
    }
    let blocks = r.count("block count", MAX_ITEMS)?;
    if blocks == 0 {
        return Err(r.fail("the experiment has no spectra"));
    }
    let layout = Layout { mode, regular: scan == "REGULAR", variables, future_block, included };
    let file_comments = header.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.sheets.clear();
    workbook.long_name = Path::new(name).file_name().unwrap_or_default().to_string_lossy().into_owned();
    workbook.source = Some(ImportSource::new(name, "vamas"));
    let mut first: Vec<Fields> = Vec::new();
    let mut total_values = 0usize;
    let mut column_id = 0;
    let mut sheet_names = HashSet::new();
    let mut next_suffix = HashMap::<String, usize>::new();
    for block in 0..blocks {
        let id = r.line("block identifier")?;
        let sample = r.line("sample identifier")?;
        let mut groups = Vec::<Fields>::new();
        let mut technique = String::new();
        for (index, &included) in layout.included.iter().enumerate() {
            let fields =
                if block > 0 && !included { first[index].clone() } else { group(&mut r, index, &layout, &technique)? };
            if index == 8 {
                technique = fields[0].1.clone();
                if !matches!(technique.as_str(), "XPS" | "UPS" | "AES dir" | "AES diff" | "XRF" | "EDX" | "ELS") {
                    return Err(r.fail(format!(
                        "unsupported technique {technique:?}; expected an electron/photon spectrum such as XPS"
                    )));
                }
            }
            groups.push(fields);
        }
        let mut meta = vec![("Block".into(), id.clone()), ("Sample".into(), sample)];
        meta.extend(groups.iter().flatten().cloned());
        for i in 0..layout.future_block {
            meta.push((format!("Future block entry {}", i + 1), r.line("future block entry")?));
        }
        let labels: Vec<(&str, &str)> =
            groups[31][1..].as_chunks::<2>().0.iter().map(|p| (p[0].1.as_str(), p[1].1.as_str())).collect();
        let count = r.count("ordinate value count", MAX_VALUES)?;
        total_values = total_values
            .checked_add(count)
            .filter(|&n| n <= MAX_VALUES)
            .ok_or_else(|| r.fail("experiment exceeds the 50000000 value import limit"))?;
        if count == 0 || !count.is_multiple_of(labels.len()) {
            return Err(
                r.fail("ordinate value count must be positive and divisible by the corresponding variable count")
            );
        }
        for _ in &labels {
            for field in ["minimum ordinate", "maximum ordinate"] {
                let s = r.line(field)?;
                r.number(&s, field)?;
            }
        }
        // Check the remaining input before allocating from an untrusted count.
        if count > r.remaining {
            return Err(r.fail("ordinate data is truncated"));
        }
        let rows = count / labels.len();
        let mut data: Vec<Vec<f64>> = (0..labels.len()).map(|_| Vec::with_capacity(rows)).collect();
        let mut read = 0;
        while read < count {
            let s = r.line("ordinate data")?;
            if s.is_empty() {
                return Err(r.fail("empty ordinate data line"));
            }
            for token in s.split_whitespace() {
                if read == count {
                    return Err(r.fail("too many ordinate values on the final data line"));
                }
                data[read % labels.len()].push(r.number(token, "ordinate value")?);
                read += 1;
            }
        }
        let base = if id.is_empty() { format!("Spectrum {}", block + 1) } else { id.clone() };
        let mut sheet_name = base.clone();
        let suffix = next_suffix.entry(base.to_lowercase()).or_insert(2);
        while !sheet_names.insert(sheet_name.to_lowercase()) {
            sheet_name = format!("{base} ({suffix})");
            *suffix += 1;
        }
        let mut sheet = Worksheet::new(sheet_name);
        let comments = format!(
            "{file_comments}\n{}",
            meta.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n")
        );
        let mut add = |values: Vec<f64>, label: &str, unit: &str, designation| {
            let mut col = Column::new(
                ColumnId(column_id),
                default_short_name(sheet.columns.len()),
                designation,
                ColumnData::numeric(values),
            );
            column_id += 1;
            col.long_name = label.to_string();
            col.units = unit.to_string();
            col.comments = comments.clone();
            sheet.columns.push(col);
        };
        if layout.regular {
            let axis = &groups[30];
            let start = r.number(&axis[2].1, "abscissa start")?;
            let step = r.number(&axis[3].1, "abscissa increment")?;
            if rows > 1 && (step == 0.0 || !(start + step * (rows - 1) as f64).is_finite()) {
                return Err(r.fail("abscissa increment must produce a finite, nonconstant energy axis"));
            }
            add((0..rows).map(|i| start + step * i as f64).collect(), &axis[0].1, &axis[1].1, Designation::X);
        }
        for (i, (values, (label, unit))) in data.into_iter().zip(labels).enumerate() {
            add(values, label, unit, if !layout.regular && i == 0 { Designation::X } else { Designation::Y });
        }
        header.extend(meta.into_iter().map(|(k, v)| (format!("Block {} ({id}): {k}", block + 1), v)));
        workbook.sheets.push(sheet);
        if block == 0 {
            first = groups;
        }
    }
    let trailing: Vec<_> = r.lines[r.at..].iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if !(trailing.is_empty() || (trailing.len() == 1 && trailing[0].eq_ignore_ascii_case("end of experiment"))) {
        return Err(r.fail("unexpected content after the declared spectrum blocks"));
    }
    Ok(VamasImport { workbook, header, warnings: Vec::new() })
}

#[cfg(test)]
mod tests;
