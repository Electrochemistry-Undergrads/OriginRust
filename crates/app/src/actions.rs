//! Things the user asked for during one frame.
//!
//! Widgets do not change the project while they are being drawn (they only
//! read it). They push an [`Action`]; the application applies all actions
//! after the frame's drawing is done. This keeps borrowing simple and gives
//! every change one place where it becomes an undo step.

use crate::dialogs::analysis::AnalysisKind;
use crate::dialogs::fit::FitKind;
use crate::dialogs::fit_more::FitMoreKind;
use crate::dialogs::graph_props::PropsTab;
use crate::panels::PanelId;
use argos_core::graph::PlotKind;
use argos_core::template::Template;
use argos_core::{ColumnId, Designation, WindowId};
use std::path::PathBuf;

/// The folders of Help > Open Folder (T787): where Argos keeps copies of projects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyFolder {
    /// The recovery files of the autosave.
    Autosave,
    /// The previous versions of saved projects.
    Backup,
    /// Projects whose changes were not saved.
    Unsaved,
}

/// How Copy writes the cells (the Copy submenu of the Edit menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyKind {
    /// What the cells show.
    Plain,
    /// Every digit of the numbers.
    FullPrecision,
    /// The label rows above the values, which are written as shown.
    WithLabels,
    /// Copy (formula), Copy (label rows), Copy (formula and label rows), Copy All (T88): whole
    /// columns only, as Origin's.
    Part(argos_core::clipboard::CopyPart),
}

/// What to do with the selected cells of a worksheet.
#[derive(Debug, Clone, PartialEq)]
pub enum CellOp {
    Copy(CopyKind),
    Cut,
    /// Paste what is on the clipboard: asks the system for the text, which comes back as `PasteText`.
    Paste,
    /// Edit > Paste Transpose: as `Paste`, and the text that comes back is pasted transposed.
    PasteTranspose,
    PasteText(String),
    /// Edit > Set As Begin / Set As End: the top (or bottom) selected row becomes the first (or
    /// last) row of each selected column's data range.
    SetRangeEnd(argos_core::data_range::RangeEnd),
    /// Empty the cells (the Delete key).
    Clear,
    /// Store the same text in every selected cell (Ctrl+Enter in the cell editor).
    Fill(String),
    /// Column > Mask > Apply, Remove or Swap on the selected cells.
    Mask(argos_core::sheetops::MaskOp),
    /// Edit > Insert: blank rows above the selected rows (only in the selected columns for a
    /// block of cells), or new columns left of the selected columns.
    Insert,
    /// Edit > Delete: the selected rows (only in the selected columns for a block of cells) or
    /// the selected columns.
    Delete,
    /// Edit > Paste Link (false) or Paste Link Transpose (true): link the cells from the clicked one
    /// to the block last copied (T211).
    PasteLink(bool),
    /// Edit > Remove Links: the selected cells keep their values and lose their links (T211).
    RemoveLinks,
}

/// One of the label rows above the data of a column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabelRow {
    LongName,
    Units,
    Comments,
    /// The F(x)= row: editing it opens Set Column Values.
    Formula,
    /// The read-only summary of a column's own X values.
    SamplingInterval,
    /// The Sparklines row (T175): a small line of the column's values, read-only.
    Sparklines,
    /// The Categories row (T187): the categories of a categorical column, read-only.
    Categories,
    /// The Filter row (T92): the worksheet filter's condition, read-only.
    Filter,
    /// A user parameter row, by name.
    Param(String),
}

/// What to do with a sheet tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetOp {
    /// A new empty sheet after the last one.
    Add,
    /// A new empty sheet before the active one.
    Insert,
    Delete,
    Duplicate,
    /// Duplicate Without Data: the columns and labels of the sheet in a new last sheet (T90).
    DuplicateWithoutData,
    /// Mirror Sheet: a new last sheet whose columns follow the sheet's columns (T586).
    Mirror,
    /// Sheet Name to Show: what the sheet's tab shows (T90).
    ShowName(argos_core::sheet_tab::SheetLabel),
    /// The corner menu's View switches: show or hide a label row, the row labels or grid lines (T92).
    ToggleView(argos_core::sheet_view::ViewSwitch),
    /// Navigate...: the window that lists the sheets and goes to one (T93).
    Navigate,
    /// Open the window that asks for a new name.
    RenameDialog,
    /// Add Notes as Sheet: a Notes sheet after the last sheet (T188).
    AddNotes,
    /// Add Graph as Sheet...: the window that picks the graph (T190).
    AddGraph,
    /// The corner menu's Add User Parameter Row...: the window that asks its name (T309).
    AddParamRow,
    /// Activate this sheet in every workbook of the book's Explorer folder that has a sheet of the
    /// same name (Origin 2027, T277).
    ActivateInFolder,
}

/// An edit of one object of a graph, from the graph window (Origin's right-click menus).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GraphOp {
    /// Change Plot to: line, scatter, line + symbol, column.
    SetPlotKind { layer: usize, plot: usize, kind: PlotKind },
    /// Move to Right Y Axis / Move to Left Y Axis: the plot goes to the right Y layer of its
    /// panel (made when there is none) or back to the panel's own layer.
    MovePlotToAxis { layer: usize, plot: usize, right: bool },
    /// Move to Layer N: the plot goes to another layer of the graph, with that layer's axes (T61).
    MovePlotToLayer { layer: usize, plot: usize, to: usize },
    /// Hide Data Plot.
    HidePlot { layer: usize, plot: usize },
    /// Change X / Change Y: the plot reads another column of its sheet (`y` false for X). The axis
    /// limits are not touched.
    SetPlotColumn { layer: usize, plot: usize, y: bool, column: argos_core::ColumnId },
    /// Ungroup: the plots of the plot's group become single plots, keeping their look.
    Ungroup { layer: usize, plot: usize },
    /// Remove Trendline: the plot's last trendline goes.
    RemoveTrendline { layer: usize, plot: usize },
    /// Hide Axis (`y` false for the X axis).
    HideAxis { layer: usize, y: bool },
    /// Hide Grids, or show the major grid lines again.
    ToggleGrids { layer: usize, y: bool },
    /// Rescale To Show All: automatic limits on both axes of the layer.
    Rescale { layer: usize },
    /// Exchange X-Y Axes: the settings of the two axes and the X and Y columns of every plot trade places.
    /// A layer with a plot against the row number (no X column) is left as it is.
    ExchangeAxes { layer: usize },
    /// Graph > Offset Grouped Data in Layer: the layer's stack mode. Choosing the mode the layer
    /// already has changes nothing and makes no undo step.
    SetStack { layer: usize, stack: argos_core::graph::Stack },
    /// Axis Zoom In and Axis Zoom Out: the axis range shrinks or grows about its middle.
    AxisZoom { layer: usize, y: bool, zoom_in: bool },
    /// Axis Center: the axis keeps its span and moves so that the value at `page` (the right-clicked
    /// page point, in points) becomes the middle of its range. The range becomes fixed.
    AxisCenter { layer: usize, y: bool, page: (f64, f64) },
    /// Delete on the legend: it is hidden.
    HideLegend { layer: usize },
    /// The legend's Bring to the front (`front`) / Push to the back, over or under the labels and drawn
    /// objects (T152).
    OrderLegend { layer: usize, front: bool },
    /// An axis title's Bring to the front (`front`) / Push to the back (T153).
    OrderTitle { layer: usize, y: bool, front: bool },
    /// The legend's Push to back of data (`behind`) / Bring to front of data (T152).
    LegendBehindData { layer: usize, behind: bool },
    /// Text Color Follows Plot in the legend's context menu.
    LegendTextColorFollowsPlot { layer: usize, enabled: bool },
    /// Text Color Follows Plot in an X or Y axis title's context menu.
    TitleTextColorFollowsPlot { layer: usize, y: bool, enabled: bool },
    /// Reconstruct Legend: the entries are made again from the plots (the automatic text); a title stays.
    ReconstructLegend { layer: usize },
    /// Update Legend: custom legend text is kept; lines of plots that are gone are dropped and
    /// lines for plots that the text does not mention are added. Automatic text needs no update.
    UpdateLegend { layer: usize },
    /// Delete on an axis title: it is hidden.
    HideTitle { layer: usize, y: bool },
    /// Delete on a free text label.
    DeleteLabel { layer: usize, label: usize },
    /// Delete on a drawn line, arrow, rectangle or ellipse.
    DeleteShape { layer: usize, shape: usize },
    /// Delete on a slope annotation.
    DeleteSlope { layer: usize, slope: usize },
    /// Delete on a straight line.
    DeleteStraightLine { layer: usize, line: usize },
    /// Add Color Scale / Add Bubble Scale (T80): a scale of the layer's mapped plot beside the frame.
    AddScale { layer: usize, kind: argos_core::layer_scale::LayerScaleKind },
    /// Delete on a colour scale or bubble scale.
    DeleteScale { layer: usize, scale: usize },
    /// Move a drawn object to the top or bottom of its own layer's shape stack.
    OrderShape { layer: usize, shape: usize, front: bool },
    /// A text label's Bring to the front / Push to the back (T137): the top or bottom of its layer's labels,
    /// which are drawn in order.
    OrderLabel { layer: usize, label: usize, front: bool },
    /// Hide Layer (every plot of the layer is hidden).
    HideLayer { layer: usize },
    /// Hide Other Layers.
    HideOtherLayers { layer: usize },
    /// The Data menu's data markers and display range (T118); `layer` is the active layer.
    DataMarkers { layer: usize, op: MarkerOp },
    /// Graph > New Layer(Axes) and the Graph toolbar: a layer of `kind` next to the active layer `layer`.
    AddLayer { layer: usize, kind: argos_core::layers::NewLayerKind },
    /// Delete Layer of the layer icon: the layer goes, its children become independent.
    DeleteLayer { layer: usize },
}

