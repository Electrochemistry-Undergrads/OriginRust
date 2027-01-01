//! The project: every workbook and graph, plus the folder tree that
//! organizes them.

use crate::column::{Column, ColumnData, Designation};
use crate::graph::{ErrorStyle, Graph, Indexed, IndexedError, IntervalError, LegendScope, Plot, StatPlot};
use crate::ids::{ColumnId, WindowId};
use crate::matrix::{MatrixBook, MatrixSheet};
use crate::multi_y::{MultiYError, MultiYKind, MultiYOptions, MultiYPlan};
use crate::panels::{PanelError, PanelLayout, PanelPage, panel_layers};
use crate::template::{Template, right_y_layer};
use crate::worksheet::{Workbook, Worksheet};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A window of the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum Window {
    Workbook(Workbook),
    Graph(Graph),
    /// File > New > Notes (T154).
    Notes(crate::notes_window::Notes),
    Matrix(MatrixBook),
    /// File > New > Layout (T237).
    Layout(crate::layout_page::LayoutPage),
}

impl Window {
    pub fn id(&self) -> WindowId {
        match self {
            Window::Workbook(b) => b.id,
            Window::Graph(g) => g.id,
            Window::Notes(n) => n.id,
            Window::Layout(l) => l.id,
            Window::Matrix(m) => m.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Window::Workbook(b) => &b.name,
            Window::Graph(g) => &g.name,
            Window::Notes(n) => &n.name,
            Window::Layout(l) => &l.name,
            Window::Matrix(m) => &m.name,
        }
    }

    pub fn title(&self) -> String {
        match self {
            Window::Workbook(b) => b.title(),
            Window::Graph(g) => g.title(),
            Window::Notes(n) => n.title(),
            Window::Layout(l) => l.title(),
            Window::Matrix(m) => m.title(),
        }
    }
}

/// View > View Windows (T100): which windows the workspace shows when the Project Explorer's active
/// folder changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewWindows {
    /// Every window, whatever folder is active.
    None,
    /// Only the windows of the active folder (Origin's default).
    #[default]
    ActiveFolder,
    /// The windows of the active folder and of the folders inside it.
    ActiveFolderAndSubfolders,
}

impl ViewWindows {
    pub const ALL: [ViewWindows; 3] =
        [ViewWindows::None, ViewWindows::ActiveFolder, ViewWindows::ActiveFolderAndSubfolders];

    pub fn is_default(&self) -> bool {
        *self == ViewWindows::default()
    }

    /// The menu text, as Origin's.
    pub fn name(self) -> &'static str {
        match self {
            ViewWindows::None => "None",
            ViewWindows::ActiveFolder => "Windows in Active Folder",
            ViewWindows::ActiveFolderAndSubfolders => "Active Folder and Subfolders",
        }
    }
}

/// A folder of the project explorer. Windows that no folder lists belong to
/// the root folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Folder {
    pub name: String,
    /// The folder's Comments (Folder Properties, T100).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comments: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<Folder>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<WindowId>,
    /// When the folder was made and last modified (Folder Properties; [`crate::folder_info`]). `None`
    /// when unknown, as in projects saved before this was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<f64>,
    /// Folder Properties' User Tree.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_tree: Vec<crate::folder_info::TreeNode>,
}

/// One block of the Results Log (the report of a run of an analysis or a fit), as it is kept in a project file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoggedResult {
    pub title: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// Windows in creation order.
    pub windows: Vec<Window>,
    /// Which windows the workspace shows for the Project Explorer's active folder (View > View
    /// Windows, T100; Origin 2016 starts with Windows in Active Folder).
    #[serde(default, skip_serializing_if = "ViewWindows::is_default")]
    pub view_windows: ViewWindows,
    #[serde(default)]
    pub root: Folder,
    /// Where the windows were in the workspace when the project was saved, bottom of the stack
    /// first. Empty when unknown (a new project, or one read from an Origin file); windows that are
    /// not listed are placed by the cascade. The desktop app fills it just before saving and reads
    /// it on opening; it is view state, not data, so editing it is never an undo step.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub window_places: Vec<WindowPlace>,
    /// Window Properties' Comments of the windows that have them (T249), one entry per window.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub window_comments: Vec<WindowComment>,
    /// Analysis runs whose results follow their input (Recalculate Auto or Manual).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub analysis_links: Vec<crate::analysis_link::AnalysisLink>,
    /// Page Setup (File > Page Setup): paper, orientation and margins for printing. Saved with the
    /// project; changing it is an undo step like any other setting.
    #[serde(default, skip_serializing_if = "is_default_page_setup")]
    pub page_setup: crate::page_setup::PageSetup,
    /// Colour of masked points: an index into Origin's colour list ([`crate::template::ORIGIN_COLOR_LIST`]),
    /// 1 (red) at first. Column > Mask > Change Color steps it on (Origin's `@MC`, a global setting
    /// there; saved with the project here).
    #[serde(default = "default_mask_color", skip_serializing_if = "is_default_mask_color")]
    pub mask_color: u8,
    /// Column > Mask > Disable Masking, one switch for the whole project as in Origin (`@MM`). The
    /// columns carry a copy ([`crate::column::Column::mask_disabled`], what the readers use), which
    /// [`Project::apply_mask_switch`] brings back in line after every edit, so new columns follow it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    masking_off: bool,
    /// Hide masked points (Origin's Mask toolbar switch `@MP`): graphs leave masked points out, as
    /// gaps like missing values, instead of drawing them in the mask colour. Analysis is unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hide_masked: bool,
    /// The view mode of graph windows that are not in Page View (View > Print View, Window View,
    /// Draft View); a graph that is not listed is in Page View. View state: it is saved with the
    /// project but setting it is never an undo step (see [`Project::set_view_mode`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub view_modes: Vec<(WindowId, ViewMode)>,
    /// View > Actively Update Plots of a workbook window is off (T816): the picture in a graph window that is
    /// not active may wait, and says so on itself. Data, results, exports, prints, copies and saved files are
    /// always current.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plots_wait: bool,
    /// The Project Explorer's Favorites folder (T130): shortcuts to windows, in the order they were
    /// added. A window stays in its own folder; deleting it removes its shortcut.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<WindowId>,
    /// Tools > Protection > Audit Log (T131): the log of changes, `None` while it is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audit: Option<crate::audit::AuditLog>,
    /// The Results Log as it was when the project was saved (T825). Filled only while the project is
    /// written and read back on opening: the open project keeps the log in the app, outside undo, so
    /// this is empty in memory. Absent when the log is empty; a project from before has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub results_log: Vec<LoggedResult>,
    /// The next unused identifier (shared by windows and columns).
    next_id: u64,
}

/// The settings of the whole project that a drawing reads (see [`crate::drawn`]).
#[derive(Debug, PartialEq)]
pub(crate) struct DrawnSettings {
    hide_masked: bool,
    mask_color: u8,
    masking_off: bool,
    /// Not seen in a picture, but drawing again when it changes lets a graph window note what it was drawn from
    /// (View > Actively Update Plots, T816).
    plots_wait: bool,
}

impl Project {
    pub(crate) fn drawn_settings(&self) -> DrawnSettings {
        // Every field is named, so that a new one has to be sorted into "drawn" or not.
        let Project {
            hide_masked,
            mask_color,
            masking_off,
            // Each window a picture reads is compared by itself.
            windows: _,
            // Not read when a graph, a worksheet picture or a layout item is drawn. The view mode is part of the
            // app's own key, and the page setup is read only for printing.
            view_windows: _,
            root: _,
            window_places: _,
            window_comments: _,
            analysis_links: _,
            page_setup: _,
            view_modes: _,
            favorites: _,
            audit: _,
            // Reports are not drawn.
            results_log: _,
            next_id: _,
            plots_wait,
        } = self;
        DrawnSettings {
            hide_masked: *hide_masked,
            mask_color: *mask_color,
            masking_off: *masking_off,
            plots_wait: *plots_wait,
        }
    }
}

/// Origin's rule for the short name of a window (measured on workbooks in Origin 2016 with `win -r`,
/// workbook-model.md 1): only ASCII letters and digits are kept (spaces, `_`, `-`, `.`, `/`, brackets
/// and the like are dropped); a name that is then empty or starts with a digit gets an `A` in front;
/// the result is cut to 13 characters without a message (`12345678901234` becomes `A123456789012`).
pub fn clean_window_name(text: &str) -> String {
    let mut name: String = text.chars().filter(char::is_ascii_alphanumeric).collect();
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert(0, 'A');
    }
    name.chars().take(13).collect()
}

/// Origin's rule for the short name of a graph window (measured in Origin 2016 with `win -r` on
/// 2026-12-02, workbook-model.md 1), not the workbook one: ASCII letters, digits, `_` and `-` are kept and
/// every other character is dropped (`a.b`, `a#b`, `a(b)`, `my graph` give `ab` and `mygraph`); a name may
/// start with a digit (`1abc` stays); the result is cut to 24 characters without a message.
pub fn clean_graph_name(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').take(24).collect()
}

/// `formula` with every `[old]` (any case) replaced by `[new]`.
fn replace_book_reference(formula: &str, old: &str, new: &str) -> String {
    let needle = format!("[{}]", old.to_ascii_lowercase());
    let lower = formula.to_ascii_lowercase();
    let mut out = String::with_capacity(formula.len());
    let mut i = 0;
    while let Some(k) = lower[i..].find(&needle) {
        out.push_str(&formula[i..i + k]);
        out.push('[');
        out.push_str(new);
        out.push(']');
        i += k + needle.len();
    }
    out.push_str(&formula[i..]);
    out
}

/// `formula` with every `[old]` (any case) of `renames` replaced by `[new]`, in one pass over the
/// text, so a name that is the new name of another is not changed twice.
fn replace_book_references(formula: &str, renames: &[(String, String)]) -> String {
    let mut out = String::with_capacity(formula.len());
    let mut rest = formula;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            out.push_str(&rest[open..]);
            return out;
        };
        // `["Book1"]"Sheet1"!col(A)`, as a mirror is written, quotes the name.
        let name = &after[..close];
        let bare = name.strip_prefix('"').and_then(|n| n.strip_suffix('"'));
        let quote = if bare.is_some() { "\"" } else { "" };
        let name = bare.unwrap_or(name);
        match renames.iter().find(|(old, _)| old.eq_ignore_ascii_case(name)) {
            Some((_, new)) => out.extend(["[", quote, new, quote, "]"]),
            None => out.push_str(&rest[open..open + close + 2]),
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

fn default_mask_color() -> u8 {
    1
}

fn is_default_mask_color(c: &u8) -> bool {
    *c == 1
}

fn is_default_page_setup(s: &crate::page_setup::PageSetup) -> bool {
    *s == crate::page_setup::PageSetup::default()
}

/// The Comments of one window (Window Properties, T249).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowComment {
    pub window: WindowId,
    pub text: String,
}

/// The place of one window in the desktop app's workspace (ADR 0007 point 1).
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub window: WindowId,
    /// Top-left corner relative to the workspace's top-left corner, and size, in screen points,
    /// of the window in its normal (not maximised) state.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub state: WindowState,
}

/// How a window was shown.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WindowState {
    #[default]
    Normal,
    Minimised,
    Maximised,
    /// Closed: listed in the project explorer only.
    Hidden,
}

/// How a graph window shows its page (View > Print View, Page View, Window View, Draft View; measured
/// in Origin 2016, graphing spec 22). The numbers are LabTalk's `page.viewmode`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    /// 1: the page at its own size (looked the same as Page View).
    Print,
    /// 2: the page at its own size on a grey ground; the default.
    #[default]
    Page,
    /// 3: the page stretched over the whole window.
    Window,
    /// 4: as Window View, with plain text.
    Draft,
}

impl ViewMode {
    pub const ALL: [ViewMode; 4] = [ViewMode::Print, ViewMode::Page, ViewMode::Window, ViewMode::Draft];

    /// LabTalk's `page.viewmode`.
    pub fn number(self) -> u8 {
        match self {
            ViewMode::Print => 1,
            ViewMode::Page => 2,
            ViewMode::Window => 3,
            ViewMode::Draft => 4,
        }
    }

    /// The mode of a `page.viewmode` value (other values are ignored by Origin).
    pub fn from_number(n: u8) -> Option<ViewMode> {
        ViewMode::ALL.into_iter().find(|m| m.number() == n)
    }

    /// Window and Draft View stretch the page over the whole window.
    pub fn fills_window(self) -> bool {
        matches!(self, ViewMode::Window | ViewMode::Draft)
    }
}

impl Default for Project {
    fn default() -> Self {
        Self::new()
    }
}

/// Origin's Combine Smaller Values for a binned Pareto chart (T319): a category whose count is below the value
/// (`Count`), or whose share of the total is below the percent (`Percent`), is combined. An equal one stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParetoCombine {
    /// Combine the categories with less than this percent of the total.
    Percent(f64),
    /// Combine the categories with a count below this.
    Count(f64),
}

/// The categories of a binned Pareto chart with the smaller ones combined (T319). `rows` are sorted by count, most
/// first; the small ones leave their places and one row "Other" (their sum) goes last, also when it is larger than
/// the others. "Other" becomes "Other 2", "Other 3" ... when a kept category already has that name. With no small
/// category the rows come back unchanged. A difference from the threshold within 1e-12 of the total counts as equal
/// (as in the pivot table), so 4 of 20 is not below 20 %.
fn combine_smaller(rows: Vec<(String, f64)>, mode: ParetoCombine, total: f64) -> Vec<(String, f64)> {
    let tolerance = 1e-12 * total.abs().max(1.0);
    let threshold = match mode {
        ParetoCombine::Count(c) => c,
        ParetoCombine::Percent(p) => p / 100.0 * total,
    };
    let is_small = |v: f64| v < threshold && (threshold - v).abs() > tolerance;
    let (small, mut kept): (Vec<(String, f64)>, Vec<(String, f64)>) = rows.into_iter().partition(|r| is_small(r.1));
    if small.is_empty() {
        return kept;
    }
    let sum: f64 = small.iter().map(|r| r.1).sum();
    let mut label = "Other".to_string();
    let mut k = 2;
    while kept.iter().any(|r| r.0 == label) {
        label = format!("Other {k}");
        k += 1;
    }
    kept.push((label, sum));
    kept
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ProjectError {
    /// Plot > Graph Maker (T640): the slots cannot make a graph.
    #[error("{0}")]
    GraphMaker(&'static str),
    /// Plot > User Templates (T821): the template cannot plot (see [`crate::user_template::UserTemplateError`]).
    #[error("{0}")]
    Template(crate::user_template::UserTemplateError),
    #[error("there is no window with id {0:?}")]
    NoSuchWindow(WindowId),
    #[error("column '{0}' recalculates its formula, so the file cannot be read into it")]
    ReimportFormula(String),
    #[error("sheet '{0}' of the import is no longer in the workbook, so the file cannot be read into it")]
    ReimportSheetDeleted(String),
    #[error("sheet '{0}' has a column of its own where the file's data goes, so the file cannot be read into it")]
    ReimportColumnsChanged(String),
    /// An EDF book and a file whose Time columns (of a recording with gaps), signals and annotations are not in
    /// the same places.
    #[error(
        "the gaps, the sampling rates or the signals of the recording are not those sheet '{0}' was made for, so the file cannot be read into its columns; import the file again"
    )]
    ReimportGapsChanged(String),
    /// A JCAMP-DX book and a file whose columns (the X and Y of its NTUPLES pages, or the pages a block holds) are
    /// not in the same places, as the file has changed since the import.
    #[error(
        "the pages or blocks of the file are not those sheet '{0}' was made from (its columns are in other places), so the file cannot be read into them; import the file again"
    )]
    ReimportLayoutChanged(String),
    /// An SPSS book saved when each string over 255 bytes was read as several columns, and a file with such strings,
    /// which are one column each now (T659).
    #[error(
        "sheet '{0}' was imported when Argos read each string over 255 bytes as several columns, so the file cannot be read into its columns; import the file again"
    )]
    ReimportLongStrings(String),
    #[error("there is no window named '{0}'")]
    NoSuchWindowName(String),
    #[error("window '{0}' is not a workbook")]
    NotAWorkbook(String),
    #[error("window '{0}' is not a graph")]
    NotAGraph(String),
    #[error("window '{0}' is not a matrix")]
    NotAMatrix(String),
    #[error("the matrix book has no sheet {0}")]
    NoSuchMatrixSheet(usize),
    #[error("there is no column with id {0:?}")]
    NoSuchColumn(ColumnId),
    #[error("stacked histograms need at least one Y column that holds numbers")]
    StackedHistogramsNeedNumbers,
    #[error("column '{0}' was not found")]
    NoSuchColumnName(String),
    #[error("workbook '{0}' has no column that matches the graph's")]
    NoMatchingColumns(String),
    #[error("a Line Series needs two or more Y columns, not {0}")]
    LineSeriesNeedsTwoColumns(usize),
    #[error("the columns of a Line Series must all be of one sheet")]
    LineSeriesOneSheet,
    #[error("a Line Series cannot have a right Y axis; leave out --y2 or choose another template")]
    LineSeriesNoRightAxis,
    #[error("the graph has no layer {0}")]
    NoSuchLayer(usize),
    #[error("the layer has no plot {0}")]
    NoSuchPlot(usize),
    #[error("{0}")]
    Panels(#[from] PanelError),
    #[error("{0}")]
    MultiY(#[from] MultiYError),
    #[error("the {0} template puts one Y column on each axis by itself; leave out --y2 and the left/right split")]
    MultiYNoRightAxis(&'static str),
    #[error("{0}")]
    VectorColumns(&'static str),
    #[error("a workbook keeps at least one sheet")]
    LastSheet,
    #[error("{0}")]
    StockColumns(&'static str),
    #[error("{0}")]
    MarginalColumns(&'static str),
    #[error("a scatter matrix needs 2 to {max} numeric columns (got {0}); select two or more columns", max = crate::scatter_matrix::MAX_VARIABLES)]
    ScatterMatrixColumns(usize),
    #[error("a scatter matrix plots numbers; column {0} holds text")]
    ScatterMatrixText(String),
    #[error("the gap between scatter matrix cells must be from 0 to 10 percent of the page")]
    ScatterMatrixGap,
    #[error("the confidence level of the scatter matrix ellipse must be above 0 and below 100 percent")]
    ScatterMatrixEllipse,
    #[error("an X bar R chart takes subgroups of 2 to 10 values and a column with numbers (asked for {0})")]
    QcSubgroup(usize),
    /// T270: the column that names the subgroups of a run chart names no row that has a value.
    #[error("the group column names no row that has a value")]
    RunChartGroups,
    /// T111: the Num Sigma of an X bar R chart is not above 0 (or not a number).
    #[error("the number of sigmas must be greater than 0")]
    QcSigma,
    /// T111: the control limits of an X bar R chart, or the axes around them, are beyond the largest number.
    #[error("the control limits are too large to draw; enter a smaller number of sigmas")]
    QcLimits,
    #[error("a zoom graph needs a Y column; select one or more")]
    ZoomNeedsColumn,
    #[error("{0}")]
    WindRoseColumns(&'static str),
    #[error("{0}")]
    WindRose(String),
    #[error("a 2D kernel density needs one Y column with an X column")]
    Kde2dColumns,
    #[error("{0}")]
    Kde2d(String),
    /// The grid range is far from the data, or the grid too coarse to meet a point; the text says where the data are.
    #[error("the density is 0 at every grid point ({0}); change the grid range or take more grid points")]
    Kde2dEmpty(String),
    #[error("the function graph cannot be made: {0}")]
    FunctionGraph(String),
    #[error("a Piper diagram needs six Y columns: Ca, Mg, Na+K, Cl, SO4, HCO3+CO3 (got {0})")]
    PiperColumns(usize),
    #[error("a lollipop plot needs two or more Y columns (got {0}); select at least two Y columns")]
    LollipopNeedsTwoColumns(usize),
    #[error("a lollipop plot cannot have a right Y axis; use one Y axis or another template")]
    LollipopNoRightAxis,
    #[error("a violin plot cannot have a right Y axis; use one Y axis or another template")]
    ViolinNoRightAxis,
    #[error("a split violin needs at least two columns, the last one holding exactly two different values: {0}")]
    SplitViolin(String),
    #[error("a ridgeline chart cannot have a right Y axis; use one Y axis or another template")]
    RidgelineNoRightAxis,
    #[error("a hexbin plot cannot have a right Y axis; use one Y axis or another template")]
    HexbinNoRightAxis,
    #[error("a parallel plot needs two or more numeric columns (got {0}); select at least two Y columns")]
    ParallelNeedsTwoColumns(usize),
    #[error(
        "a parallel index needs three or more numeric columns (got {0}) and a group column; select at least three Y columns"
    )]
    ParallelIndexNeedsThreeColumns(usize),
    #[error(
        "a parallel index needs a group column (a column of text, such as a species name); select one or name it with --group"
    )]
    ParallelIndexNeedsGroup,
    #[error("a parallel plot cannot have a right Y axis; use one Y axis or another template")]
    ParallelNoRightAxis,
    #[error("a treemap needs a category column (a column of text) and a numeric value column; select both")]
    TreemapNeedsCategory,
    #[error("a treemap needs a numeric value column; select one")]
    TreemapNeedsValue,
    #[error("a treemap cannot have a right Y axis; use one Y axis or another template")]
    TreemapNoRightAxis,
    #[error("a sunburst plot needs a category column (a column of text) and a numeric value column; select both")]
    SunburstNeedsCategory,
    #[error("a sunburst plot needs a numeric value column; select one")]
    SunburstNeedsValue,
    #[error("a cause-and-effect diagram needs one or more category columns; select them")]
    FishboneColumns,
    #[error("a Sankey diagram needs a source and a target column (text) and a numeric value column; select them")]
    SankeyColumns,
    #[error("an alluvial diagram needs two or more category columns (its stages); select them")]
    AlluvialColumns,
    #[error("a network plot or a chord diagram needs a source and a target column; select them")]
    NetworkColumns,
    #[error("a chord diagram from a matrix needs a column of source names and two or more numeric columns of flows")]
    ChordMatrixColumns,
    #[error(
        "an UpSet plot needs two or more set columns (1 or 0 in each row for in or out of the set, or columns that list the members of each set); select them"
    )]
    UpSetColumns,
    #[error("{0}")]
    BadName(String),
    #[error("a sunburst plot cannot have a right Y axis; use one Y axis or another template")]
    SunburstNoRightAxis,
    #[error("tick at least one value for the graph slicer to show")]
    SlicerNothingShown,
    #[error("a browser graph needs at least two similar columns to step through")]
    BrowserNeedsTwo,
    #[error("the graph has no browser")]
    NoBrowser,
    #[error("no sticky note there (notes go on graphs, workbooks and sheets)")]
    NoStickyNote,
    #[error("{0}")]
    CellFormula(String),
    #[error("the cell has no formula to fill down")]
    NoCellFormula,
    #[error("{0}")]
    DataSet(String),
    #[error("the graph has no slicer")]
    NoSlicer,
    #[error("no such operation")]
    NoSuchOperation,
    #[error("{0}")]
    Analysis(String),
    #[error("this workbook was not imported from a file, so it has nothing to refresh from")]
    NotImported,
    #[error("type an example of what the column should hold in one of its cells first")]
    FlashFillNoExample,
    #[error("no rule builds the examples from the other columns; type another example")]
    FlashFillNoRule,
    #[error("the graph is no time series explorer, or has no such interval")]
    NoExplorer,
    #[error("that interval length gives no intervals or more than 1000")]
    ExplorerLength,
    #[error(
        "a grouped plot of indexed data needs exactly one numeric data column (designated Y; a numeric group column must be designated X or Group); select one"
    )]
    IndexedNeedsData,
    #[error(
        "a grouped plot of indexed data needs one or two group columns with levels besides the data column; select them"
    )]
    IndexedNeedsGroup,
    #[error(
        "a grouped plot of indexed data takes at most two group columns (got {0}); deeper hierarchies are not made yet"
    )]
    IndexedTooManyGroups(usize),
    #[error("a grouped plot of indexed data cannot have a right Y axis; use one Y axis or another template")]
    IndexedNoRightAxis,
    #[error("an interval plot needs at least one numeric data column; select one")]
    IntervalNeedsData,
    #[error("an interval plot cannot have a right Y axis; use one Y axis or another template")]
    IntervalNoRightAxis,
    #[error("a Pareto chart needs exactly one column with cells to count; select one")]
    ParetoNeedsColumn,
    #[error("Combine Smaller Values needs a number of 0 or more; enter one")]
    ParetoCombineValue,
    #[error("Combine Smaller Values by percent needs counts that add up to more than 0")]
    ParetoCombineTotal,
    #[error("Histogram + Probabilities needs exactly one column of numbers; select one")]
    HistogramProbabilitiesNeedsColumn,
    #[error("a Pareto chart has its own right Y axis (the cumulative percent); use one column and no right axis")]
    ParetoNoRightAxis,
    #[error("a stacked histograms graph cannot have a right Y axis; use one Y axis or another template")]
    StackedHistogramsNoRightAxis,
    #[error("{0}")]
    Matrix(#[from] crate::matrix::MatrixError),
}

