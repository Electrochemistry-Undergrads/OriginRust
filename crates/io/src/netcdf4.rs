//! NetCDF-4 files (`.nc` holding HDF5) as workbooks (T666; `docs/spec/import-netcdf.md` section 4), laid out as the
//! classic NetCDF importer lays out what Origin 2016's NetCDF filter gave (T649). The HDF5 is read by
//! [`crate::hdf5::format`].
//!
//! In a NetCDF-4 file each variable of the root group is an HDF5 dataset, in the group's link creation order (the
//! definition order). A dimension is a dataset marked `CLASS = "DIMENSION_SCALE"` with its id in `_Netcdf4Dimid`; when
//! the dimension has no variable of its name the dataset's `NAME` starts "This is a netCDF dimension but not a netCDF
//! variable" and it is not a variable. A variable names its dimensions in `DIMENSION_LIST`, a list of references to
//! the dimension scales; a coordinate variable is its own dimension scale.
//!
//! As the classic importer: one sheet holding every one-dimensional variable, grouped by dimension (the last-defined
//! dimension first) and in definition order within one; a coordinate variable is X, the others Y; the long name is
//! the variable's name, the units its `units` attribute (`None` when it has none) and the comment its `long_name`;
//! `_FillValue` cells are empty; a character variable is one text cell; the sheet is named after the last column's
//! variable and the book's long name is the file's path. Variables in subgroups and of no or several dimensions are not
//! imported.

use crate::error::IoError;
use crate::hdf5::format::{Dataset, File, Values};
use crate::netcdf::NetcdfImport;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};

const NOT_A_VARIABLE: &str = "This is a netCDF dimension but not a netCDF variable";

fn attr<'a>(d: &'a Dataset, name: &str) -> Option<&'a str> {
    d.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// Reads a NetCDF-4 file; `fail` makes the error for a message.
pub(crate) fn read_netcdf4(
    bytes: &[u8],
    source: &str,
    fail: &dyn Fn(String) -> IoError,
) -> Result<NetcdfImport, IoError> {
    let (file, root) =
        File::open(bytes).map_err(|e| fail(format!("this NetCDF-4 (HDF5) file could not be read: {e}")))?;
    let mut warnings = Vec::new();
    // The root group's datasets in definition order.
    let mut datasets: Vec<Dataset> = Vec::new();
    let mut groups = Vec::new();
    for link in file.group_links(root).map_err(fail)? {
        match file.dataset_at(link.addr, &link.name) {
            // Enumerations (boolean variables) are left out, as before T665: their texts would be placed by the
            // Re-Import of an older book by position, where a column the file gained would take another's place.
            Ok(Some(d)) if matches!(d.dtype, crate::hdf5::format::Dtype::Enum { .. }) => {
                warnings.push(format!("{}: enumeration variables are not imported", link.name))
            }
            Ok(Some(d)) => datasets.push(d),
            Ok(None) => groups.push(link.name),
            Err(e) => warnings.push(format!("{}: {e}", link.name)),
        }
    }
    if !groups.is_empty() {
        warnings.push(format!("the variables of groups are not imported: {}", groups.join(", ")));
    }
    // Dimensions: (id, name, dataset address).
    let mut dims: Vec<(i64, String, u64)> = datasets
        .iter()
        .enumerate()
        .filter(|(_, d)| attr(d, "CLASS") == Some("DIMENSION_SCALE"))
        .map(|(i, d)| {
            let id = attr(d, "_Netcdf4Dimid").and_then(|v| v.parse::<f64>().ok()).map_or(i as i64, |v| v as i64);
            (id, d.path.clone(), d.addr)
        })
        .collect();
    dims.sort();
    let is_variable = |d: &Dataset| !attr(d, "NAME").is_some_and(|n| n.starts_with(NOT_A_VARIABLE));
    let dim_of = |d: &Dataset| -> Option<usize> {
        if d.dims.len() != 1 {
            return None;
        }
        if let Some(k) = dims.iter().position(|x| x.2 == d.addr) {
            return Some(k);
        }
        let list = d.refs.iter().find(|(k, _)| k == "DIMENSION_LIST").and_then(|(_, l)| l.first()?.first().copied());
        if let Some(addr) = list {
            return dims.iter().position(|x| x.2 == addr);
        }
        // Without a dimension list: the one dimension of that length.
        let same: Vec<usize> = dims
            .iter()
            .enumerate()
            .filter(|(_, x)| datasets.iter().any(|v| v.addr == x.2 && v.dims == d.dims))
            .map(|(k, _)| k)
            .collect();
        (same.len() == 1).then(|| same[0])
    };
    let mut order: Vec<(usize, usize)> = Vec::new();
    let mut skipped = Vec::new();
    for (i, d) in datasets.iter().enumerate().filter(|(_, d)| is_variable(d)) {
        match dim_of(d) {
            Some(k) => order.push((k, i)),
            None => skipped.push(format!("{} ({} dimensions)", d.path, d.dims.len())),
        }
    }
    if !skipped.is_empty() {
        warnings.push(format!(
            "{} variables with no or several dimensions were not imported: {}",
            skipped.len(),
            skipped.join("; ")
        ));
    }
    order.sort_by_key(|&(k, i)| (std::cmp::Reverse(k), i));
    let mut sheet = Worksheet::new("Sheet1");
    for (k, i) in order {
        let d = &datasets[i];
        let data = match &d.values {
            Values::Texts(t) if matches!(d.dtype, crate::hdf5::format::Dtype::Text(1)) => {
                ColumnData::text(vec![t.concat().trim_end_matches('\0').to_string()])
            }
            Values::Texts(t) => ColumnData::text(t.clone()),
            Values::Numbers(v) => {
                let fill = attr(d, "_FillValue").and_then(|f| f.parse::<f64>().ok());
                ColumnData::numeric(v.iter().map(|&x| if fill == Some(x) { f64::NAN } else { x }).collect())
            }
            Values::Records(_) => {
                warnings.push(format!("{}: compound variables are not imported", d.path));
                continue;
            }
        };
        let at = sheet.columns.len();
        let designation = if d.path == dims[k].1 { Designation::X } else { Designation::Y };
        let mut col = Column::new(ColumnId(at as u64 + 1), default_short_name(at), designation, data);
        col.long_name = d.path.clone();
        col.units = attr(d, "units").map_or_else(|| "None".to_string(), str::to_string);
        col.comments = attr(d, "long_name").unwrap_or_default().to_string();
        sheet.columns.push(col);
        let name: String = d.path.chars().take(31).collect();
        if !name.trim().is_empty() {
            sheet.name = name;
        }
    }
    if sheet.columns.is_empty() {
        return Err(fail("the file has no one-dimensional variables (only those are imported)".into()));
    }
    let attributes =
        file.object_attributes(root).unwrap_or_default().into_iter().filter(|(k, _)| !k.starts_with('_')).collect();
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = source.to_string();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "netcdf"));
    Ok(NetcdfImport { workbook, attributes, skipped, warnings })
}

#[cfg(test)]
mod tests;
