//! Reader and writer for Origin project files (`.opj`, written by Origin 7.5 to 2016). The writer
//! (`write/`) saves workbooks in the format of Origin.
//!
//! It reads workbooks, their sheets and columns (names, long names, units, comments,
//! designations), the column values and basic graphs (axes, titles, plots; see `graph.rs`).
//! Matrices, notes, fits and everything else are skipped and reported in [`OpjImport::warnings`]. The format is described in
//! `docs/spec/opj-format.md`.
//!
//! The file is read through a buffered reader: the data blocks are stepped over on the
//! first pass and read one column at a time on the second, so memory use is about the
//! size of the decoded numbers, not of the file.

pub(crate) mod dataset;
mod details;
pub(crate) mod field;
pub(crate) mod frame;
mod graph;
mod grid_style;
mod objects;
mod space3d;
pub(crate) mod strings;
#[cfg(test)]
pub(crate) mod testutil;
pub(crate) mod tree;
pub(crate) mod window;
mod write;

pub use write::{
    MAX_CELL_TEXT, OpjWrite, cell_holds, julian_day_now, text_drops_format, write, write_file, write_named,
};

use crate::error::IoError;
use argos_core::column::{Column, Designation, RecalcMode};
use argos_core::ids::{ColumnId, WindowId};
use argos_core::worksheet::{ImportSource, Workbook, Worksheet};
use dataset::{DataSetInfo, Values};
use frame::{FrameError, Frames};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;

/// What [`read_opj`] found.
#[derive(Clone, Debug)]
pub struct OpjImport {
    /// The workbooks in file order, each with its sheets in file order. Ids are placeholders.
    pub workbooks: Vec<Workbook>,
    /// The Origin version that saved the file, for example `9.3`; `unknown` if the header is damaged.
    pub version: String,
    /// The first line of the file, for example `CPYA 4.3168 226 W64 #`.
    pub signature: String,
    /// The graph windows, in file order. Their plots refer to the ids of the columns in
    /// `workbooks`; [`OpjImport::into_project`] renumbers both together.
    pub graphs: Vec<argos_core::graph::Graph>,
    /// The folders directly under the root folder of the project, with the windows each lists by
    /// name. Windows that no folder lists are in the root.
    pub folders: Vec<OpjFolder>,
    /// The root folder's dates, Created and Modified.
    pub root_dates: (Option<f64>, Option<f64>),
    /// Plain-English notes about what was skipped or could not be read.
    pub warnings: Vec<String>,
    /// The Comments (Window Properties) of the windows, by window name (T283).
    pub comments: Vec<(String, String)>,
    /// The Notes windows in file order, as name and text (lines separated by `\n`); Origin's results
    /// log is left out (T470).
    pub notes: Vec<(String, String)>,
    /// The matrix books in file order, each with its sheets (T471). Ids are placeholders.
    pub matrices: Vec<argos_core::matrix::MatrixBook>,
}

/// A folder of the project explorer as the file lists it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpjFolder {
    pub name: String,
    /// The folder's dates as the file keeps them (Folder Properties, T100).
    pub created: Option<f64>,
    pub modified: Option<f64>,
    /// Names of the windows in this folder (workbooks, graphs and Notes windows that were imported).
    pub windows: Vec<String>,
    pub folders: Vec<OpjFolder>,
}

impl OpjImport {
    /// Builds a project from the workbooks, keeping Origin's window names.
    ///
    /// Trailing missing cells of every column are dropped: Origin stores at
    /// least 32 cells per column, so a column with 5 values would otherwise
    /// show 27 empty rows that the user never entered.
    pub fn into_project(self) -> argos_core::Project {
        let mut project = argos_core::Project::new();
        let mut renumbered: HashMap<ColumnId, ColumnId> = HashMap::new();
        let mut by_name: HashMap<String, WindowId> = HashMap::new();
        let cell_formulas = self.version.parse::<f64>().is_ok_and(|v| v >= CELL_FORMULAS_SINCE);
        for mut book in self.workbooks {
            for sheet in &mut book.sheets {
                for column in &mut sheet.columns {
                    trim_trailing_missing(column);
                }
            }
            let old: Vec<ColumnId> = book.sheets.iter().flat_map(|s| s.columns.iter().map(|c| c.id)).collect();
            let file_name = book.name.clone();
            let id = project.adopt_named_workbook(book);
            if cell_formulas {
                project.read_cell_formulas(id);
            }
            by_name.insert(file_name, id);
            if let Some(b) = project.workbook(id) {
                let new = b.sheets.iter().flat_map(|s| s.columns.iter().map(|c| c.id));
                renumbered.extend(old.into_iter().zip(new));
            }
        }
        // T471: matrix books keep their names, long names and sheets.
        let mut matrix_ids = Vec::new();
        for book in self.matrices {
            let (name, active) = (book.name.clone(), book.active_sheet);
            let id = project.adopt_matrix_book(&book.long_name, book.sheets);
            if let Some(b) = project.matrix_book_mut(id) {
                b.name = name.clone();
                b.active_sheet = active.min(b.sheets.len().saturating_sub(1));
            }
            by_name.insert(name, id);
            matrix_ids.push(id);
        }
        for mut graph in self.graphs {
            // Columns that were not imported leave the graph; the others get their new numbers in `remap_columns`.
            let known = |id: &ColumnId| renumbered.contains_key(id);
            for layer in &mut graph.layers {
                layer.plots.retain_mut(|p| {
                    let ids = [&mut p.x, &mut p.y_error, &mut p.x_error, &mut p.size_from, &mut p.color_from];
                    for id in ids.into_iter().chain([&mut p.error.minus_column]) {
                        *id = id.filter(known);
                    }
                    p.decor.colors = p.decor.colors.take().filter(|c| c.by.as_ref().is_none_or(known));
                    known(&p.y)
                });
                layer.field = layer.field.take().filter(|f| f.referenced_columns().iter().all(known));
                // The stack offsets are found by Y column, so they are renumbered too.
                layer.plot_offsets.retain_mut(|o| {
                    o.follows = o.follows.filter(known);
                    known(&o.column)
                });
                if layer.plot_offsets.is_empty() && layer.stack == argos_core::graph::Stack::Individual {
                    layer.stack = argos_core::graph::Stack::None;
                }
            }
            graph.remap_columns(&|id| renumbered.get(&id).copied().unwrap_or(id));
            for field in graph.layers.iter_mut().filter_map(|l| l.field.as_mut()) {
                if let argos_core::graph::FieldSource::Matrix { window, .. } = &mut field.source
                    && let Some(&id) = matrix_ids.get(window.0 as usize)
                {
                    *window = id;
                }
            }
            let file_name = graph.name.clone();
            let id = project.adopt_graph(graph);
            by_name.insert(file_name, id);
        }
        // Origin leaves masked points out of the pictures it keeps of its graphs.
        let masked = project.workbooks().flat_map(|b| &b.sheets).flat_map(|s| &s.columns).any(|c| !c.mask.is_empty());
        project.hide_masked = masked;
<<<<<<< HEAD
=======
        // T471: matrix books keep their names, long names and sheets.
        let mut matrix_ids = Vec::new();
        for book in self.matrices {
            let (name, active) = (book.name.clone(), book.active_sheet);
            let id = project.adopt_matrix_book(&book.long_name, book.sheets);
            if let Some(b) = project.matrix_book_mut(id) {
                b.name = name.clone();
                b.active_sheet = active.min(b.sheets.len().saturating_sub(1));
            }
            by_name.insert(name, id);
            matrix_ids.push(id);
        }
        // A 3D surface names its matrix by position until the book has a window.
        let graphs: Vec<WindowId> = project.graphs().map(|g| g.id).collect();
        for id in graphs {
            let Some(graph) = project.graph_mut(id) else { continue };
            for layer in &mut graph.layers {
                if layer.coords.space3d().is_some_and(|c| c.grid.is_some())
                    && let Some(f) = &mut layer.field
                    && let argos_core::graph::FieldSource::Matrix { window, .. } = &mut f.source
                    && let Some(&book) = matrix_ids.get(window.0 as usize)
                {
                    *window = book;
                }
            }
        }
>>>>>>> op3-three
        // T470: Notes windows keep their names and text.
        for (name, text) in self.notes {
            let id = project.add_notes();
            if let Some(n) = project.notes_mut(id) {
                n.name = name.clone();
                n.text = text;
            }
            by_name.insert(name, id);
        }
        project.root.folders = self.folders.iter().map(|f| f.to_core(&by_name)).collect();
        (project.root.created, project.root.modified) = self.root_dates;
        for (name, text) in &self.comments {
            if let Some(id) = by_name.get(name) {
                project.set_window_comments(*id, text);
            }
        }
        project
    }
}

