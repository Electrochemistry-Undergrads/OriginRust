//! HDF5 files (`.h5`, `.hdf5`, `.he5`) as workbooks (T665; `docs/spec/import-hdf5.md`). The reading is in
//! [`format`]; the workbook follows Origin 2016's HDF5 filter (`impHDF5`, its Origin C `HDF5MANAGER.H`), read from its
//! source because a hung Origin blocked measurements.
//!
//! Origin imports every dataset, each into its own book in a project folder named after the file: a dataset of one
//! dimension (or a scalar) is one column whose long name is the dataset's name and comment `Member of "/g1/x"`, with no
//! units; numeric datasets of two or more dimensions become matrices; datasets of two or more dimensions come first,
//! then the others, each group's own datasets before its subgroups in name order. An Argos import is one book, so its
//! long name is the file name and each dataset is a sheet named after it; a dataset of two or more dimensions is a
//! column per index of its last dimension ("m 1", "m 2" ...; rows the other dimensions in order) where Origin makes a
//! matrix. A `units` attribute gives the columns' units (Origin keeps attributes out of the labels).

pub mod format;

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use format::{Dataset, Dtype, File, Values};
use std::collections::HashSet;
use std::path::Path;

/// What an HDF5 file gave.
#[derive(Debug, Clone)]
pub struct Hdf5Import {
    pub workbook: Workbook,
    /// The paths of the datasets read.
    pub datasets: Vec<String>,
    pub warnings: Vec<String>,
}

/// Whether `bytes` hold the HDF5 signature at 0 or at a power-of-two user-block offset.
pub fn looks_like_hdf5(bytes: &[u8]) -> bool {
    let sig = b"\x89HDF\r\n\x1a\n";
    let mut at = 0usize;
    loop {
        if bytes.get(at..at + 8) == Some(sig) {
            return true;
        }
        at = if at == 0 { 512 } else { at * 2 };
        if at + 8 > bytes.len() || at > 1 << 20 {
            return false;
        }
    }
}

/// A dataset as the columns of one sheet.
fn sheet(d: Dataset, name: String) -> Worksheet {
    let leaf = d.path.rsplit('/').next().unwrap_or("").to_string();
    let units =
        d.attrs.iter().find(|(k, _)| k.eq_ignore_ascii_case("units")).map(|(_, v)| v.clone()).unwrap_or_default();
    let comment = format!("Member of \"{}\"", d.path);
    let mut sheet = Worksheet::new(name);
    // A compound dataset: one column per member, named after it (as Origin; nested members "parent->member").
    if let Values::Records(members) = &d.values {
        for (j, (member, values)) in members.iter().enumerate() {
            let data = match values {
                Values::Numbers(v) => ColumnData::numeric(v.clone()),
                Values::Texts(v) => ColumnData::text(v.clone()),
                Values::Records(_) => continue,
            };
            // As Origin: the first column is X (its book template's), members named "<dataset>->member".
            let designation = if sheet.columns.is_empty() { Designation::X } else { Designation::Y };
            let mut c = Column::new(ColumnId(j as u64 + 1), default_short_name(j), designation, data);
            c.long_name = format!("{leaf}->{member}");
            c.comments = comment.clone();
            sheet.columns.push(c);
        }
        return sheet;
    }
    // Columns: one for a scalar or 1-D dataset, else one per index of the last dimension.
    let width = if d.dims.len() >= 2 { d.dims[d.dims.len() - 1].max(1) } else { 1 };
    for j in 0..width {
        let data = match &d.values {
            Values::Numbers(v) => ColumnData::numeric(v.iter().skip(j).step_by(width).copied().collect()),
            Values::Texts(v) => ColumnData::text(v.iter().skip(j).step_by(width).cloned().collect()),
            Values::Records(_) => ColumnData::numeric(Vec::new()),
        };
        // As Origin: the first column is X (the default book's), the rest Y.
        let designation = if j == 0 { Designation::X } else { Designation::Y };
        let mut c = Column::new(ColumnId(j as u64 + 1), default_short_name(j), designation, data);
        c.long_name = if width == 1 { leaf.clone() } else { format!("{leaf} {}", j + 1) };
        c.comments = comment.clone();
        c.units = units.clone();
        sheet.columns.push(c);
    }
    sheet
}

/// Whether a datatype holds an enumeration, at any depth (a data set that was refused before T665).
fn holds_enum(t: &Dtype) -> bool {
    match t {
        Dtype::Enum { .. } => true,
        Dtype::Compound(members) => members.iter().any(|(_, _, m)| holds_enum(m)),
        _ => false,
    }
}

/// Reads an HDF5 file; `source` is its path (its file name titles the book).
pub fn read_hdf5(bytes: &[u8], source: &str) -> Result<Hdf5Import, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    let (file, root) = File::open(bytes).map_err(fail)?;
    let (mut datasets, warnings) = file.walk(root).map_err(fail)?;
    // As Origin (measured): datasets of more dimensions first (3-D before 2-D), then the rest (stable within each rank).
    datasets.sort_by_key(|d| std::cmp::Reverse(if d.dims.len() >= 2 { d.dims.len() } else { 1 }));
    if datasets.is_empty() {
        let why = warnings.first().cloned().unwrap_or_else(|| "the file holds no datasets".to_string());
        return Err(fail(why));
    }
    // Names are taken first by the datasets that were readable before enumerations were (T665), then by those that
    // hold one: a sheet keeps its name when the file gains a dataset of the same leaf name, so a Re-Import still
    // finds each dataset's own sheet.
    let mut order: Vec<usize> = (0..datasets.len()).collect();
    order.sort_by_key(|&i| holds_enum(&datasets[i].dtype));
    let mut used = HashSet::new();
    let mut names = vec![String::new(); datasets.len()];
    for i in order {
        let leaf: String = datasets[i].path.rsplit('/').next().unwrap_or("").chars().take(28).collect();
        let base = if leaf.trim().is_empty() { "Sheet".to_string() } else { leaf };
        let mut name = base.clone();
        let mut k = 1;
        while !used.insert(name.to_lowercase()) {
            k += 1;
            name = format!("{base}{k}");
        }
        names[i] = name;
    }
    let mut sheets = Vec::new();
    let mut paths = Vec::new();
    for (d, name) in datasets.into_iter().zip(names) {
        paths.push(d.path.clone());
        sheets.push(sheet(d, name));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = sheets;
    workbook.source = Some(ImportSource::new(source, "hdf5"));
    Ok(Hdf5Import { workbook, datasets: paths, warnings })
}

#[cfg(test)]
pub(crate) mod test_writer;
#[cfg(test)]
mod tests;
