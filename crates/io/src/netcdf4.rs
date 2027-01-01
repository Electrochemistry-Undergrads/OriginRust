//! NetCDF-4 files (`.nc` holding HDF5) as workbooks (T666; `docs/spec/import-netcdf.md` section 4), laid out as the
//! classic NetCDF importer lays out what Origin 2016's NetCDF filter gave (T649). The HDF5 is read by
//! [`crate::hdf5::format`].
//!
//! In a NetCDF-4 file each variable of a group is an HDF5 dataset, in the group's link creation order (the
//! definition order). A dimension is a dataset marked `CLASS = "DIMENSION_SCALE"` with its id in `_Netcdf4Dimid`; when
//! the dimension has no variable of its name the dataset's `NAME` starts "This is a netCDF dimension but not a netCDF
//! variable" and it is not a variable. A variable names its dimensions in `DIMENSION_LIST`, a list of references to
//! the dimension scales; a coordinate variable is its own dimension scale. Dimensions belong to the file, so a
//! variable of a subgroup can use a dimension of its parent group.
//!
//! As the classic importer, for each group with one-dimensional variables one sheet: the root's sheet first, then
//! the groups in the order the file lists them (a group before its subgroups). In a sheet one block per dimension
//! (the last-defined dimension first, and in definition order within one); a coordinate variable is X, the others Y,
//! and a one-dimensional coordinate that belongs to a parent group is copied in front of the block as X. The long name is the
//! variable's name (a variable of a group is named with its group, "/g1/T"), the units its `units` attribute
//! (`None` when it has none) and the comment its `long_name`; `_FillValue` cells are empty; a character variable is
//! one text cell. A group's sheet is named after its path without the first "/" ("g1_sub"), at most 28 characters;
//! the root's sheet is named after the last column's variable. Variables of no or several dimensions are not imported;
//! a damaged or very deep group structure gives warnings, not a failure (T666).

use crate::error::IoError;
use crate::hdf5::format::{Dataset, File, Values};
use crate::netcdf::NetcdfImport;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::collections::{HashMap, HashSet};

const NOT_A_VARIABLE: &str = "This is a netCDF dimension but not a netCDF variable";
/// The most groups nested in each other that are read (a damaged file may nest them without end).
const MAX_DEPTH: usize = 32;
/// The most links read from the file (groups and datasets, each link counted, so a dataset linked from many groups
/// counts many times).
const MAX_OBJECTS: usize = 100_000;
/// The most values read from the file, counting a dataset each time it is linked (a hostile file may link one
/// large dataset from many groups).
const MAX_READ_VALUES: usize = 20_000_000;

fn attr<'a>(d: &'a Dataset, name: &str) -> Option<&'a str> {
    d.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// A group of the file: its path ("" for the root, "/g1/sub" otherwise), its parent and its attributes.
struct Group {
    path: String,
    parent: Option<usize>,
    attrs: Vec<(String, String)>,
}

/// A dataset of the file and the group it belongs to.
struct Flat {
    group: usize,
    data: Dataset,
}

/// A dimension scale of the file: its id, its dataset (an index into the datasets) and the group it is in.
struct Dim {
    id: i64,
    name: String,
    addr: u64,
    flat: usize,
    group: usize,
}

/// The number of values of a decoded variable.
fn value_count(v: &Values) -> usize {
    match v {
        Values::Numbers(x) => x.len(),
        Values::Texts(t) => t.len(),
        Values::Records(r) => r.iter().map(|(_, v)| value_count(v)).max().unwrap_or(0),
    }
}

/// The groups and datasets of the file, walked from the root in link creation order; a group is entered before its
/// subgroups. A group is entered once (a link back to a group already read gives nothing); a dataset linked from
/// several groups is a variable of each, and is copied rather than decoded again. The walk stops with a warning at
/// `MAX_OBJECTS` links, `MAX_READ_VALUES` values and `MAX_DEPTH` levels of groups.
struct Walk<'a> {
    file: &'a File<'a>,
    groups: Vec<Group>,
    flat: Vec<Flat>,
    /// The addresses of the groups read (the root too), against a link back to one.
    seen: HashSet<u64>,
    /// The index in `flat` of each dataset decoded, by address.
    decoded: HashMap<u64, usize>,
    objects: usize,
    values: usize,
    warnings: Vec<String>,
}