impl OpjFolder {
    /// The folder of the project model; windows the import does not have are left out.
    fn to_core(&self, by_name: &HashMap<String, WindowId>) -> argos_core::project::Folder {
        argos_core::project::Folder {
            name: self.name.clone(),
            folders: self.folders.iter().map(|f| f.to_core(by_name)).collect(),
            created: self.created,
            modified: self.modified,
            windows: self.windows.iter().filter_map(|n| by_name.get(n).copied()).collect(),
            ..Default::default()
        }
    }
}

/// A column's sampling interval from its column record (T303, measured in Origin 2016 with
/// `wks.colN.xinit` / `xinc`): the first X at `0x1D2` and the step at `0x1DA` (f64), the column that
/// "belongs to" no X column (`0x23` is 0). Origin keeps 1 and 1 there for a column without an
/// interval; a column that has one beside an X column also gets 0xFFFF at `0x33`.
fn column_sampling(record: &[u8]) -> Option<argos_core::sampling::SamplingInterval> {
    let f64_at = |at: usize| record.get(at..at + 8).map(|b| f64::from_le_bytes(b.try_into().expect("8 bytes")));
    let u16_at = |at: usize| record.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    if u16_at(0x23)? != 0 {
        return None;
    }
    let (x0, inc) = (f64_at(0x1D2)?, f64_at(0x1DA)?);
    let marked = u16_at(0x33) == Some(0xFFFF);
    let usable = x0.is_finite() && inc.is_finite() && inc != 0.0;
    (usable && (marked || (x0, inc) != (1.0, 1.0))).then(|| argos_core::sampling::SamplingInterval {
        x0,
        inc,
        long_name: String::new(),
        units: String::new(),
    })
}

/// A numeric column's display from its column record (T337, measured in Origin 2016): `0x1E` holds the
/// display in its high nibble (0 Decimal, 1 Scientific, 2 Engineering, 3 Decimal:1,000) over a low nibble
/// of 0 (the Numeric format); `0x1F` the digits (decimal places + 3, `0x80 | n` significant digits, 0 the
/// default). `None` for anything else, which keeps Argos's own default.
///
/// A low nibble of 9 is Text & Numeric with the same displays, and 5 in the high nibble a custom format, whose text is in
/// the storage of the column (T744).
fn column_display(rec: &window::WinColumn) -> Option<argos_core::format::NumberFormat> {
    use argos_core::format::NumberFormat as F;
    let record = &rec.record;
    let (value_type, digits) = (*record.get(0x1E)?, *record.get(0x1F)?);
    if let Some(f) = date_time_display(value_type, digits) {
        return Some(f);
    }
    if !matches!(value_type & 0x0F, 0 | 9) {
        return None;
    }
    if value_type >> 4 == 5 {
        return custom_format(&custom_format_text(&rec.storage)?);
    }
    let places = (digits & 0x80 == 0 && digits >= 3).then(|| digits - 3);
    let sig = (digits & 0x80 != 0).then(|| (digits & 0x7F).max(1));
    match (value_type >> 4, places, sig) {
        (0, Some(d), _) => Some(F::Decimal(d)),
        (0, _, Some(n)) => Some(F::Significant(n)),
        (1, Some(d), _) => Some(F::Scientific(d)),
        (1, _, Some(n)) => Some(F::Scientific(n - 1)),
        (1, None, None) => Some(F::ScientificAuto),
        (2, Some(d), _) => Some(F::EngineeringSi(d)),
        (2, _, Some(n)) => Some(F::EngineeringSig(n)),
        (2, None, None) => Some(F::EngineeringAuto),
        (3, Some(d), _) => Some(F::DecimalGrouped(d)),
        _ => None,
    }
}