/// The tool of a graph window (the Tools toolbar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GraphTool {
    #[default]
    Pointer,
    /// The Data Reader.
    Reader,
    /// The Text tool: the next click on the page places a text label.
    Text,
    /// A drawing tool (Line, Arrow, Rectangle, Circle): a drag on the graph draws one object.
    Draw(argos_core::shape::ShapeKind),
    /// The Slope tool: two clicks on data points of one plot mark the slope between them.
    Slope,
    /// One of the Data menu's tools (Mask, Move, Remove Bad Data Points).
    Data(DataTool),
    /// Zoom In (a mode): the next click on the page zooms in at that point.
    ZoomIn,
    /// The Pan tool: a drag on the page moves the view.
    Pan,
    /// The Tools-bar Scale In: a rectangle drag rescales the active layer's axes (T69).
    ScaleIn,
    /// The Tools-bar Scale Out: a click or drag steps back to the previous scale (T69).
    ScaleOut,
    /// Held R over a 3D layer: a drag turns its view (T172); no other tool works meanwhile.
    Rotate3d,
}

/// A change of a graph window's view (screen-only; the graph is not changed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewOp {
    /// Zoom Out: half the zoom, down to 25 percent.
    ZoomOut,
    /// The Standard toolbar's zoom combo, as a whole percentage of the fitted page.
    SetZoom(u32),
    /// Whole Page: the page fits the window.
    WholePage,
    /// Zoom All: the page and all objects fit the window (T69).
    ZoomAll,
}

/// The tools of a graph's Data menu that act on the points of a plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataTool {
    /// Data > Mask Data Points: a drag masks the points in a rectangle, a click on a masked point
    /// unmasks it.
    Mask,
    /// Data > Move Data Points: a drag moves a point, changing its X and Y cells.
    Move,
    /// Data > Remove Bad Data Points: a click sets the Y cell of a point missing.
    RemoveBad,
    /// Data > Mark Data Range: a click on a point moves the nearer data marker of its plot there (T118).
    MarkRange,
}

/// A change of the data markers or the display range of a graph (T118).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerOp {
    /// Mark Data Range: markers at the ends of plot `plot` of the layer.
    Mark { plot: usize },
    /// A marker moved: the plot's markers are now on rows `a` and `b`.
    Move { plot: usize, a: usize, b: usize },
    /// Clear Data Markers.
    Clear,
    /// Set Display Range.
    SetRange,
    /// Reset to Full Range.
    ResetRange,
    /// Data > Analysis Markers > Hide, Show Partial Ranges, Show All (T135), for every layer of the graph.
    Show(argos_core::data_markers::MarkerShow),
    /// Data > Analysis Markers > Tiny, Small, Medium, Large (T135).
    Size(argos_core::data_markers::MarkerSize),
}

/// A change of worksheet cells made from a graph's Data menu tools (one undo step each).
#[derive(Debug, Clone, PartialEq)]
pub enum DataEdit {
    /// Masks or unmasks the Y cells of points.
    Mask { cells: Vec<argos_core::DataCell>, masked: bool },
    /// Sets the Y cells of points missing.
    RemoveBad { cells: Vec<argos_core::DataCell> },
    /// Moves a point: its Y cell and, when the plot has an X column, its X cell.
    Move { y: (argos_core::DataCell, f64), x: Option<(argos_core::DataCell, f64)> },
    /// Cluster gadget's Clear Data: sets the Y cells of the points missing (the rows stay).
    Clear { cells: Vec<argos_core::DataCell> },
    /// Cluster gadget's Delete Worksheet Rows: deletes the whole rows that hold the points.
    DeleteRows { cells: Vec<argos_core::DataCell> },
}

/// Which File > Import item opened the file chooser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportPick {
    /// One file (Ctrl+K).
    Single,
    /// Several files.
    Multiple,
    /// Several files, with the comma preset as the delimiter.
    Csv,
    /// Excel workbooks (File > Import > Excel).
    Excel,
    /// PDF files (File > Import > PDF Tables, T463).
    Pdf,
}

/// A change to a sticky note from its strip (T421).
#[derive(Debug, Clone, PartialEq)]
pub enum StickyChange {
    Text(String),
    Color(argos_core::sticky::NoteColor),
    Collapsed(bool),
}