impl Walk<'_> {
    /// The full name of `name` in group `g` ("T" in the root, "/a/T" in group "/a").
    fn full(&self, g: usize, name: &str) -> String {
        if g == 0 { name.to_string() } else { format!("{}/{name}", self.groups[g].path) }
    }

    /// Counts `n` more values read; false, with the warning, when the file's values would be too many.
    fn take_values(&mut self, n: usize) -> bool {
        if self.values + n > MAX_READ_VALUES {
            self.warnings.push(format!("the variables hold more than {MAX_READ_VALUES} values; the rest is not read"));
            return false;
        }
        self.values += n;
        true
    }

    fn visit(&mut self, links: Vec<crate::hdf5::format::Link>, g: usize, depth: usize) {
        for link in links {
            self.objects += 1;
            if self.objects > MAX_OBJECTS {
                self.warnings.push(format!("the file has more than {MAX_OBJECTS} objects; the rest is not read"));
                return;
            }
            let full = self.full(g, &link.name);
            if let Some(&k) = self.decoded.get(&link.addr) {
                let mut copy = self.flat[k].data.clone();
                if !self.take_values(value_count(&copy.values)) {
                    return;
                }
                // The link's name is the variable's name here, whatever name the dataset was first read under.
                copy.path = link.name.clone();
                self.flat.push(Flat { group: g, data: copy });
                continue;
            }
            match self.file.dataset_at(link.addr, &link.name) {
                // Enumerations (boolean variables) are left out, as before T665: their texts would be placed by the
                // Re-Import of an older book by position, where a column the file gained would take another's place.
                Ok(Some(d)) if matches!(d.dtype, crate::hdf5::format::Dtype::Enum { .. }) => {
                    self.warnings.push(format!("{full}: enumeration variables are not imported"))
                }
                Ok(Some(d)) => {
                    if !self.take_values(value_count(&d.values)) {
                        return;
                    }
                    self.decoded.insert(link.addr, self.flat.len());
                    self.flat.push(Flat { group: g, data: d });
                }
                Ok(None) => {
                    // A group is read once: a link back to a group already read ends there.
                    if !self.seen.insert(link.addr) {
                        continue;
                    }
                    if depth >= MAX_DEPTH {
                        self.warnings
                            .push(format!("{full}: groups nested deeper than {MAX_DEPTH} levels are not read"));
                        continue;
                    }
                    let attrs = self.file.object_attributes(link.addr).unwrap_or_default();
                    let child = self.groups.len();
                    // A group of the root is "/a"; a group of group "a" is "/a/b".
                    let path = if g == 0 { format!("/{}", link.name) } else { full.clone() };
                    self.groups.push(Group { path, parent: Some(g), attrs });
                    match self.file.group_links(link.addr) {
                        Ok(sub) => self.visit(sub, child, depth + 1),
                        Err(e) => self.warnings.push(format!("{full}: {e}")),
                    }
                }
                Err(e) => self.warnings.push(format!("{full}: {e}")),
            }
        }
    }
}

/// True when group `anc` is `g` or one of its parents.
fn ancestor_or_self(groups: &[Group], anc: usize, g: usize) -> bool {
    let mut at = Some(g);
    while let Some(k) = at {
        if k == anc {
            return true;
        }
        at = groups[k].parent;
    }
    false
}

/// The full name of a dataset: its plain name in the root, "/a/T" in group "a".
fn full_name(groups: &[Group], f: &Flat) -> String {
    if f.group == 0 { f.data.path.clone() } else { format!("{}/{}", groups[f.group].path, f.data.path) }
}

/// A sheet name for `base`: at most 28 characters, and a number when another sheet of `taken` has the name
/// (ignoring case), as the HDF5 importer names its sheets.
fn sheet_name(base: &str, taken: &[String]) -> String {
    let base: String = base.chars().take(28).collect();
    let free = |n: &str| !taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    if free(&base) {
        return base;
    }
    (2..)
        .map(|k| {
            let suffix = k.to_string();
            let keep: String = base.chars().take(28 - suffix.len()).collect();
            format!("{keep}{suffix}")
        })
        .find(|n| free(n))
        .unwrap_or(base)
}