/// The version from which a cell that begins with `=` is a formula (Origin 2018).
const CELL_FORMULAS_SINCE: f64 = 9.5;
/// The number of the shown sheet in the header of a window, counted from 0.
const WINDOW_ACTIVE_LAYER_AT: usize = 0x29;
/// The custom display format in the storage of a column: setting 0x298 of its SYSTEM group. A setting is a number, a
/// type byte and a text with its length.
fn custom_format_text(storage: &[u8]) -> Option<String> {
    const GROUP: &[u8] = b"SYSTEM\x03\x00X\x01";
    const CUSTOM_FORMAT: [u8; 2] = [0x98, 0x02];
    let mut rest = &storage[storage.windows(GROUP.len()).position(|w| w == GROUP)? + GROUP.len()..];
    loop {
        let (id, len) = (rest.get(..2)?, usize::from(*rest.get(3)?));
        let text = rest.get(4..4 + len)?;
        if id == CUSTOM_FORMAT {
            return Some(String::from_utf8_lossy(text).into_owned()).filter(|t| !t.is_empty());
        }
        if id == [0, 0] {
            return None;
        }
        rest = &rest[4 + len..];
    }
}

/// The custom formats that are a number of digits: `.2` decimal places, `*3` significant digits, `S.2` and `S*3` the
/// same in scientific and `E.2`, `E*3` in engineering notation.
fn custom_format(text: &str) -> Option<argos_core::format::NumberFormat> {
    use argos_core::format::NumberFormat as F;
    let text = text.trim();
    let (kind, digits) = match text.strip_prefix(['S', 'E']) {
        Some(rest) => (text.chars().next(), rest),
        None => (None, text),
    };
    let places = digits.strip_prefix('.').and_then(|n| n.parse::<u8>().ok()).filter(|n| *n <= 15);
    let sig = digits.strip_prefix('*').and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=15).contains(n));
    match (kind, places, sig) {
        (None, Some(n), _) => Some(F::Decimal(n)),
        (None, _, Some(n)) => Some(F::Significant(n)),
        (Some('S'), Some(n), _) => Some(F::Scientific(n)),
        (Some('S'), _, Some(n)) => Some(F::Scientific(n - 1)),
        (Some('E'), Some(n), _) => Some(F::EngineeringSi(n)),
        (Some('E'), _, Some(n)) => Some(F::EngineeringSig(n)),
        _ => None,
    }
}

/// Origin's Date display list in the order of `wks.colN.subformat` 1 to 20 (workbook-model.md, measured
/// 2026-11-13) as Argos formats.
pub(crate) const DATE_SUBFORMATS: [argos_core::format::NumberFormat; 20] = {
    use argos_core::datetime::{DatePattern as D, TimePattern as T};
    use argos_core::format::NumberFormat as F;
    [
        F::Date(D::Mdy),
        F::Date(D::LongDate),
        F::Date(D::MonthDay),
        F::Date(D::MonthDayNum),
        F::Date(D::DayOnly),
        F::Date(D::WeekdayShort),
        F::Date(D::WeekdayLetter),
        F::Date(D::YearOnly),
        F::Date(D::Year2),
        F::DateTime(D::Mdy, T::Hm),
        F::DateTime(D::Mdy, T::Hms),
        F::Date(D::Yymmdd),
        F::DateTime(D::Yymmdd, T::Hm),
        F::DateTime(D::Yymmdd, T::Hms),
        F::DateTime(D::Yymmdd, T::Hhmm),
        F::DateTime(D::Yymmdd, T::Hhmmss),
        F::Date(D::MonthShort),
        F::Date(D::MonthLetter),
        F::Date(D::Quarter),
        F::Date(D::MdyDash),
    ]
};

/// The date pattern of Origin's date tick-label format `index` (`layer.x.label.numFormat` minus 1, the low
/// nibble of byte `0x26` of a tick label block): the same list as the Date subformats (T475; opj-format.md
/// 13.14 saw numbers 1 to 13 drawn as that list). A format with a time of day gives its date part;
/// month/day/year for anything else.
pub(crate) fn tick_date_pattern(index: u8) -> argos_core::datetime::DatePattern {
    use argos_core::format::NumberFormat as F;
    match DATE_SUBFORMATS.get(usize::from(index)) {
        Some(F::Date(p) | F::DateTime(p, _)) => *p,
        _ => argos_core::datetime::DatePattern::Mdy,
    }
}

/// The date tick-label format number (minus 1) of a date pattern, when Origin's list has it within
/// the 4 bits that hold it (T475).
pub(crate) fn tick_date_index(p: argos_core::datetime::DatePattern) -> Option<u8> {
    use argos_core::format::NumberFormat as F;
    DATE_SUBFORMATS.iter().position(|f| *f == F::Date(p)).filter(|&i| i < 16).map(|i| i as u8)
}

/// The name styles of Origin's Month and Day of Week displays in the order of their subformats 1 to 3.
const NAME_STYLES: [argos_core::format::NameStyle; 3] =
    [argos_core::format::NameStyle::Short, argos_core::format::NameStyle::Full, argos_core::format::NameStyle::Letter];

/// A Date, Time, Month or Day of Week column's display from the value-type byte (`0x1E`: 3 Date, 2 Time,
/// 4 Month, 5 Day of Week in the low nibble) and the next byte (`0x1F`: the subformat minus 1), as
/// Origin 2016 writes them (T474, measured: `wks.colN.format` 4, 3, 5, 6 with every subformat).
fn date_time_display(value_type: u8, index: u8) -> Option<argos_core::format::NumberFormat> {
    use argos_core::format::NumberFormat as F;
    let i = usize::from(index);
    match value_type & 0x0F {
        0x03 => DATE_SUBFORMATS.get(i).copied(),
        0x02 => argos_core::datetime::TimePattern::ALL.get(i).map(|t| F::Time(*t)),
        0x04 => NAME_STYLES.get(i).map(|s| F::Month(*s)),
        0x05 => NAME_STYLES.get(i).map(|s| F::Weekday(*s)),
        _ => None,
    }
}

