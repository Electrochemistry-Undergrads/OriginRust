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
use std::rc::Rc;

const NOT_A_VARIABLE: &str = "This is a netCDF dimension but not a netCDF variable";
/// The most groups nested in each other that are read (a damaged file may nest them without end).
const MAX_DEPTH: usize = 32;
/// The most links read from the file (groups and datasets, each link counted, so a dataset linked from many groups
/// counts many times).
const MAX_OBJECTS: usize = 100_000;
/// The most values copied into columns for datasets that already fill one (a hostile file may link one large dataset
/// from many groups). The first column of a dataset is not counted: each dataset has the limit of the HDF5 reader.
const MAX_COPIED_VALUES: usize = 20_000_000;
/// The most characters of a group's path, which the names of all its variables repeat.
const MAX_PATH: usize = 2_000;

fn attr<'a>(d: &'a Dataset, name: &str) -> Option<&'a str> {
    d.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// A group of the file: its path ("" for the root, "/g1/sub" otherwise), its parent and its attributes.
struct Group {
    path: String,
    parent: Option<usize>,
    attrs: Vec<(String, String)>,
}

/// A variable of a group: the name of its link and the dataset, which several links may share.
struct Flat {
    group: usize,
    name: String,
    data: Rc<Dataset>,
}

/// A dimension scale of the file: its id, its dataset (an index into the datasets) and the group it is in.
struct Dim {
    id: i64,
    name: String,
    addr: u64,
    flat: usize,
    group: usize,
}

/// What a column of these values costs: a number each, and the length of the texts in numbers of eight bytes.
fn cost(v: &Values) -> usize {
    match v {
        Values::Numbers(x) => x.len(),
        Values::Texts(t) => t.iter().map(|s| 1 + s.len() / 8).sum(),
        // Compound variables are not imported.
        Values::Records(_) => 0,
    }
}

/// False for a dimension without a variable, which the library stores as a dataset.
fn is_variable(d: &Dataset) -> bool {
    !attr(d, "NAME").is_some_and(|n| n.starts_with(NOT_A_VARIABLE))
}

/// The groups and datasets of the file, walked from the root in link creation order; a group is entered before its
/// subgroups. A group is entered once (a link back to a group already read gives nothing); a dataset linked from
/// several groups is a variable of each, and is decoded once. The walk stops with a warning at `MAX_OBJECTS` links;
/// groups deeper than `MAX_DEPTH` levels are left out.
struct Walk<'a> {
    file: &'a File<'a>,
    groups: Vec<Group>,
    flat: Vec<Flat>,
    /// The addresses of the groups read (the root too), against a link back to one.
    seen: HashSet<u64>,
    /// Each dataset read, by address, or why it is not imported.
    read: HashMap<u64, Result<Rc<Dataset>, String>>,
    objects: usize,
    /// The link limit was met: every level of the walk ends.
    stopped: bool,
    warnings: Vec<String>,
}

impl Walk<'_> {
    /// The full name of `name` in group `g` ("T" in the root, "/a/T" in group "/a").
    fn full(&self, g: usize, name: &str) -> String {
        if g == 0 { name.to_string() } else { format!("{}/{name}", self.groups[g].path) }
    }

    /// The dataset at `addr`, `None` for a group; the error says why it is not imported.
    fn dataset(&self, addr: u64, name: &str) -> Option<Result<Rc<Dataset>, String>> {
        match self.file.dataset_at(addr, name) {
            // Enumerations (boolean variables) are left out, as before T665: their texts would be placed by the
            // Re-Import of an older book by position, where a column the file gained would take another's place.
            Ok(Some(d)) if matches!(d.dtype, crate::hdf5::format::Dtype::Enum { .. }) => {
                Some(Err("enumeration variables are not imported".into()))
            }
            Ok(Some(mut d)) => {
                // Only one-dimensional variables become columns: the values of the others are not kept.
                if d.dims.len() != 1 || !is_variable(&d) {
                    d.values = Values::Numbers(Vec::new());
                }
                Some(Ok(Rc::new(d)))
            }
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }

    fn visit(&mut self, links: Vec<crate::hdf5::format::Link>, g: usize, depth: usize) {
        for link in links {
            if self.stopped {
                return;
            }
            self.objects += 1;
            if self.objects > MAX_OBJECTS {
                self.stopped = true;
                self.warnings.push(format!("the file has more than {MAX_OBJECTS} objects; the rest is not read"));
                return;
            }
            // A group is read once: a link back to a group already read ends there.
            if self.seen.contains(&link.addr) {
                continue;
            }
            let full = self.full(g, &link.name);
            let read = match self.read.get(&link.addr) {
                Some(read) => Some(read.clone()),
                None => self.dataset(link.addr, &link.name),
            };
            if let Some(read) = read {
                self.read.entry(link.addr).or_insert_with(|| read.clone());
                match read {
                    // The link's name is the variable's name here, whatever name the dataset was first read under.
                    Ok(data) => self.flat.push(Flat { group: g, name: link.name, data }),
                    Err(e) => self.warnings.push(format!("{full}: {e}")),
                }
                continue;
            }
            self.seen.insert(link.addr);
            if depth >= MAX_DEPTH {
                self.warnings.push(format!("{full}: groups nested deeper than {MAX_DEPTH} levels are not read"));
                continue;
            }
            // A group of the root is "/a"; a group of group "a" is "/a/b".
            let path = if g == 0 { format!("/{}", link.name) } else { full.clone() };
            if path.chars().count() > MAX_PATH {
                let start: String = path.chars().take(40).collect();
                self.warnings
                    .push(format!("{start}...: a group whose path is longer than {MAX_PATH} characters is not read"));
                continue;
            }
            let attrs = self.file.object_attributes(link.addr).unwrap_or_default();
            let child = self.groups.len();
            self.groups.push(Group { path, parent: Some(g), attrs });
            match self.file.group_links(link.addr) {
                Ok(sub) => self.visit(sub, child, depth + 1),
                Err(e) => self.warnings.push(format!("{full}: {e}")),
            }
        }
    }
}