impl Project {
    /// The colour masked points are drawn in.
    pub fn mask_color_rgb(&self) -> crate::Color {
        let list = &crate::template::ORIGIN_COLOR_LIST;
        let (r, g, b) = list[usize::from(self.mask_color) % list.len()];
        crate::Color::rgb(r, g, b)
    }

    /// Column > Mask > Change Color: the next colour of Origin's list, back to red (1) after the
    /// 24th (index 23), so black is never chosen (Origin's rule for `@MC`, measured 2026-11-15).
    pub fn cycle_mask_color(&mut self) {
        self.mask_color = if self.mask_color > 22 { 1 } else { self.mask_color + 1 };
    }

    /// Whether masking is disabled (Column > Mask > Disable Masking); the menu then offers Enable
    /// Masking.
    pub fn masking_disabled(&self) -> bool {
        self.masking_off
    }

    /// Switches masking off or on for the whole project.
    pub fn set_masking_disabled(&mut self, disabled: bool) {
        self.masking_off = disabled;
        self.apply_mask_switch();
    }

    /// Gives every column the project's masking switch (columns made after the switch, by an import,
    /// Unstack or a new sheet, start with masking on). Called after each edit and on loading.
    pub fn apply_mask_switch(&mut self) {
        let disabled = self.masking_off;
        for w in &mut self.windows {
            if let Window::Workbook(b) = w {
                for c in b.sheets.iter_mut().flat_map(|s| &mut s.columns) {
                    c.mask_disabled = disabled;
                }
            }
        }
    }

    pub fn new() -> Self {
        Project {
            windows: Vec::new(),
            view_windows: ViewWindows::default(),
            root: Folder { name: "Project".into(), ..Folder::default() },
            window_places: Vec::new(),
            window_comments: Vec::new(),
            analysis_links: Vec::new(),
            page_setup: crate::page_setup::PageSetup::default(),
            mask_color: default_mask_color(),
            masking_off: false,
            hide_masked: false,
            view_modes: Vec::new(),
            plots_wait: false,
            favorites: Vec::new(),
            audit: None,
            results_log: Vec::new(),
            next_id: 1,
        }
    }

    /// The Comments of window `id` (Window Properties, T249); empty when it has none.
    pub fn window_comments(&self, id: WindowId) -> &str {
        self.window_comments.iter().find(|c| c.window == id).map_or("", |c| c.text.as_str())
    }

    /// Sets the Comments of window `id`; empty text removes them. A window the project does not hold
    /// is left alone. Returns whether anything changed.
    pub fn set_window_comments(&mut self, id: WindowId, text: &str) -> bool {
        if self.window(id).is_none() || self.window_comments(id) == text {
            return false;
        }
        self.window_comments.retain(|c| c.window != id);
        if !text.is_empty() {
            self.window_comments.push(WindowComment { window: id, text: text.to_string() });
        }
        true
    }

    /// Add Shortcut to Favorites (T130): true when the window was added (it exists and was not there yet).
    pub fn add_favorite(&mut self, id: WindowId) -> bool {
        if self.window(id).is_none() || self.favorites.contains(&id) {
            return false;
        }
        self.favorites.push(id);
        true
    }

    /// Removes a window's shortcut from Favorites; true when it was there.
    pub fn remove_favorite(&mut self, id: WindowId) -> bool {
        let before = self.favorites.len();
        self.favorites.retain(|w| *w != id);
        self.favorites.len() != before
    }

    /// The view mode of a graph window (Page View unless set).
    pub fn view_mode(&self, graph: WindowId) -> ViewMode {
        self.view_modes.iter().find(|(w, _)| *w == graph).map_or(ViewMode::Page, |(_, m)| *m)
    }

    /// Sets the view mode of a graph window; Page View, the default, is not stored.
    pub fn set_view_mode(&mut self, graph: WindowId, mode: ViewMode) {
        self.view_modes.retain(|(w, _)| *w != graph);
        if mode != ViewMode::Page {
            self.view_modes.push((graph, mode));
        }
    }

    pub(crate) fn fresh_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(crate) fn next_id(&self) -> u64 {
        self.next_id
    }

    /// Where new ids go on (see [`crate::Document`]). Never below an id that is in use.
    pub(crate) fn set_next_id(&mut self, id: u64) {
        self.next_id = id;
    }

    /// A fresh window identifier.
    pub fn new_window_id(&mut self) -> WindowId {
        WindowId(self.fresh_id())
    }

    pub fn new_column_id(&mut self) -> ColumnId {
        ColumnId(self.fresh_id())
    }

    /// Makes sure future identifiers do not collide with any identifier that
    /// is already in use. Call this after loading a project from a file.
    pub fn repair_ids(&mut self) {
        let mut max = 0;
        for w in &self.windows {
            max = max.max(w.id().0);
            if let Window::Workbook(b) = w {
                for s in &b.sheets {
                    for c in &s.columns {
                        max = max.max(c.id.0);
                    }
                }
            }
            if let Window::Matrix(m) = w {
                max = m.sheets.iter().fold(max, |max, s| max.max(s.data_id));
            }
        }
        self.next_id = self.next_id.max(max + 1);
    }

    /// Gives window `id` the short name `wanted`, cleaned by Origin's rule ([`clean_window_name`], for a
    /// graph [`clean_graph_name`]). Refused (with a message) when another window has the cleaned name, in
    /// any case. A graph name with nothing left becomes `A`, as Origin 2016's `win -r` (`###` gave `A`, T725). Column
    /// formulas that name the old window (`[Old]...`) are changed to the new name. Returns the name
    /// the window got.
    pub fn rename_window(&mut self, id: WindowId, wanted: &str) -> Result<String, String> {
        let window = self.window(id).ok_or_else(|| "no such window".to_string())?;
        let old = window.name().to_string();
        let new = match window {
            Window::Graph(_) => {
                Some(clean_graph_name(wanted)).filter(|n| !n.is_empty()).unwrap_or_else(|| "A".to_string())
            }
            _ => clean_window_name(wanted),
        };
        if self.windows.iter().any(|w| w.id() != id && w.name().eq_ignore_ascii_case(&new)) {
            return Err(format!("The name {new} is already used by another window."));
        }
        match self.windows.iter_mut().find(|w| w.id() == id) {
            Some(Window::Workbook(b)) => b.name = new.clone(),
            Some(Window::Graph(g)) => g.name = new.clone(),
            Some(Window::Notes(n)) => n.name = new.clone(),
            Some(Window::Layout(l)) => l.name = new.clone(),
            Some(Window::Matrix(m)) => m.name = new.clone(),
            None => {}
        }
        if old != new {
            for w in &mut self.windows {
                if let Window::Workbook(b) = w {
                    for c in b.sheets.iter_mut().flat_map(|s| &mut s.columns) {
                        if let Some(f) = &mut c.formula {
                            *f = replace_book_reference(f, &old, &new);
                        }
                    }
                }
            }
            // T637: cell formulas that name the book follow too.
            if matches!(self.window(id), Some(Window::Workbook(_))) {
                self.rename_book_in_cell_formulas(&old, &new);
            }
        }
        Ok(new)
    }

    /// A window name that is not in use: `prefix` followed by the smallest
    /// free number, for example `Book1`, `Graph3`.
    pub fn unique_name(&self, prefix: &str) -> String {
        (1..)
            .map(|n| format!("{prefix}{n}"))
            .find(|name| !self.windows.iter().any(|w| w.name().eq_ignore_ascii_case(name)))
            .expect("the name sequence is unbounded")
    }

    /// A free window name made from `wanted` (a file's name, for example): `wanted` cleaned by Origin's
    /// rule ([`clean_window_name`]), followed by the smallest free number when another window has it
    /// (Origin's File > Import > Image names books `gray`, `gray1`, `gray2`, measured).
    pub fn unique_name_from(&self, wanted: &str) -> String {
        let base = clean_window_name(wanted);
        let taken = |name: &str| self.windows.iter().any(|w| w.name().eq_ignore_ascii_case(name));
        if !taken(&base) {
            return base;
        }
        (1..).map(|n| format!("{base}{n}")).find(|name| !taken(name)).expect("the name sequence is unbounded")
    }

    // ----- windows -------------------------------------------------------

    pub fn window(&self, id: WindowId) -> Option<&Window> {
        self.windows.iter().find(|w| w.id() == id)
    }

    pub fn window_by_name(&self, name: &str) -> Option<&Window> {
        self.windows.iter().find(|w| w.name().eq_ignore_ascii_case(name))
    }

    pub fn remove_window(&mut self, id: WindowId) -> Option<Window> {
        let i = self.windows.iter().position(|w| w.id() == id)?;
        fn forget(f: &mut Folder, id: WindowId) {
            f.windows.retain(|w| *w != id);
            f.folders.iter_mut().for_each(|c| forget(c, id));
        }
        forget(&mut self.root, id);
        self.window_places.retain(|p| p.window != id);
        self.window_comments.retain(|c| c.window != id);
        self.favorites.retain(|w| *w != id);
        Some(self.windows.remove(i))
    }

    pub fn workbooks(&self) -> impl Iterator<Item = &Workbook> {
        self.windows.iter().filter_map(|w| match w {
            Window::Workbook(b) => Some(b),
            Window::Graph(_) | Window::Notes(_) | Window::Matrix(_) | Window::Layout(_) => None,
        })
    }

    pub fn graphs(&self) -> impl Iterator<Item = &Graph> {
        self.windows.iter().filter_map(|w| match w {
            Window::Graph(g) => Some(g),
            Window::Workbook(_) | Window::Notes(_) | Window::Matrix(_) | Window::Layout(_) => None,
        })
    }

    /// The named Master page used by another graph (T66).
    pub fn master_graph_for(&self, graph: &Graph) -> Option<&Graph> {
        if !graph.page.style.use_master_items {
            return None;
        }
        match self.window_by_name("Master")? {
            Window::Graph(master) if master.id != graph.id => Some(master),
            _ => None,
        }
    }

    /// The Notes windows (T154).
    pub fn notes(&self) -> impl Iterator<Item = &crate::notes_window::Notes> {
        self.windows.iter().filter_map(|w| match w {
            Window::Notes(n) => Some(n),
            _ => None,
        })
    }

    pub fn notes_window(&self, id: WindowId) -> Option<&crate::notes_window::Notes> {
        self.notes().find(|n| n.id == id)
    }

    pub fn notes_mut(&mut self, id: WindowId) -> Option<&mut crate::notes_window::Notes> {
        self.windows.iter_mut().find_map(|w| match w {
            Window::Notes(n) if n.id == id => Some(n),
            _ => None,
        })
    }

    /// Adds an empty layout page (`Layout1`, `Layout2`, ...) and returns its id (T237).
    pub fn add_layout(&mut self) -> WindowId {
        let id = WindowId(self.fresh_id());
        let page = crate::layout_page::LayoutPage::new(id, self.unique_name("Layout"));
        self.windows.push(Window::Layout(page));
        id
    }

    /// The layout pages (T237).
    pub fn layouts(&self) -> impl Iterator<Item = &crate::layout_page::LayoutPage> {
        self.windows.iter().filter_map(|w| match w {
            Window::Layout(l) => Some(l),
            _ => None,
        })
    }

    pub fn layout(&self, id: WindowId) -> Option<&crate::layout_page::LayoutPage> {
        self.layouts().find(|l| l.id == id)
    }

    pub fn layout_mut(&mut self, id: WindowId) -> Option<&mut crate::layout_page::LayoutPage> {
        self.windows.iter_mut().find_map(|w| match w {
            Window::Layout(l) if l.id == id => Some(l),
            _ => None,
        })
    }

    /// Adds an empty Notes window (`Notes1`, `Notes2`, ...) and returns its id (T154).
    pub fn add_notes(&mut self) -> WindowId {
        let id = WindowId(self.fresh_id());
        let notes = crate::notes_window::Notes::new(id, self.unique_name("Notes"));
        self.windows.push(Window::Notes(notes));
        id
    }

    pub fn workbook(&self, id: WindowId) -> Option<&Workbook> {
        self.workbooks().find(|b| b.id == id)
    }

    pub fn workbook_mut(&mut self, id: WindowId) -> Option<&mut Workbook> {
        self.windows.iter_mut().find_map(|w| match w {
            Window::Workbook(b) if b.id == id => Some(b),
            _ => None,
        })
    }