/// The value-type and subformat bytes of a Date, Time, Month or Day of Week display (T474); `None` for
/// a display that Origin's lists do not have (such as `dd.MM.yyyy`).
pub(crate) fn date_time_code(f: argos_core::format::NumberFormat) -> Option<(u8, u8)> {
    use argos_core::format::NumberFormat as F;
    let at = |list: &[F]| list.iter().position(|x| *x == f).map(|i| i as u8);
    match f {
        F::Date(_) | F::DateTime(..) => at(&DATE_SUBFORMATS).map(|i| (0x03, i)),
        F::Time(t) => argos_core::datetime::TimePattern::ALL.iter().position(|x| *x == t).map(|i| (0x02, i as u8)),
        F::Month(s) => NAME_STYLES.iter().position(|x| *x == s).map(|i| (0x04, i as u8)),
        F::Weekday(s) => NAME_STYLES.iter().position(|x| *x == s).map(|i| (0x05, i as u8)),
        _ => None,
    }
}

/// A column's own width in characters from its column record (T334, measured in Origin 2016):
/// `0x4A` holds tenths of a character (`wks.col2.width=14` stored 140; the default 67 is width 7).
/// `None` for the default width or a missing value.
fn column_width(record: &[u8]) -> Option<u16> {
    let tenths = u16::from_le_bytes([*record.get(0x4A)?, *record.get(0x4B)?]);
    let chars = ((f64::from(tenths) / 10.0).round() as u16).max(1);
    (tenths > 0 && chars != argos_core::column::DEFAULT_WIDTH).then_some(chars)
}

fn trim_trailing_missing(column: &mut argos_core::Column) {
    let keep = match &column.data {
        argos_core::ColumnData::Numeric(v) => v.iter().rposition(|x| !x.is_nan()).map_or(0, |i| i + 1),
        argos_core::ColumnData::Text(v) => v.iter().rposition(|t| !t.is_empty()).map_or(0, |i| i + 1),
        argos_core::ColumnData::Mixed { numbers, texts } => {
            let last_number = numbers.iter().rposition(|x| !x.is_nan()).map_or(0, |i| i + 1);
            let last_text = texts.iter().rev().find(|(_, t)| !t.is_empty()).map_or(0, |(r, _)| r + 1);
            last_number.max(last_text)
        }
    };
    if keep == column.len() {
        return;
    }
    if let Some(v) = column.numeric_mut() {
        v.truncate(keep);
        if let argos_core::ColumnData::Mixed { texts, .. } = &mut column.data {
            std::sync::Arc::make_mut(texts).retain(|r, _| *r < keep);
        }
    } else if let Some(v) = column.text_mut() {
        v.truncate(keep);
    }
}

/// Reads an `.opj` file.
pub fn read_opj(path: &Path) -> Result<OpjImport, IoError> {
    let file = File::open(path).map_err(|e| IoError::io(path, e))?;
    read_opj_from(BufReader::with_capacity(1 << 20, file), path)
}

/// Reads an `.opj` project from any seekable byte source; `path` is used in messages and
/// recorded as the source of the workbooks.
pub fn read_opj_from<R: Read + Seek>(reader: R, path: &Path) -> Result<OpjImport, IoError> {
    let bad = |reason: String| IoError::OpjFormat { path: path.to_path_buf(), reason };
    let from_frame = |e: FrameError| frame_error(e, &bad, path);
    let mut f = Frames::new(reader).map_err(|e| IoError::io(path, e))?;

    let line = f.line(200).map_err(|_| bad("it does not start with the Origin signature 'CPYA'".into()))?;
    let signature = strings::decode_cp1252(&line).trim().to_string();
    if signature.starts_with("CPYUA") {
        return Err(bad("it is in the newer Unicode project format (.opju); open it by its .opju name".into()));
    }
    if !signature.starts_with("CPYA") {
        return Err(bad("it does not start with the Origin signature 'CPYA'".into()));
    }
    let header = f.block().map_err(from_frame)?;
    let version = origin_version(&header);
    f.block().map_err(from_frame)?; // empty block that closes the header

    let (sets, data_damage) = dataset::scan(&mut f);
    let (windows, window_damage) = if data_damage.is_none() { window::scan(&mut f) } else { (Vec::new(), None) };
    let whole = data_damage.is_none() && window_damage.is_none();
    let tail = if whole { tree::scan(&mut f, windows.len()) } else { tree::Tail::default() };
    let parts = Parts { signature, version, sets, data_damage, windows, window_damage, tail, format: "opj" };
    build(f, parts, &bad, path)
}

/// What a project file holds, before it is turned into workbooks, graphs and the rest. The `.opj` and the
/// `.opju` reader both end here, so that a project gives the same import from either file.
pub(crate) struct Parts {
    pub signature: String,
    pub version: String,
    pub sets: Vec<DataSetInfo>,
    /// Why the list of data sets ended early.
    pub data_damage: Option<String>,
    pub windows: Vec<window::Window>,
    /// Why the list of windows ended early.
    pub window_damage: Option<String>,
    pub tail: tree::Tail,
    /// The kind of file that the workbooks name as their source: `opj` or `opju`.
    pub format: &'static str,
}

fn frame_error(e: FrameError, bad: &dyn Fn(String) -> IoError, path: &Path) -> IoError {
    match e {
        FrameError::Io(source) => IoError::io(path, source),
        other => bad(other.to_string()),
    }
}