/// The values copied into columns for datasets that already fill one, against `MAX_COPIED_VALUES`.
#[derive(Default)]
struct Copies {
    /// The addresses of the datasets that fill a column.
    filled: HashSet<u64>,
    values: usize,
    warned: bool,
}

impl Copies {
    /// Counts `n` more copied values; false when they would be too many, with one warning for the file.
    fn take(&mut self, n: usize, name: &str, warnings: &mut Vec<String>) -> bool {
        if self.values.saturating_add(n) <= MAX_COPIED_VALUES {
            self.values += n;
            return true;
        }
        if !self.warned {
            self.warned = true;
            warnings.push(format!(
                "{name}: variables linked from several places hold more than {MAX_COPIED_VALUES} values; further copies are not imported"
            ));
        }
        false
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
    if f.group == 0 { f.name.clone() } else { format!("{}/{}", groups[f.group].path, f.name) }
}

/// A sheet name for `base`: at most 28 characters, and a number when another sheet has the name (ignoring case), as
/// the HDF5 importer names its sheets. `taken` holds the names in lower case, each with the next number to try.
fn sheet_name(base: &str, taken: &mut HashMap<String, usize>) -> String {
    let base: String = base.chars().take(28).collect();
    let key = base.to_ascii_lowercase();
    let mut name = base.clone();
    let mut k = taken.get(&key).copied().unwrap_or(2);
    while taken.contains_key(&name.to_ascii_lowercase()) {
        let suffix = k.to_string();
        let keep: String = base.chars().take(28 - suffix.len()).collect();
        name = format!("{keep}{suffix}");
        k += 1;
    }
    taken.insert(name.to_ascii_lowercase(), 2);
    taken.insert(key, k);
    name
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
        read: HashMap::new(),
        objects: 0,
        stopped: false,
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
            name: f.name.clone(),
            addr: f.data.addr,
            flat: i,
            group: f.group,
        });
    }
    dims.sort_by(|a, b| (a.id, &a.name, a.addr).cmp(&(b.id, &b.name, b.addr)));
    let dim_at: HashMap<u64, usize> = dims.iter().enumerate().map(|(k, x)| (x.addr, k)).collect();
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
    let mut taken: HashMap<String, usize> = HashMap::new();
    // The sheet of each group that has one.
    let mut sheet_of: Vec<Option<String>> = vec![None; groups.len()];
    let mut copies = Copies::default();
    for (g, list) in order.iter_mut().enumerate() {
        list.sort_by_key(|&(k, i)| (std::cmp::Reverse(k), i));
        // The variables that become columns, and how many values the sheet has on each dimension.
        let mut on_dim: HashMap<usize, usize> = HashMap::new();
        list.retain(|&(k, i)| {
            let f = &flat[i];
            let name = full_name(&groups, f);
            if matches!(f.data.values, Values::Records(_)) {
                warnings.push(format!("{name}: compound variables are not imported"));
                return false;
            }
            let n = cost(&f.data.values);
            if !copies.filled.insert(f.data.addr) && !copies.take(n, &name, &mut warnings) {
                return false;
            }
            *on_dim.entry(k).or_default() += n;
            true
        });
        // A group with no column of its own has no sheet: one of only copied coordinates would repeat the root's.
        if list.is_empty() {
            continue;
        }
        let mut sheet = Worksheet::new("Sheet1");
        // A coordinate of a parent group's dimension, in front of the block: as X.
        // Only a one-dimensional coordinate is a column: a two-dimensional one (a CF station name) is not.
        let own: HashSet<u64> = list.iter().map(|&(_, i)| flat[i].data.addr).collect();
        let mut copied: Vec<usize> = Vec::new();
        let mut copied_set: HashSet<usize> = HashSet::new();
        for &(k, _) in list.iter() {
            let coordinate = &flat[dims[k].flat];
            let d = &coordinate.data;
            let column = d.dims.len() == 1 && is_variable(d) && !matches!(d.values, Values::Records(_));
            if dims[k].group == g || own.contains(&dims[k].addr) || !column || !copied_set.insert(dims[k].flat) {
                continue;
            }
            // A copy no longer than the group's own variables on it at most doubles the sheet; the rest is counted.
            let more = cost(&d.values).saturating_sub(on_dim[&k]);
            if copies.take(more, &full_name(&groups, coordinate), &mut warnings) {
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
                Values::Records(_) => continue,
            };
            let at = sheet.columns.len();
            let designation = if is_x { Designation::X } else { Designation::Y };
            let mut col = Column::new(ColumnId(at as u64 + 1), default_short_name(at), designation, data);
            col.long_name = full_name(&groups, f);
            col.units = attr(d, "units").map_or_else(|| "None".to_string(), str::to_string);
            col.comments = attr(d, "long_name").unwrap_or_default().to_string();
            sheet.columns.push(col);
        }
        // The root's sheet is named after its last column, as before groups were read; a group's after its path.
        sheet.name = if g == 0 {
            let last = sheet.columns.last().map_or(String::new(), |c| c.long_name.clone());
            let name: String = last.chars().take(31).collect();
            let name = if name.trim().is_empty() { "Sheet1".to_string() } else { name };
            taken.insert(name.to_ascii_lowercase(), 2);
            name
        } else {
            sheet_name(&groups[g].path.trim_start_matches('/').replace('/', "_"), &mut taken)
        };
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