    /// Makes the sheet called `name` (any case, as Origin's sheet names) the active sheet of each of
    /// `books` that has one (Origin 2027's same sheet across the workbooks of a folder, T277); books
    /// without such a sheet are left as they are. Returns the books whose active sheet changed.
    pub fn activate_sheet_named(&mut self, books: &[WindowId], name: &str) -> Vec<WindowId> {
        let mut changed = Vec::new();
        for &id in books {
            if let Some(b) = self.workbook_mut(id)
                && let Some(i) = b.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(name))
                && b.active_sheet != i
            {
                b.active_sheet = i;
                changed.push(id);
            }
        }
        changed
    }

    pub fn graph(&self, id: WindowId) -> Option<&Graph> {
        self.graphs().find(|g| g.id == id)
    }

    pub fn graph_mut(&mut self, id: WindowId) -> Option<&mut Graph> {
        self.windows.iter_mut().find_map(|w| match w {
            Window::Graph(g) if g.id == id => Some(g),
            _ => None,
        })
    }

    pub fn matrix_books(&self) -> impl Iterator<Item = &MatrixBook> {
        self.windows.iter().filter_map(|w| match w {
            Window::Matrix(m) => Some(m),
            _ => None,
        })
    }

    pub fn matrix_book(&self, id: WindowId) -> Option<&MatrixBook> {
        self.matrix_books().find(|m| m.id == id)
    }

    pub fn matrix_book_mut(&mut self, id: WindowId) -> Option<&mut MatrixBook> {
        self.windows.iter_mut().find_map(|w| match w {
            Window::Matrix(m) if m.id == id => Some(m),
            _ => None,
        })
    }

    /// A fresh identifier for the numbers of a matrix sheet.
    pub fn new_matrix_data_id(&mut self) -> u64 {
        self.fresh_id()
    }

    /// Adds a matrix book with one sheet of Origin's default size (32 x 32 missing values).
    pub fn add_matrix_book(&mut self, long_name: &str) -> WindowId {
        let id = WindowId(self.fresh_id());
        let data_id = self.fresh_id();
        let mut book = MatrixBook::new(id, self.unique_name("MBook"), data_id);
        book.long_name = long_name.to_string();
        self.windows.push(Window::Matrix(book));
        id
    }

    /// Adds a matrix book that a conversion or an importer built from `sheets`. The book gets a
    /// fresh window id and name, and every sheet a fresh data id. An X or Y range that is not finite
    /// becomes the column or row numbers: the project file cannot hold it.
    pub fn adopt_matrix_book(&mut self, long_name: &str, mut sheets: Vec<MatrixSheet>) -> WindowId {
        let id = WindowId(self.fresh_id());
        for s in &mut sheets {
            s.mend_ranges();
            s.data_id = self.fresh_id();
        }
        let mut book = MatrixBook::new(id, self.unique_name("MBook"), 0);
        book.long_name = long_name.to_string();
        if !sheets.is_empty() {
            book.sheets = sheets;
        }
        self.windows.push(Window::Matrix(book));
        id
    }

    /// Adds an empty workbook (one empty sheet) and returns its id.
    pub fn add_workbook(&mut self, long_name: &str) -> WindowId {
        let id = WindowId(self.fresh_id());
        let mut book = Workbook::new(id, self.unique_name("Book"));
        book.long_name = long_name.to_string();
        self.windows.push(Window::Workbook(book));
        id
    }

    /// Adds a workbook that an importer built. The importer does not know
    /// which identifiers and names are free, so the workbook and all its
    /// columns get fresh ones here. Returns the new window id.
    pub fn adopt_workbook(&mut self, book: Workbook) -> WindowId {
        self.adopt_workbook_mapped(book).0
    }

    /// Like [`Project::adopt_workbook`], and also returns which new column id each old one got.
    pub(crate) fn adopt_workbook_mapped(&mut self, book: Workbook) -> (WindowId, HashMap<ColumnId, ColumnId>) {
        // The book comes from somewhere else: an id that names none of its columns names nothing here.
        self.adopt_workbook_keeping(book, false)
    }

    /// Adds `book` under new ids. With `outside`, what follows a column of another book of this project
    /// (a mirror, a link, a sparkline) goes on following it; see [`Project::renumber_columns`].
    fn adopt_workbook_keeping(&mut self, mut book: Workbook, outside: bool) -> (WindowId, HashMap<ColumnId, ColumnId>) {
        let id = WindowId(self.fresh_id());
        book.id = id;
        book.name = self.unique_name("Book");
        book.record_imported();
        let all = self.renumber_columns(&mut book.sheets, outside);
        // The book's named cells (T400) follow their columns.
        book.names.retain_mut(|n| {
            let (first, last) = (all.get(&n.column), n.last_column.map(|c| all.get(&c)));
            let (Some(&first), false) = (first, last == Some(None)) else { return false };
            n.column = first;
            n.last_column = last.flatten().copied();
            true
        });
        self.windows.push(Window::Workbook(book));
        (id, all)
    }

    /// Gives every column of `sheets`, copied together, a new id and returns which each old one got. All that
    /// stands on the sheets follows: formats, notes, what stands in cells, links and mirrors, also between the
    /// sheets. With `outside`, a link, sparkline or mirror whose source is not among `sheets` keeps it (the
    /// source is in this project); without, it ends.
    pub(crate) fn renumber_columns(&mut self, sheets: &mut [Worksheet], outside: bool) -> HashMap<ColumnId, ColumnId> {
        let mut all = HashMap::new();
        let renamed: Vec<HashMap<ColumnId, ColumnId>> = sheets
            .iter_mut()
            .map(|sheet| {
                let columns = sheet.columns.iter_mut();
                let renamed: HashMap<_, _> =
                    columns.map(|c| (std::mem::replace(&mut c.id, ColumnId(self.fresh_id())), c.id)).collect();
                all.extend(&renamed);
                renamed
            })
            .collect();
        for (sheet, own) in sheets.iter_mut().zip(&renamed) {
            // The sheet's own first: an importer's sheets may number their columns alike.
            let map = |c: ColumnId| own.get(&c).or_else(|| all.get(&c)).copied().or(outside.then_some(c));
            sheet.remap_cond_format_columns(&map);
            sheet.remap_note_columns(&map);
            sheet.remap_format_columns(&map);
            for c in &mut sheet.columns {
                c.mirror_of = c.mirror_of.and_then(map);
            }
        }
        all
    }

    /// Like [`Project::adopt_workbook`], but keeps the workbook's own short
    /// name when no other window uses it (a project imported from another
    /// program keeps its window names). A name that is taken or empty is
    /// replaced by a free `Book<n>` name.
    pub fn adopt_named_workbook(&mut self, book: Workbook) -> WindowId {
        let wanted = book.name.clone();
        let free = !wanted.is_empty() && !self.windows.iter().any(|w| w.name().eq_ignore_ascii_case(&wanted));
        let id = self.adopt_workbook(book);
        if free && let Some(b) = self.workbook_mut(id) {
            b.name = wanted;
        }
        id
    }

    /// Adds a graph that an importer built. It gets a fresh window id; its name is kept when no
    /// other window uses it and replaced by a free `Graph<n>` name otherwise.
    pub fn adopt_graph(&mut self, mut graph: Graph) -> WindowId {
        let id = WindowId(self.fresh_id());
        graph.id = id;
        let wanted = graph.name.clone();
        let free = !wanted.is_empty() && !self.windows.iter().any(|w| w.name().eq_ignore_ascii_case(&wanted));
        if !free {
            graph.name = self.unique_name("Graph");
        }
        self.windows.push(Window::Graph(graph));
        id
    }

    /// File > Append: brings every window of `other` into this project, in a new folder named
    /// `folder` that holds `other`'s folder tree. Window and column ids of `other` are moved past
    /// this project's ids (graphs keep plotting their own columns); window names that are taken
    /// here get free names, and the formulas of the appended workbooks follow the new names.
    /// `other`'s analysis results that recalculate are kept as plain values.
    /// Returns the new windows' ids and how many recalculation links were dropped.
    pub fn append(&mut self, other: Project, folder: &str) -> (Vec<WindowId>, usize) {
        self.append_into(other, Some(folder))
    }

    /// Opening a window file (File > Save Window As): like [`Project::append`], but the windows
    /// join this project's root folder and no folder is made (Origin adds a window to the active
    /// folder; Argos has no active folder yet). `other`'s folders are dropped.
    pub fn append_windows(&mut self, other: Project) -> (Vec<WindowId>, usize) {
        self.append_into(other, None)
    }

    fn append_into(&mut self, mut other: Project, folder: Option<&str>) -> (Vec<WindowId>, usize) {
        let shift = self.next_id;
        let w = |id: WindowId| WindowId(id.0 + shift);
        let c = |id: ColumnId| ColumnId(id.0 + shift);
        let dropped_links = other.analysis_links.len();
        // What the labels link to there, before books of this project can have the same names.
        let linked = other.label_link_columns().into_iter().map(|(text, id)| (text, c(id))).collect();
        let mut new_ids = Vec::new();
        for window in &mut other.windows {
            match window {
                Window::Workbook(book) => {
                    book.id = w(book.id);
                    for n in &mut book.names {
                        n.column = c(n.column);
                        n.last_column = n.last_column.map(c);
                    }
                    for sheet in &mut book.sheets {
                        for col in &mut sheet.columns {
                            col.id = c(col.id);
                            col.analysis = None;
                            col.mirror_of = col.mirror_of.map(c);
                        }
                        sheet.remap_cond_format_columns(&|id| Some(c(id)));
                        sheet.remap_note_columns(&|id| Some(c(id)));
                        sheet.remap_format_columns(&|id| Some(c(id)));
                        // A graph sheet (T190) follows its graph's new id.
                        sheet.graph_sheet = sheet.graph_sheet.map(w);
                        for g in &mut sheet.cell_graphs {
                            g.graph = w(g.graph);
                        }
                    }
                }
                Window::Graph(graph) => {
                    graph.id = w(graph.id);
                    graph.remap_columns(&c);
                    graph.remap_windows(&w);
                }
                Window::Notes(notes) => notes.id = w(notes.id),
                Window::Layout(l) => {
                    l.id = w(l.id);
                    l.remap_windows(&w);
                }
                Window::Matrix(m) => {
                    m.id = w(m.id);
                    // Data ids come from the same counter as window ids.
                    for s in &mut m.sheets {
                        s.data_id += shift;
                    }
                }
            }
        }
        fn shift_folder(f: &mut Folder, w: &dyn Fn(WindowId) -> WindowId) {
            for id in &mut f.windows {
                *id = w(*id);
            }
            for sub in &mut f.folders {
                shift_folder(sub, w);
            }
        }
        shift_folder(&mut other.root, &w);
        // What a window has beside itself comes with it: its comments and its view.
        self.window_comments
            .extend(other.window_comments.drain(..).map(|c| WindowComment { window: w(c.window), ..c }));
        self.view_modes.extend(other.view_modes.iter().map(|&(id, mode)| (w(id), mode)));
        self.next_id = shift + other.next_id;
        let first_new = self.windows.len();
        let mut renames: Vec<(String, String)> = Vec::new();
        for window in other.windows {
            let wanted = window.name().to_string();
            let taken = self.windows.iter().any(|x| x.name().eq_ignore_ascii_case(&wanted));
            let mut window = window;
            if taken {
                let prefix = match window {
                    Window::Graph(_) => "Graph",
                    Window::Notes(_) => "Notes",
                    Window::Layout(_) => "Layout",
                    Window::Workbook(_) => "Book",
                    Window::Matrix(_) => "MBook",
                };
                let name = self.unique_name(prefix);
                if matches!(window, Window::Workbook(_)) {
                    renames.push((wanted, name.clone()));
                }
                match &mut window {
                    Window::Workbook(b) => b.name = name,
                    Window::Graph(g) => g.name = name,
                    Window::Notes(n) => n.name = name,
                    Window::Layout(l) => l.name = name,
                    Window::Matrix(m) => m.name = name,
                }
            }
            new_ids.push(window.id());
            self.windows.push(window);
        }
        if !renames.is_empty() {
            for window in &mut self.windows[first_new..] {
                let Window::Workbook(book) = window else { continue };
                for sheet in &mut book.sheets {
                    let columns = sheet.columns.iter_mut().flat_map(|c| [&mut c.formula, &mut c.before_formula]);
                    let cells = sheet.cell_formulas.iter_mut().map(|f| &mut f.formula);
                    let filter = sheet.filter.iter_mut().map(|f| &mut f.condition);
                    for f in columns.flatten().chain(cells).chain(filter) {
                        *f = replace_book_references(f, &renames);
                    }
                }
            }
        }
        self.adopt_label_links(first_new, &linked);
        if let Some(folder) = folder {
            let mut sub = other.root;
            sub.name = folder.to_string();
            self.root.folders.push(sub);
        }
        (new_ids, dropped_links)
    }

    /// Window > Duplicate: a copy of a workbook or graph as a new window with a free name. A
    /// workbook's copy has its own columns (fresh ids; a copied analysis result is plain data, no
    /// longer linked to its source); a graph's copy plots the same columns. Returns the new id.
    pub fn duplicate_window(&mut self, id: WindowId) -> Option<WindowId> {
        match self.window(id)?.clone() {
            Window::Workbook(mut book) => {
                for col in book.sheets.iter_mut().flat_map(|s| s.columns.iter_mut()) {
                    col.analysis = None;
                }
                Some(self.adopt_workbook_keeping(book, true).0)
            }
            Window::Graph(graph) => Some(self.adopt_graph(graph)),
            Window::Notes(mut notes) => {
                notes.id = WindowId(self.fresh_id());
                notes.name = self.unique_name("Notes");
                let id = notes.id;
                self.windows.push(Window::Notes(notes));
                Some(id)
            }
            Window::Matrix(m) => Some(self.adopt_matrix_book(&m.long_name, m.sheets)),
            Window::Layout(mut l) => {
                l.id = WindowId(self.fresh_id());
                l.name = self.unique_name("Layout");
                let id = l.id;
                self.windows.push(Window::Layout(l));
                Some(id)
            }
        }
    }

    /// Adds an empty graph in the style of `template` and returns its id.
    pub fn add_graph(&mut self, template: Template) -> WindowId {
        let id = WindowId(self.fresh_id());
        let name = self.unique_name("Graph");
        self.windows.push(Window::Graph(template.new_graph(id, &name)));
        id
    }

    // ----- columns -------------------------------------------------------

    /// Appends a column to a sheet and returns its id.
    pub fn add_column(
        &mut self,
        book: WindowId,
        sheet: usize,
        designation: Designation,
        data: ColumnData,
    ) -> Result<ColumnId, ProjectError> {
        let id = ColumnId(self.fresh_id());
        let ws = self
            .workbook_mut(book)
            .ok_or(ProjectError::NoSuchWindow(book))?
            .sheets
            .get_mut(sheet)
            .ok_or(ProjectError::NoSuchLayer(sheet))?;
        let name = ws.next_short_name();
        ws.columns.push(Column::new(id, name, designation, data));
        Ok(id)
    }

    /// Finds a column anywhere in the project.
    pub fn column(&self, id: ColumnId) -> Option<&Column> {
        self.locate(id).map(|(_, _, c)| c)
    }

    /// Finds a column together with the workbook and sheet that hold it.
    pub fn locate(&self, id: ColumnId) -> Option<(&Workbook, &Worksheet, &Column)> {
        for b in self.workbooks() {
            for s in &b.sheets {
                if let Some(c) = s.column(id) {
                    return Some((b, s, c));
                }
            }
        }
        None
    }

    pub fn column_mut(&mut self, id: ColumnId) -> Option<&mut Column> {
        for w in &mut self.windows {
            if let Window::Workbook(b) = w {
                for s in &mut b.sheets {
                    if let Some(c) = s.column_mut(id) {
                        return Some(c);
                    }
                }
            }
        }
        None
    }

    /// The numbers of a numeric column, or `None` if the column does not
    /// exist or holds text.
    pub fn numeric(&self, id: ColumnId) -> Option<&[f64]> {
        self.column(id).and_then(Column::numeric)
    }

    // ----- plots ---------------------------------------------------------

    /// Adds a plot of column `y` to a layer of a graph. The X column and a
    /// Y-error column are found from the column designations of the sheet; a column with a
    /// sampling interval gets no X column, its plot uses the interval (as Origin's does).
    /// The plot takes the layer's default style and its next palette color.
    pub fn add_plot(&mut self, graph: WindowId, layer: usize, y: ColumnId) -> Result<(), ProjectError> {
        let (_, sheet, _) = self.locate(y).ok_or(ProjectError::NoSuchColumn(y))?;
        let index = sheet.column_index(y).expect("column is in this sheet");
        let x = if sheet.columns[index].sampling.is_some() { None } else { sheet.x_for(index).map(|c| c.id) };
        let y_error = sheet.y_error_for(index).map(|c| c.id);
        let x_error = sheet.x_error_for(index).map(|c| c.id);
        self.add_plot_xy(graph, layer, x, y, y_error)?;
        if let Some(p) = self.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)).and_then(|l| l.plots.last_mut()) {
            p.x_error = x_error;
        }
        Ok(())
    }

    /// The Z column that belongs to the Y column `y`: a Z column after it, before the next X or Y
    /// column.
    pub fn z_column_for(&self, y: ColumnId) -> Option<ColumnId> {
        let (_, sheet, _) = self.locate(y)?;
        let index = sheet.column_index(y)?;
        sheet
            .columns
            .iter()
            .skip(index + 1)
            .take_while(|c| !matches!(c.designation, Designation::X | Designation::Y))
            .find(|c| c.designation == Designation::Z)
            .map(|c| c.id)
    }

    /// The numeric column right after `c` in its sheet, if any (not an X column).
    pub fn next_numeric_column(&self, c: ColumnId) -> Option<ColumnId> {
        let (_, sheet, _) = self.locate(c)?;
        let next = sheet.columns.get(sheet.column_index(c)? + 1)?;
        (next.data.is_numeric() && next.designation != Designation::X).then_some(next.id)
    }

    /// The column that holds the third part of a ternary plot of the Y column `y`: its Z column,
    /// or, when the sheet has none, the numeric column right after it (a sheet of three plain
    /// columns X, Y, Y).
    pub fn ternary_z_for(&self, y: ColumnId) -> Option<ColumnId> {
        self.z_column_for(y).or_else(|| {
            let (_, sheet, _) = self.locate(y)?;
            let next = sheet.columns.get(sheet.column_index(y)? + 1)?;
            (next.data.is_numeric() && next.designation != Designation::X).then_some(next.id)
        })
    }

    /// Adds a plot with explicitly chosen X and error columns.
    pub fn add_plot_xy(
        &mut self,
        graph: WindowId,
        layer: usize,
        x: Option<ColumnId>,
        y: ColumnId,
        y_error: Option<ColumnId>,
    ) -> Result<(), ProjectError> {
        self.push_plot_xy(graph, layer, x, y, y_error)?.recolor_automatic();
        Ok(())
    }

    /// [`Project::add_plot_xy`] without giving the plots their colours, which takes one step per plot of the layer:
    /// a caller that adds thousands of plots does that once, on the layer this returns (T822).
    pub(crate) fn push_plot_xy(
        &mut self,
        graph: WindowId,
        layer: usize,
        x: Option<ColumnId>,
        y: ColumnId,
        y_error: Option<ColumnId>,
    ) -> Result<&mut crate::graph::Layer, ProjectError> {
        let violin = self
            .graph(graph)
            .and_then(|g| g.layers.get(layer))
            .map(|l| l.inherited_violin(self, y))
            .unwrap_or_default();
        let g = self.graph_mut(graph).ok_or(ProjectError::NoSuchWindow(graph))?;
        let l = g.layers.get_mut(layer).ok_or(ProjectError::NoSuchLayer(layer))?;
        l.plots.push(Plot {
            x,
            y,
            y_error,
            rows: None,
            kind: l.default_kind,
            line: l.default_line.clone(),
            symbol: l.default_symbol.clone(),
            label: None,
            visible: true,
            auto_color: true,
            group: None,
            x_error: None,
            y_base: None,
            error: ErrorStyle::default(),
            hist: Default::default(),
            ridge: Default::default(),
            hexbin: Default::default(),
            parallel: Default::default(),
            treemap: Default::default(),
            indexed: None,
            stat: None,
            sunburst: Default::default(),
            pie: Default::default(),
            sankey: Default::default(),
            size_from: None,
            color_from: None,
            decor: crate::graph::PlotDecor { violin, ..Default::default() },
        });
        Ok(l)
    }

    /// The legend text of a plot: its own label if set, otherwise the Y
    /// column's comments, long name or short name (the first that is not empty).
    pub fn plot_label(&self, plot: &Plot) -> String {
        if let Some(l) = &plot.label {
            return l.clone();
        }
        match self.column(plot.y) {
            Some(c) if !c.comments.is_empty() => c.comments.lines().next().unwrap_or_default().to_string(),
            Some(c) => c.display_name().to_string(),
            None => "(missing column)".to_string(),
        }
    }

    /// The plot as Origin's Plot Details tree names it (measured, graphing spec 18):
    /// `[Book1]Sheet1! A(X), B(Y) [1*:11*]`: the short names of the book, sheet and columns and the
    /// rows, where a star marks an end that follows the data; a set row range is shown without
    /// stars. An error column is listed as `C(yEr±)` (not measured).
    pub fn plot_data_name(&self, plot: &Plot) -> String {
        let Some((book, sheet, y)) = self.locate(plot.y) else {
            return self.plot_label(plot);
        };
        let mut cols = Vec::new();
        if let Some(x) = plot.x.and_then(|x| self.column(x)) {
            cols.push(format!("{}(X)", x.short_name));
        }
        cols.push(format!("{}(Y)", y.short_name));
        if let Some(e) = plot.y_error.and_then(|e| self.column(e)) {
            cols.push(format!("{}(yEr±)", e.short_name));
        }
        let rows = match plot.rows {
            Some((a, b)) => format!("[{}:{}]", a + 1, b),
            None => format!("[1*:{}*]", y.len()),
        };
        format!("[{}]{}! {} {rows}", book.name, sheet.name, cols.join(", "))
    }

    /// The Y columns a new graph of `template` should show for a sheet.
    ///
    /// That is every numeric Y column when they all share one unit. When the
    /// units differ, one Y axis cannot show them all, so only one group is
    /// plotted: the columns in mA if there are any (an imported CH Instruments
    /// file has the current in A and in mA plus, for current-vs-time files,
    /// the charge; figures use mA), otherwise the columns that share the unit
    /// of the first Y column.
    ///
    /// A double-Y graph is made for columns with different units, so for
    /// [`Template::DoubleY`] every numeric Y column is returned.
    pub fn default_plot_columns(&self, book: WindowId, sheet: usize, template: Template) -> Vec<ColumnId> {
        let Some(ws) = self.workbook(book).and_then(|b| b.sheets.get(sheet)) else {
            return Vec::new();
        };
        // The sample names of a Piper diagram are no composition column, also when typed into a new column (T389).
        let names = |c: &Column| template == Template::Piper && c.data.is_names();
        let ys: Vec<&Column> =
            ws.columns.iter().filter(|c| c.designation == Designation::Y && c.data.is_numeric() && !names(c)).collect();
        // A scatter matrix compares variables of any unit (T114).
        if template == Template::DoubleY || template == Template::ScatterMatrix || template.multi_y().is_some() {
            return ys.iter().map(|c| c.id).collect();
        }
        if matches!(
            template,
            Template::Ternary
                | Template::Scatter3d
                | Template::Trajectory3d
                | Template::Scatter3dError
                | Template::Bars3d
        ) || template.is_surface3d()
        {
            // The plots that have a third column; without a Z column the first Y column and the
            // column after it.
            let with_z: Vec<ColumnId> = ys.iter().map(|c| c.id).filter(|&y| self.z_column_for(y).is_some()).collect();
            if !with_z.is_empty() {
                return with_z;
            }
            return ys.iter().map(|c| c.id).find(|&y| self.ternary_z_for(y).is_some()).into_iter().collect();
        }
        let Some(first) = ys.first() else {
            return Vec::new();
        };
        let unit = if ys.iter().any(|c| c.units == "mA") { "mA" } else { first.units.as_str() };
        ys.iter().filter(|c| c.units == unit).map(|c| c.id).collect()
    }

    /// The columns a fit takes when none are named: those of `default_plot_columns`, without the
    /// "Fitted ..." and "Residual of ..." columns that earlier fits wrote (ADR 0006).
    pub fn default_fit_columns(&self, book: WindowId, sheet: usize) -> Vec<ColumnId> {
        let Some(ws) = self.workbook(book).and_then(|b| b.sheets.get(sheet)) else {
            return Vec::new();
        };
        let ys: Vec<&Column> = ws
            .columns
            .iter()
            .filter(|c| c.designation == Designation::Y && c.data.is_numeric() && !c.fit_result)
            .collect();
        let Some(first) = ys.first() else {
            return Vec::new();
        };
        let unit = if ys.iter().any(|c| c.units == "mA") { "mA" } else { first.units.as_str() };
        ys.iter().filter(|c| c.units == unit).map(|c| c.id).collect()
    }

    /// Creates a graph of `template` that plots the given Y columns in one
    /// layer, and returns its id. The graph's long name is taken from the
    /// workbook that holds the first column.
    ///
    /// For [`Template::DoubleY`] the columns alternate between the axes as in
    /// Origin's Double-Y command: the 1st, 3rd, 5th ... go on the left axis and
    /// the 2nd, 4th ... on the right axis.
    pub fn plot_columns(&mut self, template: Template, ys: &[ColumnId]) -> Result<WindowId, ProjectError> {
        if let Some(kind) = template.multi_y() {
            return self.plot_multi_y_template(kind, ys);
        }
        if template == Template::DoubleY {
            let left: Vec<ColumnId> = ys.iter().step_by(2).copied().collect();
            let right: Vec<ColumnId> = ys.iter().skip(1).step_by(2).copied().collect();
            return self.plot_columns_double_y(template, &left, &right);
        }
        for y in ys {
            self.column(*y).ok_or(ProjectError::NoSuchColumn(*y))?;
        }
        if template == Template::SplitViolin {
            return self.plot_split_violin(ys);
        }
        if template == Template::StackedHistograms {
            return self.plot_stacked_histograms(ys);
        }
        if matches!(template, Template::VectorXyam | Template::VectorXyxy) {
            return self.plot_vectors(template, ys);
        }
        if matches!(template, Template::Vector3dXyz | Template::Vector3dDelta) {
            let Some(&y) = ys.first() else {
                return Err(ProjectError::VectorColumns("a 3D vector plot needs a Y column"));
            };
            return self.plot_vectors_3d(template, y);
        }
        if matches!(template, Template::HighLowClose | Template::Candlestick | Template::OhlcBar | Template::OhlcVolume)
        {
            return self.plot_stock(template, ys);
        }
        if template.is_marginal() {
            return self.plot_marginal(template, ys);
        }
        // An X bar R chart of the first column in Origin's default subgroups of 3 (the app asks for the size).
        if template == Template::Piper {
            return self.plot_piper(ys);
        }
        if template == Template::Kde2d {
            return self.plot_kde2d(ys);
        }
        if matches!(template, Template::WindRoseBinned | Template::WindRoseRaw) {
            return self.plot_wind_rose(template, ys);
        }
        if template == Template::LineSeries {
            return self.plot_line_series(ys);
        }
        if template == Template::Zoom {
            return self.plot_zoom(ys);
        }
        if template == Template::TimeSeriesExplorer {
            return self.plot_time_series_explorer(ys);
        }
        if template == Template::QcXbarR {
            let y = *ys.first().ok_or(ProjectError::QcSubgroup(crate::qc::DEFAULT_GROUP))?;
            return self.plot_qc_xbar_r(y, crate::qc::DEFAULT_GROUP).map(|(_, g)| g);
        }
        if template == Template::ScatterMatrix {
            return self.plot_scatter_matrix(ys, &crate::scatter_matrix::ScatterMatrixOptions::default());
        }
        if template == Template::Lollipop && ys.len() < 2 {
            return Err(ProjectError::LollipopNeedsTwoColumns(ys.len()));
        }
        if template.is_parallel() {
            // The numeric columns are the axes; for a parallel index a column of text among them is the group
            // (else the first text column of the sheet), for a parallel plot the last axis colours the lines.
            let axes: Vec<ColumnId> = ys.iter().copied().filter(|y| self.numeric(*y).is_some()).collect();
            let group = ys.iter().copied().find(|y| self.numeric(*y).is_none());
            let color = if template == Template::ParallelIndex {
                Some(
                    group
                        .or_else(|| self.parallel_group_default(&axes))
                        .ok_or(ProjectError::ParallelIndexNeedsGroup)?,
                )
            } else {
                axes.last().copied()
            };
            return self.plot_parallel(template, &axes, color);
        }
        if template == Template::Treemap {
            // The category columns are the columns of text, in selection order (else those of the value column's
            // sheet); the value is the last numeric column.
            let mut categories: Vec<ColumnId> = ys.iter().copied().filter(|y| self.numeric(*y).is_none()).collect();
            // No numeric column: a nested frequency treemap, every row counts 1 (T392).
            let Some(value) = ys.iter().rev().copied().find(|y| self.numeric(*y).is_some()) else {
                let first = *categories.first().ok_or(ProjectError::TreemapNeedsValue)?;
                return self.plot_treemap(&categories, first);
            };
            if categories.is_empty() {
                categories = self.treemap_default_categories(value);
            }
            return self.plot_treemap(&categories, value);
        }
        if template == Template::IntervalPlot {
            return self.plot_interval(ys);
        }
        if template == Template::Pareto {
            let [y] = ys else { return Err(ProjectError::ParetoNeedsColumn) };
            return self.plot_pareto(*y);
        }
        if template == Template::HistogramProbabilities {
            let [y] = ys else { return Err(ProjectError::HistogramProbabilitiesNeedsColumn) };
            return self.plot_histogram_probabilities(*y);
        }
        if matches!(template, Template::GroupedColumns | Template::GroupedBox) {
            // The data is the one numeric column designated Y; every other given column is a group column.
            let is_data = |p: &Self, c: ColumnId| {
                p.numeric(c).is_some() && p.column(c).is_some_and(|c| c.designation == Designation::Y)
            };
            let data: Vec<ColumnId> = ys.iter().copied().filter(|c| is_data(self, *c)).collect();
            let [y] = data[..] else { return Err(ProjectError::IndexedNeedsData) };
            let groups: Vec<ColumnId> = ys.iter().copied().filter(|c| *c != y).collect();
            return self.plot_indexed(template, &groups, y);
        }
        if template == Template::Fishbone {
            return self.plot_fishbone(ys, crate::fishbone::DEFAULT_EFFECT);
        }
        if template == Template::UpSet {
            // The columns are the sets; one column stands for the flag columns of its sheet.
            let mut sets = ys.to_vec();
            if sets.len() < 2
                && let Some((_, sheet, _)) = ys.first().and_then(|y| self.locate(*y))
            {
                sets = flag_columns(sheet);
            }
            return self.plot_upset(&sets);
        }
        if matches!(template, Template::Network | Template::Chord) {
            // The first two columns of text are the ends of the edges; the last numeric one, if any, weighs them.
            let weight = ys.iter().rev().copied().find(|y| self.numeric(*y).is_some());
            let mut ends: Vec<ColumnId> = ys.iter().copied().filter(|y| self.numeric(*y).is_none()).collect();
            if ends.len() < 2
                && let Some(w) = weight
            {
                ends = self
                    .locate(w)
                    .map(|(_, sheet, _)| sheet.columns.iter().filter(|c| !c.data.is_numeric()).map(|c| c.id).collect())
                    .unwrap_or_default();
            }
            let [source, target, ..] = ends[..] else { return Err(ProjectError::NetworkColumns) };
            return self.plot_links(template, source, target, weight);
        }
        if template == Template::Alluvial {
            // The columns of text are the stages, in order; the last numeric one, if any, weights the rows.
            let value = ys.iter().rev().copied().find(|y| self.numeric(*y).is_some());
            let mut stages: Vec<ColumnId> = ys.iter().copied().filter(|y| self.numeric(*y).is_none()).collect();
            if stages.len() < 2
                && let Some(v) = value
            {
                stages = self
                    .locate(v)
                    .map(|(_, sheet, _)| sheet.columns.iter().filter(|c| !c.data.is_numeric()).map(|c| c.id).collect())
                    .unwrap_or_default();
            }
            return self.plot_alluvial(&stages, value);
        }
        if template == Template::Sankey {
            // The first two columns of text are the source and the target, the last numeric one the flow.
            let value =
                ys.iter().rev().copied().find(|y| self.numeric(*y).is_some()).ok_or(ProjectError::SankeyColumns)?;
            let mut names: Vec<ColumnId> = ys.iter().copied().filter(|y| self.numeric(*y).is_none()).collect();
            if names.len() < 2 {
                // None chosen: the text columns of the value column's sheet.
                names = self
                    .locate(value)
                    .map(|(_, sheet, _)| sheet.columns.iter().filter(|c| !c.data.is_numeric()).map(|c| c.id).collect())
                    .unwrap_or_default();
            }
            let [source, target, ..] = names[..] else { return Err(ProjectError::SankeyColumns) };
            return self.plot_sankey(source, target, value);
        }
        if template == Template::Sunburst {
            // Like the treemap: the columns of text are the rings, in selection order (else those of the value
            // column's sheet); the value is the last numeric column.
            let mut categories: Vec<ColumnId> = ys.iter().copied().filter(|y| self.numeric(*y).is_none()).collect();
            // No numeric column: a nested frequency doughnut, every row counts 1 (T392).
            let Some(value) = ys.iter().rev().copied().find(|y| self.numeric(*y).is_some()) else {
                let first = *categories.first().ok_or(ProjectError::SunburstNeedsValue)?;
                return self.plot_sunburst(&categories, first);
            };
            if categories.is_empty() {
                categories = self.treemap_default_categories(value);
            }
            return self.plot_sunburst(&categories, value);
        }
        // One hexbin plot per layer: the colour scale and the hexagons of a second plot would cover the first's.
        let ys = if template == Template::Hexbin { &ys[..ys.len().min(1)] } else { ys };
        let long_name = ys.first().and_then(|y| self.locate(*y)).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(template);
        if matches!(template, Template::FloatingColumn | Template::FloatingBar) {
            // Origin chains the columns: each plot is a bar from the column before it to its own
            // column, which names it (measured: B, C, D, E gave the bars B-C, C-D and D-E).
            for pair in ys.windows(2) {
                self.add_plot(graph, 0, pair[1])?;
                if let Some(p) = self.graph_mut(graph).and_then(|g| g.layers[0].plots.last_mut()) {
                    p.y_base = Some(pair[0]);
                }
            }
        } else if template == Template::FillArea {
            // Columns go in pairs: the first of a pair is the lower edge of the filled area, the
            // second the upper edge (and names the plot, as in Origin). A last odd column is left
            // out.
            for pair in ys.as_chunks::<2>().0 {
                self.add_plot(graph, 0, pair[1])?;
                if let Some(p) = self.graph_mut(graph).and_then(|g| g.layers[0].plots.last_mut()) {
                    p.y_base = Some(pair[0]);
                }
            }
        } else {
            for y in ys {
                self.add_plot(graph, 0, *y)?;
                // Bubble and colour mapped plots take their third variable from the Z column.
                let z = self.z_column_for(*y);
                let xyz = matches!(
                    template,
                    Template::Ternary
                        | Template::Scatter3d
                        | Template::Trajectory3d
                        | Template::Scatter3dError
                        | Template::Bars3d
                ) || template.is_surface3d();
                let ternary_z = if xyz { self.ternary_z_for(*y) } else { None };
                // 3D Scatter + Error Bar (T156): the numeric column after Z holds the Z errors.
                let z_error = (template == Template::Scatter3dError)
                    .then(|| ternary_z.and_then(|z| self.next_numeric_column(z)))
                    .flatten();
                // 3D Ternary Colormap Surface (T173): the numeric column after Z is the height.
                let height = (template == Template::TernarySurface3d)
                    .then(|| ternary_z.and_then(|z| self.next_numeric_column(z)))
                    .flatten();
                let z_name = ternary_z.and_then(|z| self.column(z)).map(|c| c.display_name().to_string());
                let (size, color) = match template {
                    Template::Bubble => (true, false),
                    Template::ColorMapped => (false, true),
                    Template::BubbleColorMapped => (true, true),
                    _ => (false, false),
                };
                if let Some(p) = self.graph_mut(graph).and_then(|g| g.layers[0].plots.last_mut()) {
                    p.size_from = z.filter(|_| size);
                    p.color_from = z.filter(|_| color);
                    if template == Template::Ternary {
                        // The Z column of a ternary plot, the third part of each row; Origin's
                        // legend names the plot after it (measured).
                        p.size_from = ternary_z;
                        p.label = z_name;
                    } else if xyz {
                        // The Z column of a 3D plot (T155), and its Z errors (T156).
                        p.size_from = ternary_z;
                        if z_error.is_some() {
                            p.y_error = z_error;
                        }
                        if height.is_some() {
                            p.color_from = height;
                        }
                    }
                }
            }
        }
        if template == Template::Lollipop {
            self.make_lollipop(graph, ys);
        }
        // Origin's radar steps the symbol shape through the plots (black square, red circle; graphing 14.19, T739):
        // the template sets the increment, applied here once the plots are in.
        if template == Template::Radar
            && let Some(g) = self.graph_mut(graph)
        {
            for l in &mut g.layers {
                l.apply_group_increments();
            }
        }
        // Origin's DROPLINE and ColumnLabel templates (graphing 18.12): the scatter with vertical drop lines,
        // the column plot with its values written above.
        if matches!(template, Template::VerticalDropLine | Template::ColumnLabel)
            && let Some(g) = self.graph_mut(graph)
        {
            if template == Template::VerticalDropLine {
                // DROPLINE steps the symbol shape through the group (square, circle, ...), the plain
                // scatter does not (both measured).
                for l in &mut g.layers {
                    l.group_style.symbol_type = crate::graph::Increment::ByOne;
                    l.apply_group_increments();
                }
            }
            for p in g.layers.iter_mut().flat_map(|l| l.plots.iter_mut()) {
                if template == Template::VerticalDropLine {
                    p.decor.drop.vertical.on = true;
                } else {
                    p.decor.labels.enable = true;
                    p.decor.labels.position = crate::graph::LabelPosition::Above;
                }
            }
        }
        if let Some(g) = self.graph_mut(graph) {
            // A new graph has no colors chosen by the user, so spread the palette over all plots.
            if let Some(l) = g.layers.first_mut() {
                l.apply_palette();
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// The category columns of a treemap of `value` when none are named: every column of text of its sheet, in
    /// sheet order.
    pub fn treemap_default_categories(&self, value: ColumnId) -> Vec<ColumnId> {
        let Some((_, sheet, _)) = self.locate(value) else { return Vec::new() };
        sheet.columns.iter().filter(|c| !c.data.is_numeric() && c.id != value).map(|c| c.id).collect()
    }

    /// Creates a treemap of `value` (a numeric column; the areas) nested by the `categories` columns (the first
    /// the top level) and returns its id. One plot, the value column's; the categories live in its style.
    pub fn plot_treemap(&mut self, categories: &[ColumnId], value: ColumnId) -> Result<WindowId, ProjectError> {
        for c in categories.iter().chain([&value]) {
            self.column(*c).ok_or(ProjectError::NoSuchColumn(*c))?;
        }
        // A value column of text counts the rows (nested frequencies, T392); it must then be a category.
        let counted = self.numeric(value).is_none();
        if counted && !categories.contains(&value) {
            return Err(ProjectError::TreemapNeedsValue);
        }
        let mut cats: Vec<ColumnId> = Vec::new();
        for c in categories {
            if (counted || *c != value) && !cats.contains(c) {
                cats.push(*c);
            }
        }
        if cats.is_empty() {
            return Err(ProjectError::TreemapNeedsCategory);
        }
        let long_name = self.locate(value).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(Template::Treemap);
        self.add_plot(graph, 0, value)?;
        if let Some(g) = self.graph_mut(graph) {
            if let Some(l) = g.layers.first_mut() {
                l.apply_palette();
                for p in &mut l.plots {
                    p.treemap.categories = cats.clone();
                }
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// Creates an interval plot ([`Template::IntervalPlot`], T83): one plot per numeric column in `ys`, each the
    /// mean of its column at the next position 1, 2, ... with a 95 % confidence interval as error bar.
    pub fn plot_interval(&mut self, ys: &[ColumnId]) -> Result<WindowId, ProjectError> {
        for y in ys {
            self.column(*y).ok_or(ProjectError::NoSuchColumn(*y))?;
        }
        if ys.is_empty() || ys.iter().any(|y| self.numeric(*y).is_none()) {
            return Err(ProjectError::IntervalNeedsData);
        }
        let long_name = self.locate(ys[0]).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(Template::IntervalPlot);
        for y in ys {
            if let Err(e) = self.add_plot(graph, 0, *y) {
                let _ = self.remove_window(graph);
                return Err(e);
            }
            if let Some(p) = self.graph_mut(graph).and_then(|g| g.layers[0].plots.last_mut()) {
                p.x = None;
                p.y_error = None;
                p.x_error = None;
                p.stat = Some(StatPlot::Interval { error: IntervalError::Ci, level: 95.0 });
            }
        }
        if let Some(g) = self.graph_mut(graph) {
            g.layers[0].apply_palette();
            // Origin 2016's Y title (measured, T316).
            g.layers[0].y_axis.title = Some("Range".to_string());
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// Creates Plot > Statistics > Histogram + Probabilities ([`Template::HistogramProbabilities`], T85) of
    /// column `y`: its histogram in layer 1 (Y titled "Counts", as Origin), and in a right-Y layer linked to
    /// it, fixed to 0 - 100, the cumulative percent of the same bins as a blue step line.
    pub fn plot_histogram_probabilities(&mut self, y: ColumnId) -> Result<WindowId, ProjectError> {
        if self.numeric(y).is_none() {
            return Err(ProjectError::HistogramProbabilitiesNeedsColumn);
        }
        let long_name = self.locate(y).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(Template::HistogramProbabilities);
        let right = self.add_right_y_layer(graph, 0)?;
        for layer in [0, right] {
            if let Err(e) = self.add_plot(graph, layer, y) {
                let _ = self.remove_window(graph);
                return Err(e);
            }
        }
        if let Some(g) = self.graph_mut(graph) {
            g.layers[0].apply_palette();
            g.layers[0].y_axis.title = Some("Counts".to_string());
            let l = &mut g.layers[right];
            let cumulative_label = "Cumulative Percent";
            if let Some(p) = l.plots.last_mut() {
                p.x = None;
                p.y_error = None;
                p.x_error = None;
                p.kind = crate::graph::PlotKind::Line;
                p.stat = Some(StatPlot::HistogramCumulative);
                p.label = Some(cumulative_label.to_string());
                p.auto_color = false;
                p.line.color = crate::color::Color::rgb(0, 0, 255);
                p.line.connect = crate::graph::Connect::StepVertical;
            }
            l.y_axis.title = Some(cumulative_label.to_string());
            l.y_axis.min = Some(0.0);
            l.y_axis.max = Some(100.0);
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// Creates a Pareto chart ([`Template::Pareto`], T83) of the cells of column `y` (text or numbers): columns of
    /// the count of each distinct value, most frequent first, in the left layer, and the cumulative percent as a
    /// line with symbols in a right-axis layer. As Origin 2016 draws it (measured, T316): red bars with a black
    /// outline under "Count" from 0 to 1.1 times the total; the cumulative percent a blue line with blue squares
    /// at the bar centres, each labelled with its value, on a right axis "Cumulative Frequency" from 0 to 110
    /// with a tick every 20 labelled in percent, so that 100 % stands level with the total count; no X title.
    pub fn plot_pareto(&mut self, y: ColumnId) -> Result<WindowId, ProjectError> {
        let column = self.column(y).ok_or(ProjectError::NoSuchColumn(y))?;
        if crate::indexed::levels(column).is_empty() {
            return Err(ProjectError::ParetoNeedsColumn);
        }
        let total: usize = crate::indexed::counts_descending(column).iter().map(|(_, n)| *n).sum();
        let long_name = self.locate(y).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(Template::Pareto);
        let right = self.add_right_y_layer(graph, 0)?;
        for layer in [0, right] {
            if let Err(e) = self.add_plot(graph, layer, y) {
                let _ = self.remove_window(graph);
                return Err(e);
            }
            if let Some(g) = self.graph_mut(graph) {
                let l = &mut g.layers[layer];
                if let Some(p) = l.plots.last_mut() {
                    p.x = None;
                    p.y_error = None;
                    p.x_error = None;
                    p.stat = Some(if layer == 0 { StatPlot::Pareto } else { StatPlot::ParetoCumulative });
                    p.label = Some(if layer == 0 { "Count" } else { "Cumulative Frequency" }.to_string());
                    if layer != 0 {
                        p.kind = crate::graph::PlotKind::LineSymbol;
                    }
                }
                l.y_axis.title = Some(if layer == 0 { "Count" } else { "Cumulative Frequency" }.to_string());
                l.y_axis.min = Some(0.0);
                if layer == 0 {
                    l.y_axis.max = Some(1.1 * total as f64);
                    l.x_axis.show_title = false;
                } else {
                    l.y_axis.max = Some(110.0);
                    l.y_axis.major_step = Some(20.0);
                    l.y_axis.tick_suffix = "%".to_string();
                }
            }
        }
        if let Some(g) = self.graph_mut(graph) {
            style_pareto(g, right);
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// Plot > Statistics > Pareto with a category column and a count column selected (Origin 2016's Pareto Chart -
    /// Binned Data, measured by T319): the categories sorted by count, most first (equal counts in their order in
    /// the sheet), written to a new sheet "ParetoBinN" of the categories' book with the columns Data, Count and
    /// Cumulative Frequency (their comments the category column's name), and drawn from it as the raw-data Pareto
    /// chart is. Rows without a category or a count are left out (Argos's choice).
    pub fn plot_pareto_binned(&mut self, data: ColumnId, counts: ColumnId) -> Result<WindowId, ProjectError> {
        self.plot_pareto_binned_with(data, counts, None)
    }

    /// [`Project::plot_pareto_binned`] with Origin's Combine Smaller Values (T319): with `combine` set, the smaller
    /// categories become one last bar "Other" (see [`combine_smaller`]). Refused before any sheet is made when the
    /// threshold is not a number of 0 or more, or when By Percent has counts that do not add up to more than 0.
    pub fn plot_pareto_binned_with(
        &mut self,
        data: ColumnId,
        counts: ColumnId,
        combine: Option<ParetoCombine>,
    ) -> Result<WindowId, ProjectError> {
        let dcol = self.column(data).ok_or(ProjectError::NoSuchColumn(data))?;
        let values = self.numeric(counts).ok_or(ProjectError::ParetoNeedsColumn)?.to_vec();
        let source = dcol.display_name().to_string();
        let mut rows: Vec<(String, f64)> = (0..dcol.data.len().min(values.len()))
            .filter_map(|r| {
                let v = values[r];
                crate::indexed::level_text(dcol, r).filter(|_| v.is_finite()).map(|t| (t, v))
            })
            .collect();
        if rows.is_empty() {
            return Err(ProjectError::ParetoNeedsColumn);
        }
        rows.sort_by(|a, b| b.1.total_cmp(&a.1));
        let total: f64 = rows.iter().map(|r| r.1).sum();
        if let Some(mode) = combine {
            let (value, percent) = match mode {
                ParetoCombine::Percent(p) => (p, true),
                ParetoCombine::Count(c) => (c, false),
            };
            if !(value.is_finite() && value >= 0.0) {
                return Err(ProjectError::ParetoCombineValue);
            }
            if percent && total.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                return Err(ProjectError::ParetoCombineTotal);
            }
        }
        let rows = match combine {
            Some(mode) => combine_smaller(rows, mode, total),
            None => rows,
        };
        let mut running = 0.0;
        let cumulative: Vec<f64> = rows
            .iter()
            .map(|r| {
                running += r.1;
                100.0 * running / total
            })
            .collect();
        let (book, long_name) =
            self.locate(data).map(|(b, _, _)| (b.id, b.title_for_graph())).ok_or(ProjectError::NoSuchColumn(data))?;
        let wb = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let name = (1..)
            .map(|k| format!("ParetoBin{k}"))
            .find(|n| !wb.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n)))
            .expect("unbounded");
        wb.sheets.push(crate::worksheet::Worksheet::new(&name));
        let sheet = wb.sheets.len() - 1;
        let labels: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
        let x = self.add_column(book, sheet, Designation::X, ColumnData::text(labels))?;
        let y =
            self.add_column(book, sheet, Designation::Y, ColumnData::numeric(rows.iter().map(|r| r.1).collect()))?;
        let cum = self.add_column(book, sheet, Designation::Y, ColumnData::numeric(cumulative))?;
        for (id, long) in [(x, "Data"), (y, "Count"), (cum, "Cumulative Frequency")] {
            if let Some(c) = self.column_mut(id) {
                c.long_name = long.to_string();
                c.comments = source.clone();
            }
        }
        let graph = self.add_graph(Template::Pareto);
        let right = self.add_right_y_layer(graph, 0)?;
        self.add_plot_xy(graph, 0, Some(x), y, None)?;
        self.add_plot_xy(graph, right, Some(x), cum, None)?;
        if let Some(g) = self.graph_mut(graph) {
            for (layer, title) in [(0, "Count"), (right, "Cumulative Frequency")] {
                let l = &mut g.layers[layer];
                if let Some(p) = l.plots.last_mut() {
                    p.kind =
                        if layer == 0 { crate::graph::PlotKind::Column } else { crate::graph::PlotKind::LineSymbol };
                    p.label = Some(title.to_string());
                }
                l.y_axis.title = Some(title.to_string());
                l.y_axis.min = Some(0.0);
                if layer == 0 {
                    l.y_axis.max = Some(1.1 * total);
                    l.x_axis.show_title = false;
                } else {
                    l.y_axis.max = Some(110.0);
                    l.y_axis.major_step = Some(20.0);
                    l.y_axis.tick_suffix = "%".to_string();
                }
            }
            style_pareto(g, right);
            g.long_name = long_name;
        }
        Ok(graph)
    }

    /// Creates a grouped column plot ([`Template::GroupedColumns`]) or grouped box chart ([`Template::GroupedBox`])
    /// of indexed data (T76): the rows of the numeric column `y` are split by the levels of one or two `groups`
    /// columns. One group column gives one plot; with two, there is one plot per sorted level of the second, named
    /// after the level, so the legend lists the subgroups and the first column's levels are on the X axis.
    pub fn plot_indexed(
        &mut self,
        template: Template,
        groups: &[ColumnId],
        y: ColumnId,
    ) -> Result<WindowId, ProjectError> {
        for c in groups.iter().chain([&y]) {
            self.column(*c).ok_or(ProjectError::NoSuchColumn(*c))?;
        }
        if self.numeric(y).is_none() {
            return Err(ProjectError::IndexedNeedsData);
        }
        let mut cols: Vec<ColumnId> = Vec::new();
        for c in groups {
            if *c != y && !cols.contains(c) {
                cols.push(*c);
            }
        }
        match cols.len() {
            0 => return Err(ProjectError::IndexedNeedsGroup),
            1 | 2 => {}
            n => return Err(ProjectError::IndexedTooManyGroups(n)),
        }
        // One plot for the whole data, or one per level of the second group column.
        let subsets: Vec<Option<(ColumnId, String)>> = match cols.get(1) {
            None => vec![None],
            Some(second) => {
                let levels = self.column(*second).map(crate::indexed::levels).unwrap_or_default();
                levels.into_iter().map(|l| Some((*second, l))).collect()
            }
        };
        if subsets.is_empty()
            || cols.first().and_then(|c| self.column(*c)).is_none_or(|c| crate::indexed::levels(c).is_empty())
        {
            return Err(ProjectError::IndexedNeedsGroup);
        }
        let long_name = self.locate(y).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(template);
        for subset in subsets {
            if let Err(e) = self.add_plot(graph, 0, y) {
                let _ = self.remove_window(graph);
                return Err(e);
            }
            if let Some(p) = self.graph_mut(graph).and_then(|g| g.layers[0].plots.last_mut()) {
                // The categories are the group levels, not an X column; error columns do not apply.
                p.x = None;
                p.y_error = None;
                p.x_error = None;
                p.label = subset.as_ref().map(|(_, l)| l.clone());
                p.indexed = Some(Indexed { group: cols[0], subset, error: IndexedError::None });
            }
        }
        if let Some(g) = self.graph_mut(graph) {
            if let Some(l) = g.layers.first_mut() {
                l.apply_palette();
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// Creates a sunburst plot of `value` (a numeric column; the angles) with a ring per `categories` column (the
    /// first innermost) and returns its id. One plot, the value column's; the categories live in its style.
    /// A Sankey diagram (T379): the flows of `value` from the nodes named in `source` to those named in `target`.
    pub fn plot_sankey(
        &mut self,
        source: ColumnId,
        target: ColumnId,
        value: ColumnId,
    ) -> Result<WindowId, ProjectError> {
        for c in [source, target, value] {
            self.column(c).ok_or(ProjectError::NoSuchColumn(c))?;
        }
        if self.numeric(value).is_none() || source == target {
            return Err(ProjectError::SankeyColumns);
        }
        let long_name = self.locate(value).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(Template::Sankey);
        self.add_plot(graph, 0, value)?;
        if let Some(g) = self.graph_mut(graph) {
            if let Some(l) = g.layers.first_mut() {
                for p in &mut l.plots {
                    p.sankey.source = Some(source);
                    p.sankey.target = Some(target);
                }
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// An alluvial diagram (T381): the rows flow through their cells of `stages`, left to right, weighted by
    /// `value` or, without one, counted (the plot's Y column is then the first stage, which is not numeric).
    pub fn plot_alluvial(&mut self, stages: &[ColumnId], value: Option<ColumnId>) -> Result<WindowId, ProjectError> {
        for c in stages.iter().chain(value.as_ref()) {
            self.column(*c).ok_or(ProjectError::NoSuchColumn(*c))?;
        }
        if stages.len() < 2 {
            return Err(ProjectError::AlluvialColumns);
        }
        let y = value.unwrap_or(stages[0]);
        let long_name = self.locate(y).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(Template::Alluvial);
        self.add_plot(graph, 0, y)?;
        if let Some(g) = self.graph_mut(graph) {
            if let Some(l) = g.layers.first_mut() {
                for p in &mut l.plots {
                    p.sankey.stages = stages.to_vec();
                }
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// A network plot (T383): an edge per row between the nodes named in `source` and `target`, weighted by
    /// `weight` or, without one, counted (the plot's Y column is then `source`, which is not numeric).
    pub fn plot_network(
        &mut self,
        source: ColumnId,
        target: ColumnId,
        weight: Option<ColumnId>,
    ) -> Result<WindowId, ProjectError> {
        self.plot_links(Template::Network, source, target, weight)
    }

    /// A chord diagram (T402): a flow per row from the node named in `source` to the one in `target`, weighted by
    /// `weight` or, without one, counted (the plot's Y column is then `source`, which is not numeric).
    pub fn plot_chord(
        &mut self,
        source: ColumnId,
        target: ColumnId,
        weight: Option<ColumnId>,
    ) -> Result<WindowId, ProjectError> {
        self.plot_links(Template::Chord, source, target, weight)
    }

    /// A chord diagram from a flow matrix (T506): row `r` of `labels` names a source, each column of `flows` a target
    /// (its long name, else its short name), and the cell the flow from that source to that target; a missing, zero
    /// or negative cell is no flow. The flows are written to a new sheet `ChordFlows` of the book (Source, Target,
    /// Weight), which the diagram plots.
    pub fn plot_chord_matrix(&mut self, labels: ColumnId, flows: &[ColumnId]) -> Result<WindowId, ProjectError> {
        let (book, lab) = {
            let (b, _, c) = self.locate(labels).ok_or(ProjectError::NoSuchColumn(labels))?;
            let lab: Vec<String> = (0..c.len()).map(|r| c.cell_text(r).trim().to_string()).collect();
            (b.id, lab)
        };
        if flows.len() < 2 {
            return Err(ProjectError::ChordMatrixColumns);
        }
        let (mut sources, mut targets, mut weights) = (Vec::new(), Vec::new(), Vec::new());
        for f in flows {
            let c = self.column(*f).ok_or(ProjectError::NoSuchColumn(*f))?;
            let name = c.display_name().to_string();
            let v = self.numeric(*f).ok_or(ProjectError::ChordMatrixColumns)?.to_vec();
            for (r, w) in v.iter().enumerate() {
                let Some(from) = lab.get(r).filter(|s| !s.is_empty()) else { continue };
                if w.is_finite() && *w > 0.0 {
                    sources.push(from.clone());
                    targets.push(name.clone());
                    weights.push(*w);
                }
            }
        }
        if weights.is_empty() {
            return Err(ProjectError::ChordMatrixColumns);
        }
        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let name = crate::analysis::free_sheet_name(&b.sheets, "ChordFlows");
        b.sheets.push(crate::worksheet::Worksheet::new(&name));
        let sheet = b.sheets.len() - 1;
        let s = self.add_column(book, sheet, Designation::Y, ColumnData::text(sources))?;
        let t = self.add_column(book, sheet, Designation::Y, ColumnData::text(targets))?;
        let w = self.add_column(book, sheet, Designation::Y, ColumnData::numeric(weights))?;
        for (id, long) in [(s, "Source"), (t, "Target"), (w, "Weight")] {
            if let Some(c) = self.column_mut(id) {
                c.long_name = long.to_string();
            }
        }
        self.plot_chord(s, t, Some(w))
    }

    /// An UpSet plot (T403) of the set columns `sets` (two or more): a row is in a set when its cell holds a
    /// number other than 0 or text other than empty, 0, false or no; when the columns list their members
    /// ([`are_set_lists`]), each distinct name is an item. The plot's Y column is the first set.
    pub fn plot_upset(&mut self, sets: &[ColumnId]) -> Result<WindowId, ProjectError> {
        for c in sets {
            self.column(*c).ok_or(ProjectError::NoSuchColumn(*c))?;
        }
        let mut unique: Vec<ColumnId> = Vec::new();
        for c in sets {
            if !unique.contains(c) {
                unique.push(*c);
            }
        }
        if unique.len() < 2 {
            return Err(ProjectError::UpSetColumns);
        }
        let cols: Vec<&Column> = unique.iter().filter_map(|c| self.column(*c)).collect();
        let lists = are_set_lists(&cols);
        let long_name = self.locate(unique[0]).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(Template::UpSet);
        self.add_plot(graph, 0, unique[0])?;
        if let Some(g) = self.graph_mut(graph) {
            if let Some(l) = g.layers.first_mut() {
                for p in &mut l.plots {
                    p.sankey.stages = unique.clone();
                    p.sankey.upset_axes = true;
                    p.sankey.upset_lists = lists;
                }
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// A network plot or a chord diagram of the rows of `source` and `target`.
    fn plot_links(
        &mut self,
        template: Template,
        source: ColumnId,
        target: ColumnId,
        weight: Option<ColumnId>,
    ) -> Result<WindowId, ProjectError> {
        for c in [source, target].iter().chain(weight.as_ref()) {
            self.column(*c).ok_or(ProjectError::NoSuchColumn(*c))?;
        }
        if source == target {
            return Err(ProjectError::NetworkColumns);
        }
        let y = weight.unwrap_or(source);
        let long_name = self.locate(y).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(template);
        self.add_plot(graph, 0, y)?;
        if let Some(g) = self.graph_mut(graph) {
            if let Some(l) = g.layers.first_mut() {
                for p in &mut l.plots {
                    p.sankey.source = Some(source);
                    p.sankey.target = Some(target);
                }
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    pub fn plot_sunburst(&mut self, categories: &[ColumnId], value: ColumnId) -> Result<WindowId, ProjectError> {
        for c in categories.iter().chain([&value]) {
            self.column(*c).ok_or(ProjectError::NoSuchColumn(*c))?;
        }
        // A value column of text counts the rows (nested frequencies, T392); it must then be a category.
        let counted = self.numeric(value).is_none();
        if counted && !categories.contains(&value) {
            return Err(ProjectError::SunburstNeedsValue);
        }
        let mut cats: Vec<ColumnId> = Vec::new();
        for c in categories {
            if (counted || *c != value) && !cats.contains(c) {
                cats.push(*c);
            }
        }
        if cats.is_empty() {
            return Err(ProjectError::SunburstNeedsCategory);
        }
        let long_name = self.locate(value).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(Template::Sunburst);
        self.add_plot(graph, 0, value)?;
        if let Some(g) = self.graph_mut(graph) {
            if let Some(l) = g.layers.first_mut() {
                l.apply_palette();
                for p in &mut l.plots {
                    p.sunburst.categories = cats.clone();
                }
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// The column that groups the rows of a parallel index when none is named: the first column of the axes' sheet
    /// that is set as Group and holds text, else the first one that holds text (never one of the axes).
    pub fn parallel_group_default(&self, axes: &[ColumnId]) -> Option<ColumnId> {
        let (_, sheet, _) = self.locate(*axes.first()?)?;
        let texty = |c: &&Column| !c.data.is_numeric() && !axes.contains(&c.id);
        let by_designation = sheet.columns.iter().filter(texty).find(|c| c.designation == Designation::Group);
        by_designation.or_else(|| sheet.columns.iter().find(texty)).map(|c| c.id)
    }

    /// Creates a Parallel Plot or Parallel Index (`template`) with one vertical axis per column of `axes`, and
    /// returns its id. `color` is a Parallel Plot's numeric colour column or a Parallel Index's group column (a
    /// parallel index without one is refused; a parallel plot without one draws every line in the plot colour).
    /// A parallel plot needs two axes, a parallel index three.
    pub fn plot_parallel(
        &mut self,
        template: Template,
        axes: &[ColumnId],
        color: Option<ColumnId>,
    ) -> Result<WindowId, ProjectError> {
        for y in axes.iter().chain(&color) {
            self.column(*y).ok_or(ProjectError::NoSuchColumn(*y))?;
        }
        match template {
            Template::Parallel if axes.len() < 2 => return Err(ProjectError::ParallelNeedsTwoColumns(axes.len())),
            Template::ParallelIndex if axes.len() < 3 => {
                return Err(ProjectError::ParallelIndexNeedsThreeColumns(axes.len()));
            }
            Template::ParallelIndex if color.is_none() => return Err(ProjectError::ParallelIndexNeedsGroup),
            Template::Parallel | Template::ParallelIndex => {}
            _ => return self.plot_columns(template, axes),
        }
        let long_name = axes.first().and_then(|y| self.locate(*y)).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(template);
        for y in axes {
            self.add_plot(graph, 0, *y)?;
        }
        if let Some(g) = self.graph_mut(graph) {
            if let Some(l) = g.layers.first_mut() {
                l.apply_palette();
                for p in &mut l.plots {
                    p.parallel.color = color;
                }
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// Turns the plots of a new graph into a lollipop plot: vertical drop lines to the next data
    /// plot and, as Origin's template exchanges X and Y, each plot's X and Y columns traded (with
    /// the two axes) when every plot has an X column. Plots against the row number cannot be
    /// exchanged here (Argos's own limit, unmeasured), so those lollipops stand upright.
    fn make_lollipop(&mut self, graph: WindowId, ys: &[ColumnId]) {
        let labels: Vec<String> =
            ys.iter().map(|y| self.column(*y).map(|c| c.display_name().to_string()).unwrap_or_default()).collect();
        let Some(l) = self.graph_mut(graph).and_then(|g| g.layers.first_mut()) else { return };
        for p in &mut l.plots {
            p.decor.drop.vertical.on = true;
            p.decor.drop.vertical.target = crate::graph::DropTarget::NextDataPlot;
        }
        if l.plots.iter().all(|p| p.x.is_some()) {
            std::mem::swap(&mut l.x_axis, &mut l.y_axis);
            for (p, name) in l.plots.iter_mut().zip(labels) {
                if let Some(x) = p.x {
                    // The plot keeps the name of its Y column in the legend.
                    p.label = Some(name);
                    p.x = Some(p.y);
                    p.y = x;
                }
                std::mem::swap(&mut p.y_error, &mut p.x_error);
            }
        }
    }

    /// Plot > Statistics > Split Violin: one violin for every column but the last, whose two values
    /// give the left and the right half (T805).
    fn plot_split_violin(&mut self, ys: &[ColumnId]) -> Result<WindowId, ProjectError> {
        let Some((&by, data)) = ys.split_last().filter(|(_, data)| !data.is_empty()) else {
            return Err(ProjectError::SplitViolin(format!("got {} column(s)", ys.len())));
        };
        let column = self.column(by).ok_or(ProjectError::NoSuchColumn(by))?;
        if crate::violin_style::split_levels(column).is_none() {
            let held = crate::violin_style::levels_held(column);
            return Err(ProjectError::SplitViolin(format!("column {} holds {held}", column.display_name())));
        }
        if let Some(&y) = data.iter().find(|y| self.numeric(**y).is_none()) {
            let name = self.column(y).map_or_else(String::new, |c| c.display_name().to_string());
            return Err(ProjectError::SplitViolin(format!("column {name} has no numbers")));
        }
        let long_name = self.locate(data[0]).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(Template::SplitViolin);
        for y in data {
            self.add_plot(graph, 0, *y)?;
        }
        if let Some(g) = self.graph_mut(graph) {
            if let Some(name) = long_name {
                g.long_name = name;
            }
            for p in &mut g.layers[0].plots {
                p.decor.violin.split_by = Some(by);
            }
        }
        Ok(graph)
    }

    /// Creates a graph of `template` with the `left` columns on its left Y axis and the `right`
    /// columns on a right Y axis (added with [`Project::add_right_y_layer`] unless the template
    /// already has one), and returns its id. The long name comes from the first column's workbook.
    pub fn plot_columns_double_y(
        &mut self,
        template: Template,
        left: &[ColumnId],
        right: &[ColumnId],
    ) -> Result<WindowId, ProjectError> {
        if template.multi_y().is_some() {
            return Err(ProjectError::MultiYNoRightAxis(template.name()));
        }
        if template == Template::Lollipop {
            return Err(ProjectError::LollipopNoRightAxis);
        }
        if template == Template::LineSeries {
            return Err(ProjectError::LineSeriesNoRightAxis);
        }
        if template.is_violin() || template.is_split_violin() {
            return Err(ProjectError::ViolinNoRightAxis);
        }
        if template == Template::Ridgeline {
            return Err(ProjectError::RidgelineNoRightAxis);
        }
        if template == Template::Hexbin {
            return Err(ProjectError::HexbinNoRightAxis);
        }
        if template.is_parallel() {
            return Err(ProjectError::ParallelNoRightAxis);
        }
        if template == Template::Treemap {
            return Err(ProjectError::TreemapNoRightAxis);
        }
        if template == Template::Sunburst {
            return Err(ProjectError::SunburstNoRightAxis);
        }
        if template == Template::Fishbone {
            return Err(ProjectError::FishboneColumns);
        }
        if matches!(
            template,
            Template::Sankey | Template::Alluvial | Template::Network | Template::Chord | Template::UpSet
        ) {
            return Err(ProjectError::SankeyColumns);
        }
        if matches!(template, Template::GroupedColumns | Template::GroupedBox) {
            return Err(ProjectError::IndexedNoRightAxis);
        }
        if template == Template::IntervalPlot {
            return Err(ProjectError::IntervalNoRightAxis);
        }
        if template == Template::Pareto {
            return Err(ProjectError::ParetoNoRightAxis);
        }
        if template == Template::StackedHistograms {
            return Err(ProjectError::StackedHistogramsNoRightAxis);
        }
        for y in left.iter().chain(right) {
            self.column(*y).ok_or(ProjectError::NoSuchColumn(*y))?;
        }
        let first = left.first().or(right.first());
        let long_name = first.and_then(|y| self.locate(*y)).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(template);
        let right_layer = self.add_right_y_layer(graph, 0)?;
        for y in left {
            self.add_plot(graph, 0, *y)?;
        }
        for y in right {
            self.add_plot(graph, right_layer, *y)?;
        }
        if let Some(g) = self.graph_mut(graph) {
            for layer in [0, right_layer] {
                g.layers[layer].apply_palette();
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// Creates one of the 3Ys / 4Ys graphs (graphing spec 21.5): Y column *i* (from 0) goes into layer
    /// *i* mod the number of layers, so that with fewer columns than layers the last layers stay empty,
    /// as in Origin. At least one column is needed.
    pub fn plot_multi_y_template(&mut self, kind: MultiYKind, ys: &[ColumnId]) -> Result<WindowId, ProjectError> {
        if ys.is_empty() {
            return Err(MultiYError::NoColumns.into());
        }
        let n = kind.layers();
        let assignment: Vec<usize> = (0..ys.len()).map(|i| i % n).collect();
        let id = self.plot_multi_y_plan(&kind.plan(), Template::Line, ys, &assignment)?;
        kind.apply_legend_defaults(self.graph_mut(id).expect("new multi-Y graph"));
        Ok(id)
    }

    /// Creates a graph from Plot > Multi-Y > Multiple Y Axes... : the columns in order fill the layers with
    /// the numbers of plots of `options` (one each when none are given).
    pub fn plot_multi_y(&mut self, options: &MultiYOptions, ys: &[ColumnId]) -> Result<WindowId, ProjectError> {
        let per_layer = options.plots_per_layer(ys.len())?;
        let plan = options.plan(per_layer.len())?;
        let assignment: Vec<usize> =
            per_layer.iter().enumerate().flat_map(|(l, &k)| std::iter::repeat_n(l, k)).collect();
        self.plot_multi_y_plan(&plan, options.plot_type.template(), ys, &assignment)
    }

    fn plot_multi_y_plan(
        &mut self,
        plan: &MultiYPlan,
        base: Template,
        ys: &[ColumnId],
        assignment: &[usize],
    ) -> Result<WindowId, ProjectError> {
        for y in ys {
            self.column(*y).ok_or(ProjectError::NoSuchColumn(*y))?;
        }
        let long_name = ys.first().and_then(|y| self.locate(*y)).map(|(b, _, _)| b.long_name.clone());
        let id = WindowId(self.fresh_id());
        let name = self.unique_name("Graph");
        self.windows.push(Window::Graph(plan.graph(base, id, &name)));
        for (y, &layer) in ys.iter().zip(assignment) {
            self.add_plot(id, layer, *y)?;
        }
        if let Some(g) = self.graph_mut(id) {
            for l in &mut g.layers {
                l.apply_palette();
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(id)
    }

    /// Gives layer `parent` of a graph a right Y axis and returns the index of the layer that
    /// carries it. The axis belongs to the panel `parent` is drawn in (the first layer of
    /// [`Graph::same_frame`]). When that panel already has such a layer, that layer is returned and
    /// nothing changes. Otherwise a new layer (see [`right_y_layer`]) is appended, linked to the
    /// panel's root with the panel's X scale and covering the panel; the panel then no longer draws
    /// a line or ticks on its right edge, and its legend lists the plots of both layers.
    ///
    /// A panel of a multi-panel graph whose X scale is not shared with the first panel cannot get
    /// a right Y axis, because a link always goes to a root layer.
    pub fn add_right_y_layer(&mut self, graph: WindowId, parent: usize) -> Result<usize, ProjectError> {
        self.graph_mut(graph).ok_or(ProjectError::NoSuchWindow(graph))?.add_right_y_layer(parent)
    }

    /// Creates a multi-panel graph of `template` (graphing spec section 15.4) and returns its id.
    ///
    /// Each group of Y columns goes into one panel, in order; with more groups than cells, group g
    /// goes into panel `g mod cells`, as Origin's panel templates deal the columns out. Every panel
    /// is a copy of the template's layer, placed by `layout`, linked to the first panel when the
    /// layout links an axis, and with the labels at joints without a gap hidden. Each panel gets
    /// the template's palette from its first color, as Origin starts the colors again in every
    /// layer. The page follows `layout.page`; the long name comes from the first column's workbook.
    pub fn plot_panels(
        &mut self,
        template: Template,
        groups: &[Vec<ColumnId>],
        layout: &PanelLayout,
    ) -> Result<WindowId, ProjectError> {
        let cells = layout.frames()?.len();
        if groups.is_empty() {
            return Err(PanelError::NoGroups.into());
        }
        for y in groups.iter().flatten() {
            self.column(*y).ok_or(ProjectError::NoSuchColumn(*y))?;
        }
        let mut g = template.new_graph(WindowId(0), "");
        if g.layers.len() != 1 {
            return Err(PanelError::Template(template.name()).into());
        }
        let base = g.layers[0].clone();
        let count = groups.len().min(cells);
        let first = groups.iter().flatten().next();
        let long_name = first.and_then(|y| self.locate(*y)).map(|(b, _, _)| b.title_for_graph());
        let (w, h) = (g.page.width_pt, g.page.height_pt);
        match layout.page {
            PanelPage::Keep => {}
            PanelPage::Upright => {
                if w > h {
                    (g.page.width_pt, g.page.height_pt) = (h, w);
                }
            }
            PanelPage::Tiled => {
                g.page.width_pt = w * layout.cols as f64;
                g.page.height_pt = h * layout.rows as f64;
            }
        }
        panel_layers(&mut g, &base, count, layout)?;
        let graph = WindowId(self.fresh_id());
        g.id = graph;
        g.name = self.unique_name("Graph");
        self.windows.push(Window::Graph(g));
        for (k, group) in groups.iter().enumerate() {
            for y in group {
                self.add_plot(graph, k % cells, *y)?;
            }
        }
        if let Some(g) = self.graph_mut(graph) {
            for layer in &mut g.layers {
                layer.apply_palette();
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        Ok(graph)
    }

    /// Origin's Stacked Histograms preset (graphing 13.16): bottom-first panels with
    /// independent bins and axes, five-percent gaps and red hatching on white.
    pub fn plot_stacked_histograms(&mut self, ys: &[ColumnId]) -> Result<WindowId, ProjectError> {
        use crate::Color;
        use crate::graph::{FillPattern, FillStyle, HistogramStyle, LegendPosition};
        let columns: Vec<ColumnId> = ys.iter().copied().filter(|y| self.numeric(*y).is_some()).collect();
        let opts = argos_calc::freq::FreqOptions {
            min: None,
            max: None,
            size: argos_calc::freq::BinSize::Auto,
            below: false,
            above: false,
        };
        let styles: Vec<Option<HistogramStyle>> = columns
            .iter()
            .map(|y| {
                let values = self.shown_values(*y);
                argos_calc::freq::freq_counts(&values, &opts).map(|freq| {
                    // The end as Origin forms it, not start + size x bins: the X step depends on its last bit.
                    let finite = values.iter().copied().filter(|v| !v.is_nan());
                    let (min, max) = finite.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
                    let (_, end) = argos_calc::freq::auto_bin_range(min, max, freq.bin_size);
                    HistogramStyle {
                        bin_size: Some(freq.bin_size),
                        begin: Some(freq.bin_start),
                        end: Some(end),
                        gap_pct: None,
                        ..Default::default()
                    }
                })
            })
            .collect();
        if styles.iter().all(Option::is_none) {
            return Err(ProjectError::StackedHistogramsNeedNumbers);
        }
        let groups: Vec<Vec<ColumnId>> = columns.iter().map(|y| vec![*y]).collect();
        let mut layout = PanelLayout::stack(groups.len());
        layout.margin_left = 25.0;
        layout.margin_right = 5.0;
        layout.v_gap = 5.0;
        layout.link_x = false;
        // Retain the former large-panel capacity when fixed gaps would consume the page.
        if layout.frames().is_err() {
            layout.v_gap = 0.0;
        }
        let graph = self.plot_panels(Template::StackedHistograms, &groups, &layout)?;
        if let Some(g) = self.graph_mut(graph) {
            for (k, (layer, style)) in g.layers.iter_mut().zip(styles).enumerate() {
                layer.x_axis.show_title = k == 0;
                // Origin stores the step when it makes the panel (graphing 13.16).
                if let Some(HistogramStyle { begin: Some(begin), end: Some(end), .. }) = style {
                    layer.x_axis.major_step = Some(crate::autorange::stacked_histogram_step(end - begin));
                }
                for axis in [&mut layer.x_axis, &mut layer.y_axis] {
                    axis.show_opposite = true;
                    axis.opposite_ticks = false;
                }
                layer.legend.visible = true;
                layer.legend.position = LegendPosition::Automatic;
                layer.legend.background = Some(Color::WHITE);
                for plot in &mut layer.plots {
                    plot.hist = style.unwrap_or_default();
                    plot.line.color = Color::RED;
                    plot.symbol.color = Color::WHITE;
                    plot.auto_color = false;
                    plot.decor.fill = FillStyle {
                        pattern: FillPattern::BackwardDiagonal,
                        pattern_color: Color::RED,
                        ..FillStyle::default()
                    };
                }
            }
        }
        Ok(graph)
    }

    /// Separate-layer Grouped Histograms retain their shared-bin, linked-X layout.
    pub(crate) fn plot_shared_histogram_panels(&mut self, ys: &[ColumnId]) -> Result<WindowId, ProjectError> {
        use crate::graph::HistogramStyle;
        use crate::panels::{PanelLayout, PanelOrder};
        let columns: Vec<ColumnId> = ys.iter().copied().filter(|y| self.numeric(*y).is_some()).collect();
        // The bins cover the values each panel's histogram uses: the rows that show (passing the sheet's filter,
        // and not masked while Hide Masked Points is on).
        let all: Vec<f64> = columns.iter().flat_map(|y| self.shown_values(*y)).filter(|v| v.is_finite()).collect();
        let opts = argos_calc::freq::FreqOptions {
            min: None,
            max: None,
            size: argos_calc::freq::BinSize::Auto,
            below: false,
            above: false,
        };
        let freq = argos_calc::freq::freq_counts(&all, &opts).ok_or(ProjectError::StackedHistogramsNeedNumbers)?;
        let end = freq.rows.last().map_or(freq.bin_start + freq.bin_size, |r| r.end);
        let style = HistogramStyle {
            bin_size: Some(freq.bin_size),
            begin: Some(freq.bin_start),
            end: Some(end),
            gap_pct: None,
            ..Default::default()
        };
        let groups: Vec<Vec<ColumnId>> = columns.iter().map(|y| vec![*y]).collect();
        let mut layout = PanelLayout::stack(groups.len());
        layout.order = PanelOrder::TopDown;
        let graph = self.plot_panels(Template::StackedHistograms, &groups, &layout)?;
        if let Some(g) = self.graph_mut(graph) {
            for (k, layer) in g.layers.iter_mut().enumerate() {
                if !layer.palette.colors.is_empty() {
                    let n = layer.palette.colors.len();
                    layer.palette.colors.rotate_left(k % n);
                    layer.apply_palette();
                }
                for plot in &mut layer.plots {
                    plot.hist = style;
                }
            }
        }
        Ok(graph)
    }

    /// Moves plot `index` of layer `from` to the end of layer `to` (for example from the left Y
    /// axis to the right one). Automatic colors are handed out again in both layers; a color
    /// chosen by hand stays.
    pub fn move_plot_to_layer(
        &mut self,
        graph: WindowId,
        from: usize,
        index: usize,
        to: usize,
    ) -> Result<(), ProjectError> {
        self.graph_mut(graph).ok_or(ProjectError::NoSuchWindow(graph))?.move_plot_to_layer(from, index, to)
    }
}

impl Graph {
    /// [`Project::add_right_y_layer`] on the graph itself (Plot Details edits a copy of it).
    pub fn add_right_y_layer(&mut self, parent: usize) -> Result<usize, ProjectError> {
        let g = self;
        if parent >= g.layers.len() {
            return Err(ProjectError::NoSuchLayer(parent));
        }
        let panel = g.same_frame(parent)[0];
        if let Some(existing) = g.right_y_member(panel) {
            return Ok(existing);
        }
        let root = g.root_of(panel);
        if g.valid_link(panel).is_some_and(|l| l.x != crate::graph::ScaleLink::Straight) {
            return Err(PanelError::RightAxis.into());
        }
        let mut layer = right_y_layer(&g.layers[panel], root);
        layer.frame = g.place(panel);
        let p = &mut g.layers[panel];
        p.y_axis.show_opposite = false;
        p.y_axis.opposite_ticks = false;
        p.legend.scope = LegendScope::Graph;
        g.layers.push(layer);
        Ok(g.layers.len() - 1)
    }

    /// [`Project::move_plot_to_layer`] on the graph itself.
    pub fn move_plot_to_layer(&mut self, from: usize, index: usize, to: usize) -> Result<(), ProjectError> {
        let g = self;
        for layer in [from, to] {
            if layer >= g.layers.len() {
                return Err(ProjectError::NoSuchLayer(layer));
            }
        }
        if index >= g.layers[from].plots.len() {
            return Err(ProjectError::NoSuchPlot(index));
        }
        if from == to {
            return Ok(());
        }
        let plot = g.layers[from].plots.remove(index);
        // The curve's stack settings (its own offset, or the curve it follows) go with it, unless
        // another curve of the same column stays behind.
        let column = plot.y;
        if !g.layers[from].plots.iter().any(|p| p.y == column)
            && let Some(i) = g.layers[from].plot_offsets.iter().position(|o| o.column == column)
        {
            let settings = g.layers[from].plot_offsets.remove(i);
            *g.layers[to].plot_offset_mut(column) = settings;
        }
        // Its slope annotations go with it, unless another plot left behind is also theirs.
        let (stay, go): (Vec<_>, Vec<_>) = std::mem::take(&mut g.layers[from].slopes)
            .into_iter()
            .partition(|s| !s.matches(&plot) || g.layers[from].plots.iter().any(|p| s.matches(p)));
        g.layers[from].slopes = stay;
        g.layers[to].slopes.extend(go);
        g.layers[to].plots.push(plot);
        g.layers[from].recolor_automatic();
        g.layers[to].recolor_automatic();
        Ok(())
    }

    /// Puts plot `index` of layer `layer` on the right Y axis of its panel (`right`) or on the
    /// left one. The right Y layer is added when the panel has none; the left axis belongs to the
    /// panel's first layer. A plot already on that axis stays where it is. Returns the plot's
    /// layer and index after the move. A layer left without plots is kept, as Origin keeps it.
    pub fn set_plot_y_axis(&mut self, layer: usize, index: usize, right: bool) -> Result<(usize, usize), ProjectError> {
        if layer >= self.layers.len() {
            return Err(ProjectError::NoSuchLayer(layer));
        }
        if index >= self.layers[layer].plots.len() {
            return Err(ProjectError::NoSuchPlot(index));
        }
        let to = if right { self.add_right_y_layer(layer)? } else { self.same_frame(layer)[0] };
        if to == layer {
            return Ok((layer, index));
        }
        self.move_plot_to_layer(layer, index, to)?;
        Ok((to, self.layers[to].plots.len() - 1))
    }
}

/// Origin 2016's Pareto colours (measured, T316): red bars with a black outline; the cumulative percent a thin
/// blue line with blue squares, each labelled above.
fn style_pareto(g: &mut crate::graph::Graph, right: usize) {
    use crate::color::Color;
    for layer in [0, right] {
        g.layers[layer].apply_palette();
    }
    if let Some(p) = g.layers[0].plots.last_mut() {
        p.auto_color = false;
        p.symbol.color = Color::rgb(255, 0, 0);
        p.line.color = Color::BLACK;
    }
    if let Some(p) = g.layers[right].plots.last_mut() {
        let blue = Color::rgb(0, 0, 255);
        p.auto_color = false;
        p.line.color = blue;
        p.line.width_pt = 0.5;
        p.symbol.color = blue;
        p.symbol.shape = crate::graph::SymbolShape::Square;
        p.symbol.filled = true;
        p.decor.labels.enable = true;
        p.decor.labels.position = crate::graph::LabelPosition::Above;
        // Origin labels the cumulative percent to 7 significant digits (T316, graphing 14.29).
        p.decor.labels.significant = Some(7);
    }
}

/// Whether the set columns list their members (T403): no cell of any column is a number or a flag word (yes, no,
/// true, false, x, y, n, +, -; letter case ignored), and at least one column holds two different names. A column
/// with one name (or none) is a list too, so one gene in a set does not make the others flags. Such columns are not
/// 0/1 flags: every distinct name is an item of the plot (`SankeyStyle::upset_lists`).
pub fn are_set_lists(columns: &[&Column]) -> bool {
    let mut two_names = false;
    for c in columns {
        let mut names: HashSet<String> = HashSet::new();
        for r in 0..c.len() {
            if let Some(t) = crate::indexed::level_text(c, r) {
                let flag = matches!(
                    t.to_ascii_lowercase().as_str(),
                    "yes" | "no" | "true" | "false" | "x" | "y" | "n" | "+" | "-"
                );
                // A name such as Nan or Inf is no number, though Rust parses it as one: a number has a digit.
                let number = c.data.text_cell(r).is_none()
                    || (t.contains(|d: char| d.is_ascii_digit()) && t.parse::<f64>().is_ok());
                if number || flag {
                    return false;
                }
                names.insert(t);
            }
        }
        two_names |= names.len() >= 2;
    }
    !columns.is_empty() && two_names
}

/// The columns of `sheet` that hold membership flags (T403): numeric, with at least one value, every value 0 or 1
/// (missing cells allowed).
pub fn flag_columns(sheet: &Worksheet) -> Vec<ColumnId> {
    sheet
        .columns
        .iter()
        .filter(|c| {
            c.numeric().is_some_and(|v| {
                v.iter().any(|x| !x.is_nan()) && v.iter().all(|x| x.is_nan() || *x == 0.0 || *x == 1.0)
            })
        })
        .map(|c| c.id)
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_chord_diagram_from_a_flow_matrix() {
        // T506: rows are sources (A, B), columns targets (X, Y); empty, zero and negative cells are no flow.
        use crate::column::{ColumnData, Designation};
        let mut p = super::Project::new();
        let b = p.add_workbook("flows");
        let lab = p.add_column(b, 0, Designation::Label, ColumnData::text(vec!["A".into(), "B".into()])).unwrap();
        let x = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![3.0, 0.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        p.column_mut(x).unwrap().long_name = "X".into();
        p.column_mut(y).unwrap().long_name = "Y".into();
        let g = p.plot_chord_matrix(lab, &[x, y]).unwrap();
        let book = p.workbook(b).unwrap();
        let flows = book.sheets.last().unwrap();
        assert!(flows.name.starts_with("ChordFlows"), "{}", flows.name);
        let text = |k: usize| flows.columns[k].text().unwrap().to_vec();
        assert_eq!(text(0), ["A", "A", "B"]);
        assert_eq!(text(1), ["X", "Y", "Y"]);
        assert_eq!(flows.columns[2].numeric().unwrap(), &[3.0, 1.0, 2.0]);
        let plot = &p.graph(g).unwrap().layers[0].plots[0];
        assert_eq!(plot.y, flows.columns[2].id);
        assert!(p.plot_chord_matrix(lab, &[x]).is_err(), "one target column is no matrix");
    }

    #[test]
    fn the_sheet_of_one_name_becomes_active_in_every_book_that_has_it() {
        // T277: by name, in any case; a book without the sheet keeps its active sheet.
        use crate::Worksheet;
        let mut p = super::Project::new();
        let books: Vec<_> = (0..3).map(|i| p.add_workbook(&format!("Book{i}"))).collect();
        for (k, &b) in books.iter().enumerate() {
            let wb = p.workbook_mut(b).unwrap();
            wb.sheets.push(Worksheet::new(if k == 1 { "results" } else { "Results" }));
            if k == 2 {
                wb.sheets[1].name = "Other".into();
            }
        }
        let changed = p.activate_sheet_named(&books, "Results");
        assert_eq!(changed, [books[0], books[1]]);
        let active: Vec<usize> = books.iter().map(|b| p.workbook(*b).unwrap().active_sheet).collect();
        assert_eq!(active, [1, 1, 0]);
        assert!(p.activate_sheet_named(&books, "Results").is_empty(), "already active");
    }

    use super::*;

    #[test]
    fn the_results_log_is_saved_only_when_it_has_blocks_and_old_files_open_empty() {
        // T825: an empty log writes no key (a project saved as before is byte for byte the same).
        let mut p = Project::new();
        let json = serde_json::to_string(&p).unwrap();
        assert!(!json.contains("results_log"));
        assert!(serde_json::from_str::<Project>(&json).unwrap().results_log.is_empty());
        p.results_log = vec![LoggedResult { title: "Fit A".into(), lines: vec!["x = 1".into()] }];
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("results_log"));
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap().results_log, p.results_log);
        // The log is not part of the drawing: changing it draws nothing again.
        let mut q = p.clone();
        q.results_log.clear();
        assert_eq!(p.drawn_settings(), q.drawn_settings());
        assert!(p.without_data().results_log.is_empty());
    }

    #[test]
    fn actively_update_plots_is_saved_only_when_off_and_stays_the_open_projects() {
        // T816: a project without the key has the tick on; appending keeps the open project's setting.
        let mut p = Project::new();
        let json = serde_json::to_string(&p).unwrap();
        assert!(!json.contains("plots_wait"), "on by default, no new key");
        assert!(!serde_json::from_str::<Project>(&json).unwrap().plots_wait);
        p.plots_wait = true;
        let json = serde_json::to_string(&p).unwrap();
        assert!(serde_json::from_str::<Project>(&json).unwrap().plots_wait);
        let mut other = Project::new();
        other.add_workbook("");
        p.append(other.clone(), "Other");
        assert!(p.plots_wait);
        let mut on = Project::new();
        other.plots_wait = true;
        on.append(other, "Other");
        assert!(!on.plots_wait);
    }

    #[test]
    fn window_comments_are_kept_per_window_and_go_with_the_window() {
        // T249: Window Properties' Comments.
        let mut p = Project::new();
        let a = p.add_workbook("A");
        let b = p.add_workbook("B");
        assert_eq!(p.window_comments(a), "");
        assert!(p.set_window_comments(a, "run of 3 May\nsecond line"));
        assert!(!p.set_window_comments(a, "run of 3 May\nsecond line"), "no change");
        assert!(!p.set_window_comments(WindowId(999), "x"), "an unknown window is left alone");
        assert!(p.set_window_comments(b, "B notes"));
        assert_eq!(p.window_comments(a), "run of 3 May\nsecond line");
        let json = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(back.window_comments(b), "B notes");
        assert!(p.set_window_comments(a, ""));
        assert_eq!(p.window_comments.len(), 1, "empty text removes the entry");
        p.remove_window(b);
        assert!(p.window_comments.is_empty(), "the comments go with the window");
    }

    #[test]
    fn favorites_hold_shortcuts_once_and_lose_deleted_windows() {
        let mut p = Project::new();
        let a = p.add_workbook("");
        let b = p.add_workbook("");
        assert!(p.add_favorite(b) && p.add_favorite(a));
        assert!(!p.add_favorite(a), "once");
        assert!(!p.add_favorite(WindowId(999)), "no such window");
        assert_eq!(p.favorites, [b, a]);
        p.remove_window(b);
        assert_eq!(p.favorites, [a]);
        assert!(p.remove_favorite(a) && !p.remove_favorite(a));
    }

    fn sample() -> (Project, WindowId, ColumnId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("demo");
        let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 4.0, 9.0])).unwrap();
        (p, book, x, y)
    }

    #[test]
    fn a_plot_is_named_as_in_origins_plot_details_tree() {
        let (mut p, book, x, y) = sample();
        let g = p.plot_columns(crate::template::Template::Line, &[y]).unwrap();
        let sheet = p.workbook(book).unwrap().sheets[0].name.clone();
        let plot = p.graph(g).unwrap().layers[0].plots[0].clone();
        assert_eq!(plot.x, Some(x));
        assert_eq!(p.plot_data_name(&plot), format!("[Book1]{sheet}! A(X), B(Y) [1*:3*]"));
        let mut part = plot;
        part.rows = Some((1, 3));
        assert_eq!(p.plot_data_name(&part), format!("[Book1]{sheet}! A(X), B(Y) [2:3]"));
    }

    #[test]
    fn a_line_series_is_refused_a_right_y_axis() {
        let (mut p, _, _, y) = sample();
        let graphs = p.graphs().count();
        let r = p.plot_columns_double_y(crate::template::Template::LineSeries, &[y], &[y]);
        assert!(matches!(r, Err(ProjectError::LineSeriesNoRightAxis)));
        assert_eq!(p.graphs().count(), graphs, "no graph is left behind");
    }

    #[test]
    fn a_lollipop_is_refused_a_right_y_axis() {
        let (mut p, _, _, y) = sample();
        let graphs = p.graphs().count();
        let r = p.plot_columns_double_y(crate::template::Template::Lollipop, &[y], &[y]);
        assert!(matches!(r, Err(ProjectError::LollipopNoRightAxis)));
        assert_eq!(p.graphs().count(), graphs, "no graph is left behind");
    }

    #[test]
    fn a_violin_is_refused_a_right_y_axis() {
        let (mut p, _, _, y) = sample();
        let graphs = p.graphs().count();
        let r = p.plot_columns_double_y(crate::template::Template::Violin, &[y], &[y]);
        assert!(matches!(r, Err(ProjectError::ViolinNoRightAxis)));
        assert_eq!(p.graphs().count(), graphs, "no graph is left behind");
    }

    #[test]
    fn names_and_ids_are_unique() {
        let (mut p, book, x, y) = sample();
        assert_eq!(p.workbook(book).unwrap().name, "Book1");
        let book2 = p.add_workbook("");
        assert_eq!(p.workbook(book2).unwrap().name, "Book2");
        assert_ne!(x, y);
        let g = p.add_graph(Template::Line);
        assert_eq!(p.graph(g).unwrap().name, "Graph1");
        p.remove_window(book2);
        assert_eq!(p.unique_name("Book"), "Book2");
    }

    #[test]
    fn adding_a_plot_keeps_the_colors_the_user_chose() {
        let (mut p, book, _, y) = sample();
        let y2 = p
            .add_column(book, 0, crate::column::Designation::Y, crate::column::ColumnData::numeric(vec![1.0]))
            .unwrap();
        let g = p.add_graph(Template::Line);
        p.add_plot(g, 0, y).unwrap();
        let chosen = crate::Color::rgb(1, 2, 3);
        {
            // What the graph settings window does when the user picks a color.
            let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[0];
            plot.line.color = chosen;
            plot.auto_color = false;
        }
        p.add_plot(g, 0, y2).unwrap();
        let plots = &p.graph(g).unwrap().layers[0].plots;
        assert_eq!(plots[0].line.color, chosen);
        assert_ne!(plots[1].line.color, chosen);
    }

    /// With a gradient palette (the cyclic voltammetry template) every automatic color moves
    /// along when a plot is added, so scans added one at a time get distinct colors; a color
    /// chosen by hand stays. Adding only the newest plot's color gave two scans the same color.
    #[test]
    fn adding_plots_one_at_a_time_keeps_a_gradient_distinct() {
        let (mut p, book, _, y) = sample();
        let mut ys = vec![y];
        for _ in 0..3 {
            let c = crate::column::ColumnData::numeric(vec![1.0]);
            ys.push(p.add_column(book, 0, crate::column::Designation::Y, c).unwrap());
        }
        let g = p.add_graph(Template::CyclicVoltammetry);
        assert_eq!(p.graph(g).unwrap().layers[0].palette.mode, crate::graph::PaletteMode::Spread);
        for &c in &ys[..3] {
            p.add_plot(g, 0, c).unwrap();
        }
        let colors = |p: &Project| -> Vec<crate::Color> {
            p.graph(g).unwrap().layers[0].plots.iter().map(|q| q.line.color).collect()
        };
        let three = colors(&p);
        assert!(three[0] != three[1] && three[1] != three[2] && three[0] != three[2], "{three:?}");
        let chosen = crate::Color::rgb(200, 0, 0);
        {
            let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[1];
            plot.line.color = chosen;
            plot.auto_color = false;
        }
        p.add_plot(g, 0, ys[3]).unwrap();
        let four = colors(&p);
        assert_eq!(four[1], chosen);
        assert!(four[0] != four[2] && four[2] != four[3] && four[0] != four[3], "{four:?}");
    }

    #[test]
    fn add_plot_finds_x_from_designations() {
        let (mut p, _, x, y) = sample();
        let g = p.add_graph(Template::Line);
        p.add_plot(g, 0, y).unwrap();
        let plot = &p.graph(g).unwrap().layers[0].plots[0];
        assert_eq!(plot.x, Some(x));
        assert_eq!(plot.y, y);
        assert_eq!(p.plot_label(plot), "B");
        assert_eq!(p.numeric(y).unwrap(), &[1.0, 4.0, 9.0]);
    }

    #[test]
    fn default_plot_columns_keep_one_unit() {
        let (mut p, book, _, y) = sample();
        // Same (empty) unit everywhere: every Y column is plotted.
        let y2 = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 3])).unwrap();
        assert_eq!(p.default_plot_columns(book, 0, Template::Line), vec![y, y2]);
        // Mixed units without mA: the unit of the first Y column wins.
        p.column_mut(y2).unwrap().units = "C".into();
        assert_eq!(p.default_plot_columns(book, 0, Template::Line), vec![y]);
        // Current in A and in mA plus charge: only the mA column.
        p.column_mut(y).unwrap().units = "A".into();
        let ma = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 3])).unwrap();
        p.column_mut(ma).unwrap().units = "mA".into();
        assert_eq!(p.default_plot_columns(book, 0, Template::Line), vec![ma]);
        // Text columns are never plotted.
        let t = p.add_column(book, 0, Designation::Y, ColumnData::text(vec!["a".into()])).unwrap();
        assert!(!p.default_plot_columns(book, 0, Template::Line).contains(&t));
    }

    #[test]
    fn window_short_names_follow_origins_rule_and_formulas_follow_a_rename() {
        // Origin 2016 `win -r` (workbook-model.md 1)
        assert_eq!(clean_window_name("ABCDEFGHIJKLMN"), "ABCDEFGHIJKLM");
        assert_eq!(clean_window_name("abcdefghijklmnopqrstuvwxyz"), "abcdefghijklm");
        for (typed, got) in [
            ("a b", "ab"),
            ("a_b", "ab"),
            ("a-b", "ab"),
            ("a.b", "ab"),
            ("x/y", "xy"),
            ("ab(c)", "abc"),
            ("Ab#1", "Ab1"),
        ] {
            assert_eq!(clean_window_name(typed), got, "{typed}");
        }
        assert_eq!(clean_window_name("1abc"), "A1abc");
        assert_eq!(clean_window_name("123"), "A123");
        assert_eq!(clean_window_name("12345678901234"), "A123456789012");
        assert_eq!(clean_window_name("___"), "A");
        // Graphs keep `_` and `-`, may start with a digit and take 24 characters (Origin 2016, 2026-12-02).
        for (typed, got) in [
            ("1abc", "1abc"),
            ("a.b", "ab"),
            ("a_b-c", "a_b-c"),
            ("my graph", "mygraph"),
            ("a#b/c(d)[e],f$g@h+i", "abcdefghi"),
            ("___", "___"),
            ("abcdefghijklmnopqrstuvwxyz0123456789", "abcdefghijklmnopqrstuvwx"),
        ] {
            assert_eq!(clean_graph_name(typed), got, "{typed}");
        }
        let mut q = Project::new();
        let g = q.add_graph(Template::Line);
        assert_eq!(q.rename_window(g, "1st run-B").unwrap(), "1strun-B");
        // Nothing left of the typed name: Origin 2016's win -r named the graph A (T725).
        assert_eq!(q.rename_window(g, "###").unwrap(), "A");
        assert_eq!(q.window(g).unwrap().name(), "A");
        // A file's name as a window name: cleaned, then numbered when taken (Origin's gray, gray1).
        let mut p = Project::new();
        assert_eq!(p.unique_name_from("my photo"), "myphoto");
        let a = p.add_workbook("");
        p.rename_window(a, "myphoto").unwrap();
        assert_eq!(p.unique_name_from("my photo"), "myphoto1");
        let mut p = Project::new();
        let a = p.add_workbook("Data");
        let b = p.add_workbook("Other");
        let col = p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![1.0])).unwrap();
        p.column_mut(col).unwrap().formula = Some("[Book1]Sheet1!col(A) * 2 + [book1]Sheet1!col(B)".into());
        let first = p.window(a).unwrap().name().to_string();
        assert_eq!(first, "Book1");
        assert_eq!(p.rename_window(a, "Raw data 2026"), Ok("Rawdata2026".to_string()));
        assert_eq!(
            p.column(col).unwrap().formula.as_deref(),
            Some("[Rawdata2026]Sheet1!col(A) * 2 + [Rawdata2026]Sheet1!col(B)")
        );
        let taken = p.window(b).unwrap().name().to_string();
        assert!(p.rename_window(a, &taken.to_lowercase()).is_err(), "another window's name, in any case");
        assert_eq!(p.window(a).unwrap().name(), "Rawdata2026");
    }

    #[test]
    fn adopt_named_workbook_keeps_a_free_name() {
        let (mut p, _, _, _) = sample();
        let a = p.adopt_named_workbook(Workbook::new(WindowId(0), "Rates"));
        let b = p.adopt_named_workbook(Workbook::new(WindowId(0), "rates"));
        let c = p.adopt_named_workbook(Workbook::new(WindowId(0), ""));
        assert_eq!(p.workbook(a).unwrap().name, "Rates");
        assert_eq!(p.workbook(b).unwrap().name, "Book2", "a taken name (ignoring case) is replaced");
        assert_eq!(p.workbook(c).unwrap().name, "Book3");
    }

    #[test]
    fn adopt_workbook_assigns_fresh_ids() {
        let (mut p, _, _, y) = sample();
        let mut book = Workbook::new(WindowId(0), "whatever");
        book.sheets[0].columns.push(Column::new(ColumnId(0), "A", Designation::X, ColumnData::numeric(vec![1.0])));
        book.sheets[0].columns.push(Column::new(ColumnId(0), "B", Designation::Y, ColumnData::numeric(vec![2.0])));
        let id = p.adopt_workbook(book);
        let b = p.workbook(id).unwrap();
        assert_eq!(b.name, "Book2");
        let ids: Vec<_> = b.sheets[0].columns.iter().map(|c| c.id).collect();
        assert!(ids[0] != ids[1] && ids[0].0 > y.0);
    }

    #[test]
    fn json_round_trip_keeps_everything_but_data() {
        let (mut p, _, _, y) = sample();
        let g = p.add_graph(Template::CyclicVoltammetry);
        p.add_plot(g, 0, y).unwrap();
        let json = serde_json::to_string(&p).unwrap();
        let mut back: Project = serde_json::from_str(&json).unwrap();
        back.repair_ids();
        assert_eq!(back.graph(g), p.graph(g));
        assert_eq!(back.column(y).unwrap().short_name, "B");
        assert!(back.column(y).unwrap().is_empty(), "data is stored outside the JSON");
        assert_eq!(back.new_column_id().0, p.new_column_id().0);
    }

    /// A sheet with X and the Y columns B, C, D, E.
    fn four_ys() -> (Project, Vec<ColumnId>) {
        let (mut p, book, _, y) = sample();
        let mut ys = vec![y];
        for k in 0..3 {
            let c = ColumnData::numeric(vec![f64::from(k); 3]);
            ys.push(p.add_column(book, 0, Designation::Y, c).unwrap());
        }
        (p, ys)
    }

    fn plot_ys(p: &Project, g: WindowId, layer: usize) -> Vec<ColumnId> {
        p.graph(g).unwrap().layers[layer].plots.iter().map(|q| q.y).collect()
    }

    #[test]
    fn add_right_y_layer_adds_one_linked_layer_and_reuses_it() {
        let (mut p, _, _, y) = sample();
        let g = p.add_graph(Template::Line);
        p.add_plot(g, 0, y).unwrap();
        assert_eq!(p.add_right_y_layer(g, 0), Ok(1));
        assert_eq!(p.add_right_y_layer(g, 0), Ok(1), "no third layer");
        assert_eq!(p.add_right_y_layer(g, 1), Ok(1), "asking from the right layer finds itself");
        let graph = p.graph(g).unwrap();
        assert_eq!(graph.layers.len(), 2);
        assert_eq!(graph.link_parent(1), Some(0));
        assert_eq!(graph.layers[0].legend.scope, LegendScope::Graph);
        assert!(graph.layers[1].plots.is_empty());
        assert_eq!(p.add_right_y_layer(g, 5), Err(ProjectError::NoSuchLayer(5)));
        // The double-Y template already has its right layer.
        let d = p.add_graph(Template::DoubleY);
        assert_eq!(p.add_right_y_layer(d, 0), Ok(1));
        assert_eq!(p.graph(d).unwrap().layers.len(), 2);
    }

    #[test]
    fn moving_a_plot_takes_its_slope_annotations_along() {
        let (mut p, ys) = four_ys();
        let g = p.plot_columns(Template::Line, &ys[..2]).unwrap();
        let right = p.add_right_y_layer(g, 0).unwrap();
        {
            let l = &mut p.graph_mut(g).unwrap().layers[0];
            let (a, b) = (l.plots[0].clone(), l.plots[1].clone());
            l.slopes.push(crate::graph::SlopeAnnotation::for_plot(&a, 0, 2));
            l.slopes.push(crate::graph::SlopeAnnotation::for_plot(&b, 1, 2));
        }
        p.move_plot_to_layer(g, 0, 0, right).unwrap();
        let graph = p.graph(g).unwrap();
        assert_eq!(graph.layers[right].slopes.len(), 1);
        assert_eq!(graph.layers[right].slopes[0].plot, ys[0]);
        assert_eq!(graph.layers[0].slopes.len(), 1);
        assert_eq!(graph.layers[0].slopes[0].plot, ys[1]);
    }

    #[test]
    fn multi_y_templates_deal_the_columns_out_round_and_round() {
        let (mut p, mut ys) = four_ys();
        let book = p.workbooks().next().unwrap().id;
        ys.push(p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![9.0; 3])).unwrap());
        let g = p.plot_columns(Template::Multi3YYy, &ys).unwrap();
        assert_eq!(p.graph(g).unwrap().layers.len(), 3);
        assert_eq!(plot_ys(&p, g, 0), vec![ys[0], ys[3]]);
        assert_eq!(plot_ys(&p, g, 1), vec![ys[1], ys[4]]);
        assert_eq!(plot_ys(&p, g, 2), vec![ys[2]]);
        // The first plot of a layer has the layer's template colour; the second the next one of its list.
        let graph = p.graph(g).unwrap();
        assert_eq!(graph.layers[1].plots[0].line.color, crate::Color::rgb(255, 0, 0));
        assert_ne!(graph.layers[1].plots[1].line.color, crate::Color::rgb(255, 0, 0));
        let g = p.plot_columns(Template::Multi4YyYy, &ys[..2]).unwrap();
        let graph = p.graph(g).unwrap();
        assert_eq!(graph.layers.len(), 4, "all layers are made whatever the number of columns");
        assert!(graph.layers[2].plots.is_empty() && graph.layers[3].plots.is_empty());
    }

    #[test]
    fn multi_y_needs_a_column_and_no_right_axis_split() {
        let (mut p, ys) = four_ys();
        assert_eq!(p.plot_columns(Template::Multi4YYyy, &[]), Err(MultiYError::NoColumns.into()));
        assert_eq!(
            p.plot_columns_double_y(Template::Multi3YYY, &ys[..1], &ys[1..2]),
            Err(ProjectError::MultiYNoRightAxis("3ys-y-y-y"))
        );
    }

    #[test]
    fn multiple_y_axes_fills_the_layers_with_the_given_numbers() {
        let (mut p, ys) = four_ys();
        let o = MultiYOptions { per_layer: vec![2, 1, 1], ..MultiYOptions::default() };
        let g = p.plot_multi_y(&o, &ys).unwrap();
        assert_eq!(plot_ys(&p, g, 0), vec![ys[0], ys[1]]);
        assert_eq!(plot_ys(&p, g, 2), vec![ys[3]]);
        let bad = MultiYOptions { per_layer: vec![2, 1], ..MultiYOptions::default() };
        assert_eq!(p.plot_multi_y(&bad, &ys), Err(MultiYError::PlotsPerLayer { sum: 3, columns: 4 }.into()));
    }

    #[test]
    fn moving_a_plot_recolors_both_layers() {
        let (mut p, ys) = four_ys();
        let g = p.plot_columns(Template::Line, &ys[..3]).unwrap();
        let right = p.add_right_y_layer(g, 0).unwrap();
        p.move_plot_to_layer(g, 0, 1, right).unwrap();
        assert_eq!(plot_ys(&p, g, 0), vec![ys[0], ys[2]]);
        assert_eq!(plot_ys(&p, g, right), vec![ys[1]]);
        let graph = p.graph(g).unwrap();
        // Left: the first two palette colors; right: its own first color.
        assert_eq!(graph.layers[0].plots[1].line.color, graph.layers[0].palette.colors[1]);
        assert_eq!(graph.layers[right].plots[0].line.color, graph.layers[right].palette.colors[0]);
        assert_eq!(p.move_plot_to_layer(g, 0, 7, right), Err(ProjectError::NoSuchPlot(7)));
        assert_eq!(p.move_plot_to_layer(g, 0, 0, 9), Err(ProjectError::NoSuchLayer(9)));
    }

    #[test]
    fn set_plot_y_axis_makes_the_right_layer_and_moves_back_leaving_it_empty() {
        let (mut p, ys) = four_ys();
        let g = p.plot_columns(Template::Line, &ys[..3]).unwrap();
        let graph = p.graph_mut(g).unwrap();
        assert_eq!(graph.set_plot_y_axis(0, 1, false), Ok((0, 1)), "already left");
        assert_eq!(graph.layers.len(), 1);
        assert_eq!(graph.set_plot_y_axis(0, 1, true), Ok((1, 0)));
        assert_eq!(graph.layers.len(), 2);
        assert_eq!(graph.right_y_member(0), Some(1));
        assert_eq!(graph.set_plot_y_axis(1, 0, true), Ok((1, 0)), "already right");
        assert_eq!(graph.set_plot_y_axis(0, 1, true), Ok((1, 1)), "the second Y column joins it");
        assert_eq!(graph.layers.len(), 2, "the right layer is reused");
        assert_eq!(graph.set_plot_y_axis(1, 0, false), Ok((0, 1)));
        assert_eq!(graph.set_plot_y_axis(1, 0, false), Ok((0, 2)));
        assert_eq!(graph.layers.len(), 2, "the empty right layer stays");
        assert!(graph.layers[1].plots.is_empty());
        assert_eq!(graph.set_plot_y_axis(0, 9, true), Err(ProjectError::NoSuchPlot(9)));
        assert_eq!(graph.set_plot_y_axis(5, 0, true), Err(ProjectError::NoSuchLayer(5)));
    }

    #[test]
    fn a_moved_plot_keeps_its_stack_settings() {
        let (mut p, ys) = four_ys();
        let g = p.plot_columns(Template::Line, &ys[..2]).unwrap();
        let right = p.add_right_y_layer(g, 0).unwrap();
        p.graph_mut(g).unwrap().layers[0].plot_offset_mut(ys[1]).y = 7.0;
        p.move_plot_to_layer(g, 0, 1, right).unwrap();
        let graph = p.graph(g).unwrap();
        assert!(graph.layers[0].plot_offset(ys[1]).is_none());
        assert_eq!(graph.layers[right].plot_offset(ys[1]).map(|o| o.y), Some(7.0));
    }

    #[test]
    fn double_y_plots_alternate_between_the_axes() {
        let (mut p, ys) = four_ys();
        let book = p.workbooks().next().unwrap().id;
        // Mixed units: a double-Y graph still takes every Y column by default.
        p.column_mut(ys[1]).unwrap().units = "C".into();
        assert_eq!(p.default_plot_columns(book, 0, Template::DoubleY), ys);
        let g = p.plot_columns(Template::DoubleY, &ys).unwrap();
        assert_eq!(plot_ys(&p, g, 0), vec![ys[0], ys[2]]);
        assert_eq!(plot_ys(&p, g, 1), vec![ys[1], ys[3]]);
        assert_eq!(p.graph(g).unwrap().long_name, "demo");
        // The same as naming the axes explicitly on the line template.
        let h = p.plot_columns_double_y(Template::Line, &[ys[0], ys[2]], &[ys[1], ys[3]]).unwrap();
        let (a, b) = (p.graph(g).unwrap(), p.graph(h).unwrap());
        for layer in 0..2 {
            assert_eq!(a.layers[layer].plots, b.layers[layer].plots);
        }
        let missing = ColumnId(999);
        assert_eq!(p.plot_columns_double_y(Template::Line, &[missing], &[]), Err(ProjectError::NoSuchColumn(missing)));
        assert_eq!(
            p.plot_columns_double_y(Template::StackedHistograms, &[missing], &[missing]),
            Err(ProjectError::StackedHistogramsNoRightAxis)
        );
    }

    /// A sheet with X and the Y columns B to G.
    fn six_ys() -> (Project, Vec<ColumnId>) {
        let (mut p, mut ys) = four_ys();
        let book = p.workbooks().next().unwrap().id;
        for k in 0..2 {
            ys.push(p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![f64::from(k); 3])).unwrap());
        }
        (p, ys)
    }

    fn singles(ys: &[ColumnId]) -> Vec<Vec<ColumnId>> {
        ys.iter().map(|y| vec![*y]).collect()
    }

    #[test]
    fn a_stack_links_every_panel_to_the_bottom_one_and_hides_the_inner_x_labels() {
        use crate::graph::{LayerLink, ScaleLink};
        let (mut p, ys) = four_ys();
        let g = p.plot_panels(Template::Line, &singles(&ys[..3]), &PanelLayout::stack(3)).unwrap();
        let graph = p.graph(g).unwrap();
        assert_eq!(graph.layers.len(), 3);
        // The Line template's page (6.4 x 4.8 inch) turned upright.
        let line = Template::Line.new_graph(WindowId(0), "").page;
        assert_eq!((graph.page.width_pt, graph.page.height_pt), (line.height_pt, line.width_pt));
        assert_eq!(graph.layers[0].link, None);
        for k in [1, 2] {
            assert_eq!(graph.layers[k].link, Some(LayerLink { parent: 0, x: ScaleLink::Straight, y: ScaleLink::None }));
            assert_eq!(graph.link_parent(k), Some(0));
        }
        for (k, y) in ys[..3].iter().enumerate() {
            assert_eq!(plot_ys(&p, g, k), vec![*y]);
        }
        let x_shown: Vec<bool> =
            graph.layers.iter().map(|l| l.x_axis.show_tick_labels && l.x_axis.show_title).collect();
        assert_eq!(x_shown, vec![true, false, false]);
        let end_hidden: Vec<bool> = graph.layers.iter().map(|l| l.y_axis.hide_end_label).collect();
        assert_eq!(end_hidden, vec![true, true, false]);
        // Every panel starts the palette again, as Origin does in every layer.
        let first = graph.layers[0].palette.colors[0];
        assert!(graph.layers.iter().all(|l| l.plots[0].line.color == first));
        assert_eq!(graph.long_name, "demo");
        assert_eq!(graph.panels(), vec![0, 1, 2]);
        // With a gap of 1, every panel shows its X labels and nothing is hidden.
        let gap = PanelLayout { v_gap: 1.0, ..PanelLayout::stack(3) };
        let g = p.plot_panels(Template::Line, &singles(&ys[..3]), &gap).unwrap();
        let graph = p.graph(g).unwrap();
        assert!(graph.layers.iter().all(|l| l.x_axis.show_tick_labels && l.x_axis.show_title));
        assert!(graph.layers.iter().all(|l| !l.y_axis.hide_end_label));
    }

    #[test]
    fn a_cv_stack_keeps_the_cv_style_in_every_panel() {
        use crate::graph::{AutoRange, TickDirection};
        let (mut p, ys) = four_ys();
        let g = p.plot_panels(Template::CyclicVoltammetry, &singles(&ys[..2]), &PanelLayout::stack(2)).unwrap();
        let graph = p.graph(g).unwrap();
        let cv = Template::CyclicVoltammetry.new_graph(WindowId(0), "").page;
        assert_eq!((graph.page.width_pt, graph.page.height_pt), (cv.height_pt, cv.width_pt));
        assert!((graph.page.width_pt - 259.2).abs() < 1e-9 && (graph.page.height_pt - 360.0).abs() < 1e-9);
        for l in &graph.layers {
            assert_eq!(l.y_axis.auto_range, AutoRange::SymmetricZero);
            assert!(l.x_axis.show_opposite && l.y_axis.show_opposite);
            assert_eq!((l.x_axis.major_tick, l.y_axis.major_tick), (TickDirection::In, TickDirection::In));
        }
    }

    #[test]
    fn a_grid_deals_extra_groups_out_in_turn_like_origins_4_panel() {
        let (mut p, ys) = six_ys();
        let layout = PanelLayout::grid(2, 2, &Template::Line.new_graph(WindowId(0), "").layers[0].frame);
        let g = p.plot_panels(Template::Line, &singles(&ys), &layout).unwrap();
        assert_eq!(plot_ys(&p, g, 0), vec![ys[0], ys[4]]);
        assert_eq!(plot_ys(&p, g, 1), vec![ys[1], ys[5]]);
        assert_eq!(plot_ys(&p, g, 2), vec![ys[2]]);
        assert_eq!(plot_ys(&p, g, 3), vec![ys[3]]);
        let graph = p.graph(g).unwrap();
        // Twice the Line template's page in both directions; no links.
        let line = Template::Line.new_graph(WindowId(0), "").page;
        assert_eq!((graph.page.width_pt, graph.page.height_pt), (2.0 * line.width_pt, 2.0 * line.height_pt));
        assert!(graph.layers.iter().all(|l| l.link.is_none() && l.x_axis.show_tick_labels));
        // The second plot of a panel takes the palette's second color.
        let layer = &graph.layers[0];
        assert_eq!(layer.plots[1].line.color, layer.palette.colors[1]);
        // Three groups in a 2 x 2 grid give three panels; the fourth cell stays empty.
        let g = p.plot_panels(Template::Line, &singles(&ys[..3]), &layout).unwrap();
        let graph = p.graph(g).unwrap();
        assert_eq!(graph.layers.len(), 3);
        let tops: Vec<f64> = graph.layers.iter().map(|l| l.frame.top).collect();
        assert!(tops[0] == tops[1] && tops[2] > tops[0], "{tops:?}");
    }

    #[test]
    fn panel_graphs_need_groups_existing_columns_and_a_one_layer_template() {
        let (mut p, ys) = four_ys();
        let before = p.windows.len();
        let stack = PanelLayout::stack(2);
        assert_eq!(p.plot_panels(Template::Line, &[], &stack), Err(ProjectError::Panels(PanelError::NoGroups)));
        let missing = ColumnId(999);
        assert_eq!(
            p.plot_panels(Template::Line, &[vec![ys[0]], vec![missing]], &stack),
            Err(ProjectError::NoSuchColumn(missing))
        );
        assert_eq!(
            p.plot_panels(Template::DoubleY, &singles(&ys[..2]), &stack),
            Err(ProjectError::Panels(PanelError::Template("double-y")))
        );
        let bad = PanelLayout { margin_left: 60.0, margin_right: 40.0, ..stack };
        assert_eq!(
            p.plot_panels(Template::Line, &singles(&ys[..2]), &bad),
            Err(ProjectError::Panels(PanelError::NoRoom))
        );
        assert_eq!(p.windows.len(), before, "no graph is left behind");
        // A group may hold several columns; an empty group gives an empty panel.
        let g = p.plot_panels(Template::Line, &[vec![ys[0], ys[1]], vec![]], &stack).unwrap();
        assert_eq!(plot_ys(&p, g, 0), vec![ys[0], ys[1]]);
        assert!(plot_ys(&p, g, 1).is_empty());
    }

    #[test]
    fn a_right_y_axis_belongs_to_the_panel_it_is_added_to() {
        let (mut p, ys) = four_ys();
        let g = p.plot_panels(Template::Line, &singles(&ys[..2]), &PanelLayout::stack(2)).unwrap();
        let r = p.add_right_y_layer(g, 1).unwrap();
        assert_eq!(r, 2);
        assert_eq!(p.add_right_y_layer(g, 1), Ok(2), "asked again, the same layer");
        assert_eq!(p.add_right_y_layer(g, 2), Ok(2), "asked from the right layer itself");
        let graph = p.graph(g).unwrap();
        assert_eq!(graph.link_parent(2), Some(0), "links go to the root");
        assert_eq!(graph.layers[2].frame, graph.layers[1].frame, "it covers panel 1");
        assert_eq!(graph.same_frame(1), vec![1, 2]);
        assert_eq!(graph.right_y_member(0), None, "panel 0 has no right axis");
        assert_eq!(graph.layers[1].legend.scope, LegendScope::Graph);
        assert_eq!(graph.layers[0].legend.scope, LegendScope::Layer);
        assert_eq!(graph.panels(), vec![0, 1]);
        // A panel that does not share X with the root cannot get one.
        let side = PanelLayout { link_x: false, link_y: true, ..PanelLayout::stack(2) };
        let g = p.plot_panels(Template::Line, &singles(&ys[..2]), &side).unwrap();
        assert_eq!(p.add_right_y_layer(g, 1), Err(ProjectError::Panels(PanelError::RightAxis)));
        assert_eq!(p.add_right_y_layer(g, 0), Ok(2), "the root can");
    }

    #[test]
    fn json_round_trip_keeps_linked_layers() {
        let (mut p, ys) = four_ys();
        let g = p.plot_columns(Template::DoubleY, &ys).unwrap();
        let json = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(back.graph(g), p.graph(g));
        assert_eq!(back.graph(g).unwrap().right_y_member(0), Some(1));
    }

    #[test]
    fn append_brings_the_windows_over_with_fresh_ids_and_graphs_keep_their_data() {
        let mut here = Project::new();
        let b = here.add_workbook("");
        here.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0])).unwrap();
        let mine = here.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0, 6.0])).unwrap();
        here.plot_columns(Template::Line, &[mine]).unwrap();

        let mut other = Project::new();
        let ob = other.add_workbook("XRD");
        other.add_column(ob, 0, Designation::X, ColumnData::numeric(vec![10.0, 20.0, 30.0])).unwrap();
        let theirs = other.add_column(ob, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        other.plot_columns(Template::Line, &[theirs]).unwrap();

        let before = here.windows.len();
        let (new, dropped) = here.append(other, "XRD project");
        assert_eq!((new.len(), dropped), (2, 0));
        assert_eq!(here.windows.len(), before + 2);
        let names: Vec<&str> = here.windows.iter().map(|w| w.name()).collect();
        let unique: std::collections::HashSet<String> = names.iter().map(|n| n.to_lowercase()).collect();
        assert_eq!(unique.len(), names.len(), "names stay unique: {names:?}");
        let graph = here.graph(new[1]).unwrap();
        let y = graph.layers[0].plots[0].y;
        assert_eq!(here.numeric(y).unwrap(), [1.0, 2.0, 3.0], "the appended graph plots its own column");
        assert_eq!(here.numeric(mine).unwrap(), [5.0, 6.0], "this project's data is untouched");
        assert_eq!(here.root.folders.last().unwrap().name, "XRD project");
        let fresh = here.new_column_id();
        assert!(fresh.0 > y.0, "new ids come after the appended ones");
    }

    #[test]
    fn append_windows_puts_the_windows_in_the_root_folder_without_a_new_folder() {
        let mut here = Project::new();
        here.add_workbook("");
        let mut other = Project::new();
        let ob = other.add_workbook("");
        other.add_column(ob, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        let (ids, dropped) = here.append_windows(other);
        assert_eq!((ids.len(), dropped), (1, 0));
        assert!(here.root.folders.is_empty());
        assert_eq!(here.windows.len(), 2);
        assert_ne!(here.windows[1].name(), here.windows[0].name(), "a clash is renamed");
    }

    #[test]
    fn a_window_appended_twice_takes_the_next_free_names_and_keeps_its_long_name() {
        // Origin 2016 (T732, re-workspace/scratch/t732/wf2.out.txt): a workbook file opened twice next to Book1 gave
        // Book2 and Book3, both with the long name "My data".
        let mut here = Project::new();
        let book = here.add_workbook("");
        here.workbook_mut(book).unwrap().long_name = "My data".into();
        for _ in 0..2 {
            let mut other = Project::new();
            let ob = other.add_workbook("");
            other.workbook_mut(ob).unwrap().long_name = "My data".into();
            here.append_windows(other);
        }
        let names: Vec<(String, String)> = here.workbooks().map(|b| (b.name.clone(), b.long_name.clone())).collect();
        let want = ["Book1", "Book2", "Book3"].map(|n| (n.to_string(), "My data".to_string()));
        assert_eq!(names, want);
    }

    #[test]
    fn append_renames_the_books_that_formulas_of_the_appended_windows_read() {
        let mut here = Project::new();
        here.add_workbook("");
        here.add_workbook("");
        let mut other = Project::new();
        let a = other.add_workbook("");
        let b = other.add_workbook("");
        other.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let ca = other.add_column(a, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0])).unwrap();
        other.set_column_values(ca, "[Book2]Sheet1!col(A) * 10", None).unwrap();
        let (ids, _) = here.append(other, "x");
        let names: Vec<String> = ids.iter().map(|i| here.window(*i).unwrap().name().to_string()).collect();
        assert_eq!(names, ["Book3", "Book4"]);
        let formula = here
            .windows
            .iter()
            .flat_map(|w| match w {
                Window::Workbook(b) => {
                    b.sheets.iter().flat_map(|s| s.columns.iter()).filter_map(|c| c.formula.clone()).collect()
                }
                Window::Graph(_) | Window::Notes(_) | Window::Matrix(_) | Window::Layout(_) => Vec::new(),
            })
            .next();
        assert_eq!(formula.as_deref(), Some("[Book4]Sheet1!col(A) * 10"));
    }

    #[test]
    fn replacing_book_names_in_one_pass_never_changes_a_name_twice() {
        let renames = [("Book1".to_string(), "Book2".to_string()), ("Book2".to_string(), "Book3".to_string())];
        assert_eq!(
            replace_book_references("[book1]S!col(A) + [Book2]S!col(A) + [Other]S!col(A) + [x", &renames),
            "[Book2]S!col(A) + [Book3]S!col(A) + [Other]S!col(A) + [x"
        );
    }

    fn book_with_rule(p: &mut Project) -> (WindowId, ColumnId) {
        let b = p.add_workbook("");
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let sheet = &mut p.workbook_mut(b).unwrap().sheets[0];
        let rule = crate::condformat::CondFormat::new(
            sheet,
            crate::condformat::CondRange::whole_columns(vec![c]),
            crate::condformat::Rule::min_max(),
        );
        sheet.cond_formats.push(rule);
        (b, c)
    }

    fn rule_columns(p: &Project, b: WindowId) -> Vec<ColumnId> {
        p.workbook(b).unwrap().sheets[0].cond_formats[0].range.columns.clone()
    }

    #[test]
    fn duplicate_window_and_append_remap_the_rules() {
        let mut p = Project::new();
        let (b, _) = book_with_rule(&mut p);
        let copy = p.duplicate_window(b).unwrap();
        let col = p.workbook(copy).unwrap().sheets[0].columns[0].id;
        assert_eq!(rule_columns(&p, copy), vec![col]);

        let mut other = Project::new();
        let (ob, oc) = book_with_rule(&mut other);
        let (new, _) = p.append(other, "f");
        let _ = (ob, oc);
        let col = p.workbook(new[0]).unwrap().sheets[0].columns[0].id;
        assert_eq!(rule_columns(&p, new[0]), vec![col]);
    }

    #[test]
    fn duplicate_window_and_append_remap_the_notes() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        p.workbook_mut(b).unwrap().sheets[0].set_note(c, 1, "n");
        let copy = p.duplicate_window(b).unwrap();
        let col = p.workbook(copy).unwrap().sheets[0].columns[0].id;
        assert_ne!(col, c);
        assert_eq!(p.workbook(copy).unwrap().sheets[0].note(col, 1), Some("n"));
        assert_eq!(p.workbook(b).unwrap().sheets[0].note(c, 1), Some("n"));

        let mut other = Project::new();
        let ob = other.add_workbook("");
        let oc = other.add_column(ob, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        other.workbook_mut(ob).unwrap().sheets[0].set_note(oc, 0, "o");
        let (new, _) = p.append(other, "f");
        let col = p.workbook(new[0]).unwrap().sheets[0].columns[0].id;
        assert_eq!(p.workbook(new[0]).unwrap().sheets[0].note(col, 0), Some("o"));
    }

    #[test]
    fn duplicate_window_and_append_remap_the_cell_formats() {
        use crate::cellformat::{CellFormat, FormatTarget, LabelKind};
        let bold = CellFormat { bold: Some(true), ..Default::default() };
        let mut p = Project::new();
        let b = p.add_workbook("");
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let s = &mut p.workbook_mut(b).unwrap().sheets[0];
        s.apply_cell_format(FormatTarget::cells(vec![c], 1, None), bold.clone());
        s.apply_cell_format(FormatTarget::label_rows(vec![c], vec![LabelKind::Units]), bold.clone());
        let copy = p.duplicate_window(b).unwrap();
        let sheet = &p.workbook(copy).unwrap().sheets[0];
        let col = sheet.columns[0].id;
        assert_ne!(col, c);
        assert!(sheet.cell_format_at(col, 1).bold && !sheet.cell_format_at(col, 0).bold);
        assert!(sheet.format_index().resolve_label(sheet, col, &LabelKind::Units).bold);
        assert!(p.workbook(b).unwrap().sheets[0].cell_format_at(c, 1).bold, "the original keeps its own ids");

        let mut other = Project::new();
        let ob = other.add_workbook("");
        let oc = other.add_column(ob, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        other.workbook_mut(ob).unwrap().sheets[0].apply_cell_format(FormatTarget::whole_columns(vec![oc]), bold);
        let (new, _) = p.append(other, "f");
        let sheet = &p.workbook(new[0]).unwrap().sheets[0];
        assert!(sheet.cell_format_at(sheet.columns[0].id, 0).bold);
    }

    #[test]
    fn append_remaps_the_column_ids_inside_plot_styles() {
        use crate::graph::PlotKind;
        let mut here = Project::new();
        let hb = here.add_workbook("");
        for i in 0..5 {
            here.add_column(hb, 0, Designation::Y, ColumnData::numeric(vec![100.0 + i as f64])).unwrap();
        }

        let mut other = Project::new();
        let ob = other.add_workbook("");
        let mut cols = Vec::new();
        for i in 0..4 {
            let d = ColumnData::numeric(vec![i as f64, i as f64 + 0.5, i as f64 + 1.0]);
            cols.push(other.add_column(ob, 0, Designation::Y, d).unwrap());
        }
        let g = other.plot_columns(Template::Line, &[cols[0]]).unwrap();
        {
            let plot = &mut other.graph_mut(g).unwrap().layers[0].plots[0];
            plot.kind = PlotKind::Treemap;
            plot.treemap.categories = vec![cols[1], cols[2]];
            plot.treemap.order_column = Some(cols[3]);
            plot.sunburst.categories = vec![cols[2], cols[1]];
            plot.parallel.color = Some(cols[3]);
        }
        {
            let l = &mut other.graph_mut(g).unwrap().layers[0];
            l.x_axis.rug.plot = Some(cols[0]);
            l.y_axis.rug_opposite.plot = Some(cols[0]);
            let mut sl = crate::graph::SlopeAnnotation::new(cols[0], 0, 2);
            sl.x = Some(cols[1]);
            l.slopes.push(sl);
        }
        let (new, _) = here.append(other, "f");
        let graph = here.graph(new[1]).unwrap();
        let l = &graph.layers[0];
        let plot = &l.plots[0];
        let data = |id: ColumnId| here.numeric(id).unwrap().to_vec();
        let want = |i: usize| vec![i as f64, i as f64 + 0.5, i as f64 + 1.0];
        assert_eq!(data(plot.y), want(0));
        assert_eq!(plot.treemap.categories.iter().map(|&c| data(c)).collect::<Vec<_>>(), vec![want(1), want(2)]);
        assert_eq!(data(plot.treemap.order_column.unwrap()), want(3));
        assert_eq!(plot.sunburst.categories.iter().map(|&c| data(c)).collect::<Vec<_>>(), vec![want(2), want(1)]);
        assert_eq!(data(plot.parallel.color.unwrap()), want(3));
        assert_eq!(data(l.x_axis.rug.plot.unwrap()), want(0));
        assert_eq!(data(l.y_axis.rug_opposite.plot.unwrap()), want(0));
        assert_eq!(l.x_axis.rug_opposite.plot, None, "an unset rug choice stays unset");
        assert_eq!(data(l.slopes[0].plot), want(0), "a slope annotation follows its plot's column");
        assert_eq!(data(l.slopes[0].x.unwrap()), want(1), "and its plot's X column");
    }
}