/// Turns the parts of a project file into the import; `f` gives the values of the data sets and `bad`
/// makes the error for a file that cannot be read.
pub(crate) fn build<V: Values>(
    f: V,
    parts: Parts,
    bad: &dyn Fn(String) -> IoError,
    path: &Path,
) -> Result<OpjImport, IoError> {
    let Parts { signature, version, sets, data_damage, windows, window_damage, tail, format } = parts;
    let from_frame = |e: FrameError| frame_error(e, bad, path);
    let mut warnings = Vec::new();
    if let Some(why) = data_damage {
        if sets.is_empty() {
            return Err(bad(why));
        }
        warnings.push(format!("The data of the project is damaged after {} column(s): {why}.", sets.len()));
    }
    if let Some(why) = window_damage {
        warnings.push(format!("The window list is damaged ({why}); windows after that point are missing."));
    }
    if let Some(problem) = &tail.problem {
        warnings.push(format!("The folder tree could not be read ({problem}); every window is in the root folder."));
    }
    let folders = tail.root.as_ref().map_or_else(Vec::new, |root| folder_list(&root.folders, &windows, &tail.notes));
    let notes: Vec<(String, String)> = tail.notes.iter().flatten().map(|n| (n.name.clone(), n.text.clone())).collect();

    let mut b = Builder {
        f,
        sets,
        recalcs: tail.recalcs,
        formula_scripts: 0,
        warnings,
        next_column: 1,
        skipped: BTreeMap::new(),
        counts: Counts::default(),
        column_of_set: HashMap::new(),
        sheet_of_id: HashMap::new(),
    };
    let mut workbooks = b.workbooks(&windows).map_err(from_frame)?;
    let (matrices, matrix_data) = b.matrices(&windows).map_err(from_frame)?;
    let matrix_sets = matrix_data.len();
    // Before the graphs, so that their plots find the columns.
    let nameless = workbooks.is_empty() && b.sets.len() > matrix_sets;
    let plotted = plotted_sets(&windows);
    let loose = b.loose_books(&workbooks, &plotted, nameless).map_err(from_frame)?;
    let named: HashMap<String, ColumnId> =
        b.column_of_set.iter().filter_map(|(set, id)| Some((b.sets.get(*set)?.name.clone(), *id))).collect();
    let cells: Vec<_> = b.sets.iter().enumerate().filter_map(|(i, s)| Some((i, b.f.cells_object(s)?))).collect();
<<<<<<< HEAD
    let mut extras = field::Extras::new(&cells, &tail.ranges, &b.sheet_of_id, &workbooks);
    extras.matrices = matrix_data;
    let columns = graph::Columns { of_set: &b.column_of_set, named: &named, extras: &extras };
=======
    let extras = field::Extras::new(&cells, &tail.ranges, &b.sheet_of_id, &workbooks);
    let matrix_sets = space3d::matrix_sets(b.sets.iter().map(|s| s.name.as_str()), &matrices);
    let columns = graph::Columns { of_set: &b.column_of_set, named: &named, extras: &extras, matrices: &matrix_sets };
>>>>>>> op3-three
    let mut graphs: Vec<argos_core::graph::Graph> = windows
        .iter()
        .filter(|w| graph::is_graph(w))
        .map(|w| graph::build_from(w, &columns, &mut b.warnings))
        .collect();
    // T476: a plot keeps a row range only when it is not all the rows of its Y data set
    let set_of: HashMap<ColumnId, usize> = b.column_of_set.iter().map(|(s, c)| (*c, *s)).collect();
    for plot in graphs.iter_mut().flat_map(|g| g.layers.iter_mut()).flat_map(|l| l.plots.iter_mut()) {
        let used = set_of.get(&plot.y).and_then(|s| b.sets.get(*s)).map(|s| (s.used.0 as usize, s.used.1 as usize));
        plot.rows = match (plot.rows, used) {
            (Some((first, end)), Some(used)) if first < end && (first, end) != used => Some((first, end)),
            _ => None,
        };
    }
    if version_before_9(&version) {
        // Said for every such file: graphs the reader misses would otherwise go unmentioned.
        b.warnings.push(format!(
            "This project was saved by Origin {version}, before version 9. Graphs of such files were not \
             verified (only 9.x projects were checked), so a graph may be missing or drawn wrong."
        ));
    }
    if nameless {
        b.warnings.push(
            "No workbook could be matched to its columns; the columns were grouped by their stored names, \
             so sheet names, long names, units, comments and column roles are missing."
                .to_string(),
        );
    } else if !loose.is_empty() {
        let names: Vec<String> = loose.iter().map(|w| format!("'{}'", w.name)).collect();
        b.warnings.push(format!(
            "Some plots use data whose workbook is not in the project; the data was put into {}.",
            names.join(", ")
        ));
    }
    let books = workbooks.len();
    workbooks.extend(loose);
    let source = ImportSource::new(path.display().to_string(), format);
    for w in &mut workbooks {
        w.source = Some(source.clone());
    }
    b.finish_warnings(windows.len() - graphs.len() - matrices.len(), books);
    if workbooks.is_empty() && matrices.is_empty() {
        b.warnings.push("The project holds no workbook data (only graphs or empty workbooks).".to_string());
    }
    let comments =
        windows.iter().filter(|w| !w.comments.is_empty()).map(|w| (w.name.clone(), w.comments.clone())).collect();
    let root_dates = tail.root.as_ref().map_or((None, None), |root| (root.created, root.modified));
    Ok(OpjImport {
        workbooks,
        graphs,
        version,
        signature,
        folders,
        root_dates,
        warnings: b.warnings,
        comments,
        notes,
        matrices,
    })
}

/// The version number stored in the header block, as `9.3`.
pub(crate) fn origin_version(header: &[u8]) -> String {
    let Some(bytes) = header.get(0x1B..0x23) else { return "unknown".to_string() };
    let v = f64::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]]);
    if !v.is_finite() || v <= 0.0 || v >= 100.0 {
        return "unknown".to_string();
    }
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// True when `version` (as returned by [`origin_version`]) is a number below 9.0.
fn version_before_9(version: &str) -> bool {
    version.parse::<f64>().is_ok_and(|v| v < 9.0)
}

#[derive(Default)]
struct Counts {
    stray: usize,
    time_columns: usize,
    unlinked: usize,
}

struct Builder<V> {
    f: V,
    sets: Vec<DataSetInfo>,
    /// The formulas of the file that recalculate (from the attribute records).
    recalcs: Vec<tree::Recalc>,
    /// Formulas that carry a script in front of them, kept in the formula text.
    formula_scripts: usize,
    warnings: Vec<String>,
    next_column: u64,
    /// Reason a column was skipped -> how many.
    skipped: BTreeMap<String, usize>,
    counts: Counts,
    /// 0-based position of a data set -> the column imported from it (for the plots of graphs).
    /// The workbook and the sheet (positions) by the object id of the sheet.
    sheet_of_id: HashMap<u32, (usize, usize)>,
    column_of_set: HashMap<usize, ColumnId>,
}

impl<V: Values> Builder<V> {
    fn new_id(&mut self) -> ColumnId {
        let id = ColumnId(self.next_column);
        self.next_column += 1;
        id
    }

    /// Decodes one data set into a column of the given designation.
    fn column(&mut self, set: usize, short_name: &str, designation: Designation) -> Result<Option<Column>, FrameError> {
        let info = self.sets[set].clone();
        match self.f.values(&info)? {
            Ok(d) => {
                self.counts.stray += usize::from(d.stray_bytes > 0);
                let id = self.new_id();
                self.column_of_set.insert(set, id);
                let mut column = Column::new(id, short_name, designation, d.data);
                let rows = column.len();
                column.mask = self.f.masked(&info)?.into_iter().filter(|&r| r < rows).collect();
                Ok(Some(column))
            }
            Err(reason) => {
                *self.skipped.entry(reason).or_insert(0) += 1;
                Ok(None)
            }
        }
    }