/// Reads a NetCDF-4 file; `fail` makes the error for a message.
pub(crate) fn read_netcdf4(
    bytes: &[u8],
    source: &str,
    fail: &dyn Fn(String) -> IoError,
) -> Result<NetcdfImport, IoError> {
    let (file, root) =
        File::open(bytes).map_err(|e| fail(format!("this NetCDF-4 (HDF5) file could not be read: {e}")))?;
    let root_links = file.group_links(root).map_err(fail)?;
    let mut walk = Walk {
        file: &file,
        groups: vec![Group {
            path: String::new(),
            parent: None,
            attrs: file.object_attributes(root).unwrap_or_default(),
        }],
        flat: Vec::new(),
        seen: HashSet::from([root]),
        decoded: HashMap::new(),
        objects: 0,
        values: 0,
        warnings: Vec::new(),
    };
    walk.visit(root_links, 0, 0);
    let Walk { groups, flat, mut warnings, .. } = walk;
    // Groups with no variable of their own or below them: one warning for all.
    let mut has_data = vec![false; groups.len()];
    for f in &flat {
        let mut at = Some(f.group);
        while let Some(k) = at {
            has_data[k] = true;
            at = groups[k].parent;
        }
    }
    let empty: Vec<&str> = (1..groups.len()).filter(|&g| !has_data[g]).map(|g| groups[g].path.as_str()).collect();
    if !empty.is_empty() {
        warnings.push(format!("groups without variables that can be read: {}", empty.join(", ")));
    }
    // Dimensions of the whole file: (id, name, address) sorted by id.
    // A dataset linked from two groups is one dimension.
    let mut dims: Vec<Dim> = Vec::new();
    let mut dim_addrs: HashSet<u64> = HashSet::new();
    for (i, f) in flat.iter().enumerate().filter(|(_, f)| attr(&f.data, "CLASS") == Some("DIMENSION_SCALE")) {
        if !dim_addrs.insert(f.data.addr) {
            continue;
        }
        dims.push(Dim {
            id: attr(&f.data, "_Netcdf4Dimid").and_then(|v| v.parse::<f64>().ok()).map_or(i as i64, |v| v as i64),
            name: f.data.path.clone(),
            addr: f.data.addr,
            flat: i,
            group: f.group,
        });
    }
    dims.sort_by(|a, b| (a.id, &a.name, a.addr).cmp(&(b.id, &b.name, b.addr)));
    let dim_at: HashMap<u64, usize> = dims.iter().enumerate().map(|(k, x)| (x.addr, k)).collect();
    let is_variable = |d: &Dataset| !attr(d, "NAME").is_some_and(|n| n.starts_with(NOT_A_VARIABLE));
    let dim_of = |i: usize, g: usize| -> Option<usize> {
        let d = &flat[i].data;
        if d.dims.len() != 1 {
            return None;
        }
        if let Some(&k) = dim_at.get(&d.addr) {
            return Some(k);
        }
        let list = d.refs.iter().find(|(k, _)| k == "DIMENSION_LIST").and_then(|(_, l)| l.first()?.first().copied());
        if let Some(addr) = list {
            return dim_at.get(&addr).copied();
        }
        // Without a dimension list: the one dimension of that length among those of the group and its parents.
        let same: Vec<usize> = dims
            .iter()
            .enumerate()
            .filter(|(_, x)| ancestor_or_self(&groups, x.group, g))
            .filter(|(_, x)| flat[x.flat].data.dims == d.dims)
            .map(|(k, _)| k)
            .collect();
        (same.len() == 1).then(|| same[0])
    };
    // Per group: (dimension, dataset) of its variables, in the order of the sheet.
    let mut order: Vec<Vec<(usize, usize)>> = vec![Vec::new(); groups.len()];
    let mut skipped = Vec::new();
    for (i, f) in flat.iter().enumerate().filter(|(_, f)| is_variable(&f.data)) {
        match dim_of(i, f.group) {
            Some(k) => order[f.group].push((k, i)),
            None => skipped.push(format!("{} ({} dimensions)", full_name(&groups, f), f.data.dims.len())),
        }
    }
    if !skipped.is_empty() {
        warnings.push(format!(
            "{} variables with no or several dimensions were not imported: {}",
            skipped.len(),
            skipped.join("; ")
        ));
    }
    let mut sheets: Vec<Worksheet> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    // The sheet of each group that has one.
    let mut sheet_of: Vec<Option<String>> = vec![None; groups.len()];
    for (g, list) in order.iter_mut().enumerate() {
        if list.is_empty() {
            continue;
        }
        list.sort_by_key(|&(k, i)| (std::cmp::Reverse(k), i));
        let mut sheet = Worksheet::new("Sheet1");
        // A coordinate of a parent group's dimension, in front of the block: as X.
        // Only a one-dimensional coordinate is a column: a two-dimensional one (a CF station name) is not.
        let own: HashSet<u64> = list.iter().map(|&(_, i)| flat[i].data.addr).collect();
        let mut copied: Vec<usize> = Vec::new();
        let mut copied_set: HashSet<usize> = HashSet::new();
        for &(k, _) in list.iter() {
            let coordinate = &flat[dims[k].flat];
            let one_dim = coordinate.data.dims.len() == 1;
            let parent = dims[k].group != g && !own.contains(&dims[k].addr) && one_dim && is_variable(&coordinate.data);
            if parent && copied_set.insert(dims[k].flat) {
                copied.push(dims[k].flat);
            }
        }
        let mut items: Vec<(usize, bool)> = copied.iter().map(|&i| (i, true)).collect();
        items.extend(list.iter().map(|&(k, i)| (i, flat[i].data.addr == dims[k].addr)));
        for (i, is_x) in items {
            let f = &flat[i];
            let d = &f.data;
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
                    warnings.push(format!("{}: compound variables are not imported", full_name(&groups, f)));
                    continue;
                }
            };
            let at = sheet.columns.len();
            let designation = if is_x { Designation::X } else { Designation::Y };
            let mut col = Column::new(ColumnId(at as u64 + 1), default_short_name(at), designation, data);
            col.long_name = full_name(&groups, f);
            col.units = attr(d, "units").map_or_else(|| "None".to_string(), str::to_string);
            col.comments = attr(d, "long_name").unwrap_or_default().to_string();
            sheet.columns.push(col);
        }
        if sheet.columns.is_empty() {
            continue;
        }
        // The root's sheet is named after its last column, as before groups were read; a group's after its path.
        sheet.name = if g == 0 {
            let last = sheet.columns.last().map_or(String::new(), |c| c.long_name.clone());
            let name: String = last.chars().take(31).collect();
            if name.trim().is_empty() { "Sheet1".to_string() } else { name }
        } else {
            sheet_name(&groups[g].path.trim_start_matches('/').replace('/', "_"), &taken)
        };
        taken.push(sheet.name.clone());
        sheet_of[g] = Some(sheet.name.clone());
        sheets.push(sheet);
    }
    if sheets.is_empty() {
        return Err(fail("the file has no one-dimensional variables (only those are imported)".into()));
    }
    // The root's attributes, then each group's as "/g1: title"; a group's sheet is named with its path.
    let mut attributes: Vec<(String, String)> =
        groups[0].attrs.iter().filter(|(k, _)| !k.starts_with('_')).cloned().collect();
    for (g, group) in groups.iter().enumerate().skip(1) {
        for (k, v) in group.attrs.iter().filter(|(k, _)| !k.starts_with('_')) {
            attributes.push((format!("{}: {k}", group.path), v.clone()));
        }
        if let Some(name) = &sheet_of[g] {
            attributes.push((format!("Sheet {name}"), group.path.clone()));
        }
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = source.to_string();
    workbook.sheets = sheets;
    workbook.source = Some(ImportSource::new(source, "netcdf"));
    Ok(NetcdfImport { workbook, attributes, skipped, warnings })
}

#[cfg(test)]
mod tests;