#[derive(Debug, Clone)]
pub enum Action {
    /// Window > Sticky Note (T421): pin a note to the window, or to the workbook's active sheet when `sheet`.
    AddStickyNote {
        window: WindowId,
        sheet: bool,
    },
    /// A sticky note's strip: change its text, colour or collapsed state (T421).
    EditStickyNote {
        target: argos_core::sticky::NoteTarget,
        change: StickyChange,
    },
    /// A sticky note's Delete Note button (T421).
    RemoveStickyNote {
        target: argos_core::sticky::NoteTarget,
    },
    NewProject,
    /// File > New > Graph and the Standard toolbar button: an empty graph.
    NewGraph,
    /// File > Save Project without Data...: a copy without values to a file of its own.
    SaveProjectWithoutData,
    /// File > Duplicate Project without Data: an unsaved copy without values replaces the project.
    DuplicateProjectWithoutData,
    OpenProject,
    SaveProject,
    SaveProjectAs,
    /// File > Save Window As...: ask for a name and write this window (a workbook, or a graph with
    /// the workbooks and matrix books it reads) to a window file.
    SaveWindowAs(WindowId),
    /// File > Save Template As...: ask for a name and save the graph's look, or the workbook's
    /// structure (T160), as a user template.
    SaveTemplateAs(WindowId),
    /// File > Save Workbook As Analysis Template...: ask for a name and save the workbook's structure
    /// with its recalculating analysis runs (T163).
    SaveAnalysisTemplateAs(WindowId),
    /// Plot > User Templates > Manage...: rename and delete the saved templates.
    ManageTemplates,
    /// File > Batch Processing...: the window that runs a workbook template on data files (T165).
    BatchProcessing,
    /// Batch Peak Analysis Using Theme...: the window that runs a Peak Analyzer theme on these curves
    /// (none: the curves a plot of the active sheet would show) (T169).
    BatchPeaks {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    /// File > New > Notes and the Standard toolbar's New Notes (T154).
    NewNotes,
    /// File > New > Matrix and the Standard toolbar's New Matrix (T192): a matrix book with one
    /// sheet of Origin's default size (32 x 32 missing values), one undo step.
    NewMatrix,
    /// File > New > Layout and the Standard toolbar's New Layout (T237): an empty layout page.
    NewLayout,
    /// A layout item moved or resized with the mouse (T237 slice 2): its new rectangle in page
    /// fractions, one undo step.
    LayoutSetItem {
        layout: WindowId,
        index: usize,
        rect: (f64, f64, f64, f64),
        resize: bool,
    },
    /// A graph, worksheet or text put on a layout page with a click or a drag (T237): its content
    /// and rectangle in page fractions.
    LayoutPlace {
        layout: WindowId,
        content: argos_core::layout_page::LayoutContent,
        rect: (f64, f64, f64, f64),
    },
    /// Rotate Page in a layout page's right-click menu (T237): width and height change places (`LayoutPage::rotate`).
    LayoutRotate {
        layout: WindowId,
    },
    /// Paste on a layout page (T823): what the clipboard holds, at the page point `at`, or where the page was
    /// clicked last.
    LayoutPaste {
        layout: WindowId,
        at: Option<(f64, f64)>,
    },
    /// Paste Link and Paste Link Transpose on a layout page (T823).
    LayoutPasteLink {
        layout: WindowId,
        at: Option<(f64, f64)>,
        transpose: bool,
    },
    /// Ctrl+C and Ctrl+X with an item of a layout page selected (T823).
    LayoutCopyItem {
        layout: WindowId,
        index: usize,
        cut: bool,
    },
    /// Insert Images From Files... on a layout page (T823): the file picker.
    LayoutPickImage {
        layout: WindowId,
        at: Option<(f64, f64)>,
    },
    /// Puts the chosen picture files on a layout page, the first with its top left corner at `at`; without a point
    /// one picture waits for a click (T823).
    LayoutInsertImage {
        layout: WindowId,
        at: Option<(f64, f64)>,
        pictures: Vec<argos_core::layout_page::LayoutPicture>,
    },
    /// New Table... on a layout page (T823), or a double-click on table `index` there.
    LayoutTable {
        layout: WindowId,
        index: Option<usize>,
        at: Option<(f64, f64)>,
    },
    /// Layout > Set Picture Holder and Clear Picture Holder (T823): one undo step.
    LayoutHolder {
        layout: WindowId,
        index: usize,
        on: bool,
    },
    /// Delete on a selected layout item (T237 slice 2): one undo step.
    LayoutDeleteItem {
        layout: WindowId,
        index: usize,
    },
    /// Layout > Add Text... (`index` `None`) or a double-click on layout text (T237 slice 8): the
    /// text window.
    LayoutText {
        layout: WindowId,
        index: Option<usize>,
        /// Where new text goes (page fractions), from the page's right-click menu; `None` waits for
        /// a click.
        at: Option<(f64, f64)>,
    },
    /// Layout > Add Rectangle / Ellipse / Line (T237 slice 11): one undo step.
    LayoutAddShape {
        layout: WindowId,
        shape: argos_core::layout_page::LayoutShape,
        arrow: bool,
    },
    /// A double-click on a drawn layout object (T237 slice 11): its properties window.
    LayoutShape {
        layout: WindowId,
        index: usize,
    },
    /// Format > Layout Page... [F2] (T237 slices 4 and 6): the window that sets the page size and
    /// colour of `layout`.
    LayoutPageSetup {
        layout: WindowId,
    },
    /// Layout > Export Page as Image... (T237 slice 3): asks for a file and writes the page.
    LayoutExport {
        layout: WindowId,
    },
    /// Layout > Add Graph... (T237): the window that adds a graph's picture to `layout`.
    LayoutAddGraph {
        layout: WindowId,
        /// Layout > Add Worksheet... (T237 slice 5): a worksheet's picture instead.
        sheets: bool,
    },
    /// File > Import > Binary 2D Array...: choose a file, then its options window (T199).
    ImportBinary2d,
    /// File > Import > Image...: choose a picture; it becomes a matrix book of gray levels (T204).
    ImportImage,
    /// File > New > Function Plot (T213): opens the function window for a graph made on OK.
    NewFunctionPlot,
    /// Plot > Profile (T234): the profile window for matrix `book`, or for the matrix shown by the
    /// contour of `graph`.
    Profile {
        book: Option<WindowId>,
        graph: Option<WindowId>,
    },
    /// Plot > Contour/Heat Map > Ternary Contour (T226).
    TernaryContour {
        a: argos_core::ColumnId,
        b: argos_core::ColumnId,
        c: argos_core::ColumnId,
        z: argos_core::ColumnId,
    },
    /// Plot > Contour/Heat Map > Polar Contour (T225): a polar contour of `z` over `theta` and `r`.
    PolarContour {
        theta: argos_core::ColumnId,
        r: argos_core::ColumnId,
        z: argos_core::ColumnId,
    },
    /// Ctrl+C or Edit > Copy in a matrix window: the selected cells to the clipboard (T192).
    MatrixCopy {
        id: WindowId,
    },
    /// A typed matrix cell (T192): `None` clears it (missing). One undo step.
    SetMatrixCell {
        id: WindowId,
        sheet: usize,
        row: usize,
        col: usize,
        value: Option<f64>,
    },
    /// Worksheet > Convert to Matrix > Direct (T192 slice 4): converts `columns` (all of the active
    /// sheet when empty). One undo step.
    ConvertToMatrix {
        book: WindowId,
        columns: Vec<argos_core::ColumnId>,
    },
    /// Worksheet > Convert to Matrix > XYZ Gridding...: opens its window, which starts with `columns` (T789).
    XyzGridding {
        book: WindowId,
        columns: Vec<argos_core::ColumnId>,
    },
    /// Analysis > Mathematics > XYZ > Interpolate Z from XY: opens its window for `columns` (T789).
    InterpolateZ {
        book: WindowId,
        columns: Vec<argos_core::ColumnId>,
    },
    /// Worksheet > Convert to Matrix > Expand...: opens its window for `columns` (all of the active sheet when
    /// empty), T818.
    ExpandToMatrix {
        book: WindowId,
        columns: Vec<argos_core::ColumnId>,
    },
    /// An Image menu command on the active sheet of matrix book `id` (T207).
    ImageCmd {
        id: WindowId,
        cmd: crate::menus::ImageCmd,
    },
    /// A Matrix menu command on the active sheet of matrix book `id` (T192 slice 3).
    MatrixCmd {
        id: WindowId,
        cmd: crate::menus::MatrixCmd,
    },
    /// A heat map or contour graph of a matrix sheet (its active one) or of XYZ columns (T192).
    PlotField {
        template: argos_core::template::FieldTemplate,
        matrix: Option<WindowId>,
        xyz: Option<(argos_core::ColumnId, argos_core::ColumnId, argos_core::ColumnId)>,
    },
    /// A matrix book's sheet tab was clicked (view state, no undo step).
    SetMatrixSheet {
        id: WindowId,
        sheet: usize,
    },
    /// The text of a Notes window after editing: one undo step.
    SetNotesText {
        id: WindowId,
        text: String,
    },
    /// A data cell's Insert Graph...: the window that picks the graph (T194).
    PickCellGraph {
        column: ColumnId,
        row: usize,
    },
    /// Put a graph in a data cell or take it out (T194), one undo step.
    SetCellGraph {
        column: ColumnId,
        row: usize,
        graph: Option<WindowId>,
    },
    /// Set Data Style > Rich Text on or off for the selected cells of the active sheet (T208).
    SetRichText {
        book: WindowId,
        on: bool,
    },
    /// Set Data Style > Wrap Text on or off for the selected cells of the active sheet (T753).
    SetWrapText {
        book: WindowId,
        on: bool,
    },
    /// Set Data Style > Float on or off for the selected cells of the active sheet (T214).
    SetFloat {
        book: WindowId,
        on: bool,
    },
    /// The graph page's Insert Images From Files...: the file picker (T216).
    PickGraphImage {
        graph: WindowId,
        layer: usize,
        page: (f64, f64),
    },
    /// Puts PNG pictures on a graph layer, the first with its top left corner at the page point, each next one
    /// stepped right and down from the one before; one undo step (T216, T823).
    InsertGraphImage {
        graph: WindowId,
        layer: usize,
        page: (f64, f64),
        pictures: Vec<argos_core::shape::Picture>,
    },
    /// Worksheet > Name Manager... of this workbook (T434).
    NameManager(WindowId),
    /// Worksheet > Data Sets > Group Selected Columns...: ask for the data set's name (T533).
    GroupDataSet(Vec<ColumnId>),
    /// Worksheet > Data Sets > Summarize Replicates of the workbook's shown sheet, plotting the means when `plot`.
    SummarizeReplicates {
        book: WindowId,
        plot: bool,
        /// The SEMs, not the SDs, are the error bars (T590).
        sem: bool,
    },
    /// Worksheet > Data Sets > Compare Data Sets: one-way ANOVA with each data set of the shown sheet as a group.
    CompareDataSets(WindowId),
    /// File > Import > Data Connector... of an imported workbook (T625).
    DataConnector(WindowId),
    /// Worksheet > Data Sets > Kaplan-Meier of Survival Data Sets of the shown sheet (T589).
    SurvivalDataSets(WindowId),
    /// Worksheet > Data Sets > Two-Way ANOVA of Data Sets of the shown sheet (T591).
    TwoWayDataSets(WindowId),
    /// Worksheet > Data Sets > Column Statistics of Data Sets of the shown sheet (T618).
    DataSetStatistics(WindowId),
    /// Deletes a name of a workbook, one undo step (T434).
    DeleteName {
        book: WindowId,
        name: String,
    },
    /// Renames the name `old` to `name` and makes it refer to `reference`, one undo step (T434, the Name Manager's
    /// Edit). A refused change keeps the manager open with the reason.
    ChangeName {
        book: WindowId,
        old: String,
        name: String,
        reference: String,
    },
    /// A data cell's Define Name...: its window (T396).
    DefineName {
        column: ColumnId,
        row: usize,
    },
    /// A drag or double click on the border of a row number (T819): the sheet's new row heights and the heights
    /// kept after a smaller font, under this name in the undo list.
    SetRowSizes {
        book: WindowId,
        sheet: usize,
        sizes: argos_core::worksheet_row_sizes::RowSizes,
        font_sizes: argos_core::worksheet_row_sizes::RowSizes,
        label: &'static str,
    },
    /// A data cell's Insert Variables...: its window (T820).
    InsertVariable {
        column: ColumnId,
        row: usize,
    },
    /// Name a data cell, or rows `row..=last` of its column (T400), for formulas, one undo step (T396).
    SetCellName {
        column: ColumnId,
        row: usize,
        last: usize,
        /// The last column of a block of several columns (T432).
        last_column: Option<ColumnId>,
        name: String,
    },
    /// Draw an arrow across a data cell (`Some(double)`) or take it out (T205), one undo step.
    SetCellArrow {
        column: ColumnId,
        row: usize,
        double: Option<bool>,
    },
    /// A data cell's Insert Images from Files...: the file picker (T202).
    PickCellImage {
        column: ColumnId,
        row: usize,
    },
    /// Put a PNG picture in a data cell or take it out (T202), one undo step.
    SetCellImage {
        column: ColumnId,
        row: usize,
        png: Option<std::sync::Arc<Vec<u8>>>,
    },
    /// A data cell's Insert Sparklines...: the window that picks the data column (T200).
    PickCellSparkline {
        column: ColumnId,
        row: usize,
    },
    /// Draw a column's sparkline in a data cell or take it out (T200), one undo step.
    SetCellSparkline {
        column: ColumnId,
        row: usize,
        source: Option<ColumnId>,
    },
    /// Add Graph as Sheet (T190): a sheet of `book` that shows `graph`, one undo step.
    AddGraphSheet {
        book: WindowId,
        graph: WindowId,
    },
    /// The text of a Notes sheet after editing (T188): one undo step.
    SetNotesSheetText {
        book: WindowId,
        sheet: usize,
        text: String,
    },
    /// Column > Fill Column With > a pattern: open its window for these columns.
    FillPattern {
        kind: crate::dialogs::fill_pattern::FillKind,
        columns: Vec<ColumnId>,
    },
    /// A drawn object's right-click Copy (and Cut, which also deletes it, one undo step; T125).
    CopyShape {
        graph: WindowId,
        layer: usize,
        shape: usize,
        cut: bool,
    },
    /// Cut or Copy of every selected drawn object and text label of the graph, together (T125): one
    /// clipboard, one undo step for Cut.
    CopyObjects {
        graph: WindowId,
        cut: bool,
    },
    /// An axis title's right-click Copy as a text label (and Cut, which also deletes the title, one
    /// undo step; T148).
    CopyTitle {
        graph: WindowId,
        layer: usize,
        y: bool,
        cut: bool,
    },
    /// Format > Object Properties...: the selected object's properties, as a double-click (T150).
    ObjectProperties {
        graph: WindowId,
    },
    /// The graph Edit menu's Cut, Copy, Paste and Clear (and Ctrl+X, C, V) on the selected object;
    /// Paste goes to the last clicked point of the active layer (T149).
    GraphClipboard {
        graph: WindowId,
        op: crate::menus::GraphClip,
    },
    /// The legend's right-click Copy as a free text label with its text and font (and Cut, which
    /// also hides the legend, one undo step; T178).
    CopyLegend {
        graph: WindowId,
        layer: usize,
        cut: bool,
    },
    /// A text label's right-click Copy (and Cut, which also deletes it, one undo step; T147).
    CopyLabel {
        graph: WindowId,
        layer: usize,
        label: usize,
        cut: bool,
    },
    /// The page's right-click Paste: the copied drawn object or label at page point `page`, one
    /// undo step.
    PasteShape {
        graph: WindowId,
        layer: usize,
        page: (f64, f64),
    },
    /// A graph's Paste Link and Paste Link Transpose: a text or table linked to the copied worksheet
    /// cells, at the layer and page point of the right-click menu or (`None`) where Paste puts things
    /// (T756).
    PasteLinkInGraph {
        graph: WindowId,
        at: Option<(usize, (f64, f64))>,
        transpose: bool,
    },
    /// Column > Fill Column With > Row Numbers / Uniform / Normal Random Numbers: fill these columns
    /// at once, one undo step.
    QuickFill {
        kind: argos_core::fill_pattern::QuickFill,
        columns: Vec<ColumnId>,
    },
    /// Column > Set Sampling Interval...: open its window for these columns.
    SetSamplingInterval {
        columns: Vec<ColumnId>,
    },
    /// Column > Show X Column...: open its window for these columns.
    ShowXColumn {
        columns: Vec<ColumnId>,
    },
    /// Plot > User Templates > a saved one: plot the columns in its look.
    PlotUserTemplate {
        book: WindowId,
        columns: Vec<ColumnId>,
        name: String,
    },
    /// Ask for files and open the import dialog; with a path, skip the file chooser.
    Import(Option<PathBuf>),
    /// File > Import > Single ASCII, Multiple ASCII or Comma Delimited: the file chooser for that item.
    ImportPick(ImportPick),
    /// File > Import > Import Wizard (Ctrl+3).
    ImportWizard,
    /// Edit > Go to... (Ctrl+G) in a workbook.
    GoToCell(WindowId),
    /// Edit > Select... in a workbook (T756).
    SelectColumns(WindowId),
    /// Statistics > Statistical Process Control > Acceptance Sampling...: its window (T369).
    AcceptanceSampling,
    /// Statistics > Power and Sample Size > a test.
    Power(argos_core::analysis::PowerKind),
    /// Statistics > Power and Sample Size > Sample Size for Estimation... (T770).
    EstimationSize,
    /// Edit > Find in Sheets... in this workbook.
    FindInSheets(WindowId),
    /// Edit > Replace... in this workbook.
    ReplaceInSheets(WindowId),
    Undo,
    Redo,
    /// Owner-only: undo consecutive completed AI calls, stopping at a manual history entry.
    UndoAiChanges,
    /// A change captured by the shared Format toolbar.
    FormatText(crate::text_format::Request),
    WorksheetColorDialog(Box<crate::dialogs::worksheet_color::WorksheetColorDialog>),
    FormatObject(crate::object_format::Request),
    NewWorkbook,
    AddColumn(WindowId),
    /// Right-click on a user parameter row's title (T310): rename it (opens the name window) or delete it.
    RenameParamRow {
        book: WindowId,
        name: String,
    },
    DeleteParamRow {
        book: WindowId,
        name: String,
    },
    /// A sheet tab dragged onto another tab (T306): sheet `from` moves to position `to`.
    MoveSheet {
        book: WindowId,
        from: usize,
        to: usize,
    },
    /// Column > Add New Columns...: the window that asks how many columns to add (T305).
    AddColumnsDialog(WindowId),
    /// Column > Add Column to All Sheets... of this workbook's window (T359).
    AddColumnAcross(WindowId),
    /// Analysis > Repeat Last Analysis on All Sheets (T414): every sheet of this workbook.
    RepeatAnalysisAllSheets(WindowId),
    /// Analysis > Repeat Last Analysis (T360) on these columns of `book` (none: the sheet's Y columns).
    RepeatAnalysis {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    DeleteColumns(Vec<ColumnId>),
    /// Column > Move Columns: these columns go to the first or last position or one step left or right.
    MoveColumns {
        columns: Vec<ColumnId>,
        to: argos_core::sheetops::MoveTo,
    },
    /// The column header's Swap Columns...: the two columns exchange places.
    SwapColumns(ColumnId, ColumnId),
    /// Edit > Find in Project (F3): open the Find window.
    FindInProject,
    /// View > Project Browser: open it (T433).
    ProjectBrowser,
    /// The operation tree (T443): switch an analysis link to Auto or Manual, or stop it (None).
    SetAnalysisMode {
        index: usize,
        mode: argos_core::column::RecalcMode,
    },
    /// The operation tree's Parameters...: edit operation `index`'s settings (T469).
    OperationParams(usize),
    /// Open the sheet of a column and select the column (T443).
    GoToColumn(argos_core::ColumnId),
    /// A Notes window's Export Report...: ask where, then write it (T439).
    ExportReport(WindowId),
    /// Write Notes window `notes`'s report to `path` (T439).
    ExportReportTo {
        notes: WindowId,
        path: std::path::PathBuf,
    },
    /// File > Find in Project Files... (T361).
    FindInProjectFiles,
    /// File > Export > Worksheet as Image...: save the active sheet as a picture.
    ExportWorksheetImage(WindowId),
    /// View > View Windows (T100).
    ViewWindows(argos_core::project::ViewWindows),
    /// An axis's Save Format as Theme...: ask for a name and save the axis's format as a graph theme.
    SaveAxisTheme {
        graph: WindowId,
        layer: usize,
        y: bool,
    },
    /// A legend's Save Format as Theme...: ask for a name and save the legend's styles as a graph theme (T167).
    SaveLegendTheme {
        graph: WindowId,
        layer: usize,
    },
    /// Tools > Theme Organizer...: list the graph themes and apply one to the active graph.
    ThemeOrganizer,
    /// Tools > Fitting Function Organizer...: browse the built-in fit functions.
    FitOrganizer,
    /// Tools > Import Filters Manager...: the import file types and the saved import settings.
    FilterManager,
    /// File > Import > Add/Remove File Types...: the Import Menu Customization window.
    CustomizeImportMenu,
    /// Plot > System Templates...: the window of the built-in templates, for these columns.
    SystemTemplates {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    /// File > New > From Template: an empty graph from the saved template of this name, or (None,
    /// More...) from a template file picked with the system dialog.
    NewFromTemplate(Option<String>),
    /// File > New > From Template: an empty workbook from the saved workbook template of this name (T160).
    NewBookFromTemplate(String),
    /// Window > Folders: make this folder the Project Explorer's active one.
    GoToFolder(Vec<usize>),
    /// The explorer folder's Properties...: its name, comments and information.
    FolderProperties(Vec<usize>),
    /// Graph > Add Function Graph...: open its window for the active layer (T119).
    AddFunctionGraph {
        graph: WindowId,
        layer: usize,
    },
    /// Graph > Graph Slicer...: open its window for the graph (T406).
    GraphSlicer {
        graph: WindowId,
    },
    /// Graph > Browser Graph...: open its window for the active layer (T410).
    BrowserGraph {
        graph: WindowId,
        layer: usize,
    },
    /// Graph > Next / Previous Dataset (T450): the browser's next or previous dataset, else the explorer's interval.
    BrowseStep {
        graph: WindowId,
        next: bool,
    },
    /// The browser bar above a graph: show dataset `to` (T410).
    BrowseGraph {
        graph: WindowId,
        to: usize,
    },
    /// The explorer bar above a Time Series Explorer: show interval `to` (T416).
    ExploreInterval {
        graph: WindowId,
        to: usize,
    },
    /// The explorer bar: intervals of X length `length`, or equal parts with `None` (T453).
    ExplorerLength {
        graph: WindowId,
        length: Option<f64>,
    },
    /// The explorer bar: the detail layer's Y axis fits each interval, or keeps the whole range (T488).
    ExplorerRescaleY {
        graph: WindowId,
        on: bool,
    },
    /// The explorer bar: split the series into `intervals` (T416).
    ExplorerIntervals {
        graph: WindowId,
        intervals: usize,
    },
    /// Plot > Graph Maker... (T640): open the window for the active sheet of `book`.
    GraphMaker {
        book: WindowId,
    },
    /// Window > Duplicate (Batch Plotting): open the window that picks sheets or columns.
    BatchPlot {
        graph: WindowId,
        columns: bool,
    },
    /// File > Import > Re-Import Directly / Re-Import...: read the book's source file again.
    Reimport {
        book: WindowId,
        choose: bool,
    },
    /// File > Import > Auto Refresh...: open its window for the workbook (T442).
    AutoRefresh {
        book: WindowId,
    },
    /// The column header's Copy Columns to...: open its window for these columns.
    CopyColumnsTo(Vec<ColumnId>),
    /// Edit > Reset to Full Range: every column of the workbook's active sheet uses all its rows.
    ResetFullRange(WindowId),
    /// Column > Hide/Unhide Columns > Hide Selected.
    HideColumns(Vec<ColumnId>),
    /// Column > Hide/Unhide Columns > Unhide All, on the active sheet of the workbook.
    UnhideColumns(WindowId),
    /// Column > Set as Categorical: marks the columns as categorical, or, when they all are
    /// already, takes the mark off.
    SetCategorical(Vec<ColumnId>),
    /// Column header > Add or Update Sparklines... (T175): gives the columns sparklines and shows
    /// the sheet's Sparklines row, as one undo step.
    AddSparklines(Vec<ColumnId>),
    SetDesignation {
        columns: Vec<ColumnId>,
        designation: Designation,
    },
    SetCell {
        column: ColumnId,
        row: usize,
        text: String,
    },
    SelectSheet {
        book: WindowId,
        sheet: usize,
    },
    /// Copy, cut, paste or clear the selected cells of a workbook.
    Cells {
        book: WindowId,
        op: CellOp,
    },
    /// Change one label row of a column (a double click on the label cell).
    SetLabel {
        column: ColumnId,
        row: LabelRow,
        text: String,
    },
    /// Add, insert, delete, duplicate or rename the active sheet of a workbook.
    Sheet {
        book: WindowId,
        op: SheetOp,
    },
    ColumnProperties(ColumnId),
    SetColumnValues(ColumnId),
    /// Column > Flash Fill...: work out the column's rule from its typed examples and show it (T430).
    FlashFill(ColumnId),
    /// The Set Values window for several columns of one sheet at once (Ctrl+Shift+Q).
    SetMultipleColumnsValues(Vec<ColumnId>),
    /// Recalculate these columns now. Columns without a recalculating formula are skipped.
    Recalculate(Vec<ColumnId>),
    /// Open the window of an analysis tool for these columns of a workbook; without columns,
    /// for the columns a plot of the active sheet would show.
    /// The Interpolate window with this method chosen (Mathematics > Linear, Spline or B-Spline
    /// Interpolation).
    /// The Interpolate window taking its X values from a column (Interpolate/Extrapolate Y from X).
    InterpolateFromColumn {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    InterpolateWith {
        book: WindowId,
        columns: Vec<ColumnId>,
        method: argos_core::analysis::InterpMethod,
    },
    Analyze {
        book: WindowId,
        columns: Vec<ColumnId>,
        kind: AnalysisKind,
    },
    /// Open the Fit window for a column of a workbook (or, without one, the first Y column of
    /// the active sheet), starting with a model of this kind.
    Fit {
        book: WindowId,
        column: Option<ColumnId>,
        kind: FitKind,
    },
    /// Open Multiple Linear Regression, Compare Models or Rank Models for a column.
    FitMore {
        book: WindowId,
        column: Option<ColumnId>,
        kind: FitMoreKind,
    },
    /// Analysis > Fitting > Simulate Curve: the window, with the active workbook if there is one.
    SimulateCurve {
        book: Option<WindowId>,
    },
    /// Analysis > Fitting > Simulate Surface: the window, with the active workbook if there is one.
    SimulateSurface {
        book: Option<WindowId>,
    },
    /// Sort the rows of the sheet that holds this column by the column's values.
    SortSheet {
        column: ColumnId,
        descending: bool,
    },
    /// Worksheet > Sort Range: sort the rows of the selected columns by the first of them; the
    /// other columns of the sheet keep their rows.
    SortRange {
        columns: Vec<ColumnId>,
        descending: bool,
    },
    /// Worksheet > Sort Columns: sort each selected column on its own.
    SortColumns {
        columns: Vec<ColumnId>,
        descending: bool,
    },
    /// Worksheet > Sort Worksheet > Custom... (no columns) or Sort Range > Custom...: open the
    /// nested sort window.
    SortCustom {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    /// Worksheet > Sort Columns by Label...
    SortByLabel(WindowId),
    /// Worksheet > Transpose, Stack Columns, Unstack Columns, Split Columns, Reduce Rows: open
    /// the window; the result goes to a new sheet.
    Reshape {
        book: WindowId,
        columns: Vec<ColumnId>,
        kind: crate::dialogs::reshape::ReshapeKind,
    },
    /// Worksheet > Append Worksheet (T846): open the window with the sheets of `book`; the result goes to a new
    /// sheet.
    AppendSheets {
        book: WindowId,
    },
    /// Analysis > Peaks and Baseline > Multiple Peak Fit on the active data plot of `graph`, or on
    /// the Y column `y` of a workbook (a graph of it is made first, as Origin does).
    MultiPeakFit {
        graph: Option<WindowId>,
        y: ColumnId,
        layer: usize,
    },
    /// Analysis > Data Manipulation > Subtract Straight Line on the active data plot of `graph`: pick the two
    /// points on the graph (T348).
    SubtractLinePick {
        graph: WindowId,
        y: ColumnId,
        layer: usize,
    },
    /// Analysis > Mathematics > CV Charge on the active data plot of `graph`: pick the peak's feet on the
    /// graph (T349).
    CvChargePick {
        graph: WindowId,
        y: ColumnId,
        layer: usize,
    },
    /// Analysis > Mathematics > Integrate Ranges on the active data plot of `graph`: pick the limits of each
    /// range on the graph (T353).
    IntegrateRangesPick {
        graph: WindowId,
        y: ColumnId,
        layer: usize,
    },
    /// Worksheet > Pivot Table: open the window; the table goes to a new sheet.
    PivotTable {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    /// Column > Reverse Order: turn the values of each selected column round.
    ReverseColumns(Vec<ColumnId>),
    /// Empty every column of the active sheet of this workbook (one undo step).
    ClearWorksheet(WindowId),
    /// Column > Filter > Add or Remove Filter: the window for the sheet filter, with presets for
    /// this column.
    RowFilterDialog {
        book: WindowId,
        column: Option<ColumnId>,
    },
    /// Column > Filter > Enable/Disable Filter.
    ToggleRowFilter(WindowId),
    /// Column > Mask > Change Color: the next colour of the project's mask colour.
    MaskColor,
    /// Column > Mask > Disable Masking / Enable Masking, for the whole project.
    ToggleMasking,
    /// Column > Mask > Hide/Show Masked Points for the whole project.
    ToggleHideMasked,
    /// Column > Mask Cells by Condition...: the window for these columns.
    MaskByConditionDialog {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    /// View > Freeze/Unfreeze Panes (a toggle): freezes the rows above and the columns left of the
    /// selection, or unfreezes what is frozen.
    FreezePanes(WindowId),
    /// Worksheet > Conditional Formatting > Highlight Min Max / Highlight Top Bottom: the window
    /// for a rule on the selected cells.
    CondFormatDialog {
        book: WindowId,
        kind: crate::dialogs::cond_format::CondKind,
    },
    /// Worksheet > Conditional Formatting > Conditional Format Manager: the list of the active
    /// sheet's rules.
    CondFormatManager(WindowId),
    /// Worksheet > Conditional Formatting > Remove Conditional Format: removes the rules that
    /// touch the selection.
    RemoveCondFormat(WindowId),
    /// Format Cells... (cell, column and row menus; Format > Cell...): the window for the
    /// formats of the selection.
    FormatCellsDialog(WindowId),
    /// Format > Worksheet (F4): worksheet-wide Data font defaults.
    WorksheetFontsDialog(WindowId),
    /// Worksheet dimensions derived from the current workbook viewport.
    UpdateWorksheetViewport {
        book: WindowId,
        sheet: usize,
        minimum_rows: usize,
        fitted: Option<argos_core::sheet_view::FittedCells>,
    },
    /// Cell menu > Add Note... / Edit Note...: the note editor for the single selected cell.
    NoteDialog(WindowId),
    /// Cell menu > Delete Note: removes the note of the single selected cell.
    DeleteNote(WindowId),
    /// Column > Filter > Reapply Filter.
    ReapplyRowFilter(WindowId),
    /// Open the window that keeps only the rows matching a condition.
    FilterRows(WindowId),
    PlotColumns {
        book: WindowId,
        columns: Vec<ColumnId>,
        template: Template,
    },
    /// Plot > Statistics > Grouped Histogram... (T271): its window for the active sheet of `book`.
    GroupedHistogram {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    /// Plot > Statistics > Run Chart... (T270): its window for the selected numeric column (else the
    /// sheet's first numeric Y column).
    RunChart {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    /// Plot > Statistics > Pareto Chart - Binned Data (T319): the category column, then its count column.
    ParetoBinned {
        columns: Vec<ColumnId>,
    },
    /// Plot > Symbol > Y Error: a scatter plot of the Y columns that shows the error bars of
    /// their Y error columns; with `x` (XY Error) also those of their X error columns.
    PlotYError {
        book: WindowId,
        columns: Vec<ColumnId>,
        x: bool,
    },
    /// Plot > Multi-Panel: one panel per selected Y column on a rows x columns grid.
    PlotPanels {
        book: WindowId,
        columns: Vec<ColumnId>,
        rows: usize,
        cols: usize,
    },
    /// Plot > Multi-Panel > Stack: choose grouping and layout before making the graph.
    StackPanels {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    /// Graph > Merge Graph Windows...
    MergeGraphs,
    LabelPanels {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    /// Plot > Multi-Y > Multiple Y Axes... (T61) for the selected columns (none: the sheet's Y columns).
    MultiYAxes {
        book: WindowId,
        columns: Vec<ColumnId>,
    },
    /// Multiple Comparisons Plot... (T64) of a report sheet (`None`: the workbook's active sheet).
    ComparisonPlot {
        book: WindowId,
        sheet: Option<usize>,
    },
    /// A plot's menu: Add Trendline... or Edit Trendline... (the plot's last one).
    Trendline {
        graph: WindowId,
        layer: usize,
        plot: usize,
        edit: bool,
    },
    /// Edit the clicked fitted curve only while its rendered document revision is current.
    EditTrendline {
        graph: WindowId,
        layer: usize,
        plot: usize,
        trendline: usize,
        revision: u64,
    },
    /// Graph > Add Error Bars: choose an existing Y-error column for one plot of the layer.
    AddErrorBars {
        graph: WindowId,
        layer: usize,
    },
    /// Window > Refresh (F5): recalculates the columns of the active workbook that are waiting
    /// for it; a graph is redrawn every frame anyway.
    Refresh(Option<WindowId>),
    /// Opens Plot Setup (Origin's window for the data of the plots) for one layer.
    PlotSetup {
        graph: WindowId,
        layer: usize,
    },
    /// Opens Layer Contents for one layer with this plot type chosen (Graph > Add Plot to Layer).
    AddPlotToLayer {
        graph: WindowId,
        layer: usize,
        kind: argos_core::graph::PlotKind,
    },
    /// Opens Layer Contents (Origin's add, remove, group and order window) for one layer.
    LayerContents {
        graph: WindowId,
        layer: usize,
    },
    /// Fit Page to Layers...: opens its window.
    FitPageToLayers {
        graph: WindowId,
    },
    /// The 3D Axis window of a 3D layer (T164) on its X, Y or Z data axis (`dim` 0, 1 or 2).
    Axis3d {
        graph: WindowId,
        layer: usize,
        dim: usize,
    },
    /// A mouse turn of a 3D layer's view finished (T172): its turn and tilt, one undo step ("Rotate 3D view").
    Rotate3d {
        graph: WindowId,
        layer: usize,
        azimuth: f64,
        elevation: f64,
    },
    /// Format > Fit Page To Printer: the page takes the default printer's printable size at once.
    FitPageToPrinter {
        graph: WindowId,
    },
    /// Opens Layer Management (arrange, size/position and link the layers) for a graph, with a layer selected when given.
    LayerManagement {
        graph: WindowId,
        layer: Option<usize>,
    },
    /// Opens the graph settings on a tab, for one layer, with a plot chosen in the Plots tab.
    GraphProperties {
        graph: WindowId,
        layer: usize,
        tab: PropsTab,
        plot: Option<usize>,
    },
    /// A change of a graph made from its window (right-click menus, the Delete key, Ctrl+R).
    /// Graph > New Layer(Axes) > Open Dialog...: capture the input graph and active layer.
    AddLayerDialog {
        graph: WindowId,
        layer: usize,
    },
    GraphEdit {
        graph: WindowId,
        op: GraphOp,
    },
    /// Switches a graph's tool.
    GraphTool {
        graph: WindowId,
        tool: GraphTool,
    },
    /// The Data Reader selected a point for the floating report.
    ReadDataInfo {
        graph: WindowId,
        point: crate::reader::Point,
    },
    /// View > Show Data Info.
    ToggleDataInfo(WindowId),
    /// View > Print View, Page View, Window View, Draft View: the graph window's mode (view state, no undo step).
    SetViewMode {
        graph: WindowId,
        mode: argos_core::project::ViewMode,
    },
    /// View > Show > Layer Icons.
    /// View > Show > Labels or Data (T177): sets the flag on every layer of the graph, one undo step.
    SetShowElements {
        graph: WindowId,
        labels: Option<bool>,
        data: Option<bool>,
    },
    /// Data > Lock Position (T186): one undo step.
    SetLockPosition {
        graph: WindowId,
        position: argos_core::graph::LockPosition,
    },
    SetLayerIcons {
        graph: WindowId,
        on: bool,
    },
    /// View > Show > Frame on the active Cartesian layer.
    SetLayerFrame {
        graph: WindowId,
        layer: usize,
        on: bool,
    },
    /// A graph-window switch saved with its page.
    SetPageSwitch {
        graph: WindowId,
        switch: PageSwitch,
        on: bool,
    },
    /// View > Full Screen: the graph's page over the whole screen until Esc.
    FullScreen(WindowId),
    /// Add Shortcut to Favorites (T130): the window gets a shortcut in the Project Explorer's Favorites.
    AddFavorite(WindowId),
    /// Tools > Protection > Audit Log (T131): open the project's audit log window.
    AuditLog,
    /// Tools > Fitting Function Builder... (F8, T132).
    FitBuilder,
    /// Tools > Options... (T134).
    Options,
    /// Graph > New Table (T136): the cell editor for a new table in the active layer.
    NewTable {
        graph: WindowId,
        layer: usize,
    },
    /// File > Open Sample Projects (T133): the list of samples.
    SampleProjects,
    /// Help > Open Folder (T787).
    OpenSafetyFolder(SafetyFolder),
    /// Help > Check for Updates...: check now and install a newer build (`updater.rs`).
    CheckForUpdates,
    /// Open a sample project by name (it replaces the project, after asking about unsaved changes).
    OpenSample(String),
    /// Remove from Favorites (T130).
    RemoveFavorite(WindowId),
    /// Column header > Slide Show of Dependent Graphs (T129): the graphs that plot any of the columns, one
    /// after another over the whole screen.
    SlideShow(Vec<argos_core::ColumnId>),
    /// Zoom Out or Whole Page of a graph window.
    GraphView {
        graph: WindowId,
        op: ViewOp,
    },
    /// Scale In finished: the new ends of the active layer's axes.
    ScaleIn {
        graph: WindowId,
        layer: usize,
        x: (f64, f64),
        y: (f64, f64),
    },
    /// Scale Out: back to the previous scale of the active layer.
    ScaleOut {
        graph: WindowId,
        layer: usize,
    },
    /// A change that a Data menu tool made to the cells of a plot's worksheet.
    DataEdit(DataEdit),
    /// Add Text: opens the text window for a new label in a layer (the active one when `layer`
    /// is `None`) at a point given as fractions of the layer frame (the middle when `None`).
    AddText {
        graph: WindowId,
        layer: Option<usize>,
        at: Option<(f64, f64)>,
    },
    /// Opens the text window for an existing label (double click, Properties).
    EditText {
        graph: WindowId,
        layer: usize,
        label: usize,
    },
    /// Edits the existing axis title with text-selection formatting.
    EditTitle {
        graph: WindowId,
        layer: usize,
        vertical: bool,
    },
    /// Edits the existing legend content, retaining plot substitutions.
    EditLegendText {
        graph: WindowId,
        layer: usize,
    },
    /// Graph > Legend > Add Legend Title (T751): the legend editor with a title to type over in its Title box.
    AddLegendTitle {
        graph: WindowId,
        layer: usize,
    },
    /// Moves a label to a new anchor (fractions of the layer frame): one undo step.
    MoveLabel {
        graph: WindowId,
        layer: usize,
        label: usize,
        x: f64,
        y: f64,
    },
    /// Adds a drawn object to a layer: one undo step.
    AddShape {
        graph: WindowId,
        layer: usize,
        shape: argos_core::shape::Shape,
    },
    /// Object Edit Align / Make Same Width / Make Same Height on the graph's selected drawn objects
    /// and text labels (T159): one undo step.
    ArrangeObjects {
        graph: WindowId,
        op: crate::obj_align::Arrange,
    },
    /// Object Edit Group / Ungroup on the graph's selected drawn objects and text labels (T162):
    /// one undo step.
    GroupObjects {
        graph: WindowId,
        ungroup: bool,
    },
    /// Moves several drawn objects and text labels together (a drag of a selection or a group,
    /// T162): one undo step.
    MoveObjects {
        graph: WindowId,
        changes: Vec<crate::obj_align::Change>,
    },
    /// Ctrl+drag (T125): copies the objects that `changes` move, and the copies move; the originals stay. One undo step.
    DuplicateObjects {
        graph: WindowId,
        changes: Vec<crate::obj_align::Change>,
    },
    /// Moves a drawn object by `(dx, dy)` fractions of the layer frame: one undo step.
    MoveShape {
        graph: WindowId,
        layer: usize,
        shape: usize,
        dx: f64,
        dy: f64,
    },
    /// Adds a slope annotation to a layer: one undo step.
    AddSlope {
        graph: WindowId,
        layer: usize,
        slope: argos_core::graph::SlopeAnnotation,
    },
    /// Opens the properties window of a slope annotation (double click, Properties).
    EditSlope {
        graph: WindowId,
        layer: usize,
        slope: usize,
    },
    /// Graph > Add Straight Line...: opens the window for a new line in `layer`.
    AddStraightLine {
        graph: WindowId,
        layer: usize,
    },
    /// Opens the window of a straight line (double click, Properties).
    EditStraightLine {
        graph: WindowId,
        layer: usize,
        line: usize,
    },
    /// Edits the title of an existing colour or bubble scale.
    /// Properties of a colour or bubble scale: the Color Scale Control, or Plot Details for a bubble scale.
    ScaleProperties {
        graph: WindowId,
        layer: usize,
        scale: usize,
    },
    EditScaleTitle {
        graph: WindowId,
        layer: usize,
        scale: usize,
    },
    /// Move a straight line along its axis after a pointer drag.
    MoveStraightLine {
        graph: WindowId,
        layer: usize,
        line: usize,
        revision: u64,
        value: f64,
    },
    /// Reposition a color or bubble scale after a pointer drag.
    /// Moves or resizes a layer with the mouse (T752) to `frame`, in fractions of the page: one undo step.
    PlaceLayer {
        graph: WindowId,
        layer: usize,
        revision: u64,
        frame: argos_core::graph::Frame,
        resize: bool,
    },
    MoveLayerScale {
        graph: WindowId,
        layer: usize,
        scale: usize,
        revision: u64,
        position: (f64, f64),
    },
    /// Writes a hint on the status bar.
    Hint(String),
    /// Resize a drawn object, if its original geometry still exists.
    ResizeShape {
        graph: WindowId,
        layer: usize,
        shape: usize,
        before: argos_core::shape::Shape,
        after: argos_core::shape::Shape,
    },
    /// Opens the properties window of a drawn object (double click, Properties).
    EditShape {
        graph: WindowId,
        layer: usize,
        shape: usize,
    },
    /// Copies the data points inside a drawn rectangle or ellipse to a new workbook (T355).
    ExtractRegion {
        graph: WindowId,
        layer: usize,
        shape: usize,
    },
    /// Mask toolbar: starts the graph's mask tool, unmasking when `unmask` (Mask Range or Unmask Range).
    MaskTool {
        graph: WindowId,
        unmask: bool,
    },
    /// Mask toolbar: swaps the mask of every cell of the column's data (Swap Mask on a graph).
    SwapPlotMask(ColumnId),
    /// Masks (`mask`) or unmasks the Y cells of the data points inside a drawn rectangle or ellipse (T413).
    MaskRegion {
        graph: WindowId,
        layer: usize,
        shape: usize,
        mask: bool,
    },
    /// Copies the data points inside any drawn rectangle or ellipse of the layer to a new workbook (T422).
    ExtractAllRegions {
        graph: WindowId,
        layer: usize,
    },
    /// Writes the level lines of a contour plot to a new workbook: X and Y per level (Extract Contour Lines).
    ExtractContourLines {
        graph: WindowId,
        layer: usize,
    },
    /// Masks or unmasks the Y cells of the data points inside any drawn rectangle or ellipse of the layer (T422).
    MaskAllRegions {
        graph: WindowId,
        layer: usize,
        mask: bool,
    },
    /// Deletes the data points inside a drawn rectangle or ellipse: their Y cells become missing values (T422, T355).
    DeleteRegionData {
        graph: WindowId,
        layer: usize,
        shape: usize,
    },
    /// Deletes the data points inside any drawn rectangle or ellipse of the layer (T422).
    DeleteAllRegionsData {
        graph: WindowId,
        layer: usize,
    },
    /// Moves the legend to a manual position: one undo step.
    MoveLegend {
        graph: WindowId,
        layer: usize,
        position: argos_core::graph::LegendPosition,
    },
    /// An axis title dragged on the graph: `(dx, dy)` page points added to its offset (T335).
    MoveAxisTitle {
        graph: WindowId,
        layer: usize,
        y: bool,
        dx: f64,
        dy: f64,
    },
    /// Copy Page: the graph as a picture on the clipboard.
    CopyPage(WindowId),
    /// Copy Format of a whole graph (T72).
    CopyGraphFormat {
        graph: WindowId,
        part: argos_core::format_clip::GraphPart,
    },
    /// Edit > Copy Format: the format of the selected axis when an axis is selected (Origin does
    /// the same), else of the whole graph.
    EditCopyFormat {
        graph: WindowId,
        part: argos_core::format_clip::GraphPart,
    },
    /// Copy Format of one axis.
    CopyAxisFormat {
        graph: WindowId,
        layer: usize,
        y: bool,
        part: argos_core::format_clip::AxisPart,
    },
    /// Paste Format of a graph format onto the graph, every group it holds.
    PasteGraphFormat {
        graph: WindowId,
    },
    /// The page's Paste Format To: an axis format onto several axes of the graph (T174).
    PasteAxesFormat {
        graph: WindowId,
        targets: argos_core::format_clip::AxisTargets,
        part: argos_core::format_clip::AxisPart,
    },
    /// Paste Format To: an axis format onto one axis.
    PasteAxisFormat {
        graph: WindowId,
        layer: usize,
        y: bool,
        part: argos_core::format_clip::AxisPart,
    },
    CopyLegendStyles {
        graph: WindowId,
        layer: usize,
    },
    /// Paste Format To of a legend format onto one axis.
    PasteLegendAxis {
        graph: WindowId,
        layer: usize,
        y: bool,
        kind: argos_core::format_clip::AllKind,
    },
    /// The page's Paste Format To > All with a legend format; with an axis format, the kinds that
    /// change nothing.
    PasteLegendOntoPage {
        graph: WindowId,
        kind: argos_core::format_clip::AllKind,
    },
    /// A plot's Paste Format To.
    PastePlotFormat {
        graph: WindowId,
        layer: usize,
        plot: usize,
        kind: argos_core::format_clip::AllKind,
    },
    /// Copy Format of one plot (T72).
    CopyPlotFormat {
        graph: WindowId,
        layer: usize,
        plot: usize,
    },
    /// Paste Format To of a plot format: onto the plot `at` (layer, plot), or onto every line and symbol plot.
    PastePlotPart {
        graph: WindowId,
        at: Option<(usize, usize)>,
        part: argos_core::format_clip::PlotPart,
    },
    /// The page's Paste Format To > All Legends.
    PasteAllLegends {
        graph: WindowId,
        part: argos_core::format_clip::LegendPart,
    },
    /// A legend's Copy Format > Dimensions or All (T179).
    CopyLegendFormat {
        graph: WindowId,
        layer: usize,
        part: argos_core::format_clip::LegendPart,
    },
    /// A legend's Paste Format To > Dimensions or All (T179).
    PasteLegendFormat {
        graph: WindowId,
        layer: usize,
        part: argos_core::format_clip::LegendPart,
    },
    /// Edit > Paste Format...: the Apply Formats window.
    PasteFormatDialog {
        graph: WindowId,
    },
    /// Gadgets > Integrate on a graph.
    StartIntegrate {
        graph: WindowId,
    },
    /// Gadgets > Rise Time on a graph (T138).
    StartRiseTime {
        graph: WindowId,
    },
    /// Gadgets > Intersect on a graph (T139).
    StartIntersect {
        graph: WindowId,
    },
    /// Gadgets > Quick Peaks on a graph (T140).
    StartQuickPeaks {
        graph: WindowId,
    },
    /// Gadgets > Quick Sigmoidal Fit on a graph (T141).
    StartSigmoid {
        graph: WindowId,
    },
    /// Gadgets > FFT on a graph (T142).
    StartFft {
        graph: WindowId,
    },
    /// Gadgets > Statistics on a graph (T143).
    StartStatisticsGadget {
        graph: WindowId,
    },
    /// Gadgets > Quick Fit on a graph (T143).
    StartQuickFit {
        graph: WindowId,
    },
    /// Gadgets > Vertical Cursor on a graph (T144).
    StartVerticalCursor {
        graph: WindowId,
    },
    /// Gadgets > Differentiate on a graph (T145).
    StartDifferentiate {
        graph: WindowId,
    },
    /// Gadgets > Interpolate on a graph (T145).
    StartInterpolate {
        graph: WindowId,
    },
    /// Gadgets > Cluster on a graph (T146).
    /// Gadgets > 2D Integrate... (T189): the gadget on a contour or heat map layer.
    StartIntegrate2d {
        graph: WindowId,
    },
    StartCluster {
        graph: WindowId,
    },
    /// A command of a graph's open gadget.
    Gadget {
        graph: WindowId,
        op: crate::gadget::GadgetOp,
    },
    /// Makes a layer of a graph the active one (a click on its layer icon or inside its frame).
    ActivateLayer {
        graph: WindowId,
        layer: usize,
    },
    ExportGraph(WindowId),
    /// Send Graphs to PowerPoint... of this graph's page: the window that picks the graphs (T232).
    SendGraphsToPowerPoint(WindowId),
    /// Send Graphs to PowerPoint... of a Project Explorer folder (T232): the folder's own graphs, by its path.
    SendFolderGraphsToPowerPoint(Vec<usize>),
    /// Write these graphs into a PowerPoint file, one slide each (T232), or, when the path ends in
    /// `.docx`, a Word document, one page each (T242).
    WriteGraphDocument {
        graphs: Vec<WindowId>,
        path: std::path::PathBuf,
    },
    /// File > Export without an active graph: the Export Graphs window on every graph of the project (T182).
    ExportProjectGraphs(crate::menus::ProjectGraphsExport),
    ExportData(WindowId),
    /// File > Export > Worksheet as Excel...: the sheets of this book as an `.xlsx` file.
    ExportExcel(WindowId),
    /// File > Print...: the graph page through the system print dialog.
    Print(WindowId),
    PrintPreview(WindowId),
    /// File > Page Setup..., in the form of the active window's kind.
    PageSetup(crate::dialogs::printing::SetupKind),
    /// Bring a window's tab to the front, reopening it if it was closed.
    Focus(WindowId),
    /// Window > Window Switcher: the switcher stays open until a window is chosen.
    OpenSwitcher,
    /// Close a window: it leaves the workspace, its data stays (Hide in the project explorer).
    HideWindow(WindowId),
    /// Window > Duplicate: copy this workbook or graph into a new window.
    DuplicateWindow(WindowId),
    /// File > Append: bring the windows of another project file into this one (the file, or `None`
    /// to ask for it).
    AppendProject(Option<std::path::PathBuf>),
    /// The File menu was opened: read the recent files again.
    ReloadRecent,
    /// File > Recent Projects, Recent Books or Recent Graphs: open this entry the way Open does.
    OpenRecent(std::path::PathBuf, crate::recent::RecentKind),
    /// File > Import > Recent Imports: import this entry again with the default settings.
    ImportRecent(std::path::PathBuf),
    /// Clear Recent Projects / Imports / Books / Graphs.
    ClearRecent(crate::recent::RecentKind),
    /// A command ran from the Plot, Worksheet, Analysis or Statistics menu (or its Most Recently
    /// Used list): it goes to the top of that menu's list.
    UsedCommand {
        menu: crate::mru::MruMenu,
        cmd: crate::menus::Cmd,
    },
    /// File > Export > Recent Exports: open the export of that file again on its window.
    OpenRecentExport(argos_io::recent::ExportEntry),
    /// Clear Recent Exports.
    ClearRecentExports,
    /// Remove a window from the project.
    DeleteWindow(WindowId),
    /// Put a window into a folder of the project explorer (the path of indices; empty is the root).
    MoveWindow {
        window: WindowId,
        folder: Vec<usize>,
    },
    /// A new empty folder inside the folder at this path.
    NewFolder(Vec<usize>),
    /// Rename the folder at this path (the folder menu and F2 on a folder).
    RenameFolder(Vec<usize>),
    /// Delete the folder at this path with the windows in it (undoable as one step).
    DeleteFolder(Vec<usize>),
    /// Show or hide one plot of a graph (the tick boxes of the Object Manager).
    SetPlotVisible {
        graph: WindowId,
        layer: usize,
        plot: usize,
        visible: bool,
    },
    /// Show or hide all plots of a layer.
    SetLayerVisible {
        graph: WindowId,
        layer: usize,
        visible: bool,
    },
    /// Select a plot in the Object Manager (and in Plot Details when that is open).
    SelectPlot {
        graph: WindowId,
        layer: usize,
        plot: usize,
    },
    /// Show or hide a side panel (View > Project Explorer and the others).
    TogglePanel(PanelId),
    /// Empty the Messages Log or the Results Log.
    ClearLog(PanelId),
    RenameWindow(WindowId),
    /// Window > Cascade, Tile Horizontally, Tile Vertically.
    Cascade,
    TileHorizontally,
    TileVertically,
    /// Window > Arrange Icons (T257).
    ArrangeIcons,
    About,
    /// Open the window of View > Toolbars.
    Toolbars,
    /// Open the window of Tools > Autosave.
    Autosave,
    /// View > Status Bar: show or hide the status bar.
    ToggleStatusBar,
    /// The Formula Bar's Fill Down: copy the cell's formula down the sheet (T455).
    FillFormulaDown {
        column: ColumnId,
        row: usize,
    },
    /// The Formula Bar's Fill Right: copy the cell's formula to the cells on its right (T630).
    FillFormulaRight {
        column: ColumnId,
        row: usize,
    },
    /// The Formula Bar's Fill Block: copy the top-left cell's formula over the selected block (T633).
    FillFormulaBlock {
        column: ColumnId,
        row: usize,
        last_row: usize,
        last_column: ColumnId,
    },
    /// View > Formula Bar: show or hide the Formula Bar above the workbooks' grids (T448).
    ToggleFormulaBar,
    /// A workbook's View > Actively Update Plots: whether graph windows that are not active follow data at
    /// once (T816).
    ToggleActivePlots,
    /// Tools > AI Assistants (MCP): turn the endpoint of `argos-mcp --attach` on or off.
    ToggleAiLink,
    Quit,
}

/// Graph-window switches of the layer icon and View menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSwitch {
    ActivateByIconOnly,
    IconDoubleClickPlotSetup,
    ActiveLayerIndicator,
    AxisLayerIcons,
    ObjectGrid,
    LayerGrid,
    SnapObjects,
    SnapLayers,
    MasterItemsOnScreen,
}