    /// The matrix books (T471, measured in Origin 2016): a window whose first layer has the flag byte
    /// `0xDE`, one sheet per layer, the size in the layer header (columns at `0x2B`, rows at `0x52`), the
    /// numbers row by row in the data set named after the window (`MBook1`, then `MBook1@2`, ...), the X
    /// and Y range in annotations named `X1`, `X2`, `Y1` and `Y2` (as text; Origin's 1 to 10 when there are
    /// none), and the Z labels in the note of the sheet's one column record (T473). Returns the books and
    /// the data sets they took.
    fn matrices(
        &mut self,
        windows: &[window::Window],
    ) -> Result<(Vec<argos_core::matrix::MatrixBook>, HashMap<usize, field::MatrixData>), FrameError> {
        use argos_core::matrix::{DEFAULT_RANGE, MAX_CELLS, MatrixBook, MatrixSheet};
        let by_name: HashMap<String, usize> =
            self.sets.iter().enumerate().map(|(i, s)| (s.name.to_lowercase(), i)).collect();
        let mut books = Vec::new();
        let mut used = HashMap::new();
        for w in windows.iter().filter(|w| is_matrix(w)) {
            let mut book = MatrixBook::new(WindowId(0), w.name.clone(), 0);
            book.long_name = w.label.clone();
            book.sheets.clear();
            for (k, layer) in w.layers.iter().enumerate() {
                let u16_at = |at: usize| {
                    layer.header.get(at..at + 2).map_or(0, |b| usize::from(u16::from_le_bytes([b[0], b[1]])))
                };
                let (cols, rows) = (u16_at(MATRIX_COLS_AT), u16_at(MATRIX_ROWS_AT));
                let name = if layer.name.is_empty() { format!("MSheet{}", k + 1) } else { layer.name.clone() };
                if rows == 0 || cols == 0 || rows * cols > MAX_CELLS {
                    self.warnings.push(format!(
                        "Matrix sheet '{}' of '{}' has no size that can be read; it was left out.",
                        name, w.name
                    ));
                    continue;
                }
                let coordinate = |key: &str| {
                    layer
                        .annotations
                        .iter()
                        .find(|a| graph::annotation_name(a) == key)
                        .and_then(|a| a.first_text().trim().parse::<f64>().ok())
                        .filter(|v| v.is_finite())
                };
                let x = (coordinate("X1").unwrap_or(DEFAULT_RANGE.0), coordinate("X2").unwrap_or(DEFAULT_RANGE.1));
                let y = (coordinate("Y1").unwrap_or(DEFAULT_RANGE.0), coordinate("Y2").unwrap_or(DEFAULT_RANGE.1));
                let set_name = if k == 0 { w.name.clone() } else { format!("{}@{}", w.name, k + 1) };
                let mut values = vec![f64::NAN; rows * cols];
                let data_set = by_name.get(&set_name.to_lowercase()).copied();
                if let Some(set) = data_set {
                    let info = self.sets[set].clone();
                    match self.f.values(&info)?.map(|d| d.data) {
                        Ok(argos_core::ColumnData::Numeric(v)) => {
                            if v.len() != rows * cols {
                                self.warnings.push(format!(
                                    "Matrix sheet '{}' of '{}' stores {} number(s) for its {rows} x {cols} cells; the cells may be misplaced.",
                                    name,
                                    w.name,
                                    v.len()
                                ));
                            }
                            for (slot, x) in values.iter_mut().zip(v.iter()) {
                                *slot = *x;
                            }
                        }
                        Ok(_) => self.warnings.push(format!(
                            "Matrix sheet '{}' of '{}' holds text, which a matrix cannot; its cells are empty.",
                            name, w.name
                        )),
                        Err(reason) => self.warnings.push(format!(
                            "Matrix sheet '{}' of '{}' could not be read ({reason}); its cells are empty.",
                            name, w.name
                        )),
                    }
                }
                match MatrixSheet::from_values(name, 0, rows, cols, values, x, y) {
                    Ok(mut sheet) => {
                        // T473: the Z labels are the note of the sheet's column record, as for a column.
                        if let Some(rec) = layer.columns.first() {
                            let (long_name, units, comments) = rec.labels();
                            sheet.z = argos_core::matrix::MatrixLabel {
                                long_name,
                                units,
                                comments: comments.replace("\r\n", "\n"),
                            };
                        }
                        if let Some(set) = data_set {
                            let range = sheet
                                .values()
                                .iter()
                                .filter(|v| v.is_finite())
                                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
                            let data = field::MatrixData {
                                book: books.len(),
                                sheet: book.sheets.len(),
                                range,
                                title: sheet.z.long_name.clone(),
                            };
                            used.insert(set, data);
                        }
                        book.sheets.push(sheet)
                    }
                    Err(e) => self.warnings.push(format!("A matrix sheet of '{}' was left out: {e}.", w.name)),
                }
            }
            if !book.sheets.is_empty() {
                books.push(book);
            }
        }
        Ok((books, used))
    }

    fn workbooks(&mut self, windows: &[window::Window]) -> Result<Vec<Workbook>, FrameError> {
        // Every prefix before an underscore of a data-set name is a possible window name.
        let mut prefixes: HashSet<&str> = HashSet::new();
        for s in &self.sets {
            let base = s.name.split('@').next().unwrap_or("");
            for (i, c) in base.char_indices() {
                if c == '_' && i > 0 {
                    prefixes.insert(&base[..i]);
                }
            }
        }
        let is_book: Vec<bool> = windows.iter().map(|w| prefixes.contains(w.name.as_str())).collect();
        let mut out = Vec::new();
        for (w, book) in windows.iter().zip(is_book) {
            if !book {
                continue;
            }
            let mut wb = Workbook::new(WindowId(0), w.name.clone());
            wb.long_name = w.label.clone();
            wb.sheets.clear();
            let active = graph::u16_at(&w.header, WINDOW_ACTIVE_LAYER_AT);
            let prefix = format!("{}_", w.name);
            for (n, layer) in w.layers.iter().enumerate() {
                let name = if layer.name.is_empty() { format!("Sheet{}", n + 1) } else { layer.name.clone() };
                let mut sheet = Worksheet::new(name);
                // T343, measured in Origin 2016: the sheet's long name is an annotation named "__LONGNAME"
                // holding the text in its first block.
                if let Some(a) = layer.annotations.iter().find(|a| graph::annotation_name(a) == "__LONGNAME") {
                    sheet.long_name = a.first_text().trim().to_string();
                }
                let mut made = Vec::with_capacity(layer.columns.len());
                for rec in &layer.columns {
                    made.push(None);
                    let linked = rec.dataset.checked_sub(1).filter(|&i| i < self.sets.len());
                    let Some(i) = linked.filter(|&i| self.sets[i].name.starts_with(&prefix)) else {
                        self.counts.unlinked += 1;
                        continue;
                    };
                    let short = {
                        let rest = &self.sets[i].name[prefix.len()..];
                        let rest = rest.split('@').next().unwrap_or("");
                        if rest.is_empty() { rec.short_name.clone() } else { rest.to_string() }
                    };
                    let designation = designation_of(rec.designation);
                    let Some(mut col) = self.column(i, &short, designation)? else { continue };
                    let (long, units, comments) = rec.labels();
                    col.long_name = long;
                    col.units = units;
                    col.comments = comments;
                    if designation != Designation::X {
                        col.sampling = column_sampling(&rec.record);
                    }
                    col.width = column_width(&rec.record);
                    if let Some(f) = column_display(rec) {
                        col.format = f;
                    }
                    self.apply_formula(&mut col, layer, rec, &short);
                    // T474: a date or time column with a display Argos knows shows its dates
                    let shown =
                        rec.record.len() > 0x1F && date_time_display(rec.record[0x1E], rec.record[0x1F]).is_some();
                    if is_time_type(rec.value_type) && !shown {
                        self.counts.time_columns += 1;
                    }
                    *made.last_mut().expect("pushed above") = Some(col.id);
                    sheet.columns.push(col);
                }
                if grid_style::apply(&mut sheet, layer, &made) {
                    self.warnings.push(format!(
                        "Some cell formatting of sheet '{}' of '{}' could not be read.",
                        sheet.name, w.name
                    ));
                }
                self.sheet_of_id.insert(graph::u32_at(&layer.header, SHEET_ID_AT), (out.len(), n));
                wb.sheets.push(sheet);
            }
            if wb.sheets.iter().all(|s| s.columns.is_empty()) {
                self.sheet_of_id.retain(|_, place| place.0 < out.len());
                continue;
            }
            wb.active_sheet = usize::from(active).min(wb.sheets.len() - 1);
            out.push(wb);
        }
        Ok(out)
    }

    /// Gives `col` the formula that its sheet stores for it, with the recalculate mode and the rows
    /// the file says.
    fn apply_formula(&mut self, col: &mut Column, layer: &window::WinLayer, rec: &window::WinColumn, short: &str) {
        let Some(stored) = formula_text(layer, &[short, &rec.short_name]) else { return };
        let (formula, rows, script) = split_formula(&stored);
        if formula.trim().is_empty() {
            return;
        }
        self.formula_scripts += usize::from(script);
        let id = u16::from_le_bytes([
            rec.record.get(COL_OBJECT_AT).copied().unwrap_or(0),
            rec.record.get(COL_OBJECT_AT + 1).copied().unwrap_or(0),
        ]);
        let mode = match self.recalcs.iter().find(|r| id != 0 && r.output == u32::from(id)).map(|r| r.mode) {
            Some(2) => RecalcMode::Auto,
            Some(1) => RecalcMode::Manual,
            _ => RecalcMode::None,
        };
        col.formula = Some(formula.trim().to_string());
        col.recalc = mode;
        col.formula_rows = rows.filter(|_| mode != RecalcMode::None);
    }

    /// Workbooks rebuilt from data-set names alone: of `every` data set for a file whose windows are missing,
    /// otherwise of the data that a graph plots and no workbook holds (Origin keeps the data of a deleted
    /// workbook as long as a graph uses it, and a graph saved on its own has no workbook at all).
    fn loose_books(
        &mut self,
        taken: &[Workbook],
        plotted: &BTreeMap<usize, Designation>,
        every: bool,
    ) -> Result<Vec<Workbook>, FrameError> {
        // window name -> sheet number -> data-set indices, windows in order of first appearance
        let mut order: Vec<String> = Vec::new();
        let mut groups: HashMap<String, BTreeMap<u32, Vec<usize>>> = HashMap::new();
        for (i, s) in self.sets.iter().enumerate() {
            if self.column_of_set.contains_key(&i) || !(every || plotted.contains_key(&i)) {
                continue;
            }
            let (base, sheet) = match s.name.split_once('@') {
                Some((b, n)) => (b, n.parse::<u32>().unwrap_or(1)),
                None => (s.name.as_str(), 1),
            };
            let Some((window, _)) = base.rsplit_once('_').filter(|(w, c)| !w.is_empty() && !c.is_empty()) else {
                continue;
            };
            if !groups.contains_key(window) {
                order.push(window.to_string());
            }
            groups.entry(window.to_string()).or_default().entry(sheet).or_default().push(i);
        }
        let mut out = Vec::new();
        for window in order {
            let used = |name: &str| taken.iter().chain(&out).any(|b: &Workbook| b.name.eq_ignore_ascii_case(name));
            let name = std::iter::once(window.clone())
                .chain((1..).map(|n| format!("{window}{n}")))
                .find(|name| !used(name))
                .unwrap_or_else(|| window.clone());
            let mut wb = Workbook::new(WindowId(0), name);
            wb.sheets.clear();
            for (n, (_, members)) in groups[&window].iter().enumerate() {
                let mut sheet = Worksheet::new(format!("Sheet{}", n + 1));
                for (k, &i) in members.iter().enumerate() {
                    let short =
                        self.sets[i].name.split('@').next().unwrap_or("").rsplit('_').next().unwrap_or("").to_string();
                    let by_place = if k == 0 { Designation::X } else { Designation::Y };
                    let designation = plotted.get(&i).copied().unwrap_or(by_place);
                    if let Some(col) = self.column(i, &short, designation)? {
                        sheet.columns.push(col);
                    }
                }
                wb.sheets.push(sheet);
            }
            if wb.sheets.iter().any(|s| !s.columns.is_empty()) {
                out.push(wb);
            }
        }
        Ok(out)
    }

    fn finish_warnings(&mut self, windows: usize, books: usize) {
        let skipped_windows = windows.saturating_sub(books);
        if skipped_windows > 0 && books > 0 {
            self.warnings.push(format!(
                "{skipped_windows} window(s) that are not workbooks or graphs (matrices, layouts) were not imported."
            ));
        }
        for (reason, n) in std::mem::take(&mut self.skipped) {
            self.warnings.push(format!("{n} column(s) were skipped because of {reason}."));
        }
        let c = &self.counts;
        if c.stray > 0 {
            self.warnings.push(format!("{} column(s) had incomplete trailing data, which was ignored.", c.stray));
        }
        if c.time_columns > 0 {
            self.warnings.push(format!(
                "{} column(s) hold dates or times; their values are Origin's day numbers, not formatted dates.",
                c.time_columns
            ));
        }
        if c.unlinked > 0 {
            self.warnings
                .push(format!("{} column record(s) could not be matched to stored data and were skipped.", c.unlinked));
        }
        if self.formula_scripts > 0 {
            self.warnings.push(format!(
                "{} column formula(s) have a script in front of the formula; the script was kept in the formula text.",
                self.formula_scripts
            ));
        }
    }
}

/// The data sets that the graphs plot, with the role each has there.
fn plotted_sets(windows: &[window::Window]) -> BTreeMap<usize, Designation> {
    let mut out = BTreeMap::new();
    let curves = windows.iter().filter(|w| graph::is_graph(w)).flat_map(|w| &w.layers).flat_map(|l| &l.columns);
    for curve in curves {
        for (set, role) in graph::curve_sets(curve) {
            out.entry(set).or_insert(role);
        }
    }
    out
}

/// The flag byte (offset `0x02` of a layer header) of a matrix sheet (opj-format.md 10.0).
const MATRIX_LAYER: u8 = 0xDE;
/// Offsets in the layer header of a matrix sheet of its number of columns and rows (u16, T471).
const MATRIX_COLS_AT: usize = 0x2B;
const MATRIX_ROWS_AT: usize = 0x52;

/// A matrix window: its first layer has the matrix flag byte (opj-format.md 10.0, T471).
fn is_matrix(w: &window::Window) -> bool {
    w.layers.first().is_some_and(|l| l.header.get(2) == Some(&MATRIX_LAYER))
}

/// Offset in a column record of the number that ties the column to the recalculation records.
const COL_OBJECT_AT: usize = 0x1E2;
/// Where the header of a worksheet layer holds the object id of the sheet.
const SHEET_ID_AT: usize = 0x101;
/// Width of the name in the header of a sheet annotation.
const ANNOTATION_NAME_WIDTH: usize = 28;
/// The kind byte of the annotation that holds a column formula.
const FORMULA_ANNOTATION: u8 = 0x06;
/// What separates a formula from the part after it in the stored text.
const FORMULA_TAIL_MARK: &str = ";\r\n#";

/// The stored text of the formula of the column called one of `names`, if the sheet has one.
fn formula_text(layer: &window::WinLayer, names: &[&str]) -> Option<String> {
    layer
        .annotations
        .iter()
        .find(|a| {
            a.header.get(2) == Some(&FORMULA_ANNOTATION)
                && a.block2.is_empty()
                && a.block3.is_empty()
                && !a.block1.is_empty()
                && names.contains(&a.name(ANNOTATION_NAME_WIDTH).as_str())
        })
        .map(window::WinAnnotation::first_text)
}

/// Splits the stored text into the formula and the rows it fills (`$[first:last]`, 1-based and
/// inclusive, after the tail mark). A text with another tail (a script in front of the formula)
/// is returned whole and flagged.
fn split_formula(text: &str) -> (&str, Option<std::ops::Range<usize>>, bool) {
    let Some((formula, tail)) = text.split_once(FORMULA_TAIL_MARK) else { return (text, None, false) };
    let range = tail
        .strip_prefix("$[")
        .and_then(|t| t.strip_suffix(']'))
        .and_then(|t| t.split_once(':'))
        .and_then(|(a, b)| Some((a.trim().parse::<usize>().ok()?, b.trim().parse::<usize>().ok()?)))
        .filter(|(a, b)| *a >= 1 && (b >= a || *b == 0));
    match range {
        // `[1:0]` runs to the last row: the whole column, no range of its own (T743)
        Some((1, 0)) => (formula, None, false),
        Some((_, 0)) => (text, None, true),
        Some((a, b)) => (formula, Some(a - 1..b), false),
        None => (text, None, true),
    }
}

/// The folders of the tree with window positions turned into window names, the Notes windows after
/// the others.
fn folder_list(
    folders: &[tree::TreeFolder],
    windows: &[window::Window],
    notes: &[Option<tree::TreeNote>],
) -> Vec<OpjFolder> {
    folders
        .iter()
        .map(|f| {
            let mut names: Vec<String> =
                f.windows.iter().filter_map(|&i| windows.get(i)).map(|w| w.name.clone()).collect();
            names.extend(f.notes.iter().filter_map(|&i| notes.get(i)?.as_ref()).map(|n| n.name.clone()));
            OpjFolder {
                name: f.name.clone(),
                created: f.created,
                modified: f.modified,
                windows: names,
                folders: folder_list(&f.folders, windows, notes),
            }
        })
        .collect()
}

/// The column role from the stored code (0 Y, 3 X, 5 Z, 2 and 6 errors, 4 labels).
fn designation_of(code: u8) -> Designation {
    match code {
        0 => Designation::Y,
        3 => Designation::X,
        5 => Designation::Z,
        2 => Designation::YError,
        6 => Designation::XError,
        4 => Designation::Label,
        // T330, measured in Origin 2016: LabTalk wks.col.type 8 (Group) and 9 (Subject) are stored as 7 and 8.
        7 => Designation::Group,
        8 => Designation::Subject,
        _ => Designation::Disregard,
    }
}

/// Column value types that mean a date, a time, a month or a weekday.
fn is_time_type(code: u8) -> bool {
    matches!(code, 0x02 | 0x03 | 0x33 | 0x04 | 0x34 | 0x05 | 0x35)
}

#[cfg(test)]
mod tests;
