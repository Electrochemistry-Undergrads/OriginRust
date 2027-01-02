//! The application window: menus, project explorer, the workspace with its
//! workbook and graph child windows, dialogs, and the one place where user actions change the
//! project.

use crate::actions::{
    Action, CellOp, CopyKind, DataEdit, DataTool, GraphOp, GraphTool, ImportPick, LabelRow, SheetOp, ViewOp,
};
use crate::autosave::{Autosave, Due};
use crate::buttons::PushButton as _;
use crate::dialogs::add_layer::LayerChoice;
use crate::dialogs::analysis::{AnalysisDialog, AnalysisKind, AnalysisOutcome, FilterDialog, FilterOutcome};
use crate::dialogs::autosave::{AutosaveDialog, AutosaveOutcome};
use crate::dialogs::cell_format::CellFormatDialog;
use crate::dialogs::cell_note::CellNoteDialog;
use crate::dialogs::column_props::ColumnPropsDialog;
use crate::dialogs::comparison_plot::{ComparisonPlotDialog, Outcome as ComparisonPlotOutcome};
use crate::dialogs::cond_format::CondFormatDialog;
use crate::dialogs::cond_manager::{CondManagerDialog, ManagerOutcome};
use crate::dialogs::cv_pick::{CvPickDialog, CvPickOutcome};

/// What Column > Add Column to All Sheets... edits (T359).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ColumnAcross {
    pub book: WindowId,
    pub long_name: String,
    pub units: String,
    pub formula: String,
    pub recalc: argos_core::column::RecalcMode,
    /// Every workbook of the project instead of this one.
    pub project: bool,
    /// Every workbook of this book's project folder and its subfolders (T412); wins over `project`.
    pub folder: bool,
    /// Insert right after this column of each sheet (T412); empty: at the end.
    pub after: String,
    /// The sheets chosen one by one (T418), as (workbook, sheet index); when set it wins over the other choices.
    pub chosen: Option<Vec<(WindowId, usize)>>,
    pub problem: Option<String>,
}

impl ColumnAcross {
    fn new(book: WindowId) -> Self {
        ColumnAcross {
            book,
            long_name: String::new(),
            units: String::new(),
            formula: String::new(),
            recalc: argos_core::column::RecalcMode::None,
            project: false,
            folder: false,
            after: String::new(),
            chosen: None,
            problem: None,
        }
    }
}

/// What the Integrate gadget's Preferences window edits (T357).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GadgetPrefs {
    pub graph: WindowId,
    pub from: f64,
    pub to: f64,
    pub baseline: bool,
    pub absolute: bool,
    /// Differentiate and Interpolate (T145): their settings window, and whether it came before the gadget opened
    /// (Cancel then closes the gadget again).
    pub di: crate::gadget::DiffInterp,
    pub starting: bool,
}
use crate::dialogs::append_sheets::{AppendOutcome, AppendSheetsDialog};
use crate::dialogs::color_scale_control::ColorScaleControl;
use crate::dialogs::error_bars::{ErrorBarsDialog, Outcome as ErrorBarsOutcome};
use crate::dialogs::export::{ExportDialog, ExportOutcome};
use crate::dialogs::export_excel::ExcelExportDialog;
use crate::dialogs::export_sheet::SheetExportDialog;
use crate::dialogs::filter_manager::{FilterManager, FilterManagerOutcome};
use crate::dialogs::find::{FindDialog, FindOutcome};
use crate::dialogs::fit::{FitDialog, FitDialogOutcome, FitKind};
use crate::dialogs::fit_more::{FitMoreDialog, FitMoreKind, FitMoreOutcome};
use crate::dialogs::go_to::{GoToDialog, GoToOutcome};
use crate::dialogs::graph_props::{GraphPropsDialog, PropsTab};
use crate::dialogs::import::{ImportDialog, ImportOutcome, ImportRequest};
use crate::dialogs::import_excel::{ExcelImportDialog, split_excel};
use crate::dialogs::import_menu::{ImportMenuDialog, ImportMenuOutcome};
use crate::dialogs::import_theme::Themed;
use crate::dialogs::import_wizard::{ImportWizard, WizardPage};
use crate::dialogs::label_panels::{LabelPanelsDialog, Outcome as LabelPanelsOutcome};
use crate::dialogs::mask_condition::MaskConditionDialog;
use crate::dialogs::merge_graphs::{MergeGraphsDialog, Outcome as MergeGraphsOutcome};
use crate::dialogs::multi_y::{MultiYDialog, Outcome as MultiYOutcome};
use crate::dialogs::multipeak::{MultiPeakDialog, MultiPeakOutcome};
use crate::dialogs::pivot::PivotDialog;
use crate::dialogs::power::{PowerDialog, PowerOutcome};
use crate::dialogs::printing::{PageSetupDialog, PageSetupOutcome, PreviewOutcome, PrintPreview, SetupKind};
use crate::dialogs::range_pick::{RangePickDialog, RangePickOutcome};
use crate::dialogs::recovery::{RecoveryChoice, RecoveryOffer};
use crate::dialogs::reshape::{ReshapeDialog, ReshapeOutcome};
use crate::dialogs::row_filter::RowFilterDialog;
use crate::dialogs::scale_title::ScaleTitleDialog;
use crate::dialogs::set_values::SetValuesDialog;
use crate::dialogs::shape_object::ShapeDialog;
use crate::dialogs::simsurface::{Outcome as SimulateSurfaceOutcome, SimulateSurfaceDialog};
use crate::dialogs::simulate::{Outcome as SimulateOutcome, SimulateDialog};
use crate::dialogs::slope_object::SlopeDialog;
use crate::dialogs::sort::{SortDialog, SortOutcome};
use crate::dialogs::stack_panels::{Outcome as StackPanelsOutcome, StackPanelsDialog};
use crate::dialogs::straight_line::StraightLineDialog;
use crate::dialogs::subtract_pick::{SubtractPickDialog, SubtractPickOutcome};
use crate::dialogs::table_editor::{TableEditor, TableTarget};
use crate::dialogs::text_object::TextDialog;
use crate::dialogs::trendline::{Outcome as TrendlineOutcome, TrendlineDialog};
use crate::dialogs::worksheet_color::WorksheetColorDialog;
use crate::dialogs::worksheet_fonts::WorksheetFontsDialog;
use crate::dialogs::worksheet_image::WorksheetImageDialog;
use crate::graph_scale::{self, ScaleTool};
use crate::graph_view::{self, GraphUi};
use crate::grid::{self, BookUi, Sel};
use crate::live::{self, Live, Note};
use crate::menus::{self, MenuContext, WindowKind};
use crate::panels::logs::Logs;
use crate::panels::{self, PanelData, PanelId, Panels, explorer, objects};
use crate::recent::{self, Recent, RecentKind};
use crate::theme;
use crate::toolbar::{self, Bar, Toolbars};
use crate::workspace::{WindowInfo, Workspace};
use argos_core::cellformat::CellFormat;
use argos_core::clipboard::CopyOptions;
use eframe::egui::{self, RichText};

/// Copy Page's size factor: the picture is this fraction of the page size. Origin's option is
/// 40 % up to 2021a and 100 % from 2021b, so 40 % is the 2016 default (graphing.md 9.6).
const COPY_PAGE_SIZE_FACTOR: f64 = 0.4;
use argos_core::graph::{LabelForm, PageGrid, TickLabelSource};
use argos_core::project::{Folder, Window};
use argos_core::template::Template;
use argos_core::{ColumnData, ColumnId, Designation, Document, Project, WindowId};
use argos_io::batch::{ImportMode, PlaceOptions, Target, place_workbook_with};
use argos_io::project_file;
use argos_io::recent::{ExportEntry, ExportKind};
use argos_io::recovery::{self, AutosaveSettings, Session};
use argos_io::window_file::{self, WindowFileKind};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

mod graph_paste_link;
mod insert_variable;
mod layout_paste;
mod no_data;
mod pictures;
mod rise_time;
mod row_height;
mod safety_nets;
mod select_columns;

pub const APP_NAME: &str = "Argos";

/// What to do at start-up, from the command line.
#[derive(Default, Debug)]
pub struct Startup {
    /// A project to open, or data files to import with default settings.
    pub paths: Vec<PathBuf>,
    /// Save a picture of the window to this file after a few frames, then quit.
    /// This is how the user interface is checked without a person at the screen.
    pub screenshot: Option<PathBuf>,
    /// Things to open before the picture is taken, for example `graph-settings:x`.
    pub show: Vec<String>,
    /// The folder of the recovery files. `None` runs without recovery: nothing is scanned, written or
    /// removed (the tests, `--no-recovery`).
    pub recovery_dir: Option<PathBuf>,
    /// The folders of the project backups and the unsaved copies (T787); `None` keeps neither.
    pub copy_dirs: Option<argos_io::safety_copies::Folders>,
    /// Where the hidden toolbars are kept (`toolbars.json`, T843): they stay hidden at the next start. `None`
    /// shows every bar and writes nothing (the tests).
    pub toolbars_path: Option<PathBuf>,
    /// Where the autosave switch and interval are kept; `None` keeps the defaults and writes nothing.
    pub settings_path: Option<PathBuf>,
    /// The file of the recent projects and imports (`recent.json`); `None` keeps no lists and writes
    /// nothing (the tests pass a temporary file).
    pub recent_path: Option<PathBuf>,
    /// Private format clipboard snapshot; None keeps it in memory only (including tests).
    pub format_clipboard_path: Option<PathBuf>,
    /// Reusable graph custom-color wells; None keeps only an in-memory collection.
    pub custom_colors_path: Option<PathBuf>,
    /// The folder of saved dialog settings (`import-themes`: importer files and separate graph-export
    /// files); `None` hides the theme rows and writes nothing (tests pass a temporary folder).
    pub themes_dir: Option<PathBuf>,
    /// Where Filter Manager saves drag-and-drop preferences; the File > Import menu is saved beside
    /// it (`import-menu.json`). None keeps both in memory.
    pub import_filters_path: Option<PathBuf>,
    /// The folder of the user graph templates (File > Save Template As, Plot > User Templates);
    /// `None` greys both and writes nothing (tests pass a temporary folder).
    pub templates_dir: Option<PathBuf>,
    /// Where graph themes are kept (Save Format as Theme, Theme Organizer); `None` greys them out.
    pub graph_themes_dir: Option<PathBuf>,
    /// The Peak Analyzer themes file (T169); `None` hides Save as Theme and lists no theme.
    pub peak_themes_path: Option<PathBuf>,
    /// Where the Fitting Function Builder saves its `.FDF` files (T132); `None` saves nothing.
    pub fit_functions_dir: Option<PathBuf>,
    /// Turn the AI link on at start (`--mcp`). It is never saved: a run starts with it off.
    pub mcp: bool,
    /// The run folders the AI link may listen in, best first. `None` has no folder, so the link
    /// cannot start (the tests; they pass a temporary folder of their own).
    pub mcp_dirs: Option<Vec<PathBuf>>,
    /// Whether this run may check for and install updates: set by the window of the installed program, never by the
    /// tests (crates/app/src/updater.rs).
    pub updates: bool,
    /// The files of the running program for an update; `None` where they are not known (the tests).
    pub update_install: Option<crate::updater::Install>,
    /// The check at start is on (the Options tick box, and not turned off by ARGOS_NO_UPDATE_CHECK).
    pub update_check_at_start: bool,
    /// Kept until the first frame is drawn: this is a start of a new version that may still fail (`updater::Start`).
    pub update_start: Option<std::fs::File>,
}

/// Something that needs an answer about unsaved changes first.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Pending {
    New,
    /// Open the project in `pending_path` (dropped onto the window or given at start-up).
    OpenFile,
    /// Open the newest recovery of an earlier run (the Recover button).
    Recover,
    /// Duplicate Project without Data (it replaces the open project).
    DuplicateNoData,
    /// Open the sample project in `pending_sample` (T133).
    Sample,
    Quit,
}

/// More new windows than this at once are not all opened.
const MAX_TABS_AT_ONCE: usize = 8;
pub(crate) const MAX_ADDED_COLUMNS: usize = 1000;

struct RenameDialog {
    window: WindowId,
    long_name: String,
    /// The window's short name (Origin's Window Properties have both); cleaned by Origin's rule on OK.
    short_name: String,
    /// Why the last OK was refused (a short name another window has).
    error: Option<String>,
    /// Set when a folder is renamed instead of a window: its path.
    folder: Option<Vec<usize>>,
    /// The window's Comments (T249).
    comments: String,
}

/// The draft of a sheet's names and comments.
struct SheetNameDialog {
    book: WindowId,
    sheet: usize,
    name: String,
    long_name: String,
    comments: String,
}

pub struct ArgosApp {
    doc: Document,
    path: Option<PathBuf>,
    /// Find in Project Files' Open (T449): the file and the search, to go to its first hit once it has opened.
    jump_after_open: Option<(PathBuf, crate::project_find::FindSpec)>,
    /// The search to run on the project just opened (T449), done on the next frame.
    jump_now: Option<crate::project_find::FindSpec>,
    /// The Origin file the project was imported from; saving over it first keeps a `.bak` copy.
    foreign_source: Option<PathBuf>,
    workspace: Workspace,
    /// Windows that were already shown once. A window the user closed is not reopened by itself.
    known: HashSet<WindowId>,
    active: Option<WindowId>,
    books: HashMap<WindowId, BookUi>,
    graphs: HashMap<WindowId, GraphUi>,
    data_info: crate::reader::DataInfo,
    /// Notes windows (T154).
    notes: HashMap<WindowId, crate::notes_view::NotesUi>,
    /// Matrix windows (T192).
    matrices: HashMap<WindowId, crate::matrix_view::MatrixUi>,
    /// Layout pages (T237).
    layouts: HashMap<WindowId, crate::layout_view::LayoutUi>,
    /// Ctrl+V with a picture on the clipboard (T823).
    paste_key: crate::layout_clip::PasteKey,
    /// Layout > Add Graph's window (T237).
    layout_add_graph: Option<crate::dialogs::layout_add_graph::LayoutAddGraph>,
    /// Layout > Page Setup's window (T237 slice 4).
    layout_page_setup: Option<crate::dialogs::layout_page_setup::LayoutPageSetup>,
    /// Layout > Add Text's window (T237 slice 8).
    layout_text: Option<crate::dialogs::layout_text::LayoutText>,
    /// A drawn layout object's properties window (T237 slice 11).
    layout_shape: Option<crate::dialogs::layout_shape::LayoutShapeDialog>,
    import: Option<ImportDialog>,
    import_excel: Option<ExcelImportDialog>,
    import_wizard: Option<ImportWizard>,
    graph_props: Option<GraphPropsDialog>,
    layer_contents: Option<crate::dialogs::layer_contents::LayerContentsDialog>,
    layer_management: Option<crate::dialogs::layer_management::LayerManagementDialog>,
    add_layer_dialog: Option<crate::dialogs::add_layer::AddLayerDialog>,
    fit_page: Option<crate::dialogs::fit_page::FitPageDialog>,
    /// File > Import > Binary 2D Array's options window (T199).
    import_bin2d: Option<crate::dialogs::import_bin2d::ImportBin2dDialog>,
    /// The Matrix menu's Set Matrix Values, Set Dimensions, Expand and Shrink windows (T192).
    matrix_dialog: Option<crate::dialogs::matrix_ops::MatrixOpDialog>,
    /// Worksheet > Convert to Matrix > Expand's window (T818).
    expand_to_matrix: Option<crate::dialogs::expand_to_matrix::ExpandToMatrixDialog>,
    xyz_gridding: Option<crate::dialogs::xyz_gridding::XyzGriddingDialog>,
    /// Analysis > Mathematics > XYZ > Interpolate Z from XY (T789).
    interp_z: Option<crate::dialogs::interp_z::InterpZDialog>,
    axis3d: Option<crate::dialogs::axis3d::Axis3dDialog>,
    plot_setup: Option<crate::dialogs::plot_setup::PlotSetupDialog>,
    error_bars: Option<ErrorBarsDialog>,
    trendline: Option<TrendlineDialog>,
    stack_panels: Option<StackPanelsDialog>,
    merge_graphs: Option<MergeGraphsDialog>,
    label_panels: Option<LabelPanelsDialog>,
    simulate: Option<SimulateDialog>,
    simulate_surface: Option<SimulateSurfaceDialog>,
    column_props: Option<ColumnPropsDialog>,
    text_dialog: Option<TextDialog>,
    shape_dialog: Option<ShapeDialog>,
    slope_dialog: Option<SlopeDialog>,
    apply_formats: Option<crate::format_clip_ui::ApplyFormats>,
    straight_line_dialog: Option<StraightLineDialog>,
    scale_title_dialog: Option<ScaleTitleDialog>,
    color_scale_control: Option<ColorScaleControl>,
    comparison_plot: Option<ComparisonPlotDialog>,
    multi_y: Option<MultiYDialog>,
    set_values: Option<SetValuesDialog>,
    /// Each workbook's selection while Set Column Values is open (T423): a new selection is a picked reference.
    formula_pick: Option<std::collections::HashMap<WindowId, (crate::grid::Sel, Vec<ColumnId>, usize)>>,
    /// The book, format sheet, active sheet and selection while a range is edited in the Conditional Format Manager.
    cond_range_pick: Option<(WindowId, usize, usize, crate::grid::Sel, Vec<ColumnId>)>,
    analysis: Option<AnalysisDialog>,
    fit: Option<FitDialog>,
    fit_more: Option<FitMoreDialog>,
    filter: Option<FilterDialog>,
    row_filter: Option<RowFilterDialog>,
    mask_condition: Option<MaskConditionDialog>,
    cond_format: Option<CondFormatDialog>,
    cond_manager: Option<CondManagerDialog>,
    pub(crate) cell_note: Option<CellNoteDialog>,
    pub(crate) cell_format: Option<CellFormatDialog>,
    pub(crate) worksheet_fonts: Option<WorksheetFontsDialog>,
    pub(crate) worksheet_color: Option<WorksheetColorDialog>,
    reshape: Option<ReshapeDialog>,
    /// Worksheet > Append Worksheet (T846).
    append: Option<AppendSheetsDialog>,
    pivot: Option<PivotDialog>,
    multi_peak: Option<MultiPeakDialog>,
    subtract_pick: Option<SubtractPickDialog>,
    cv_pick: Option<CvPickDialog>,
    /// File > Find in Project Files... (T361).
    pub(crate) find_files: Option<crate::dialogs::find_files::FindFilesDialog>,
    /// The last analysis run from its window, with its menu label, for Repeat Last Analysis (T360).
    last_analysis: Option<(argos_core::analysis::Tool, &'static str)>,
    /// Column > Add Column to All Sheets... (T359).
    pub(crate) column_across: Option<ColumnAcross>,
    /// The Integrate gadget's Preferences window (T357).
    pub(crate) gadget_prefs: Option<GadgetPrefs>,
    /// The Find X/Y window of the Quick Fit and Quick Sigmoidal Fit gadgets (T779).
    pub(crate) gadget_find: Option<crate::dialogs::gadget_find_xy::GadgetFind>,
    /// The Preferences window of the Rise Time gadget (T788).
    pub(crate) rise_prefs: Option<crate::gadget_rise::RisePrefs>,
    range_pick: Option<RangePickDialog>,
    /// The graph whose Data Reader the Peak Analyzer's anchor picking turned on (T351).
    anchor_graph: Option<WindowId>,
    export: Option<ExportDialog>,
    export_sheet: Option<SheetExportDialog>,
    export_sheet_image: Option<WorksheetImageDialog>,
    export_excel: Option<ExcelExportDialog>,
    page_setup: Option<PageSetupDialog>,
    print_preview: Option<PrintPreview>,
    rename: Option<RenameDialog>,
    go_to: Option<GoToDialog>,
    select_columns: Option<crate::dialogs::select_columns::SelectColumnsDialog>,
    /// File > Save Template As: the name prompt.
    template_prompt: Option<crate::dialogs::user_templates::SaveTemplatePrompt>,
    /// Plot > User Templates > Manage.
    template_manager: Option<crate::dialogs::user_templates::TemplateManager>,
    /// File > Batch Processing... (T165).
    batch: Option<crate::dialogs::batch_process::BatchDialog>,
    /// Add Graph as Sheet... (T190).
    graph_sheet_picker: Option<crate::dialogs::graph_sheet::GraphSheetPicker>,
    /// Send Graphs to PowerPoint... (T232).
    send_ppt: Option<crate::dialogs::send_ppt::SendPptDialog>,
    /// A data cell's Define Name... (T396).
    name_cell: Option<crate::dialogs::name_cell::NameCellDialog>,
    /// The cell menu's Insert Variables window (T820).
    insert_variable: Option<crate::dialogs::insert_variable::InsertVariableDialog>,
    /// Worksheet > Name Manager... (T434).
    name_manager: Option<crate::dialogs::name_cell::NameManager>,
    /// A data cell's Insert Sparklines... (T200).
    cell_sparkline_picker: Option<crate::dialogs::cell_sparkline::CellSparklinePicker>,
    /// Batch Peak Analysis Using Theme... (T169).
    batch_peaks: Option<crate::dialogs::batch_peaks::BatchPeaksDialog>,
    /// Column > Fill Column With > A set of Numbers / Date/Time values / Text&Numeric values.
    fill_pattern: Option<crate::dialogs::fill_pattern::FillPatternDialog>,
    /// Column > Set Sampling Interval... and Show X Column....
    sampling: Option<crate::dialogs::sampling::SamplingDialog>,
    /// The column header's Copy Columns to....
    copy_columns: Option<crate::dialogs::copy_columns::CopyColumnsDialog>,
    /// The sheet tab's Navigate....
    sheet_navigate: Option<crate::dialogs::sheet_navigate::SheetNavigateDialog>,
    /// Edit > Find in Project, and the settings of the last search (Origin keeps them).
    find_project: Option<crate::dialogs::find_project::FindProjectDialog>,
    find_spec: crate::project_find::FindSpec,
    /// Window > Duplicate (Batch Plotting).
    batch_plot: Option<crate::dialogs::batch_plot::BatchPlotDialog>,
    /// Plot > Graph Maker... (T640).
    pub(crate) graph_maker: Option<crate::dialogs::graph_maker::GraphMakerDialog>,
    qc_chart: Option<crate::dialogs::qc_chart::QcDialog>,
    /// Plot > Statistics > Grouped Histogram's window (T271).
    grouped_hist: Option<crate::dialogs::grouped_hist::GroupedHistDialog>,
    /// Plot > Statistics > Run Chart's window (T270).
    run_chart: Option<crate::dialogs::run_chart::RunChartDialog>,
    /// Plot > Statistics > Pareto Chart - Binned Data's window (T319).
    pareto_bin: Option<crate::dialogs::pareto_bin::ParetoBinDialog>,
    function_graph: Option<crate::dialogs::function_graph::FunctionGraphDialog>,
    pub(crate) graph_slicer: Option<crate::dialogs::graph_slicer::GraphSlicerDialog>,
    pub(crate) browser_graph: Option<crate::dialogs::browser_graph::BrowserGraphDialog>,
    pub(crate) flash_fill: Option<crate::dialogs::flash_fill::FlashFillDialog>,
    /// Flash Fill as you type (T602): the column and the fill offered after a second typed text example.
    pub(crate) flash_hint: Option<(ColumnId, argos_core::flash_fill::FlashFill)>,
    pub(crate) project_browser: Option<crate::dialogs::project_browser::ProjectBrowserDialog>,
    pub(crate) op_params: Option<crate::dialogs::op_params::OpParamsDialog>,
    pub(crate) data_set: Option<crate::dialogs::data_set::DataSetDialog>,
    pub(crate) pdf_pages: Option<crate::dialogs::pdf_pages::PdfPagesDialog>,
    pub(crate) data_connector: Option<crate::dialogs::data_connector::DataConnectorDialog>,
    pub(crate) auto_refresh: Option<crate::dialogs::auto_refresh::AutoRefreshDialog>,
    /// The Formula Bar of each workbook (T448).
    formula_bars: HashMap<WindowId, crate::formula_bar::FormulaBar>,
    /// View > Formula Bar is on (off to start with).
    pub(crate) show_formula_bar: bool,
    /// Auto Refresh (T442): per workbook, when its next check is due (seconds of the UI clock) and the source
    /// file's modification time at the last read.
    refresh_clock: HashMap<WindowId, (f64, Option<std::time::SystemTime>)>,
    /// The open function window is File > New > Function Plot's: OK makes the graph (T213).
    function_graph_new: bool,
    /// The Audit Log window is open (T131).
    audit_log: bool,
    fit_builder: Option<crate::dialogs::fit_builder::FitBuilder>,
    sample_projects: Option<crate::dialogs::sample_projects::SampleProjects>,
    /// The sample project to open once the question about unsaved changes is answered (T133).
    pending_sample: Option<String>,
    /// Plot > Statistics > Scatter Matrix's options (T114).
    scatter_matrix: Option<crate::dialogs::scatter_matrix::ScatterMatrixDialog>,
    kde2d: Option<crate::dialogs::kde2d::Kde2dDialog>,
    wind_rose: Option<crate::dialogs::wind_rose::WindRoseDialog>,
    /// The explorer folder's Properties....
    folder_props: Option<crate::dialogs::folder_props::FolderPropsDialog>,
    /// Save Format as Theme (with the copied axis format) and the Theme Organizer (T102).
    save_theme: Option<(crate::dialogs::graph_themes::SaveThemeDialog, argos_core::format_clip::FormatClip)>,
    theme_organizer: Option<crate::dialogs::graph_themes::ThemeOrganizer>,
    /// Plot > System Templates....
    system_templates: Option<crate::dialogs::system_templates::SystemTemplatesDialog>,
    /// Tools > Fitting Function Organizer.
    fit_organizer: Option<crate::dialogs::fit_organizer::FitOrganizer>,
    /// Tools > Import Filters Manager.
    filter_manager: Option<FilterManager>,
    /// File > Import's file types, and their customization window while it is open.
    import_menu: argos_io::import_menu::ImportMenu,
    import_menu_dialog: Option<ImportMenuDialog>,
    drop_import_settings: argos_io::import_filters::DropSettings,
    /// The Project Explorer's active folder when last checked, so that a change brings a window of the
    /// new folder forward (View Windows, T100).
    last_folder: Vec<usize>,
    show_x: Option<crate::dialogs::sampling::ShowXDialog>,
    /// The saved user templates as last read from the folder (at start and after a change).
    user_templates: Vec<String>,
    /// The saved user workbook templates, read with them (T160).
    user_book_templates: Vec<String>,
    power: Option<PowerDialog>,
    /// Statistics > Power and Sample Size > Sample Size for Estimation... (T770).
    estimation_size: Option<crate::dialogs::estimation_size::EstimationSizeDialog>,
    /// Statistics > Statistical Process Control > Acceptance Sampling... (T369).
    acceptance: Option<crate::dialogs::acceptance::AcceptanceDialog>,
    find: Option<FindDialog>,
    sort: Option<SortDialog>,
    sheet_name: Option<SheetNameDialog>,
    /// Add New Columns (T305): the workbook and how many columns to add.
    add_columns: Option<(WindowId, usize)>,
    /// Add User Parameter Row (T309): the workbook, the sheet and the name typed so far.
    /// T310: the last item is the row being renamed (`None` adds a row).
    param_row: Option<(WindowId, usize, String, Option<String>)>,
    /// The text of the last Copy or Cut (the system clipboard has it too).
    copied: String,
    /// The formulas of the cells last copied (T492), pasted with their text inside Argos only.
    copied_formulas: Option<argos_core::clipboard::CopiedFormulas>,
    /// Edit > Paste Transpose asked for the clipboard: the next pasted text is transposed.
    paste_transposed: bool,
    worksheet_clipboard: crate::wks_clipboard::WorksheetClipboard,
    /// The pixel size of the last page put on the clipboard by Copy Page.
    copied_page: Option<[usize; 2]>,
    about: bool,
    /// The running update: whether Help > Check for Updates... asked for it (only then a window shows), and the
    /// channel it reports through.
    update_run: Option<(bool, std::sync::mpsc::Receiver<crate::updater::Outcome>)>,
    /// Help > About > Licences: the window with the licence texts.
    licences: bool,
    /// Which toolbars are shown.
    toolbars: Toolbars,
    worksheet_format: crate::worksheet_format::Cache,
    /// View > Status Bar turned the status bar off.
    status_bar_hidden: bool,
    /// View > Full Screen is on (T66): one graph's page over the whole screen until Esc.
    full_screen: Option<crate::view_modes::FullScreen>,
    /// The Full Screen reminder was switched off with its tick (kept for this run only).
    full_screen_reminder_off: bool,
    /// Full Screen was ended where the window could not be told: the next frame tells it.
    leave_full_screen: bool,
    /// The side panels: Project Explorer, Object Manager and the logs.
    panels: Panels,
    /// What the status bar and the message boxes said, and the reports of the tools.
    logs: Logs,
    /// The message box text that is already in the Messages Log.
    logged_message: Option<(String, String)>,
    /// A message the user has to dismiss (title, text).
    message: Option<(String, String)>,
    status: String,
    /// The document's revision when `status` was set.
    status_revision: u64,
    next_token: u64,
    pending: Option<Pending>,
    pending_path: Option<PathBuf>,
    /// Window files that came with the project in `pending_path`; they join it once it is open.
    pending_windows: Vec<PathBuf>,
    /// Folder of the last imported Origin project, used as the start folder of file choosers.
    import_folder: Option<PathBuf>,
    quit_confirmed: bool,
    /// A top-level menu that is held open (`--show menu:NAME`).
    open_menu: Option<String>,
    shown_title: String,
    startup: Startup,
    frame: u64,
    /// The number egui gave the first frame, and whether that frame is on the screen (`first_frame`).
    first_frame_nr: u64,
    first_frame_drawn: bool,
    /// The timer and worker that write the recovery file.
    autosave: Autosave,
    autosave_dialog: Option<AutosaveDialog>,
    options: Option<crate::dialogs::options::OptionsDialog>,
    table_editor: Option<TableEditor>,
    /// Work that an earlier run left behind, offered at start-up.
    recovery_offer: Option<RecoveryOffer>,
    /// The file the recovered project belonged to: suggested by Save, since the project has no name.
    recovered_from: Option<PathBuf>,
    /// The unsaved copy the open project was read from (T787).
    unsaved_source: Option<safety_nets::UnsavedSource>,
    /// The folders Help > Open Folder showed.
    #[cfg(test)]
    shown_folders: Vec<PathBuf>,
    /// The endpoint of `argos-mcp --attach`, when Tools > AI Assistants (MCP) is ticked.
    live: Live,
    /// The recent projects and imports (File > Recent Projects, File > Import > Recent Imports).
    recent: Recent,
    /// The Window Switcher (Ctrl+Tab) while it is open.
    switcher: Option<crate::switcher::Switcher>,
}

type ShapeLayerSnapshot = (WindowId, usize, Option<Vec<argos_core::shape::Shape>>);

impl ArgosApp {
    pub fn new(cc: &eframe::CreationContext<'_>, startup: Startup) -> Self {
        crate::format_clip_ui::initialize(startup.format_clipboard_path.clone());
        crate::custom_colors::initialize(startup.custom_colors_path.clone());
        let toolbars = Toolbars::load(startup.toolbars_path.clone());
        theme::apply(&cc.egui_ctx);
        let startup_dirs = startup.mcp_dirs.clone().unwrap_or_default();
        let recent_path = startup.recent_path.clone();
        let mut app = ArgosApp {
            doc: Document::new(Project::made_now()),
            path: None,
            jump_after_open: None,
            jump_now: None,
            foreign_source: None,
            workspace: Workspace::default(),
            known: HashSet::new(),
            active: None,
            books: HashMap::new(),
            graphs: HashMap::new(),
            data_info: crate::reader::DataInfo::default(),
            notes: HashMap::new(),
            matrices: HashMap::new(),
            layouts: HashMap::new(),
            paste_key: Default::default(),
            layout_add_graph: None,
            layout_page_setup: None,
            layout_text: None,
            layout_shape: None,
            import: None,
            import_excel: None,
            import_wizard: None,
            graph_props: None,
            layer_contents: None,
            layer_management: None,
            add_layer_dialog: None,
            fit_page: None,
            matrix_dialog: None,
            expand_to_matrix: None,
            xyz_gridding: None,
            interp_z: None,
            import_bin2d: None,
            axis3d: None,
            plot_setup: None,
            error_bars: None,
            trendline: None,
            stack_panels: None,
            merge_graphs: None,
            label_panels: None,
            simulate: None,
            simulate_surface: None,
            column_props: None,
            text_dialog: None,
            shape_dialog: None,
            slope_dialog: None,
            apply_formats: None,
            straight_line_dialog: None,
            scale_title_dialog: None,
            color_scale_control: None,
            comparison_plot: None,
            multi_y: None,
            set_values: None,
            formula_pick: None,
            cond_range_pick: None,
            analysis: None,
            fit: None,
            fit_more: None,
            filter: None,
            row_filter: None,
            mask_condition: None,
            cond_format: None,
            cond_manager: None,
            cell_note: None,
            cell_format: None,
            worksheet_fonts: None,
            worksheet_color: None,
            reshape: None,
            append: None,
            pivot: None,
            multi_peak: None,
            subtract_pick: None,
            cv_pick: None,
            find_files: None,
            last_analysis: None,
            column_across: None,
            gadget_prefs: None,
            gadget_find: None,
            rise_prefs: None,
            range_pick: None,
            anchor_graph: None,
            export: None,
            export_sheet: None,
            export_sheet_image: None,
            export_excel: None,
            page_setup: None,
            print_preview: None,
            rename: None,
            go_to: None,
            select_columns: None,
            template_prompt: None,
            template_manager: None,
            batch: None,
            graph_sheet_picker: None,
            send_ppt: None,
            name_cell: None,
            insert_variable: None,
            name_manager: None,
            cell_sparkline_picker: None,
            batch_peaks: None,
            fill_pattern: None,
            sampling: None,
            copy_columns: None,
            sheet_navigate: None,
            find_project: None,
            find_spec: Default::default(),
            batch_plot: None,
            graph_maker: None,
            qc_chart: None,
            grouped_hist: None,
            run_chart: None,
            pareto_bin: None,
            function_graph: None,
            graph_slicer: None,
            browser_graph: None,
            flash_fill: None,
            flash_hint: None,
            project_browser: None,
            op_params: None,
            data_set: None,
            pdf_pages: None,
            data_connector: None,
            auto_refresh: None,
            formula_bars: HashMap::new(),
            show_formula_bar: false,
            refresh_clock: HashMap::new(),
            function_graph_new: false,
            audit_log: false,
            fit_builder: None,
            sample_projects: None,
            pending_sample: None,
            scatter_matrix: None,
            kde2d: None,
            wind_rose: None,
            folder_props: None,
            save_theme: None,
            theme_organizer: None,
            system_templates: None,
            fit_organizer: None,
            filter_manager: None,
            import_menu: import_menu_path(&startup)
                .map(|path| argos_io::import_menu::ImportMenu::load(&path))
                .unwrap_or_default(),
            import_menu_dialog: None,
            drop_import_settings: startup
                .import_filters_path
                .as_deref()
                .map(argos_io::import_filters::DropSettings::load)
                .unwrap_or_default(),
            last_folder: Vec::new(),
            show_x: None,
            user_templates: startup.templates_dir.as_deref().map(argos_io::user_templates::names).unwrap_or_default(),
            user_book_templates: startup
                .templates_dir
                .as_deref()
                .map(|d| argos_io::user_templates::names_of(d, argos_io::user_templates::TemplateKind::Workbook))
                .unwrap_or_default(),
            power: None,
            estimation_size: None,
            acceptance: None,
            find: None,
            sort: None,
            sheet_name: None,
            add_columns: None,
            param_row: None,
            copied: String::new(),
            copied_formulas: None,
            paste_transposed: false,
            worksheet_clipboard: crate::wks_clipboard::WorksheetClipboard::default(),
            copied_page: None,
            about: false,
            update_run: None,
            licences: false,
            toolbars,
            worksheet_format: Default::default(),
            status_bar_hidden: false,
            full_screen: None,
            full_screen_reminder_off: false,
            leave_full_screen: false,
            panels: Panels::default(),
            logs: Logs::default(),
            logged_message: None,
            message: None,
            status: "Ready".to_string(),
            status_revision: 0,
            next_token: 1,
            pending: None,
            pending_path: None,
            pending_windows: Vec::new(),
            import_folder: None,
            quit_confirmed: false,
            open_menu: None,
            shown_title: String::new(),
            startup,
            frame: 0,
            first_frame_nr: 0,
            first_frame_drawn: false,
            autosave: Autosave::new(None, AutosaveSettings::default(), None),
            autosave_dialog: None,
            options: None,
            table_editor: None,
            recovery_offer: None,
            recovered_from: None,
            unsaved_source: None,
            #[cfg(test)]
            shown_folders: Vec::new(),
            live: Live::new(cc.egui_ctx.clone(), startup_dirs),
            recent: Recent::new(recent_path),
            switcher: None,
        };
        app.start_recovery();
        let paths = std::mem::take(&mut app.startup.paths);
        app.open_paths(paths, false);
        app.sync_windows();
        app.run_startup_show(&cc.egui_ctx);
        if app.startup.mcp {
            app.set_link(true);
        }
        app
    }

    // ----- autosave and recovery -----------------------------------------

    /// Reads the autosave settings, drops recovery files older than 30 days, lists what earlier runs
    /// left behind and starts this run's own session. Without a recovery folder nothing is done.
    fn start_recovery(&mut self) {
        let settings_path = self.startup.settings_path.clone();
        let settings = settings_path.as_deref().map(AutosaveSettings::load).unwrap_or_default();
        let mut session = None;
        let mut orphans = Vec::new();
        if let Some(dir) = self.startup.recovery_dir.clone() {
            let dropped = recovery::prune(&dir, recovery::MAX_AGE, std::time::SystemTime::now(), &self.startup.paths);
            if dropped > 0 {
                self.logs.info(format!("Dropped {dropped} recovery file(s) older than 30 days"));
            }
            orphans = recovery::list_orphans(&dir);
            match Session::start(&dir) {
                Ok(s) => session = Some(s),
                Err(e) => self.warn(format!("Autosave is off, the recovery folder cannot be used: {e}")),
            }
        }
        self.autosave = Autosave::new(session, settings, settings_path);
        self.prune_safety_copies();
        if !orphans.is_empty() {
            self.say(format!("Found {} project(s) from an earlier run that was not closed normally", orphans.len()));
            self.recovery_offer = Some(RecoveryOffer::new(orphans));
        }
    }

    /// The Recover button: opens the newest recovery as a new, modified project that has no file
    /// name. This run's own recovery copy is written first and only then is the old one removed, so
    /// the work is never held by nothing.
    fn recover_newest(&mut self) {
        let Some(newest) = self.recovery_offer.as_ref().and_then(|o| o.orphans.first().cloned()) else { return };
        let mut project = match recovery::load(&newest) {
            Ok(p) => p,
            Err(e) => {
                self.message = Some(("Could not recover the project".to_string(), e.to_string()));
                return;
            }
        };
        let original = newest.sidecar.as_ref().and_then(|s| s.original_path());
        let log = std::mem::take(&mut project.results_log);
        self.doc.replace(project);
        self.doc.mark_unsaved();
        self.reset_views();
        self.logs.set_results(log);
        self.belongs_to(original);
        let copy =
            self.autosave.write_now(&self.project_for_saving(), self.recovered_from.as_deref(), self.doc.revision());
        let name = crate::dialogs::recovery::name(&newest);
        match copy.and_then(|()| recovery::discard(&newest).map_err(|e| e.to_string())) {
            Ok(()) => self.say(format!("Recovered {name}; it has no file name yet, so Save asks for one")),
            Err(e) => {
                self.warn(format!("Recovered {name}, but the old recovery file stays in the recovery folder: {e}"))
            }
        }
        let others = self.recovery_offer.take().map_or(0, |o| o.orphans.len().saturating_sub(1));
        if others > 0 {
            self.logs.info(format!("{others} more recovery file(s) are kept and offered at the next start"));
        }
    }

    /// The Discard button: removes the newest recovery; the next one, if any, is offered.
    fn discard_newest(&mut self) {
        let Some(offer) = &mut self.recovery_offer else { return };
        if offer.orphans.is_empty() {
            return;
        }
        let newest = offer.orphans.remove(0);
        if offer.orphans.is_empty() {
            self.recovery_offer = None;
        }
        let name = crate::dialogs::recovery::name(&newest);
        match recovery::discard(&newest) {
            Ok(()) => self.say(format!("Discarded the recovery of {name}")),
            Err(e) => self.warn(format!("Could not discard the recovery of {name}: {e}")),
        }
    }

    /// Once per frame: shows what a finished write said, removes the recovery files when the
    /// project is clean, and starts a write when the interval has passed.
    fn autosave_step(&mut self, ctx: &egui::Context) {
        match self.autosave.poll() {
            Some(Ok(())) => self.autosave.report_success(),
            Some(Err(e)) => self.autosave_failed(&e),
            None => {}
        }
        if !self.doc.dirty {
            if let Err(e) = self.autosave.clear() {
                self.autosave_failed(&e);
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
            } else if self.autosave.write_pending() {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            return;
        }
        match self.autosave.due(self.doc.dirty, self.doc.revision()) {
            Due::Never => {}
            Due::In(wait) => ctx.request_repaint_after(wait),
            Due::Now => {
                let project = self.autosave_snapshot();
                let original = self.recovery_original();
                self.autosave.start_write(project, original.as_deref(), self.doc.revision());
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
    }

    /// A copy of the project with the current window places, for the recovery file. It adds no undo
    /// step and does not change the modified flag.
    fn autosave_snapshot(&self) -> Project {
        let mut project = self.project_for_saving();
        project.window_places = self.workspace.places();
        project
    }

    /// The open project as a file keeps it: with the Results Log (T825). The log is not in the document
    /// (so that undo does not copy it), and this copy is the only place it is added.
    fn project_for_saving(&self) -> Project {
        let mut project = self.doc.project().clone();
        project.results_log = self.logs.saved_results();
        project
    }

    /// The file the recovery should name as the project's own.
    fn recovery_original(&self) -> Option<PathBuf> {
        self.path.clone().or_else(|| self.foreign_source.clone()).or_else(|| self.recovered_from.clone())
    }

    fn autosave_failed(&mut self, error: &str) {
        if self.autosave.report_error() {
            self.warn(format!("Autosave could not write the recovery file: {error}"));
        }
    }

    /// Help > Check for Updates...: checks now, and reports the answer in a message. Without updates in this run
    /// (or no program files to update) it says so.
    fn check_for_updates(&mut self, from_menu: bool) {
        match (self.startup.updates, self.startup.update_install.clone()) {
            (true, Some(install)) => self.update_run = Some((from_menu, crate::updater::spawn(install))),
            _ if from_menu => {
                let (title, text) = crate::updater::Outcome::Off.message();
                self.message = Some((title.to_string(), text));
            }
            _ => {}
        }
    }

    /// The Options tick box: whether the check runs when Argos starts. It is kept in the update settings file.
    fn set_update_check_at_start(&mut self, on: bool) {
        // Options OK saves the box as it was shown: with ARGOS_NO_UPDATE_CHECK the box is off, and that is no choice.
        if on == self.startup.update_check_at_start {
            return;
        }
        self.startup.update_check_at_start = on;
        if let Some(install) = &self.startup.update_install
            && let Err(e) = crate::updater::set_check_at_start(install, on)
        {
            self.warn(format!("The update setting could not be kept: {e}"));
        }
    }

    /// The first frame of the window: a new version has started, so its old copy can go (`updater::frame_drawn`), and
    /// the check at start runs when it is due.
    fn first_frame(&mut self) {
        let Some(install) = self.startup.update_install.clone() else { return };
        let own = crate::updater::own_build();
        crate::updater::frame_drawn(&install, own, &crate::updater::Real);
        // After the trial is over, so that no other start counts it as a failed one.
        self.startup.update_start = None;
        if self.startup.updates
            && self.startup.update_check_at_start
            && self.update_run.is_none()
            && crate::updater::check_due(&install, own, crate::updater::now_secs())
        {
            self.update_run = Some((false, crate::updater::spawn(install)));
        }
    }

    /// The Autosave window's OK: applies the settings now and keeps them in the settings file.
    fn apply_autosave_settings(&mut self, settings: AutosaveSettings) {
        self.autosave.settings = settings;
        if let Some(path) = self.autosave.settings_path.clone()
            && let Err(e) = settings.save(&path)
        {
            self.message = Some(("Could not keep the autosave settings".to_string(), e.to_string()));
        }
        if settings.enabled {
            self.say(format!("Autosave is on, every {} minute(s)", settings.minutes));
        } else {
            self.say("Autosave is off");
        }
    }

    /// The end of this run: a normal exit removes the recovery files. Closing while changes are
    /// unsaved and nobody was asked (the system ended the program) writes them one last time and
    /// leaves them for the next start.
    fn end_autosave(&mut self) {
        let clean = !self.doc.dirty || self.quit_confirmed;
        if !clean && self.autosave.settings.enabled {
            let project = self.autosave_snapshot();
            let original = self.recovery_original();
            let _ = self.autosave.write_now(&project, original.as_deref(), self.doc.revision());
        }
        if let Err(e) = self.autosave.end(clean) {
            eprintln!("could not remove the recovery files: {e}");
        }
    }

    // ----- files ---------------------------------------------------------

    /// Opens a project file, or imports data files. With `ask`, data files go
    /// through the import dialog; without, they are imported with default settings.
    fn open_paths(&mut self, paths: Vec<PathBuf>, ask: bool) {
        if paths.is_empty() {
            return;
        }
        // A window file (T54) never replaces the project: its windows are added, as File > Append does.
        // It is routed before the project check, which refuses a window file.
        let (windows, paths): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.into_iter().partition(|p| window_file::is_window_file(p));
        if let Some(project) = paths.iter().find(|p| argos_io::is_project_file(p)) {
            if self.doc.dirty {
                self.pending_path = Some(project.clone());
                self.pending_windows = windows;
                self.pending = Some(Pending::OpenFile);
            } else {
                if self.load_project(project.clone()) {
                    self.append_window_files(&windows);
                }
            }
            return;
        }
        self.append_window_files(&windows);
        if paths.is_empty() {
            return;
        }
        // Excel workbooks have their own import window and are not graphed on their own.
        let (workbooks, paths) = split_excel(paths);
        // PDFs (T463) are read at once, without the text import window, and not graphed.
        let (pdfs, paths): (Vec<PathBuf>, Vec<PathBuf>) = paths.into_iter().partition(|p| is_pdf(p));
        if !pdfs.is_empty() {
            self.import_now(pdfs, false);
        }
        if ask {
            if !workbooks.is_empty() {
                self.import_excel = Some(self.excel_dialog(workbooks));
            }
            if !paths.is_empty() {
                self.import = Some(self.import_dialog(paths));
            }
            return;
        }
        for (files, plot) in [(paths, true), (workbooks, false)] {
            if !files.is_empty() {
                self.import_now(files, plot);
            }
        }
    }

    /// Imports `files` with the default settings into new workbooks, graphing them when `plot`.
    /// Imports PDFs reading only the pages listed in `pages` (T601; empty: every page).
    fn import_pdf_pages(&mut self, files: Vec<PathBuf>, pages: String) {
        let options = argos_io::pdf_tables::PdfOptions { pages };
        let mut items = Vec::new();
        let mut errors = Vec::new();
        for p in &files {
            match argos_io::import_pdf(p, &options) {
                Ok(i) => items.push(i),
                Err(e) => errors.push(e.to_string()),
            }
        }
        self.finish_import(ImportRequest {
            items,
            errors,
            plot: false,
            template: None,
            mode: ImportMode::NewBook,
            place: PlaceOptions::default(),
        });
    }

    fn import_now(&mut self, files: Vec<PathBuf>, plot: bool) {
        let (chi, ascii) = (argos_io::chi::ChiOptions::default(), argos_io::ascii::AsciiOptions::default());
        let mut items = Vec::new();
        let mut errors = Vec::new();
        for p in &files {
            match argos_io::import_file(p, argos_io::ImportKind::Auto, &chi, &ascii) {
                Ok(i) => items.push(i),
                Err(e) => errors.push(e.to_string()),
            }
        }
        self.finish_import(ImportRequest {
            items,
            errors,
            plot,
            template: None,
            mode: ImportMode::NewBook,
            place: PlaceOptions::default(),
        });
    }

    /// Opens a `.argos` project or imports an Origin `.opj` project, replacing the current one.
    /// File > Append: the windows of the project in `path` join this project in a folder named
    /// after the file, in one undo step. A window file goes to [`ArgosApp::append_window_file`].
    fn append_project_file(&mut self, path: &Path) {
        if window_file::is_window_file(path) {
            self.append_window_file(path);
            return;
        }
        match argos_io::open_project(path) {
            Ok(opened) => {
                let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Appended").to_string();
                let mut added = (Vec::new(), 0);
                self.doc.apply("Append project", |p| added = p.append(opened.project, &name));
                let (ids, dropped) = added;
                for id in ids.iter().take(MAX_TABS_AT_ONCE) {
                    self.focus(*id);
                }
                self.say(format!("Appended {} window(s) from {}", ids.len(), path.display()));
                let mut notes = opened.warnings;
                if dropped > 0 {
                    notes.push(format!(
                        "{dropped} analysis result(s) of the appended project no longer recalculate; their values are kept."
                    ));
                }
                if !notes.is_empty() {
                    self.message = Some(("Notes about the appended project".to_string(), notes.join("\n\n")));
                }
            }
            Err(e) => self.message = Some(("Could not append the project".to_string(), e.to_string())),
        }
    }

    fn append_window_files(&mut self, paths: &[PathBuf]) {
        for path in paths {
            self.append_window_file(path);
        }
    }

    /// Opening a window file (`.argosbook`, `.argosgraph`; `docs/spec/window-files.md`): its windows join
    /// the project in the root folder in one undo step, renamed where a name is taken, and the saved
    /// window comes to the front. Never replaces the project. The file goes to the top of Recent
    /// Books or Recent Graphs.
    fn append_window_file(&mut self, path: &Path) {
        let file = match window_file::load_window(path) {
            Ok(file) => file,
            Err(e) => {
                self.warn(format!("Could not open the window file: {}", path.display()));
                self.message = Some(("Could not open the window file".to_string(), e.to_string()));
                return;
            }
        };
        let wanted: Vec<String> = file.project.windows.iter().map(|w| w.name().to_string()).collect();
        let primary = file.primary;
        let kind = file.kind;
        let mut added = (Vec::new(), 0);
        self.doc.apply("Open window file", |p| added = p.append_windows(file.project));
        let (ids, dropped) = added;
        if let Some(id) = ids.get(primary) {
            self.focus(*id);
        }
        let mut notes = Vec::new();
        for (id, was) in ids.iter().zip(&wanted) {
            if let Some(now) = self.doc.project().window(*id).map(|w| w.name().to_string())
                && now != *was
            {
                notes.push(format!("{was} is renamed {now}, because the project already has a window of that name."));
            }
        }
        if dropped > 0 {
            notes.push(format!("{dropped} analysis result(s) no longer recalculate; their values are kept."));
        }
        self.say(format!("Opened {} window(s) from {}", ids.len(), path.display()));
        self.note_window(kind, path);
        for note in &notes {
            self.logs.warn(note.clone());
        }
        if !notes.is_empty() {
            self.message = Some(("Notes about the opened window file".to_string(), notes.join("\n\n")));
        }
    }

    /// File > Save Window As...: asks for a name (the extension of the window's kind, the window's
    /// name to start with) and writes the window.
    fn save_window_as(&mut self, id: WindowId) {
        let Some(window) = self.doc.project().window(id) else { return };
        let Some(kind) = WindowFileKind::of_window(window) else {
            self.say("A Notes window cannot be saved as a window file yet; save the project instead");
            return;
        };
        let (title, filter) = match kind {
            WindowFileKind::Book => ("Save workbook as", "Argos workbook (*.argosbook)"),
            WindowFileKind::Graph => ("Save graph as", "Argos graph (*.argosgraph)"),
        };
        let suggested = format!("{}.{}", window.name(), kind.extension());
        let mut chooser = crate::file_dialog::FileDialog::new()
            .set_title(title)
            .add_filter(filter, &[kind.extension()])
            .set_file_name(suggested);
        if let Some(dir) = self.folder() {
            chooser = chooser.set_directory(dir);
        }
        if let Some(path) = chooser.save_file() {
            self.save_window_to(id, path);
        }
    }

    /// Writes window `id` to `path`. A name without the window kind's extension gets it added (so the
    /// file of another kind, a project among them, is never written over by a mistyped name). Returns
    /// `true` when the file was written; then it is at the top of Recent Books or Recent Graphs.
    fn save_window_to(&mut self, id: WindowId, path: PathBuf) -> bool {
        let Some(window) = self.doc.project().window(id) else { return false };
        let Some(kind) = WindowFileKind::of_window(window) else { return false };
        let path = window_file::default_extension(&path, kind);
        match window_file::save_window(self.doc.project(), id, &path) {
            Ok(saved) => {
                self.say(format!("Saved {} window(s) to {}", saved.windows, path.display()));
                self.note_window(kind, &path);
                for note in &saved.notes {
                    self.logs.warn(note.clone());
                }
                if !saved.notes.is_empty() {
                    self.message = Some(("Notes about the saved window".to_string(), saved.notes.join("\n\n")));
                }
                true
            }
            Err(e) => {
                self.message = Some(("Could not save the window".to_string(), e.to_string()));
                false
            }
        }
    }

    /// A window file was opened or saved: it goes to the top of Recent Books or Recent Graphs.
    fn note_window(&mut self, kind: WindowFileKind, path: &Path) {
        if let Some(why) = self.recent.push_window(kind, path) {
            self.logs.warn(why);
        }
    }

    /// Replaces the project with the one in `path`. Returns `false` (and keeps the project) when the
    /// file cannot be opened.
    fn load_project(&mut self, path: PathBuf) -> bool {
        match argos_io::open_project(&path) {
            Ok(mut opened) => {
                // Opened from Find in Project Files (T449): its search runs on this project next.
                if let Some((p, spec)) = self.jump_after_open.take()
                    && p == path
                {
                    self.jump_now = Some(spec);
                }
                // The reports of the project come back into the log after the reset (T825).
                let log = std::mem::take(&mut opened.project.results_log);
                self.doc.replace(opened.project);
                self.reset_views();
                self.logs.set_results(log);
                self.recovered_from = None;
                self.foreign_source = opened.foreign.then(|| path.clone());
                if opened.foreign {
                    // Not saved back to the Origin file by itself (Argos reads only part of what
                    // Origin keeps there): the project has no file name yet.
                    self.say(format!(
                        "Imported {}; use Save Project As to keep changes as an Origin project",
                        path.display()
                    ));
                    if !self.in_own_folder(&path) {
                        self.import_folder = path.parent().map(Path::to_path_buf);
                    }
                    self.path = None;
                } else if opened.companion_used {
                    self.say(format!("Opened the companion of {} (graphs included)", path.display()));
                    self.path = opened.save_path;
                } else {
                    self.say(format!("Opened {}", path.display()));
                    self.path = opened.save_path;
                }
                if !self.opened_safety_copy(&path) {
                    self.note_project(&path);
                }
                if !opened.warnings.is_empty() {
                    self.message = Some((
                        "Notes about this project".to_string(),
                        opened.warnings.join(
                            "

",
                        ),
                    ));
                }
                true
            }
            Err(e) => {
                self.message = Some(("Could not open the project".to_string(), e.to_string()));
                false
            }
        }
    }

    /// File > Open's chooser: projects and window files.
    fn choose_project_file(&self) -> Option<PathBuf> {
        let mut chooser = crate::file_dialog::FileDialog::new()
            .set_title("Open project")
            .add_filter(
                "Projects and window files",
                &[
                    project_file::EXTENSION,
                    "opj",
                    "opju",
                    WindowFileKind::Book.extension(),
                    WindowFileKind::Graph.extension(),
                ],
            )
            .add_filter("Projects (Argos, Origin)", &[project_file::EXTENSION, "opj", "opju"])
            .add_filter("Argos window files", &[WindowFileKind::Book.extension(), WindowFileKind::Graph.extension()])
            .add_filter("Argos project", &[project_file::EXTENSION])
            .add_filter("Origin project", &["opj"])
            .add_filter("Origin Unicode project", &["opju"]);
        if let Some(dir) = self.folder() {
            chooser = chooser.set_directory(dir);
        }
        chooser.pick_file()
    }

    /// A file picked in File > Open. A window file is added and never asks about unsaved changes (it
    /// does not replace the project); a project asks first when the project has changes.
    fn open_picked(&mut self, path: PathBuf) {
        if window_file::is_window_file(&path) {
            self.append_window_file(&path);
        } else if self.doc.dirty {
            self.pending_path = Some(path);
            self.pending_windows.clear();
            self.pending = Some(Pending::OpenFile);
        } else {
            self.load_project(path);
        }
    }

    fn reset_views(&mut self) {
        self.workspace = Workspace::default();
        // The Results Log belongs to the project: a new or another project starts without the old reports (T825).
        self.logs.results.clear();
        self.apply_formats = None;
        self.known.clear();
        self.books.clear();
        self.graphs.clear();
        self.data_info.clear();
        self.graph_props = None;
        self.error_bars = None;
        self.trendline = None;
        self.stack_panels = None;
        self.merge_graphs = None;
        self.layer_management = None;
        self.add_layer_dialog = None;
        self.fit_page = None;
        self.matrix_dialog = None;
        self.expand_to_matrix = None;
        self.kde2d = None;
        self.wind_rose = None;
        self.estimation_size = None;
        self.rise_prefs = None;
        self.xyz_gridding = None;
        self.interp_z = None;
        self.layout_add_graph = None;
        self.layout_page_setup = None;
        self.layout_text = None;
        self.layout_shape = None;
        self.import_bin2d = None;
        self.axis3d = None;
        self.label_panels = None;
        self.simulate = None;
        self.simulate_surface = None;
        self.column_props = None;
        self.set_values = None;
        self.export = None;
        self.export_sheet = None;
        self.export_sheet_image = None;
        self.export_excel = None;
        self.page_setup = None;
        self.print_preview = None;
        self.rename = None;
        self.go_to = None;
        self.select_columns = None;
        self.insert_variable = None;
        // Its columns are those of the project that was open.
        crate::cell_link_clip::set(None);
        // Its window ids are those of the project that was open too (T492): a paste must not match another's cells.
        self.copied_formulas = None;
        crate::layout_clip::forget();
        self.table_editor = None;
        self.find = None;
        self.row_filter = None;
        self.mask_condition = None;
        self.cond_format = None;
        self.cond_manager = None;
        self.cell_note = None;
        self.cell_format = None;
        self.worksheet_fonts = None;
        self.worksheet_color = None;
        self.reshape = None;
        self.append = None;
        self.pivot = None;
        self.multi_peak = None;
        self.subtract_pick = None;
        self.cv_pick = None;
        self.range_pick = None;
        for state in self.graphs.values_mut() {
            state.pick_marks = None;
        }
        self.sort = None;
        self.sheet_name = None;
        self.add_columns = None;
        self.param_row = None;
        self.import = None;
        self.import_excel = None;
        self.import_wizard = None;
        // T824: window ids and column ids start again in every project, so whatever holds one
        // would act on the new project's data. What is left out is listed, with the reason, in
        // the test `every_window_of_the_app_is_closed_with_the_project`.
        self.notes.clear();
        self.matrices.clear();
        self.layouts.clear();
        self.formula_bars.clear();
        self.refresh_clock.clear();
        self.layer_contents = None;
        self.plot_setup = None;
        self.text_dialog = None;
        self.shape_dialog = None;
        self.slope_dialog = None;
        self.straight_line_dialog = None;
        self.scale_title_dialog = None;
        self.color_scale_control = None;
        self.comparison_plot = None;
        self.multi_y = None;
        self.formula_pick = None;
        self.cond_range_pick = None;
        self.analysis = None;
        self.fit = None;
        self.fit_more = None;
        self.filter = None;
        self.column_across = None;
        self.gadget_prefs = None;
        self.gadget_find = None;
        self.anchor_graph = None;
        self.template_prompt = None;
        self.batch = None;
        self.graph_sheet_picker = None;
        self.send_ppt = None;
        self.name_cell = None;
        self.name_manager = None;
        self.cell_sparkline_picker = None;
        self.batch_peaks = None;
        self.fill_pattern = None;
        self.sampling = None;
        self.copy_columns = None;
        self.sheet_navigate = None;
        self.find_project = None;
        self.batch_plot = None;
        self.graph_maker = None;
        self.qc_chart = None;
        self.grouped_hist = None;
        self.run_chart = None;
        self.pareto_bin = None;
        self.function_graph = None;
        self.graph_slicer = None;
        self.browser_graph = None;
        self.flash_fill = None;
        self.flash_hint = None;
        self.project_browser = None;
        self.op_params = None;
        self.data_set = None;
        self.pdf_pages = None;
        self.data_connector = None;
        self.auto_refresh = None;
        self.scatter_matrix = None;
        self.folder_props = None;
        self.save_theme = None;
        self.theme_organizer = None;
        self.system_templates = None;
        self.show_x = None;
        self.power = None;
        self.acceptance = None;
        self.table_editor = None;
        self.switcher = None;
        // A tool may hold column ids (the second signal of a correlation, for one).
        self.last_analysis = None;
        // The explorer's folder and highlighted windows: Delete would act on the new project's window
        // of that id, and a folder at the same place would hide the other windows. The sort order
        // stays.
        self.panels.explorer.folder.clear();
        self.panels.explorer.clear_selection();
        self.panels.explorer.favorites = false;
        self.panels.explorer.focus = false;
        // T825: a search of the other project's names would hide windows of this one.
        self.panels.explorer.search.clear();
        self.panels.objects.selected = None;
        self.last_folder.clear();
        // Full Screen shows a graph by its id.
        if let Some(fs) = self.full_screen.take() {
            self.full_screen_reminder_off |= fs.never_remind;
            self.leave_full_screen = true;
        }
    }

    /// Saves to the current file, asking for a name when there is none or
    /// `ask` is set. Returns `true` when the project was saved.
    fn save(&mut self, ask: bool) -> bool {
        let path = match (&self.path, ask) {
            (Some(p), false) => p.clone(),
            _ => {
                // A recovered project has no file name; it suggests the one it had.
                let named = self.path.as_ref().or(self.recovered_from.as_ref());
                let suggested = named
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Untitled.opj".to_string());
                // The default format is .opj; a project that came from a .argos file offers
                // .argos first because it keeps saving there.
                let keeps_argos = named.and_then(|p| p.extension()).is_some_and(|e| e.eq_ignore_ascii_case("argos"));
                let origin = ("Origin project (*.opj)", "opj");
                let argos = ("Argos project (*.argos)", project_file::EXTENSION);
                let (first, second) = if keeps_argos { (argos, origin) } else { (origin, argos) };
                let mut chooser = crate::file_dialog::FileDialog::new()
                    .set_title("Save project")
                    .add_filter(first.0, &[first.1])
                    .add_filter(second.0, &[second.1])
                    .set_file_name(suggested);
                if let Some(dir) = self.folder() {
                    chooser = chooser.set_directory(dir);
                }
                let Some(p) = chooser.save_file() else {
                    return false;
                };
                p
            }
        };
        self.save_to(path)
    }

    /// Writes the project to `path`. Only `.opj` and `.argos` names are written as they are; any
    /// other name gets `.opj` added, so a file of another program is never written over. The
    /// rules (companion file, refusal) are in `argos_io::save`.
    fn save_to(&mut self, mut path: PathBuf) -> bool {
        let known = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("opj") || e.eq_ignore_ascii_case(project_file::EXTENSION));
        if !known {
            let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
            name.push(".opj");
            path.set_file_name(name);
        }
        let mut backup = None;
        if self.foreign_source.as_ref().is_some_and(|src| same_file(src, &path)) {
            match argos_io::save::backup_original(&path) {
                Ok(b) => backup = b,
                Err(e) => {
                    self.message = Some(("Could not keep a copy of the original".to_string(), e.to_string()));
                    return false;
                }
            }
        }
        self.backup_before_saving(&path);
        // Where the windows are goes into the project file too (view state: no undo step).
        let places = self.workspace.places();
        if self.doc.project().window_places != places {
            self.doc.adjust_view(|p| p.window_places = places);
        }
        let saved = self.project_for_saving();
        match argos_io::save::save_project(&saved, &path) {
            Ok(outcome) => {
                // The project is safe on disk either way: in the .opj, or in the companion when
                // the .opj was refused.
                self.doc.mark_saved();
                let mut said = outcome.status();
                if let Some(b) = &backup {
                    said.push_str(&format!("; the original Origin file is kept as {}", b.display()));
                }
                self.say(said);
                // Only a file that exists is listed: the .opj, or the companion when it was refused.
                if outcome.main_written {
                    self.note_project(&path);
                } else if let Some(companion) = &outcome.companion {
                    self.note_project(companion);
                }
                self.drop_unsaved_copy(&path);
                self.path = Some(path);
                self.recovered_from = None;
                if let Some(text) = outcome.details() {
                    let title = if outcome.refusal.is_some() {
                        "The Origin project could not be written"
                    } else {
                        "Saved with a companion file"
                    };
                    self.message = Some((title.to_string(), text));
                }
                true
            }
            Err(e) => {
                self.message = Some(("Could not save the project".to_string(), e.to_string()));
                false
            }
        }
    }

    /// A project was opened or saved: it goes to the top of the recent projects.
    fn note_project(&mut self, path: &Path) {
        if let Some(why) = self.recent.push_project(path) {
            self.logs.warn(why);
        }
    }

    /// A click on an entry of the recent lists. The file is checked now (the menu never touches it):
    /// a missing file, a folder or a link to one, or a file of the wrong kind is reported and
    /// dropped from the lists. Otherwise it goes the way a dropped file does, so the question about
    /// unsaved changes comes first for a project.
    fn follow_recent(&mut self, path: PathBuf, kind: RecentKind) {
        match recent::check_target(&path, kind) {
            Ok(()) => self.open_paths(vec![path], false),
            Err(why) => {
                let title = match kind {
                    RecentKind::Projects => "Could not open the project",
                    RecentKind::Imports => "Could not import the file",
                    RecentKind::Books => "Could not open the workbook file",
                    RecentKind::Graphs => "Could not open the graph file",
                };
                self.warn(format!("{title}: {}", path.display()));
                if let Some(failed) = self.recent.forget(&path) {
                    self.logs.warn(failed);
                }
                self.message = Some((
                    title.to_string(),
                    format!("{}\n\n{why}\n\nIt was removed from the recent files.", path.display()),
                ));
            }
        }
    }

    /// The folder file choosers start in: next to the project, else next to the last imported file.
    fn folder(&self) -> Option<PathBuf> {
        if let Some(p) = &self.path {
            return p.parent().map(Path::to_path_buf);
        }
        let recovered = self.recovered_from.as_ref().filter(|p| !self.in_own_folder(p));
        if let Some(dir) = recovered.and_then(|p| p.parent()).filter(|d| d.is_dir()) {
            return Some(dir.to_path_buf());
        }
        if self.import_folder.is_some() {
            return self.import_folder.clone();
        }
        self.doc
            .project()
            .workbooks()
            .filter_map(|b| b.source.as_ref())
            // An .opj opened from the backup folder names itself as the source of its books.
            .filter(|s| !self.in_own_folder(Path::new(&s.path)))
            .last()
            .and_then(|s| Path::new(&s.path).parent().map(Path::to_path_buf))
    }

    fn finish_import(&mut self, request: ImportRequest) {
        let ImportRequest { items, errors, plot, template, mode, place } = request;
        let count = items.len();
        let sources: Vec<PathBuf> = items.iter().map(|i| i.path.clone()).collect();
        let excel_sheets: usize = items.iter().filter(|i| i.format == "excel").map(|i| i.workbook.sheets.len()).sum();
        let mut notes: Vec<String> = errors;
        for i in &items {
            for w in &i.warnings {
                notes.push(format!("{}: {w}", i.workbook.long_name));
            }
        }
        // The modes other than "New book" put every file into the sheet that was active when the
        // import started. Only the first file may replace its data; the others become new sheets.
        let target = self.import_target().map(|t| t.0);
        if count > 0 {
            let placement_notes = self.doc.apply("Import data", move |p| {
                let mut placement_notes = Vec::new();
                for (n, imported) in items.into_iter().enumerate() {
                    let t = template.unwrap_or(imported.suggested_template);
                    let this_mode = if n > 0 && mode == ImportMode::ReplaceSheet { ImportMode::NewSheet } else { mode };
                    let placed = place_workbook_with(p, imported.workbook, this_mode, target, place);
                    placement_notes.extend(placed.warnings);
                    let book = placed.book;
                    if plot {
                        let sheet = placed.sheet;
                        let ys = p.default_plot_columns(book, sheet, t);
                        if !ys.is_empty()
                            && let Err(e) = p.plot_columns(t, &ys)
                        {
                            placement_notes.push(format!("No graph was made: {e}"));
                        }
                    }
                }
                placement_notes
            });
            notes.extend(placement_notes);
            let sheets = if excel_sheets > 0 { format!(", {excel_sheets} Excel sheet(s)") } else { String::new() };
            self.say(format!("Imported {count} file(s){sheets}"));
            if let Some(why) = self.recent.push_imports(&sources) {
                self.logs.warn(why);
            }
        }
        for note in &notes {
            self.logs.warn(note.clone());
        }
        if !notes.is_empty() {
            self.message = Some(("Import notes".to_string(), notes.join("\n\n")));
        }
    }

    // ----- windows -------------------------------------------------------

    /// Gives every new window of the project a place in the workspace and drops those that are gone.
    fn sync_windows(&mut self) {
        let ids: Vec<(WindowId, bool)> =
            self.doc.project().windows.iter().map(|w| (w.id(), matches!(w, Window::Graph(_)))).collect();
        let set: HashSet<WindowId> = ids.iter().map(|(id, _)| *id).collect();
        self.workspace.retain(|id| set.contains(&id));
        self.known.retain(|k| set.contains(k));
        self.books.retain(|k, _| set.contains(k));
        self.graphs.retain(|k, _| set.contains(k));
        // A project with very many windows (an imported Origin project can have dozens) opens
        // only its first few; the others are opened from the project explorer.
        let new: Vec<(WindowId, bool)> = ids.into_iter().filter(|(id, _)| self.known.insert(*id)).collect();
        let shown = if new.len() > MAX_TABS_AT_ONCE { 1 } else { new.len() };
        let added: HashSet<WindowId> = new.iter().map(|(id, _)| *id).collect();
        for (k, (id, graph)) in new.into_iter().enumerate() {
            self.workspace.add(id, graph, k < shown);
        }
        // A project that was saved with its window places opens with them; windows it does not
        // list, and windows that were already open, keep their places.
        let places: Vec<_> =
            self.doc.project().window_places.iter().filter(|p| added.contains(&p.window)).copied().collect();
        if !places.is_empty() {
            self.workspace.restore(&places);
        }
    }

    /// Copy Page (Ctrl+J): the graph as a picture on the clipboard, to paste into a document or a
    /// presentation. As in Origin the picture is 40 % of the page size (the "size factor"
    /// before 2021b) and its margin follows the Copy Page margin setting, whose default `Auto` is
    /// the box round everything drawn plus a border (see `docs/spec/graphing.md` 9.6). It is a
    /// 300 dpi bitmap; on Windows an enhanced metafile of the same picture goes with it
    /// (`AddEMFInCopyPage=1`), so a vector editor pastes lines and text, not pixels.
    fn copy_page(&mut self, graph: WindowId, ctx: &egui::Context) {
        const DPI: f64 = 300.0;
        let size = argos_plot::ExportSize { ratio: Some(COPY_PAGE_SIZE_FACTOR), ..argos_plot::ExportSize::default() };
        let layout = argos_plot::ExportLayout { margin: argos_plot::Margin::Auto, border_px: None };
        match argos_plot::export_raster(self.doc.project(), graph, DPI, size, layout) {
            Ok(r) => {
                let metafile = argos_plot::export_bytes_with(self.doc.project(), graph, "emf", DPI, size, layout);
                match self.put_picture(&r, metafile.ok().as_deref(), ctx) {
                    Ok(with_emf) => {
                        // Paste Link on a layout page links to this graph (T823).
                        crate::layout_clip::set_page(Some(graph));
                        self.say_copied_page(&r, with_emf);
                    }
                    Err(e) => self.warn(format!("Could not copy the page: {e}")),
                }
            }
            Err(e) => self.warn(format!("Could not copy the page: {e}")),
        }
    }

    fn say_copied_page(&mut self, r: &argos_plot::Raster, with_emf: bool) {
        self.copied_page = Some([r.width as usize, r.height as usize]);
        let form = if with_emf { " and a metafile" } else { "" };
        self.say(format!(
            "Copied the page as a picture{form} of {} x {} pixels (300 dpi, 40 % size)",
            r.width, r.height
        ));
    }

    /// Puts a picture on the system's clipboard, on Windows with the metafile `emf` of the same picture;
    /// says whether the metafile went with it.
    fn put_picture(&self, r: &argos_plot::Raster, emf: Option<&[u8]>, ctx: &egui::Context) -> Result<bool, String> {
        // Under test the real clipboard is left alone.
        #[cfg(test)]
        crate::layout_clip::set_system(crate::layout_clip::SystemClip {
            text: None,
            picture: Some(crate::layout_clip::Pixels { width: r.width, height: r.height, rgba: r.rgba.clone() }),
        });
        let with_emf = cfg!(windows)
            && !cfg!(test)
            && emf.is_some_and(|emf| {
                crate::winclip::put_bitmap_and_emf(&crate::winclip::dib_from_rgba(r.width, r.height, &r.rgba), emf)
                    .is_ok()
            });
        #[cfg(target_os = "linux")]
        if !cfg!(test) {
            crate::linuxclip::put_image(r.width, r.height, &r.rgba)?;
        }
        if !with_emf && (cfg!(test) || !cfg!(target_os = "linux")) {
            let px = [r.width as usize, r.height as usize];
            ctx.copy_image(egui::ColorImage::from_rgba_unmultiplied(px, &r.rgba));
        }
        Ok(with_emf)
    }

    /// Format > Fit Page To Printer: the page gets the printable size of the default printer for
    /// Page Setup's paper in the page's orientation (the Page Setup paper less the measured edges
    /// when no printer answers, and always under test); the layers keep their frames, which are
    /// fractions of the page. One undo step.
    /// Opens the 3D Axis window (T164) on axis `dim` of a 3D layer.
    fn open_axis3d(&mut self, graph: WindowId, layer: usize, dim: usize) {
        match crate::dialogs::axis3d::Axis3dDialog::new(self.doc.project(), graph, layer, dim) {
            Some(d) => {
                self.axis3d = Some(d);
                self.focus(graph);
                self.graphs.entry(graph).or_default().active_layer = layer;
            }
            None => self.warn("The 3D Axis window needs a 3D layer"),
        }
    }

    fn fit_page_to_printer(&mut self, graph: WindowId) {
        let setup = self.doc.project().page_setup;
        let Some(page) = self.doc.project().graph(graph).map(|g| (g.page.width_pt, g.page.height_pt)) else { return };
        #[cfg(windows)]
        let (w, h) = if cfg!(test) { None } else { crate::winprint::printable_size_pt(&setup, page) }
            .unwrap_or_else(|| setup.fallback_printable_pt(page.0, page.1));
        #[cfg(not(windows))]
        let (w, h) = setup.fallback_printable_pt(page.0, page.1);
        self.doc.apply("Fit Page to Printer", |p| {
            if let Some(g) = p.graph_mut(graph) {
                g.resize_page(w, h, false);
            }
        });
        self.say("Fitted the page to the printer");
    }

    /// File > Print... (Ctrl+P): the active window printed as a vector drawing through the
    /// system's print dialog. A graph page is scaled into the paper of Page Setup as File > Print
    /// Preview shows; a workbook's active sheet prints as a table, split over as many pages as it
    /// needs (graphing.md 19.8). Windows plays the metafiles into the printer; macOS shows PDFKit's panel for a graph; elsewhere,
    /// and for a sheet on macOS, the PDF goes to `lp`.
    fn print_graph(&mut self, window: WindowId) {
        let project = self.doc.project();
        let mut setup = project.page_setup;
        // (title, page size in points, the pages as metafiles, the same as one PDF)
        let (title, page, what) = if let Some(g) = project.graph(window) {
            (g.name.clone(), (g.page.width_pt, g.page.height_pt), "graph")
        } else if let Some(l) = project.layout(window) {
            (l.name.clone(), (l.width_pt, l.height_pt), "layout page")
        } else if let Some(b) = project.workbook(window) {
            setup = setup.for_sheet();
            let area = argos_plot::sheet_pages(b.sheet(), &setup).map(|p| p.area).unwrap_or((0.0, 0.0));
            (b.name.clone(), area, "sheet")
        } else {
            return;
        };
        if cfg!(test) {
            // Tests never reach a printer.
            self.say("Printing is skipped under test");
            return;
        }
        let is_graph = what == "graph";
        #[cfg(windows)]
        {
            // A graph page goes onto the whole paper, so the metafile is made that size.
            let (mut page, mut setup) = (page, setup);
            let pages = if is_graph {
                argos_plot::graph_on_paper(project, window).and_then(|(printed, paper)| {
                    (page, setup) = (paper, setup.unmargined());
                    argos_plot::render_emf(&printed, window).map(|e| vec![e])
                })
            } else if what == "layout page" {
                argos_plot::render_layout_emf(project, window, 300.0).map(|e| vec![e])
            } else {
                project
                    .workbook(window)
                    .map_or(Ok(Vec::new()), |b| argos_plot::render_sheet_emf_pages(b.sheet(), &setup))
            };
            match pages {
                Ok(pages) => match crate::winprint::print_with_dialog(&pages, page, &setup, &title) {
                    Ok(crate::winprint::Outcome::Printed) => self.say(format!("Printed {title}")),
                    Ok(crate::winprint::Outcome::Cancelled) => {}
                    Err(e) => self.message = Some((format!("Could not print the {what}"), e)),
                },
                Err(e) => self.warn(format!("Could not print the {what}: {e}")),
            }
        }
        #[cfg(target_os = "macos")]
        if is_graph {
            match argos_plot::render_print_pdf(project, window) {
                Ok(pdf) => match crate::macprint::print_with_dialog(&pdf, &setup, page, &title) {
                    Ok(crate::macprint::Outcome::Printed) => self.say(format!("Printed {title}")),
                    Ok(crate::macprint::Outcome::CancelledOrFailed) => {}
                    Err(e) => self.message = Some(("Could not print the graph".to_string(), e)),
                },
                Err(e) => self.warn(format!("Could not print the graph: {e}")),
            }
            return;
        }
        #[cfg(not(windows))]
        {
            let pdf = if is_graph {
                argos_plot::render_print_pdf(project, window)
            } else if what == "layout page" {
                argos_plot::render_layout_image(project, window, "pdf", 300.0)
            } else {
                project.workbook(window).map_or(Ok(Vec::new()), |b| argos_plot::render_sheet_pdf(b.sheet(), &setup))
            };
            match pdf {
                Ok(pdf) => match crate::winprint::print_pdf(&pdf, &setup, page, &title, is_graph) {
                    Ok(()) => self.say(format!("Sent {title} to the default printer")),
                    Err(e) => self.message = Some((format!("Could not print the {what}"), e)),
                },
                Err(e) => self.warn(format!("Could not print the {what}: {e}")),
            }
        }
    }

    /// Gadgets > Integrate: the gadget goes on the selected plot of the active layer, or its first
    /// visible plot with numbers, over the middle half of the X axis.
    fn start_gadget(&mut self, graph: WindowId, kind: crate::gadget::GadgetKind) {
        let project = self.doc.project();
        let Some(g) = project.graph(graph) else { return };
        let state = self.graphs.entry(graph).or_default();
        let layer = state.active_layer.min(g.layers.len().saturating_sub(1));
        // 2D Integrate (T189) goes on a layer with a heat map or contour plot: the active one, else the first.
        if kind == crate::gadget::GadgetKind::Integrate2d {
            let has_field = |i: &usize| g.layers.get(*i).is_some_and(|l| l.field.is_some() && !l.display.hidden);
            let Some(layer) = Some(layer).filter(has_field).or_else(|| (0..g.layers.len()).find(has_field)) else {
                self.warn("2D Integrate needs a contour or heat map plot".to_string());
                return;
            };
            let Some(geom) = argos_plot::layout_geometry(project, graph).ok().and_then(|v| v.into_iter().nth(layer))
            else {
                return;
            };
            let (x0, x1) = (geom.x.from_unit(0.25), geom.x.from_unit(0.75));
            let (y0, y1) = (geom.y.from_unit(0.25), geom.y.from_unit(0.75));
            state.active_layer = layer;
            state.gadget = Some(crate::gadget::Integrator {
                kind,
                layer,
                plot: 0,
                x0,
                x1,
                y0,
                y1,
                end_point_baseline: false,
                circle: false,
                absolute: false,
                snap: false,
                keep_graph: false,
                di: Default::default(),
                rise: Default::default(),
                hide_asymptotes: false,
            });
            self.focus(graph);
            return;
        }
        let numeric = |i: &usize| {
            g.layers
                .get(layer)
                .and_then(|l| l.plots.get(*i))
                .is_some_and(|p| p.visible && project.column(p.y).is_some_and(|c| c.numeric().is_some()))
        };
        let selected = match state.selected {
            Some((l, argos_plot::scene::ObjectKind::Plot(p))) if l == layer => Some(p).filter(numeric),
            _ => None,
        };
        let count = g.layers.get(layer).map_or(0, |l| l.plots.len());
        let Some(plot) = selected.or_else(|| (0..count).find(numeric)) else {
            self.warn("Nothing to measure: the active layer has no plot of numbers".to_string());
            return;
        };
        let Some(geom) = argos_plot::layout_geometry(project, graph).ok().and_then(|v| v.into_iter().nth(layer)) else {
            return;
        };
        let placement =
            argos_plot::stack_places(project, graph, layer).ok().and_then(|p| p.get(plot).copied()).unwrap_or_default();
        // A Vertical Cursor (T144, measured 2026-12-11) opens in the middle of the X axis, on the nearest X of the data.
        // Quick Peaks (T140, measured) opens from 20 % to 70 % of the X axis.
        let (u0, u1) = match kind {
            crate::gadget::GadgetKind::VerticalCursor => (0.5, 0.5),
            // Origin's Rise Time gadget starts at 20 % to 70 % of the axis (measured 2026-12-07).
            crate::gadget::GadgetKind::RiseTime => (0.2, 0.7),
            // Intersect (T139): Origin's ROI box opens over the middle 60 % of both axes.
            crate::gadget::GadgetKind::Intersect => (0.2, 0.8),
            // Quick Sigmoidal Fit (T141), Statistics and Quick Fit (T143), measured: 20 % to 70 % as well.
            crate::gadget::GadgetKind::QuickPeaks
            | crate::gadget::GadgetKind::Sigmoid
            | crate::gadget::GadgetKind::Statistics
            | crate::gadget::GadgetKind::QuickFit => (0.2, 0.7),
            crate::gadget::GadgetKind::Cluster => (0.2, 0.8),
            // Differentiate and Interpolate (T145), measured: the settings window's X From and To are 20 % and 70 %.
            crate::gadget::GadgetKind::Differentiate | crate::gadget::GadgetKind::Interpolate => (0.2, 0.7),
            _ => (0.25, 0.75),
        };
        let (x0, x1) = (placement.source_x(geom.x.from_unit(u0)), placement.source_x(geom.x.from_unit(u1)));
        // The FFT gadget's ROI opens over X 0 to 10 whatever the axis (Origin's FFT Preferences, measured).
        let (x0, x1) = if kind == crate::gadget::GadgetKind::Fft { (0.0, 10.0) } else { (x0, x1) };
        // A Cluster (T146) is a rectangle over the middle half of both axes; Intersect's is `u0..u1`.
        // The Cluster gadget's rectangle opens over 20 % to 80 % of both axes (Origin's own, measured).
        let (v0, v1) = match kind {
            crate::gadget::GadgetKind::Intersect => (u0, u1),
            crate::gadget::GadgetKind::Cluster => (0.2, 0.8),
            _ => (0.25, 0.75),
        };
        let (y0, y1) = (placement.source_y(geom.y.from_unit(v0)), placement.source_y(geom.y.from_unit(v1)));
        state.gadget = Some(crate::gadget::Integrator {
            kind,
            layer,
            plot,
            x0,
            x1,
            y0,
            y1,
            end_point_baseline: false,
            circle: false,
            absolute: false,
            snap: kind == crate::gadget::GadgetKind::VerticalCursor,
            keep_graph: false,
            di: Default::default(),
            rise: Default::default(),
            hide_asymptotes: false,
        });
        if kind == crate::gadget::GadgetKind::VerticalCursor
            && let Some(g) = state.gadget.as_mut()
        {
            let v = g.snapped(self.doc.project(), graph, g.x0);
            (g.x0, g.x1) = (v, v);
        }
        // Quick Sigmoidal Fit keeps its function choice in `y0` (0 = Boltzmann); Quick Fit its order (0 = Linear).
        if matches!(kind, crate::gadget::GadgetKind::Sigmoid | crate::gadget::GadgetKind::QuickFit)
            && let Some(g) = &mut state.gadget
        {
            g.y0 = 0.0;
        }
        // Differentiate and Interpolate (T145, measured) first show their settings window; Cancel closes the gadget.
        if matches!(kind, crate::gadget::GadgetKind::Differentiate | crate::gadget::GadgetKind::Interpolate)
            && let Some(g) = state.gadget
        {
            self.gadget_prefs = Some(GadgetPrefs {
                graph,
                from: g.x0.min(g.x1),
                to: g.x0.max(g.x1),
                baseline: false,
                absolute: false,
                di: g.di,
                starting: true,
            });
        }
        // Origin's Rise Time shows its settings window first too (measured 2026-12-07).
        if kind == crate::gadget::GadgetKind::RiseTime {
            self.open_rise_prefs(graph, true);
        }
        self.focus(graph);
    }

    /// A command of a graph's Integrate gadget. New Output runs the analysis tool Integrate on the
    /// same rows, so the result lands in a sheet as from Analysis > Integrate.
    fn gadget(&mut self, graph: WindowId, op: crate::gadget::GadgetOp) {
        use crate::gadget::GadgetOp;
        if self.rise_command(graph, op) {
            return;
        }
        if op == GadgetOp::FindXY {
            self.open_gadget_find(graph);
            return;
        }
        let Some(state) = self.graphs.get_mut(&graph) else { return };
        let Some(g) = &mut state.gadget else { return };
        match op {
            GadgetOp::ToggleBaseline => g.end_point_baseline = !g.end_point_baseline,
            GadgetOp::ToggleAsymptote => g.hide_asymptotes = !g.hide_asymptotes,
            GadgetOp::Preferences => {
                let (from, to) = (g.x0.min(g.x1), g.x0.max(g.x1));
                self.gadget_prefs = Some(GadgetPrefs {
                    graph,
                    from,
                    to,
                    baseline: g.end_point_baseline,
                    absolute: g.absolute,
                    di: g.di,
                    starting: false,
                });
            }
            GadgetOp::SetRegion(circle) => g.circle = circle,
            // Origin refits over the range as its Preferences print it (six significant digits: 2.8 to 14.8), which
            // takes in the rows at the very ends that the opening fit's unrounded range just missed.
            GadgetOp::SigmoidFunction(i) => {
                g.y0 = (i + 1) as f64;
                let six = |v: f64| format!("{v:.5e}").parse().unwrap_or(v);
                (g.x0, g.x1) = (six(g.x0), six(g.x1));
            }
            // FFT (T142): every row of the plot, 4 % of the X extent to spare at each end. Only values with a place on
            // the X axis count. On a logarithmic axis the 4 % are taken in decades; on the other scales with a limit
            // (reciprocal, percent) an end that the pad takes off the axis stays at the data, or the range collapses.
            GadgetOp::ExpandRange => {
                let (layer, plot) = (g.layer, g.plot);
                let project = self.doc.project();
                let scale = argos_plot::layout_geometry(project, graph)
                    .ok()
                    .and_then(|v| v.into_iter().nth(layer))
                    .map_or(argos_core::graph::ScaleKind::Linear, |geom| geom.x.scale);
                let span = crate::gadget::gadget_xy(project, graph, layer, plot).and_then(|(x, _)| {
                    let finite = x.iter().copied().filter(|v| scale.accepts(*v));
                    let (lo, hi) = finite.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
                    (lo <= hi).then_some((lo, hi))
                });
                if let (Some((lo, hi)), Some(g)) = (span, state.gadget.as_mut()) {
                    let (x0, x1) = if scale.log_base().is_some() {
                        let f = if hi > lo { (hi / lo).powf(0.04) } else { 1.0 };
                        (lo / f, hi * f)
                    } else {
                        let pad = 0.04 * (hi - lo);
                        (lo - pad, hi + pad)
                    };
                    g.x0 = if scale.accepts(x0) { x0 } else { lo };
                    g.x1 = if scale.accepts(x1) { x1 } else { hi };
                }
            }
            GadgetOp::DerivOrder(n) => g.di.order = n.clamp(1, 9),
            // Fix ROI Position of the range gadgets (T142): the range stops following the mouse, for every kind that
            // shows the menu item; Rise Time, Statistics and Quick Fit share this field.
            GadgetOp::ToggleFixed => g.rise.fixed = !g.rise.fixed,
            // Differentiate (T145): a setting of the gadget, read when it closes.
            GadgetOp::ToggleKeepGraph => g.keep_graph = !g.keep_graph,
            // Change Data of the range gadgets: another visible plot of the gadget's layer, measured instead.
            GadgetOp::ChangeData(plot) => {
                let layer = g.layer;
                let project = self.doc.project();
                let visible = project
                    .graph(graph)
                    .and_then(|gr| gr.layers.get(layer))
                    .and_then(|l| l.plots.get(plot))
                    .is_some_and(|p| p.visible);
                if visible && crate::gadget::plot_has_numbers(project, graph, layer, plot) {
                    g.plot = plot;
                }
            }
            // Quick Fit: Change Function. Its order is kept in `y0` (see `Integrator::fit_order`).
            GadgetOp::FitOrder(n) => g.y0 = f64::from(n.clamp(1, 7)),
            // Vertical Cursor (T144): one reading at the cursor, a row of the workbook Cursor; nothing is brought forward.
            GadgetOp::NewOutput if g.kind == crate::gadget::GadgetKind::VerticalCursor => {
                let g = *g;
                let rows = g.cursor_rows(self.doc.project(), graph);
                if rows.is_empty() {
                    self.warn("No plot has a value at the cursor".to_string());
                    return;
                }
                let x = g.cursor_x();
                self.doc.apply("Vertical Cursor", |p| {
                    crate::gadget_cursor::write_cursor_report(p, graph, g.layer, g.plot, x, &rows)
                });
                self.say(format!("The reading was added to {}", crate::gadget_cursor::CURSOR_BOOK));
            }
            // Vertical Cursor (T144): the report's sheet for this graph comes forward.
            GadgetOp::GoToReport if g.kind == crate::gadget::GadgetKind::VerticalCursor => {
                match crate::gadget_cursor::report_place(self.doc.project(), graph) {
                    Some((book, sheet)) => self.go_to_report_sheet(book, Some(sheet)),
                    None => self
                        .warn("Vertical Cursor: there is no report worksheet yet; use Output Report first".to_string()),
                }
            }
            // Rise Time only (`rise_command`).
            GadgetOp::NewOutputLayer | GadgetOp::NewOutputGraph | GadgetOp::GoToReport => {}
            // Find X/Y opens its window before this match (`open_gadget_find`).
            GadgetOp::FindXY => {}
            // Differentiate with Keep Derivative Graph ticked (T145): the preview becomes a graph and a workbook, one
            // undo step, and the gadget goes.
            GadgetOp::Close if g.kind == crate::gadget::GadgetKind::Differentiate && g.keep_graph => {
                let g = *g;
                state.gadget = None;
                let project = self.doc.project();
                let (x, y) = crate::gadget::gadget_xy(project, graph, g.layer, g.plot).unwrap_or_default();
                let source = g.derivative_source(&x, &y);
                let derivative = g.derivative(&x, &y);
                let name = crate::gadget::plot_name(project, graph, g.layer, g.plot);
                if source.len() < 2 {
                    self.warn("Keep Derivative Graph: too few points in the range".to_string());
                    return;
                }
                let date = crate::gadget_rise::date_format(project, graph, g.layer, g.plot);
                let made = self.doc.apply("Keep Derivative Graph", |p| {
                    crate::gadget::keep_derivative(p, &name, g.di.order, &source, &derivative, date)
                });
                if made.is_none() {
                    self.warn("Keep Derivative Graph: the graph could not be made".to_string());
                }
            }
            GadgetOp::Close => state.gadget = None,
            // Interpolate (T145, measured): the curve goes to the Result sheet of the workbook Interpolate.
            GadgetOp::NewOutput if g.kind == crate::gadget::GadgetKind::Interpolate => {
                let g = *g;
                let project = self.doc.project();
                let name = project
                    .graph(graph)
                    .and_then(|gr| gr.layers.get(g.layer))
                    .and_then(|l| l.plots.get(g.plot))
                    .and_then(|p| project.column(p.y))
                    .map(|c| if c.long_name.is_empty() { c.short_name.clone() } else { c.long_name.clone() })
                    .unwrap_or_default();
                let curve = crate::gadget::gadget_xy(project, graph, g.layer, g.plot)
                    .map(|(x, y)| g.interpolated(&x, &y))
                    .unwrap_or_default();
                if curve.is_empty() {
                    self.warn("Interpolate: too few points in the range".to_string());
                    return;
                }
                self.doc.apply("Interpolate", |p| crate::gadget::write_interpolation(p, &name, g.di.method, &curve));
                self.say(format!("The interpolated curve was added to {}", crate::gadget::INTERPOLATE_BOOK));
            }
            // 2D Integrate (T198): a row of the results table.
            GadgetOp::NewOutput if g.kind == crate::gadget::GadgetKind::Integrate2d => {
                let g = *g;
                let Some(v) = g.volume(self.doc.project(), graph) else {
                    self.warn("No cells in the region".to_string());
                    return;
                };
                let rect = [g.x0.min(g.x1), g.x0.max(g.x1), g.y0.min(g.y1), g.y0.max(g.y1)];
                self.doc.apply("2D Integrate", |p| crate::gadget::write_volume(p, rect, &v));
                self.say(format!("The volume was added to {}", crate::gadget::VOLUME_BOOK));
            }
            // Cluster (T146): the statistics table of the points inside (or outside) is appended to [Cluster]RegionStats.
            GadgetOp::NewOutput if g.kind == crate::gadget::GadgetKind::Cluster => {
                let g = *g;
                let outer = crate::gadget_cluster::is_outer(&g);
                let found = g.cluster_hits(self.doc.project(), graph, outer, false);
                let rows = crate::gadget_cluster::table(&found);
                let region = crate::gadget_cluster::region(&g);
                self.doc.apply("Cluster", |p| crate::gadget_cluster::write_report(p, region, &rows));
                self.logs.result("Cluster Gadget", crate::gadget_cluster::log_lines(region, &rows));
                self.say(format!(
                    "The statistics were added to [{}]{}",
                    crate::gadget_cluster::CLUSTER_BOOK,
                    crate::gadget_cluster::CLUSTER_SHEET
                ));
            }
            // Statistics (T143): the table goes to the Results Log; no sheet, so no undo step.
            GadgetOp::NewOutput if g.kind == crate::gadget::GadgetKind::Statistics => {
                let g = *g;
                match g.stats_report(self.doc.project(), graph) {
                    Some(lines) => {
                        self.logs.result("Statistics", lines);
                        self.say("The statistics were added to the Results Log");
                    }
                    None => self.warn("No points in the range".to_string()),
                }
            }
            // Quick Peaks (T140): the peaks of the range are appended to the QkPeak Result sheet.
            GadgetOp::NewOutput if g.kind == crate::gadget::GadgetKind::QuickPeaks => {
                let g = *g;
                let project = self.doc.project();
                let plot = project.graph(graph).and_then(|gr| gr.layers.get(g.layer)).and_then(|l| l.plots.get(g.plot));
                let name = plot
                    .and_then(|p| project.column(p.y))
                    .map(|c| if c.long_name.is_empty() { c.short_name.clone() } else { c.long_name.clone() })
                    .unwrap_or_default();
                let found = g.quick_peaks_in_sheet(project, graph).unwrap_or_default();
                if found.is_empty() {
                    self.warn("No peak in the range".to_string());
                    return;
                }
                self.doc.apply("Quick Peaks", |p| crate::gadget::write_quick_peaks(p, &name, &found));
                self.say(format!("The peaks were added to {}", crate::gadget::QUICK_PEAKS_BOOK));
            }
            // Quick Sigmoidal Fit (T141): the fit curve goes to the source sheet, the report to the Results Log.
            GadgetOp::NewOutput if g.kind == crate::gadget::GadgetKind::Sigmoid => {
                let g = *g;
                let project = self.doc.project();
                let column = project
                    .graph(graph)
                    .and_then(|gr| gr.layers.get(g.layer))
                    .and_then(|l| l.plots.get(g.plot))
                    .map(|p| p.y);
                // The Results Log gets the fit of the range as it stands; the curve is Origin's refit over the range
                // rounded to six significant digits (2.8 to 14.8), which takes in the rows at the very ends.
                let six = |v: f64| format!("{v:.5e}").parse().unwrap_or(v);
                let mut rounded = g;
                (rounded.x0, rounded.x1) = (six(g.x0), six(g.x1));
                let fits = crate::gadget::gadget_xy(project, graph, g.layer, g.plot)
                    .map(|(x, y)| (g.sigmoid(&x, &y), rounded.sigmoid(&x, &y)));
                let (Some(column), Some((Some(fit), curve_fit))) = (column, fits) else {
                    self.warn("Sigmoidal fit failed in the range".to_string());
                    return;
                };
                let (from, to) = (rounded.x0.min(rounded.x1), rounded.x0.max(rounded.x1));
                let name = self
                    .doc
                    .project()
                    .column(column)
                    .map(|c| if c.long_name.is_empty() { c.short_name.clone() } else { c.long_name.clone() })
                    .unwrap_or_default();
                self.doc.apply("Quick Sigmoidal Fit", |p| {
                    crate::gadget::write_sigmoid_curve(p, column, &name, curve_fit.as_ref().unwrap_or(&fit), from, to);
                });
                self.logs.result(format!("Sigmoidal Fit ({}) of {name}", fit.function), fit.report_lines());
                self.say("The fit curve was added to the source sheet");
            }
            GadgetOp::NewOutput => {
                let g = *g;
                let plot = self
                    .doc
                    .project()
                    .graph(graph)
                    .and_then(|gr| gr.layers.get(g.layer))
                    .and_then(|l| l.plots.get(g.plot));
                let Some(column) = plot.map(|p| p.y) else { return };
                // The gadget measures the rows of the X interval inside the Y column's data range (T87, 13f.3):
                // the analysis tool does not read that range, so its rows are given by number here.
                let rows = match self.integrate_rows(graph, g) {
                    Ok(rows) => rows,
                    Err(message) => {
                        self.warn(format!("Could not integrate: {message}"));
                        return;
                    }
                };
                let request = argos_core::analysis::Request {
                    columns: vec![column],
                    rows,
                    tool: argos_core::analysis::Tool::Integrate(argos_core::analysis::IntegrateSpec {
                        area_type: if g.absolute {
                            argos_core::analysis::AreaType::Absolute
                        } else {
                            argos_core::analysis::AreaType::Mathematical
                        },
                        end_point_baseline: g.end_point_baseline,
                        cumulative: false,
                    }),
                };
                match self.doc.edit("Integrate", |p| p.analyze(&request)) {
                    Ok(_) => self.say("The integration result was added to the workbook of the plot's data"),
                    Err(e) => self.warn(format!("Could not integrate: {e}")),
                }
            }
        }
    }

    /// The rows the Integrate gadget's New Output integrates: the X interval's run of rows as the analysis tools take
    /// it, looked for inside the Y column's data range (Set As Begin / Set As End, T87). Without a range, the X interval itself.
    fn integrate_rows(
        &self,
        graph: WindowId,
        g: crate::gadget::Integrator,
    ) -> Result<argos_core::analysis::RowRange, String> {
        use argos_core::analysis::{RowRange, resolve_rows};
        let project = self.doc.project();
        let plot = project.graph(graph).and_then(|gr| gr.layers.get(g.layer)).and_then(|l| l.plots.get(g.plot));
        let Some(column) = plot.and_then(|p| project.column(p.y)) else { return Err("no plot".to_string()) };
        let Some(range) = column.data_range else { return Ok(RowRange::XBetween(g.x0, g.x1)) };
        let n = column.numeric().map_or(0, <[f64]>::len);
        let x: Vec<f64> = match plot.and_then(|p| p.x).and_then(|x| project.column(x)).and_then(|c| c.numeric()) {
            Some(v) => v.to_vec(),
            None => (1..=n).map(|i| i as f64).collect(),
        };
        // The run is looked for inside the data range only, as the gadget does: where X repeats, the interval's first
        // run on the whole column may lie outside the range.
        let (start, end) = range.clip(0, n.min(x.len()));
        let run = if start < end {
            resolve_rows(RowRange::XBetween(g.x0, g.x1), &column.short_name, &x[start..end], end - start).ok()
        } else {
            None
        };
        let Some((first, last)) = run else {
            return Err("the data range (Set As Begin / Set As End) has no row in the X interval".to_string());
        };
        Ok(RowRange::Rows(start + first + 1, start + last + 1))
    }

    /// Graph > New Layer(Axes): add one layer in a single undo step.
    fn add_layer(&mut self, graph: WindowId, active: usize, choice: LayerChoice, activate: bool, auto_offset: bool) {
        let Some(added) = self.doc.apply(argos_core::layers::ADD_LAYER_UNDO, |p| {
            let g = p.graph_mut(graph)?;
            match choice {
                LayerChoice::Preset(kind) if auto_offset => g.add_layer_with_auto_offset(kind, active),
                LayerChoice::Preset(kind) => g.add_layer(kind, active),
                LayerChoice::UserDefined(options) => g.add_user_defined_layer(options, active, auto_offset),
            }
        }) else {
            return;
        };
        let state = self.graphs.entry(graph).or_default();
        state.active_layer = if activate { added } else { active };
        state.selected = None;
    }

    /// Delete Layer: one undo step. The active layer, the selection and the windows that name a
    /// layer by its index are repaired for the layers that moved up.
    fn delete_layer(&mut self, graph: WindowId, layer: usize) {
        let Some(g) = self.doc.project().graph(graph) else { return };
        if layer >= g.layers.len() || g.layers.len() < 2 {
            return;
        }
        let resolved = argos_plot::layout_geometry(self.doc.project(), graph).ok();
        self.doc.apply(argos_core::layers::DELETE_LAYER_UNDO, |p| {
            graph_view::apply_op(p, graph, GraphOp::DeleteLayer { layer }, resolved.as_deref())
        });
        let remaining = self.doc.project().graph(graph).map_or(1, |g| g.layers.len());
        let state = self.graphs.entry(graph).or_default();
        state.active_layer = if state.active_layer == layer {
            argos_core::layers::active_after_delete(layer, remaining)
        } else {
            argos_core::layers::index_after_delete(state.active_layer, layer).unwrap_or(0)
        };
        state.selected =
            state.selected.and_then(|(l, kind)| argos_core::layers::index_after_delete(l, layer).map(|l| (l, kind)));
        state.reset_layer_interactions();
        // Windows that edit a layer by its index close rather than edit the wrong layer.
        if self.graph_props.as_ref().is_some_and(|d| d.graph == graph) {
            self.graph_props = None;
        }
        if self.layer_contents.as_ref().is_some_and(|d| d.graph == graph) {
            self.layer_contents = None;
        }
        if self.plot_setup.as_ref().is_some_and(|d| d.graph == graph) {
            self.plot_setup = None;
        }
        self.shape_dialog = None;
    }

    /// True when `kind` of `layer` is one of several selected objects (T125): a right-click Cut or
    /// Copy on a member then takes them all.
    fn among_several_selected(&self, graph: WindowId, layer: usize, kind: argos_plot::scene::ObjectKind) -> bool {
        self.graphs.get(&graph).is_some_and(|s| {
            let all = s.multi_selection();
            all.len() > 1 && all.contains(&(layer, kind))
        })
    }

    /// Applies a change made from a graph window (right-click menus, Delete, Ctrl+R) as one undo
    /// step.
    fn edit_graph(&mut self, graph: WindowId, op: GraphOp) {
        if let GraphOp::HidePlot { layer, plot } = op {
            self.doc.apply("Hide data plot", |p| objects::set_plot_visible(p, graph, layer, plot, false));
            return;
        }
        if let GraphOp::SetStack { layer, stack } = op {
            let same = self
                .doc
                .project()
                .graph(graph)
                .and_then(|g| g.layers.get(layer))
                .is_none_or(|l| std::mem::discriminant(&l.stack) == std::mem::discriminant(&stack));
            if !same {
                self.doc.apply("Offset grouped data in layer", |p| graph_view::apply_op(p, graph, op, None));
            }
            return;
        }
        let label = match op {
            GraphOp::SetPlotKind { .. } => "Change plot type",
            GraphOp::HideAxis { .. } => "Hide axis",
            GraphOp::ToggleGrids { .. } => "Show or hide grids",
            GraphOp::Rescale { .. } => "Rescale to show all",
            GraphOp::ExchangeAxes { .. } => "Exchange X-Y axes",
            GraphOp::AxisZoom { zoom_in: true, .. } => "Axis zoom in",
            GraphOp::AxisZoom { .. } => "Axis zoom out",
            GraphOp::AxisCenter { .. } => "Axis center",
            GraphOp::HideLegend { .. } => "Delete legend",
            GraphOp::OrderTitle { front: true, .. } => "Bring axis title to front",
            GraphOp::OrderTitle { front: false, .. } => "Push axis title to back",
            GraphOp::OrderLegend { front: true, .. } => "Bring legend to front",
            GraphOp::OrderLegend { front: false, .. } => "Push legend to back",
            GraphOp::LegendBehindData { behind: true, .. } => "Push legend to back of data",
            GraphOp::LegendBehindData { behind: false, .. } => "Bring legend to front of data",
            GraphOp::LegendTextColorFollowsPlot { .. } | GraphOp::TitleTextColorFollowsPlot { .. } => {
                "Text Color Follows Plot"
            }
            GraphOp::ReconstructLegend { .. } => "Reconstruct legend",
            GraphOp::UpdateLegend { .. } => "Update legend",
            GraphOp::HideTitle { .. } => "Delete axis title",
            GraphOp::DeleteLabel { .. } => "Delete text",
            GraphOp::DeleteShape { .. } => "Delete drawn object",
            GraphOp::DeleteSlope { .. } => "Delete slope annotation",
            GraphOp::DeleteStraightLine { .. } => "Delete straight line",
            GraphOp::AddScale { kind, .. } => match kind {
                argos_core::layer_scale::LayerScaleKind::Color => "Add color scale",
                argos_core::layer_scale::LayerScaleKind::Bubble => "Add bubble scale",
            },
            GraphOp::DeleteScale { .. } => "Delete scale",
            GraphOp::OrderShape { front: true, .. } => "Bring drawn object to front",
            GraphOp::OrderShape { front: false, .. } => "Push drawn object to back",
            GraphOp::OrderLabel { front: true, .. } => "Bring text to front",
            GraphOp::OrderLabel { front: false, .. } => "Push text to back",
            GraphOp::HideLayer { .. } => "Hide layer",
            GraphOp::HideOtherLayers { .. } => "Hide other layers",
            GraphOp::DataMarkers { op, .. } => match op {
                crate::actions::MarkerOp::Mark { .. } => "Mark data range",
                crate::actions::MarkerOp::Move { .. } => "Move data marker",
                crate::actions::MarkerOp::Clear => "Clear data markers",
                crate::actions::MarkerOp::SetRange => "Set display range",
                crate::actions::MarkerOp::ResetRange => "Reset to full range",
                crate::actions::MarkerOp::Show(_) | crate::actions::MarkerOp::Size(_) => "Analysis markers",
            },
            GraphOp::AddLayer { .. } => argos_core::layers::ADD_LAYER_UNDO,
            GraphOp::DeleteLayer { .. } => argos_core::layers::DELETE_LAYER_UNDO,
            GraphOp::MovePlotToAxis { right: true, .. } => "Move plot to right Y axis",
            GraphOp::MovePlotToAxis { .. } => "Move plot to left Y axis",
            GraphOp::MovePlotToLayer { .. } => "Move plot to layer",
            GraphOp::RemoveTrendline { .. } => "Remove trendline",
            GraphOp::SetPlotColumn { y: false, .. } => "Change X",
            GraphOp::SetPlotColumn { .. } => "Change Y",
            GraphOp::Ungroup { .. } => "Ungroup",
            GraphOp::HidePlot { .. } | GraphOp::SetStack { .. } => unreachable!("handled above"),
        };
        if let GraphOp::AddLayer { layer, kind } = op {
            self.add_layer(graph, layer, LayerChoice::Preset(kind), true, false);
            return;
        }
        if let GraphOp::DeleteLayer { layer } = op {
            self.delete_layer(graph, layer);
            return;
        }
        // The present axis ranges, for the zoom (an automatic axis has no stored limits).
        let resolved = argos_plot::layout_geometry(self.doc.project(), graph).ok();
        let shapes = self.shape_dialog_shapes();
        let selected = self.snapshot_shape_interactions();
        self.doc.apply(label, |p| graph_view::apply_op(p, graph, op, resolved.as_deref()));
        // Keep the moved object selected at its new index; clear any other selection in a changed
        // shape stack, whose old index may now identify a different object.
        let mut preserved = None;
        if let GraphOp::OrderShape { layer, shape, front } = op
            && let Some((_, _, Some(before))) = selected.iter().find(|(id, l, _)| *id == graph && *l == layer)
            && let Some(after) = self.doc.project().graph(graph).and_then(|g| g.layers.get(layer)).map(|l| &l.shapes)
            && before != after
            && shape < before.len()
            && let Some(state) = self.graphs.get_mut(&graph)
            && state.selected == Some((layer, argos_plot::scene::ObjectKind::Shape(shape)))
        {
            state.selected =
                Some((layer, argos_plot::scene::ObjectKind::Shape(if front { after.len() - 1 } else { 0 })));
            preserved = Some((graph, layer));
        }
        // A label moved in its layer's list: a selected label of that layer keeps pointing at the same label.
        if let GraphOp::OrderLabel { layer, label, front } = op
            && let Some(state) = self.graphs.get_mut(&graph)
            && let Some((l, argos_plot::scene::ObjectKind::Label(k))) = state.selected
            && l == layer
        {
            let len = self.doc.project().graph(graph).and_then(|g| g.layers.get(layer)).map_or(0, |l| l.labels.len());
            let moved = |k: usize| match (k == label, front) {
                (true, true) => len.saturating_sub(1),
                (true, false) => 0,
                (false, true) if k > label => k - 1,
                (false, false) if k < label => k + 1,
                _ => k,
            };
            state.selected = Some((layer, argos_plot::scene::ObjectKind::Label(moved(k))));
        }
        self.clear_changed_shape_selections(selected, preserved);
        self.close_shape_dialog_if_changed(shapes);
    }

    /// Snapshot layers with index-based shape interactions so a changed layer cannot leave an
    /// index pointing at a different object.
    fn snapshot_shape_interactions(&self) -> Vec<ShapeLayerSnapshot> {
        self.graphs
            .iter()
            .flat_map(|(id, state)| {
                state.shape_interaction_layers().into_iter().map(move |layer| {
                    let shapes =
                        self.doc.project().graph(*id).and_then(|g| g.layers.get(layer)).map(|l| l.shapes.clone());
                    (*id, layer, shapes)
                })
            })
            .collect()
    }

    fn clear_changed_shape_selections(
        &mut self,
        before: Vec<ShapeLayerSnapshot>,
        preserved: Option<(WindowId, usize)>,
    ) {
        for (id, layer, shapes) in before {
            let current = self.doc.project().graph(id).and_then(|g| g.layers.get(layer)).map(|l| &l.shapes);
            if shapes.as_ref() != current
                && let Some(state) = self.graphs.get_mut(&id)
            {
                state.invalidate_shape_interaction(layer, preserved == Some((id, layer)));
            }
        }
    }

    /// The drawn objects of the layer the drawn-object window edits, if it is open.
    fn shape_dialog_shapes(&self) -> Option<Vec<argos_core::shape::Shape>> {
        self.shape_dialog.as_ref().and_then(|d| d.layer_shapes(&self.doc)).map(<[_]>::to_vec)
    }

    /// Closes the drawn-object window when Delete, Undo or Redo changed the objects of its layer:
    /// its index may now name another object, and Apply would edit that one.
    fn close_shape_dialog_if_changed(&mut self, before: Option<Vec<argos_core::shape::Shape>>) {
        if let Some(d) = &self.shape_dialog
            && d.layer_shapes(&self.doc) != before.as_deref()
        {
            self.shape_dialog = None;
        }
    }

    /// Opens the Window Switcher on the windows of the Project Explorer's selected folder, most
    /// recently used first. With fewer than two windows nothing opens.
    fn open_switcher(&mut self, ctx: &egui::Context, backward: bool, sticky: bool) {
        let ids = explorer::windows_in(self.doc.project(), &self.panels.explorer.folder);
        let ids = self.workspace.recent_order(&ids);
        let workspace = &self.workspace;
        self.switcher = crate::switcher::Switcher::open(
            ctx,
            self.doc.project(),
            &ids,
            |id| !workspace.is_shown(id),
            workspace.active(),
            backward,
            sticky,
        );
    }

    /// The keys of the Window Switcher: Ctrl+Tab opens it, Tab and the arrows move, releasing
    /// Ctrl or Enter activates the selection, Esc closes it. Runs before the grid reads keys.
    fn switcher_keys(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        use crate::switcher::Nav;
        let open = self.switcher.is_some();
        let keys = crate::switcher::take_keys(ctx, open, !self.dialog_open());
        for nav in keys {
            match &mut self.switcher {
                None => {
                    if matches!(nav, Nav::Next | Nav::Prev) {
                        self.open_switcher(ctx, nav == Nav::Prev, false);
                    }
                }
                Some(s) => match nav {
                    Nav::Confirm => {
                        actions.push(Action::Focus(s.selected()));
                        self.switcher = None;
                    }
                    Nav::Cancel => self.switcher = None,
                    other => s.go(other),
                },
            }
        }
        if let Some(s) = &self.switcher
            && !s.sticky
            && !crate::switcher::ctrl_down(ctx)
        {
            actions.push(Action::Focus(s.selected()));
            self.switcher = None;
        }
    }

    fn focus(&mut self, id: WindowId) {
        if self.doc.project().window(id).is_some() {
            if !self.workspace.contains(id) {
                let graph = self.doc.project().graph(id).is_some();
                self.workspace.add(id, graph, false);
            }
            self.workspace.activate(id);
        }
    }

    /// A change from a graph's Data menu tools. A column that a formula keeps up to date refuses it, as the
    /// worksheet refuses a typed value.
    fn data_edit(&mut self, edit: DataEdit) {
        let deleting = matches!(edit, DataEdit::DeleteRows { .. });
        let result = match edit {
            DataEdit::Mask { cells, masked } => self.doc.mask_points(&cells, masked),
            DataEdit::RemoveBad { cells } => self.doc.remove_bad_points(&cells),
            DataEdit::Move { y, x } => self.doc.move_point(y, x),
            DataEdit::Clear { cells } => self.doc.clear_points("Clear Data", &cells),
            DataEdit::DeleteRows { cells } => self.doc.delete_point_rows("Delete Worksheet Rows", &cells),
        };
        match result {
            Ok(report) if deleting && report.locked > 0 => {
                self.warn(format!("{} column(s) calculated from a formula were left alone", report.locked));
            }
            Ok(report) if deleting => {
                if report.changed > 0 {
                    self.say(format!("Deleted {} row(s)", report.changed));
                }
            }
            Ok(report) if report.locked > 0 => {
                self.warn("That column is calculated from a formula; change the formula in Set Column Values");
            }
            Ok(_) => {}
            Err(e) => self.warn(format!("Could not change the data: {e}")),
        }
    }

    /// A switch of the data cell's Set Data Style menu for the selected cells, one undo step. True when it
    /// changed the sheet.
    fn apply_data_style(&mut self, book: WindowId, style: CellFormat) -> bool {
        let target = match self.format_target(book) {
            Ok(target) => target,
            Err(e) => {
                self.warn(e);
                return false;
            }
        };
        let before = self.doc.revision();
        self.doc.apply("Set Data Style", |p| {
            if let Some(b) = p.workbook_mut(book) {
                let at = b.active_sheet.min(b.sheets.len().saturating_sub(1));
                if let Some(ws) = b.sheets.get_mut(at) {
                    ws.apply_cell_format(target, style);
                }
            }
        });
        self.doc.revision() != before
    }

    /// Shows a message in the status bar and keeps it in the Messages Log.
    fn say(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.logs.info(text.clone());
        self.status = text;
        self.status_revision = self.doc.revision();
    }

    /// Like [`ArgosApp::say`] for something that did not work or was left out.
    fn warn(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.logs.warn(text.clone());
        self.status = text;
        self.status_revision = self.doc.revision();
    }

    /// Tells how many cell links ended because their source cell was deleted (T211), after what the edit itself
    /// said.
    fn tell_ended_links(&mut self) {
        let ended = self.doc.take_ended_links();
        if ended > 0 {
            let links = format!("{ended} link(s) ended; the linked cells keep their values");
            let said = self.status_revision == self.doc.revision() && !self.status.is_empty();
            self.warn(if said { format!("{}; {links}", self.status) } else { links });
        }
    }

    // ----- the AI link ---------------------------------------------------

    /// Turns the endpoint of `argos-mcp --attach` on or off (Tools > AI Assistants (MCP)). A start
    /// that fails (another Argos has it, no folder can be used) is a warning, and the link stays off.
    fn set_link(&mut self, on: bool) {
        if on == self.live.active() {
            return;
        }
        if on {
            match self.live.start(self.doc.generation()) {
                Ok(()) => self.say("AI link on: an assistant started with argos-mcp --attach can connect"),
                Err(e) => self.warn(format!("The AI link could not start: {e}")),
            }
        } else {
            self.live.stop();
            self.say("AI link off");
        }
    }

    /// Once a frame, after the owner's actions and before the new windows are opened: runs the calls
    /// of the connected assistants. A call that changes the project waits for a dialog to close and
    /// for a cell edit to end.
    fn live_step(&mut self) {
        if !self.live.active() {
            return;
        }
        let editing = self.books.values().any(|b| b.editing.is_some() || b.editing_label.is_some());
        let dialog_open = self.dialog_open();
        let blocked = editing || dialog_open;
        let context = live::Context::new(self.active, &self.doc, &self.books, &self.graphs, editing, dialog_open);
        let app_context = |doc: &Document| context.snapshot(doc);
        let files = argos_mcp::files::OpenFiles {
            project: self.path.clone(),
            origin: self.foreign_source.clone(),
            recovered_from: self.recovered_from.clone(),
        };
        let now = std::time::Instant::now();
        let copies = self.startup.copy_dirs.iter().flat_map(|d| [d.backup.clone(), d.unsaved.clone()]);
        let closed: Vec<PathBuf> = self.startup.recovery_dir.iter().cloned().chain(copies).collect();
        for note in self.live.step(&mut self.doc, blocked, &files, &closed, now, &app_context) {
            match note {
                Note::Info(t) => self.say(t),
                Note::Warn(t) => self.warn(t),
            }
        }
    }

    fn token(&mut self) -> u64 {
        self.next_token += 1;
        self.next_token
    }

    /// Only completed AI calls at the top of history are eligible. An active owner edit or dialog
    /// must finish first; the handler checks this again in case an enabled menu became stale.
    fn can_undo_ai_changes(&self) -> bool {
        self.doc.undo_label().is_some_and(|label| label.starts_with("AI: "))
            && !self.books.values().any(|book| book.editing.is_some() || book.editing_label.is_some())
            && !self.dialog_open()
    }

    fn undo_ai_changes(&mut self, ctx: &egui::Context) {
        if !self.can_undo_ai_changes() {
            return;
        }
        let mut count = 0;
        while self.doc.undo_label().is_some_and(|label| label.starts_with("AI: ")) {
            // Reuse ordinary Undo, including its existing cleanup hooks and per-step log entry.
            self.apply(Action::Undo, ctx);
            count += 1;
        }
        self.say(format!("Undone {count} AI change{}", if count == 1 { "" } else { "s" }));
    }

    /// A snapshot of the selected whole text object. Dialog editors own their own selection.
    fn text_format(&self) -> Option<crate::text_format::Snapshot> {
        if self.dialog_open() || self.books.values().any(|b| b.editing.is_some() || b.editing_label.is_some()) {
            return None;
        }
        let graph = self.active?;
        if let Some(book) = self.doc.project().workbook(graph) {
            let sheet = book.active_sheet.min(book.sheets.len().checked_sub(1)?);
            let range = grid::format_target(self.books.get(&graph)?, &book.sheets[sheet]).ok()?;
            return self.worksheet_format.snapshot(&self.doc, graph, sheet, range);
        }
        let (layer, object) = self.graphs.get(&graph)?.selected?;
        crate::text_format::Snapshot::graph(&self.doc, graph, layer, object)
    }

    /// The selected object's non-font Format-bar controls (markup, Fill and Line Color), gated
    /// like `text_format`.
    fn object_format(&self) -> Option<crate::object_format::Snapshot> {
        if self.dialog_open() || self.books.values().any(|b| b.editing.is_some() || b.editing_label.is_some()) {
            return None;
        }
        let graph = self.active?;
        let (layer, object) = self.graphs.get(&graph)?.selected?;
        crate::object_format::Snapshot::graph(&self.doc, graph, layer, object)
    }

    // ----- actions -------------------------------------------------------

    fn apply(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::NewProject => {
                if self.doc.dirty {
                    self.pending = Some(Pending::New);
                } else {
                    self.do_pending(Pending::New, ctx);
                }
            }
            Action::NewGraph => self.new_graph(),
            Action::SaveProjectWithoutData => self.save_project_without_data(),
            Action::DuplicateProjectWithoutData => {
                if self.doc.dirty {
                    self.pending = Some(Pending::DuplicateNoData);
                } else {
                    self.do_pending(Pending::DuplicateNoData, ctx);
                }
            }
            Action::OpenProject => {
                // The chooser comes first: only a project replaces this one, so only a project asks.
                if let Some(path) = self.choose_project_file() {
                    self.open_picked(path);
                }
            }
            Action::SaveProject => {
                self.save(false);
            }
            Action::SaveProjectAs => {
                self.save(true);
            }
            Action::Import(path) => {
                let pick = if path.is_some() { ImportPick::Single } else { ImportPick::Multiple };
                self.start_import(path.map(|p| vec![p]), pick);
            }
            Action::ImportPick(pick) => self.start_import(None, pick),
            Action::GoToCell(book) => self.open_go_to(book),
            Action::SelectColumns(book) => {
                self.select_columns = Some(crate::dialogs::select_columns::SelectColumnsDialog::new(book));
            }
            Action::PasteLinkInGraph { graph, at, transpose } => self.paste_link_in_graph(graph, at, transpose),
            Action::Power(kind) => self.power = Some(PowerDialog::new(kind)),
            Action::EstimationSize => self.estimation_size = Some(Default::default()),
            Action::AcceptanceSampling => self.acceptance = Some(Default::default()),
            Action::FindInSheets(book) => self.open_find(book, false),
            Action::ReplaceInSheets(book) => self.open_find(book, true),
            Action::ImportWizard => {
                // An open wizard keeps its settings: the command only brings it to the front.
                if self.import_wizard.is_some() {
                    ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, egui::Id::new("import_wizard")));
                } else {
                    self.import_wizard = Some(self.wizard(Vec::new()));
                }
            }
            Action::Undo => {
                let selected = self.snapshot_shape_interactions();
                let shapes = self.shape_dialog_shapes();
                if let Some(label) = self.doc.undo() {
                    self.say(format!("Undone: {label}"));
                }
                self.close_shape_dialog_if_changed(shapes);
                self.clear_changed_shape_selections(selected, None);
            }
            Action::Redo => {
                let selected = self.snapshot_shape_interactions();
                let shapes = self.shape_dialog_shapes();
                if let Some(label) = self.doc.redo() {
                    self.say(format!("Redone: {label}"));
                }
                self.close_shape_dialog_if_changed(shapes);
                self.clear_changed_shape_selections(selected, None);
            }
            Action::UndoAiChanges => self.undo_ai_changes(ctx),
            Action::WorksheetColorDialog(dialog) => {
                if self.text_format().is_some_and(|state| dialog.matches(&state)) {
                    self.worksheet_color = Some(*dialog);
                }
            }
            Action::FormatText(request) => {
                if self.text_format().is_some_and(|state| state.target == request.target) {
                    crate::text_format::apply(&mut self.doc, request, ctx);
                }
            }
            Action::FormatObject(request) => {
                if self.object_format().is_some_and(|state| state.target == request.target) {
                    crate::object_format::apply(&mut self.doc, request);
                }
            }
            Action::ImportImage => {
                let picked = crate::file_dialog::FileDialog::new()
                    .set_title("Import Image")
                    .add_filter("Pictures", &argos_io::image_import::EXTENSIONS)
                    .pick_file();
                if let Some(path) = picked {
                    match crate::matrix_view::import_image(&mut self.doc, &path) {
                        Ok(_) => self.say(format!("Imported {} into a new matrix book", path.display())),
                        Err(e) => self.warn(e),
                    }
                }
            }
            Action::ImportBinary2d => {
                let picked = crate::file_dialog::FileDialog::new().set_title("Import Binary 2D Array").pick_file();
                if let Some(path) = picked {
                    // Into the active matrix sheet, as Origin's Output; else a new matrix book.
                    let target = self.active.and_then(|a| {
                        self.doc
                            .project()
                            .matrix_book(a)
                            .map(|b| (a, b.active_sheet.min(b.sheets.len().saturating_sub(1))))
                    });
                    match crate::dialogs::import_bin2d::ImportBin2dDialog::new(path, target) {
                        Ok(d) => self.import_bin2d = Some(d),
                        Err(e) => self.warn(e),
                    }
                }
            }
            Action::NewLayout => {
                let mut new = None;
                self.doc.apply("New layout", |p| new = Some(p.add_layout()));
                if let Some(id) = new {
                    self.focus(id);
                }
            }
            Action::LayoutAddShape { layout, shape, arrow } => {
                self.doc.apply("Add drawing to layout", |p| {
                    if let Some(l) = p.layout_mut(layout) {
                        l.add_shape(shape, arrow);
                    }
                });
            }
            Action::LayoutShape { layout, index } => {
                self.layout_shape = crate::dialogs::layout_shape::LayoutShapeDialog::new(&self.doc, layout, index);
            }
            Action::LayoutText { layout, index, at } => {
                use crate::dialogs::layout_text::LayoutText;
                self.layout_text = match index {
                    None => Some(LayoutText { at, ..LayoutText::new(layout) }),
                    Some(k) => LayoutText::edit(&self.doc, layout, k),
                };
            }
            Action::LayoutPageSetup { layout } => {
                self.layout_page_setup = crate::dialogs::layout_page_setup::LayoutPageSetup::new(&self.doc, layout);
            }
            Action::LayoutExport { layout } => {
                let name = self.doc.project().layout(layout).map(|l| l.name.clone()).unwrap_or_default();
                let picked = crate::file_dialog::FileDialog::new()
                    .set_title("Export layout page")
                    .add_filter("PNG image", &["png"])
                    .add_filter("JPEG image", &["jpg", "jpeg"])
                    .add_filter("TIFF image", &["tif", "tiff"])
                    .add_filter("Windows bitmap", &["bmp"])
                    .add_filter("SVG drawing", &["svg"])
                    .add_filter("PDF document", &["pdf"])
                    .add_filter("Enhanced Metafile", &["emf"])
                    .set_file_name(format!("{name}.png"))
                    .save_file();
                if let Some(path) = picked {
                    match crate::layout_view::write_layout_image(self.doc.project(), layout, &path) {
                        Ok(written) => self.say(format!("Exported {}", written.display())),
                        Err(e) => self.warn(e),
                    }
                }
            }
            Action::LayoutSetItem { layout, index, rect, resize } => {
                let label = if resize { "Resize layout item" } else { "Move layout item" };
                self.doc.apply(label, |p| {
                    if let Some(it) = p.layout_mut(layout).and_then(|l| l.items.get_mut(index)) {
                        (it.x, it.y, it.w, it.h) = rect;
                    }
                });
            }
            Action::LayoutPlace { layout, content, rect } => {
                use argos_core::layout_page::LayoutContent;
                let label = match content {
                    LayoutContent::Sheet { .. } => "Add worksheet to layout",
                    LayoutContent::Text { .. } => "Add text to layout",
                    LayoutContent::Table { .. } => "Add table to layout",
                    LayoutContent::Image { .. } => "Insert Image",
                    _ => "Add graph to layout",
                };
                self.doc.apply(label, |p| {
                    if let Some(l) = p.layout_mut(layout) {
                        l.add_at(content, rect);
                    }
                });
            }
            Action::LayoutPaste { layout, at } => self.layout_paste(layout, at),
            Action::LayoutPasteLink { layout, at, transpose } => self.layout_paste_link(layout, at, transpose),
            Action::LayoutCopyItem { layout, index, cut } => self.layout_copy_item(layout, index, cut, ctx),
            Action::LayoutPickImage { layout, at } => self.layout_pick_image(layout, at, ctx),
            Action::LayoutInsertImage { layout, at, pictures } => self.layout_insert_image(layout, at, pictures),
            Action::LayoutTable { layout, index, at } => self.open_layout_table(layout, index, at),
            Action::LayoutHolder { layout, index, on } => {
                self.doc.apply(if on { "Set Picture Holder" } else { "Clear Picture Holder" }, |p| {
                    if let Some(it) = p.layout_mut(layout).and_then(|l| l.items.get_mut(index)) {
                        it.holder = on;
                    }
                });
            }
            Action::LayoutRotate { layout } => {
                self.doc.apply("Rotate layout page", |p| {
                    if let Some(l) = p.layout_mut(layout) {
                        l.rotate();
                    }
                });
            }
            Action::LayoutDeleteItem { layout, index } => {
                self.doc.apply("Delete layout item", |p| {
                    if let Some(l) = p.layout_mut(layout)
                        && index < l.items.len()
                    {
                        l.items.remove(index);
                    }
                });
            }
            Action::LayoutAddGraph { layout, sheets } => {
                match crate::dialogs::layout_add_graph::LayoutAddGraph::new(&self.doc, layout, sheets) {
                    Some(d) => self.layout_add_graph = Some(d),
                    None if sheets => self.warn("The project has no worksheet to add"),
                    None => self.warn("The project has no graph to add"),
                }
            }
            Action::NewMatrix => {
                self.doc.apply("New matrix", |p| {
                    p.add_matrix_book("");
                });
            }
            Action::SetMatrixCell { id, sheet, row, col, value } => {
                let mut failed = None;
                self.doc.apply("Edit matrix cell", |p| {
                    if let Ok(s) = p.matrix_sheet_mut(id, sheet)
                        && let Err(e) = s.set_value(row, col, value.unwrap_or(f64::NAN))
                    {
                        failed = Some(e.to_string());
                    }
                });
                if let Some(e) = failed {
                    self.say(e);
                }
            }
            Action::MatrixCopy { id } => self.matrix_copy(ctx, id),
            Action::MatrixCmd { id, cmd } => self.matrix_cmd(id, cmd),
            Action::ImageCmd { id, cmd } => self.image_cmd(id, cmd),
            Action::ConvertToMatrix { book, columns } => {
                let sheet = self.doc.project().workbook(book).map_or(0, |b| b.active_sheet);
                let columns = (!columns.is_empty()).then_some(columns.as_slice());
                match self
                    .doc
                    .edit("Convert to Matrix", |p| p.worksheet_to_matrix(book, sheet, columns, &Default::default()))
                {
                    Ok(_) => self.say("Converted to a matrix".to_string()),
                    Err(e) => self.warn(format!("Convert to Matrix: {e}")),
                }
            }
            Action::InterpolateZ { book, columns } => {
                use crate::dialogs::interp_z::InterpZDialog;
                self.interp_z = InterpZDialog::new(&self.doc, book, &columns);
                if self.interp_z.is_none() {
                    self.warn(
                        "Interpolate Z from XY: the sheet needs five numeric columns: X, Y and Z, then X and Y"
                            .to_string(),
                    );
                }
            }
            Action::XyzGridding { book, columns } => {
                use crate::dialogs::xyz_gridding::XyzGriddingDialog;
                self.xyz_gridding = XyzGriddingDialog::new(&self.doc, book, &columns);
                if self.xyz_gridding.is_none() {
                    self.warn("XYZ Gridding: the sheet needs X, Y and Z columns".to_string());
                }
            }
            Action::ExpandToMatrix { book, columns } => {
                use crate::dialogs::expand_to_matrix::ExpandToMatrixDialog;
                self.expand_to_matrix = ExpandToMatrixDialog::new(&self.doc, book, &columns);
            }
            Action::PlotField { template, matrix, xyz } => {
                let made = self.doc.edit("New graph", |p| match (matrix, xyz) {
                    (Some(id), _) => {
                        let sheet = p.matrix_book(id).map_or(0, |b| b.active_sheet);
                        p.plot_matrix(template, id, sheet)
                    }
                    (None, Some((x, y, z))) => p.plot_xyz(template, x, y, z),
                    (None, None) => Err(argos_core::project::ProjectError::NoSuchWindow(argos_core::WindowId(0))),
                });
                if let Err(e) = made {
                    self.warn(e.to_string());
                }
            }
            Action::SetMatrixSheet { id, sheet } => {
                self.doc.adjust_view(|p| {
                    if let Some(b) = p.matrix_book_mut(id)
                        && sheet < b.sheets.len()
                    {
                        b.active_sheet = sheet;
                    }
                });
            }
            Action::NewNotes => {
                self.doc.apply("New notes", |p| {
                    p.add_notes();
                });
            }
            Action::DefineName { column, row } => {
                // Several selected cells of this column: a named range (T400); of several columns: a block (T432).
                let (from, to, first, last) = self.selected_block_of(column, row).unwrap_or((column, column, row, row));
                let current = self.doc.project().name_of_block(from, to, first, last).map(str::to_string);
                let mut d = crate::dialogs::name_cell::NameCellDialog::new(from, first, last, current.as_deref());
                d.last_column = (to != from).then_some(to);
                self.name_cell = Some(d);
            }
            Action::InsertVariable { column, row } => self.open_insert_variable(column, row),
            Action::NameManager(book) => {
                self.name_manager = Some(crate::dialogs::name_cell::NameManager { book, editing: None, problem: None })
            }
            Action::GroupDataSet(columns) => {
                // The first column's long name, else the next free "Data set n".
                let p = self.doc.project();
                let first = columns.first().and_then(|c| p.column(*c)).map(|c| c.long_name.clone()).unwrap_or_default();
                let name = if first.is_empty() { "Data set 1".to_string() } else { first };
                self.data_set = Some(crate::dialogs::data_set::DataSetDialog { columns, name, survival: false });
            }
            Action::SummarizeReplicates { book, plot, sem } => {
                let sheet = self.doc.project().workbook(book).map_or(0, |b| b.active_sheet);
                let label = if plot { "Summarize and Plot Replicates" } else { "Summarize Replicates" };
                let done = self.doc.edit(label, |p| {
                    let (at, means) = p.summarize_replicates_with(book, sheet, sem)?;
                    let graph = if plot { Some(p.plot_columns(Template::LineSymbol, &means)?) } else { None };
                    Ok::<_, argos_core::project::ProjectError>((at, graph))
                });
                match done {
                    Ok((at, graph)) => {
                        self.apply(Action::SelectSheet { book, sheet: at }, ctx);
                        if let Some(g) = graph {
                            self.focus(g);
                        }
                        self.say("Summarized the replicates: mean, SD, SEM and N of each data set".to_string());
                    }
                    Err(e) => self.warn(e.to_string()),
                }
            }
            Action::DataConnector(book) => {
                if self.doc.project().workbook(book).is_some_and(|b| b.source.is_some()) {
                    self.data_connector = Some(crate::dialogs::data_connector::DataConnectorDialog { book });
                } else {
                    self.warn("This workbook was not imported from a file");
                }
            }
            Action::CompareDataSets(book) => {
                // The pooled values of each data set on a sheet of their own, then the ANOVA report of them.
                use argos_core::analysis::{AnovaSpec, OutputTarget, Request, RowRange, Tool};
                let sheet = self.doc.project().workbook(book).map_or(0, |b| b.active_sheet);
                let done = self.doc.edit("Compare Data Sets", |p| {
                    let (values, columns) = p.pool_data_sets(book, sheet).map_err(|e| e.to_string())?;
                    let request = Request { columns, rows: RowRange::All, tool: Tool::Anova(AnovaSpec::default()) };
                    let report = p.analyze_to(&request, &OutputTarget::NewSheet).map_err(|e| e.to_string())?;
                    Ok::<_, String>(report.new_sheet.unwrap_or(values))
                });
                match done {
                    Ok(at) => {
                        self.apply(Action::SelectSheet { book, sheet: at }, ctx);
                        self.say("Compared the data sets: one-way ANOVA with each data set as a group".to_string());
                    }
                    Err(e) => self.warn(e),
                }
            }
            Action::DataSetStatistics(book) => {
                // Each data set's values pooled on a sheet of their own, then Statistics on Columns of them with the
                // confidence limits of the mean.
                use argos_core::analysis::{OutputTarget, Request, RowRange, StatisticsSpec, Tool};
                let sheet = self.doc.project().workbook(book).map_or(0, |b| b.active_sheet);
                let done = self.doc.edit("Column Statistics of Data Sets", |p| {
                    let (values, columns) = p.pool_any_data_sets(book, sheet).map_err(|e| e.to_string())?;
                    let spec = StatisticsSpec { confidence_limits: true, ..StatisticsSpec::default() };
                    let request = Request { columns, rows: RowRange::All, tool: Tool::Statistics(spec) };
                    let report = p.analyze_to(&request, &OutputTarget::NewSheet).map_err(|e| e.to_string())?;
                    Ok::<_, String>(report.new_sheet.unwrap_or(values))
                });
                match done {
                    Ok(at) => {
                        self.apply(Action::SelectSheet { book, sheet: at }, ctx);
                        self.say("Column statistics of the data sets".to_string());
                    }
                    Err(e) => self.warn(e),
                }
            }
            Action::TwoWayDataSets(book) => {
                // The values stacked into indexed data (data set, row, value), then the two-way ANOVA report; the
                // interaction is fitted when some cell holds two or more values.
                use argos_core::analysis::{OutputTarget, Request, RowRange, Tool, TwoWayAnovaSpec};
                let sheet = self.doc.project().workbook(book).map_or(0, |b| b.active_sheet);
                let done = self.doc.edit("Two-Way ANOVA of Data Sets", |p| {
                    let (stacked, columns, repeated) =
                        p.stack_grouped_data_sets(book, sheet).map_err(|e| e.to_string())?;
                    let spec = TwoWayAnovaSpec { interaction: repeated, ..TwoWayAnovaSpec::default() };
                    let request =
                        Request { columns: columns.to_vec(), rows: RowRange::All, tool: Tool::TwoWayAnova(spec) };
                    let report = p.analyze_to(&request, &OutputTarget::NewSheet).map_err(|e| e.to_string())?;
                    Ok::<_, String>(report.new_sheet.unwrap_or(stacked))
                });
                match done {
                    Ok(at) => {
                        self.apply(Action::SelectSheet { book, sheet: at }, ctx);
                        self.say("Two-way ANOVA of the data sets: data set by row".to_string());
                    }
                    Err(e) => self.warn(e),
                }
            }
            Action::SurvivalDataSets(book) => {
                // The subjects stacked into time, censor and group columns, then the Kaplan-Meier report of them
                // (with the log-rank test when there are two or more data sets).
                use argos_core::analysis::{KaplanMeierSpec, OutputTarget, Request, RowRange, Tool};
                let sheet = self.doc.project().workbook(book).map_or(0, |b| b.active_sheet);
                let done = self.doc.edit("Kaplan-Meier of Survival Data Sets", |p| {
                    let (stacked, [t, c, g], groups) = p.stack_survival_sets(book, sheet).map_err(|e| e.to_string())?;
                    let columns = if groups > 1 { vec![t, c, g] } else { vec![t, c] };
                    let spec = KaplanMeierSpec { log_rank: groups > 1, ..KaplanMeierSpec::default() };
                    let request = Request { columns, rows: RowRange::All, tool: Tool::KaplanMeier(spec) };
                    let report = p.analyze_to(&request, &OutputTarget::NewSheet).map_err(|e| e.to_string())?;
                    Ok::<_, String>((report.new_sheet.unwrap_or(stacked), report.new_graph))
                });
                match done {
                    Ok((at, graph)) => {
                        self.apply(Action::SelectSheet { book, sheet: at }, ctx);
                        if let Some(g) = graph {
                            self.focus(g);
                        }
                        self.say("Kaplan-Meier of the survival data sets: report and survival curves".to_string());
                    }
                    Err(e) => self.warn(e),
                }
            }
            Action::DeleteName { book, name } => {
                let label = format!("Delete Name {name}");
                if self.doc.apply(&label, |p| p.delete_name(book, &name)) {
                    self.say(format!("The name {name} was deleted"));
                }
            }
            Action::ChangeName { book, old, name, reference } => {
                let label = format!("Change Name {name}");
                match self.doc.edit(&label, |p| p.change_name(book, &old, &name, &reference)) {
                    Ok(()) => {
                        if let Some(m) = &mut self.name_manager {
                            m.editing = None;
                            m.problem = None;
                        }
                        self.say(format!("The name {name} was changed"));
                    }
                    Err(e) => {
                        if let Some(m) = &mut self.name_manager {
                            m.problem = Some(e.to_string());
                        }
                    }
                }
            }
            Action::SetCellName { column, row, last, last_column, name } => {
                let label = format!("Define Name {name}");
                let to = last_column.unwrap_or(column);
                match self.doc.edit(&label, |p| p.define_block(&name, column, to, row, last)) {
                    Ok(_) => {
                        self.name_cell = None;
                        self.say(format!("Formulas of this workbook can read {name}"));
                    }
                    Err(e) => {
                        if let Some(d) = &mut self.name_cell {
                            d.problem = Some(e.to_string());
                        } else {
                            self.warn(e.to_string());
                        }
                    }
                }
            }
            Action::PickCellGraph { column, row } => {
                let graphs: Vec<(WindowId, String)> =
                    self.doc.project().graphs().map(|g| (g.id, Window::Graph(g.clone()).title())).collect();
                self.graph_sheet_picker = Some(crate::dialogs::graph_sheet::GraphSheetPicker::new(
                    crate::dialogs::graph_sheet::PickTarget::Cell { column, row },
                    graphs,
                ));
            }
            Action::PickCellImage { column, row } => self.pick_cell_image(column, row, ctx),
            Action::SetRichText { book, on } => {
                self.apply_data_style(book, CellFormat { rich_text: Some(on), ..Default::default() });
            }
            Action::SetWrapText { book, on } => {
                // A label row grows to its lines by itself (T753).
                let on_label = self.books.get(&book).is_some_and(|s| matches!(s.sel, grid::Sel::Label { .. }));
                // Rows keep their height, as in Origin, and a row of the usual height shows one line:
                // say where the other lines come from.
                if self.apply_data_style(book, CellFormat { wrap: Some(on), ..Default::default() }) && on {
                    if on_label {
                        self.say("Wrap Text is on for this label; its row grows to show the lines");
                    } else {
                        self.say(
                            "Wrap Text is on; rows keep their height. Worksheet Properties > Miscellaneous > \
                             Resize Cells to Fit Content shows every line",
                        );
                    }
                }
            }
            Action::SetFloat { book, on } => {
                self.apply_data_style(book, CellFormat { float: Some(on), ..Default::default() });
            }
            Action::SetCellArrow { column, row, double } => {
                let label = if double.is_some() { "Insert Arrow" } else { "Remove Arrow" };
                self.doc.apply(label, |p| {
                    p.set_cell_arrow(column, row, double);
                });
            }
            Action::SetCellImage { column, row, png } => {
                let label = if png.is_some() { "Insert Image" } else { "Remove Image" };
                self.doc.apply(label, |p| {
                    p.set_cell_image(column, row, png);
                });
            }
            Action::PickCellSparkline { column, row } => {
                let sources: Vec<(ColumnId, String)> = self
                    .doc
                    .project()
                    .locate(column)
                    .map(|(_, sheet, _)| {
                        sheet
                            .columns
                            .iter()
                            .filter(|c| c.data.is_numeric())
                            .map(|c| {
                                let name = if c.long_name.is_empty() {
                                    c.short_name.clone()
                                } else {
                                    format!("{} - {}", c.short_name, c.long_name)
                                };
                                (c.id, name)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.cell_sparkline_picker =
                    Some(crate::dialogs::cell_sparkline::CellSparklinePicker::new(column, row, sources));
            }
            Action::SetCellSparkline { column, row, source } => {
                let label = if source.is_some() { "Insert Sparklines" } else { "Remove Sparkline" };
                self.doc.apply(label, |p| {
                    p.set_cell_sparkline(column, row, source);
                });
            }
            Action::SetCellGraph { column, row, graph } => {
                let label = if graph.is_some() { "Insert Graph" } else { "Remove Graph" };
                self.doc.apply(label, |p| {
                    p.set_cell_graph(column, row, graph);
                });
            }
            Action::AddGraphSheet { book, graph } => {
                let name = self.doc.project().graph(graph).map(|g| g.name.clone()).unwrap_or_default();
                self.doc.apply("Add Graph as Sheet", |p| {
                    if let Some(b) = p.workbook_mut(book) {
                        b.add_graph_sheet(graph, &name);
                    }
                });
                if let Some(state) = self.books.get_mut(&book) {
                    state.clear_selection();
                }
            }
            Action::SetNotesSheetText { book, sheet, text } => {
                self.doc.apply("Edit notes", |p| {
                    if let Some(s) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet))
                        && s.notes_text.is_some()
                    {
                        s.notes_text = Some(text);
                    }
                });
            }
            Action::SetNotesText { id, text } => {
                self.doc.apply("Edit notes", |p| {
                    if let Some(n) = p.notes_mut(id) {
                        n.text = text;
                    }
                });
            }
            Action::NewWorkbook => {
                self.doc.apply("New workbook", |p| {
                    let book = p.add_workbook("");
                    let _ = p.add_column(book, 0, Designation::X, ColumnData::default());
                    let _ = p.add_column(book, 0, Designation::Y, ColumnData::default());
                });
            }
            Action::AddColumn(book) => self.add_columns(book, 1),
            Action::RenameParamRow { book, name } => {
                let sheet = self.doc.project().workbook(book).map_or(0, |b| b.active_sheet);
                self.param_row = Some((book, sheet, name.clone(), Some(name)));
            }
            Action::DeleteParamRow { book, name } => {
                let sheet = self.doc.project().workbook(book).map_or(0, |b| b.active_sheet);
                self.doc.apply("Delete parameter row", |p| {
                    p.workbook_mut(book)
                        .and_then(|b| b.sheets.get_mut(sheet))
                        .is_some_and(|ws| ws.remove_parameter_row(&name))
                });
            }
            Action::MoveSheet { book, from, to } => {
                // T306: the dragged sheet goes where the tab was dropped and stays the active one.
                let Some(n) = self.doc.project().workbook(book).map(|b| b.sheets.len()) else { return };
                if from >= n || to >= n || from == to {
                    return;
                }
                let mut order: Vec<usize> = (0..n).filter(|&i| i != from).collect();
                order.insert(to, from);
                self.doc.apply("Move worksheet", |p| {
                    p.workbook_mut(book).is_some_and(|w| {
                        let moved = w.reorder_sheets(&order);
                        w.active_sheet = to;
                        moved
                    })
                });
                if let Some(state) = self.books.get_mut(&book) {
                    state.clear_selection();
                }
            }
            Action::AddColumnsDialog(book) => self.add_columns = Some((book, 1)),
            Action::AddColumnAcross(book) => self.column_across = Some(ColumnAcross::new(book)),
            Action::RepeatAnalysis { book, columns } => self.repeat_analysis(book, columns),
            Action::RepeatAnalysisAllSheets(book) => self.repeat_analysis_all_sheets(book),
            Action::DeleteColumns(columns) => {
                self.doc.apply("Delete columns", |p| delete_columns(p, &columns));
            }
            Action::MoveColumns { columns, to } => {
                let ids = columns;
                let mut moved = false;
                self.doc.apply("Move columns", |p| {
                    let Some(first) = ids.first().copied() else { return };
                    if let Some((book, sheet_index)) = p
                        .locate(first)
                        .and_then(|(b, s, _)| Some((b.id, b.sheets.iter().position(|x| std::ptr::eq(x, s))?)))
                        && let Some(ws) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet_index))
                    {
                        moved = ws.move_columns(&ids, to);
                    }
                });
                if !moved {
                    self.say("The columns are already there");
                }
            }
            Action::ResetFullRange(book) => {
                let ids: Vec<ColumnId> = self
                    .doc
                    .project()
                    .workbook(book)
                    .and_then(|b| b.sheets.get(b.active_sheet))
                    .map(|s| s.columns.iter().map(|c| c.id).collect())
                    .unwrap_or_default();
                let had = self
                    .doc
                    .project()
                    .workbook(book)
                    .and_then(|b| b.sheets.get(b.active_sheet))
                    .is_some_and(|s| s.columns.iter().any(|c| c.data_range.is_some()));
                if had {
                    let mut n = 0;
                    self.doc.apply("Reset to full range", |p| n = p.reset_data_range(&ids));
                    self.say(format!("{n} column(s) use all their rows again"));
                } else {
                    self.say("Every column already uses all its rows");
                }
            }
            Action::ExportWorksheetImage(book) => {
                if let Some(workbook) = self.doc.project().workbook(book) {
                    self.export_sheet_image = Some(
                        WorksheetImageDialog::new(workbook, self.books.get(&book), self.folder())
                            .with_explorer_folder(self.doc.project(), &self.panels.explorer.folder),
                    );
                }
            }
            Action::Reimport { book, choose } => self.reimport(book, choose),
            Action::AutoRefresh { book } => {
                self.auto_refresh =
                    self.doc.project().workbook(book).and_then(crate::dialogs::auto_refresh::AutoRefreshDialog::new);
            }
            Action::SaveAxisTheme { .. } | Action::SaveLegendTheme { .. } => {
                let Some(dir) = self.startup.graph_themes_dir.clone() else {
                    self.warn("Argos has no settings folder for graph themes");
                    return;
                };
                let clip = match action {
                    Action::SaveAxisTheme { graph, layer, y } => self.doc.project().graph(graph).and_then(|g| {
                        argos_core::format_clip::copy_axis(g, layer, y, argos_core::format_clip::AxisPart::All)
                    }),
                    Action::SaveLegendTheme { graph, layer } => self
                        .doc
                        .project()
                        .graph(graph)
                        .and_then(|g| argos_core::format_clip::copy_legend_styles(g, layer)),
                    _ => None,
                };
                if let Some(clip) = clip {
                    let existing = argos_io::graph_themes::list(&dir).into_iter().map(|e| e.name).collect();
                    let name = argos_io::graph_themes::next_name(&dir);
                    self.save_theme = Some((crate::dialogs::graph_themes::SaveThemeDialog::new(name, existing), clip));
                }
            }
            Action::NewFromTemplate(name) => self.new_from_template(name),
            Action::NewBookFromTemplate(name) => {
                let Some(dir) = self.startup.templates_dir.clone() else { return };
                match argos_io::user_templates::load_book(&dir, &name) {
                    Ok(t) => self.new_book_from_template(&t),
                    Err(e) => self.message = Some(("Could not read the template".to_string(), e.to_string())),
                }
            }
            Action::FitOrganizer => {
                self.fit_organizer =
                    Some(crate::dialogs::fit_organizer::FitOrganizer::new(self.startup.fit_functions_dir.as_deref()));
            }
            Action::FilterManager => {
                self.filter_manager =
                    Some(FilterManager::new(self.startup.themes_dir.clone(), self.drop_import_settings.clone()));
            }
            Action::CustomizeImportMenu => {
                self.import_menu_dialog = Some(ImportMenuDialog::new(self.import_menu.clone()));
            }
            Action::SystemTemplates { book, columns } => {
                self.system_templates =
                    Some(crate::dialogs::system_templates::SystemTemplatesDialog::new(book, columns));
            }
            Action::ThemeOrganizer => {
                let entries =
                    self.startup.graph_themes_dir.as_deref().map(argos_io::graph_themes::list).unwrap_or_default();
                let graph = self.active.is_some_and(|a| self.doc.project().graph(a).is_some());
                self.theme_organizer =
                    Some(crate::dialogs::graph_themes::ThemeOrganizer { entries, selected: None, graph });
            }
            Action::ViewWindows(mode) => {
                if self.doc.project().view_windows != mode {
                    self.doc.apply("View windows", |p| p.view_windows = mode);
                }
                self.follow_folder();
            }
            Action::GoToFolder(path) => {
                if explorer::folder_at(&self.doc.project().root, &path).is_some() {
                    self.panels.explorer.folder = path;
                    self.panels.explorer.clear_selection();
                    self.follow_folder();
                }
            }
            Action::FolderProperties(path) => {
                if let Some(f) = explorer::folder_at(&self.doc.project().root, &path) {
                    self.folder_props = Some(crate::dialogs::folder_props::FolderPropsDialog::new(path, f));
                }
            }
            Action::BrowserGraph { graph, layer } => {
                match crate::dialogs::browser_graph::BrowserGraphDialog::new(self.doc.project(), graph, layer) {
                    Some(d) => self.browser_graph = Some(d),
                    None => self.warn("The layer has no plot to browse"),
                }
            }
            Action::BrowseStep { graph, next } => {
                let g = self.doc.project().graph(graph);
                let step = |current: usize, n: usize| {
                    if next { (current + 1 < n).then_some(current + 1) } else { current.checked_sub(1) }
                };
                if let Some(b) = g.and_then(|g| g.browser.as_ref()) {
                    let (items, current) = b.live_items(self.doc.project(), graph);
                    if let Some(to) = step(current, items.len()) {
                        self.apply(Action::BrowseGraph { graph, to }, ctx);
                    }
                } else if let Some(e) = g.and_then(|g| g.explorer) {
                    if let Some(to) = step(e.current, e.intervals) {
                        self.apply(Action::ExploreInterval { graph, to }, ctx);
                    }
                } else {
                    self.warn("The graph has no browser or explorer to step: see Graph > Browser Graph...");
                }
            }
            Action::BrowseGraph { graph, to } => {
                // Steps one after another make one undo step.
                let token = 0x7410_0000_0000 + graph.0;
                if let Err(e) = self.doc.apply_merging("Browse Graph", token, |p| p.browse_graph(graph, to)) {
                    self.warn(e.to_string());
                }
            }
            Action::ExploreInterval { graph, to } => {
                // Steps one after another (Play included) make one undo step.
                let token = 0x7416_0000_0000 + graph.0;
                if let Err(e) = self.doc.apply_merging("Explore Interval", token, |p| p.explore_interval(graph, to)) {
                    self.warn(e.to_string());
                }
            }
            Action::ExplorerLength { graph, length } => {
                let token = 0x7453_0000_0000 + graph.0;
                if let Err(e) =
                    self.doc.apply_merging("Explorer Intervals", token, |p| p.set_explorer_length(graph, length))
                {
                    self.warn(e.to_string());
                }
            }
            Action::ExplorerRescaleY { graph, on } => {
                if let Err(e) = self.doc.edit("Explorer Rescale Y", |p| p.set_explorer_rescale_y(graph, on)) {
                    self.warn(e.to_string());
                }
            }
            Action::ExplorerIntervals { graph, intervals } => {
                let token = 0x7416_1000_0000 + graph.0;
                if let Err(e) =
                    self.doc.apply_merging("Explorer Intervals", token, |p| p.set_explorer_intervals(graph, intervals))
                {
                    self.warn(e.to_string());
                }
            }
            Action::GraphSlicer { graph } => {
                match crate::dialogs::graph_slicer::GraphSlicerDialog::new(self.doc.project(), graph) {
                    Some(d) => self.graph_slicer = Some(d),
                    None => self.warn("The graph plots no worksheet column to slice"),
                }
            }
            Action::AddFunctionGraph { graph, layer } => {
                // Origin's Auto From/To: the range the layer's X axis shows (T322).
                let range = argos_plot::layout_geometry(self.doc.project(), graph)
                    .ok()
                    .and_then(|geoms| geoms.get(layer).map(|g| (g.x.min, g.x.max)));
                self.function_graph =
                    Some(crate::dialogs::function_graph::FunctionGraphDialog::over(graph, layer, range));
                self.function_graph_new = false;
            }
            Action::Profile { book, graph } => {
                use crate::dialogs::matrix_ops::{Form, MatrixOpDialog};
                // The matrix: the given book, or the one that the graph's contour layer shows.
                let target = book.map(|b| (b, None)).or_else(|| {
                    let g = self.doc.project().graph(graph?)?;
                    g.layers.iter().find_map(|l| match l.field.as_ref()?.source {
                        argos_core::graph::FieldSource::Matrix { window, sheet } => Some((window, Some(sheet))),
                        _ => None,
                    })
                });
                match target {
                    Some((b, sheet)) => {
                        self.matrix_dialog =
                            MatrixOpDialog::new(&self.doc, b, Form::Profile { horizontal: true, index: 1 });
                        if let (Some(d), Some(s)) = (self.matrix_dialog.as_mut(), sheet) {
                            d.sheet = s;
                        }
                    }
                    None => self.warn("This graph shows no matrix; a profile needs a matrix contour or image"),
                }
            }
            Action::TernaryContour { a, b, c, z } => {
                match self.doc.edit("New graph", |p| p.plot_ternary_contour(a, b, c, z)) {
                    Ok(graph) => self.focus(graph),
                    Err(e) => self.warn(e.to_string()),
                }
            }
            Action::PolarContour { theta, r, z } => {
                match self.doc.edit("New graph", |p| p.plot_xyz_polar(theta, r, z)) {
                    Ok(graph) => self.focus(graph),
                    Err(e) => self.warn(e.to_string()),
                }
            }
            Action::NewFunctionPlot => {
                // The graph is made on OK, in the same undo step as its function (T213).
                self.function_graph = Some(crate::dialogs::function_graph::FunctionGraphDialog::new(WindowId(0), 0));
                self.function_graph_new = true;
            }
            Action::GraphMaker { book } => {
                match crate::dialogs::graph_maker::GraphMakerDialog::new(self.doc.project(), book) {
                    Some(d) => self.graph_maker = Some(d),
                    None => self.warn("The sheet has no columns to plot"),
                }
            }
            Action::BatchPlot { graph, columns } => {
                match crate::dialogs::batch_plot::BatchPlotDialog::new(self.doc.project(), graph, columns) {
                    Some(d) => self.batch_plot = Some(d),
                    None => self.warn("The graph plots no worksheet column"),
                }
            }
            Action::FindInProjectFiles => {
                let folder = self.path.as_deref().and_then(|p| p.parent()).map(std::path::Path::to_path_buf);
                self.find_files = Some(crate::dialogs::find_files::FindFilesDialog::new(folder.as_deref()));
            }
            Action::SetAnalysisMode { index, mode } => {
                let label = match mode {
                    argos_core::column::RecalcMode::None => "Stop Following",
                    _ => "Recalculate Mode",
                };
                if let Err(e) = self.doc.edit(label, |p| p.set_analysis_mode(index, mode)) {
                    self.warn(e.to_string());
                }
            }
            Action::OperationParams(index) => {
                let link = self.doc.project().analysis_links.get(index);
                self.op_params = link.and_then(|l| {
                    crate::dialogs::op_params::OpParamsDialog::new(
                        index,
                        argos_core::operations::tool_name(&l.tool),
                        &l.tool,
                    )
                });
            }
            Action::GoToColumn(column) => {
                if let Some(t) = crate::dialogs::project_browser::target(
                    self.doc.project(),
                    argos_core::project_browser::ItemRef::Column(column),
                ) {
                    self.go_to_found(t, ctx);
                }
            }
            Action::ExportReport(notes) => {
                let name = self.doc.project().notes_window(notes).map_or_else(|| "report".into(), |n| n.name.clone());
                let mut chooser = crate::file_dialog::FileDialog::new()
                    .set_title("Export Report")
                    .add_filter("Web page (*.html)", &["html", "htm"])
                    .add_filter("Markdown (*.md)", &["md", "markdown"])
                    .set_file_name(format!("{name}.html"));
                if let Some(dir) = self.folder() {
                    chooser = chooser.set_directory(dir);
                }
                if let Some(path) = chooser.save_file() {
                    self.apply(Action::ExportReportTo { notes, path }, ctx);
                }
            }
            Action::ExportReportTo { notes, path } => {
                match crate::notes_view::export_report(self.doc.project(), notes, &path) {
                    Ok(n) => self.say(format!("Exported the report to {} with {n} figure(s)", path.display())),
                    Err(e) => self.warn(format!("Could not export the report: {e}")),
                }
            }
            Action::ProjectBrowser => {
                self.project_browser.get_or_insert_with(Default::default);
            }
            Action::FindInProject => {
                self.find_project = Some(crate::dialogs::find_project::FindProjectDialog::new(self.find_spec.clone()));
            }
            Action::CopyColumnsTo(columns) => {
                self.copy_columns =
                    Some(crate::dialogs::copy_columns::CopyColumnsDialog::new(columns, self.doc.project()));
            }
            Action::SwapColumns(a, b) => {
                let swapped = self.doc.edit("Swap columns", |p| {
                    let (book, sheet_index) = p
                        .locate(a)
                        .and_then(|(b, s, _)| Some((b.id, b.sheets.iter().position(|x| std::ptr::eq(x, s))?)))
                        .ok_or("the column is gone")?;
                    let ws =
                        p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet_index)).ok_or("the sheet is gone")?;
                    if ws.swap_columns(a, b) { Ok(()) } else { Err("select two columns of the same sheet") }
                });
                match swapped {
                    Ok(()) => self.say("Swapped the two columns"),
                    Err(e) => self.warn(format!("Could not swap: {e}")),
                }
            }
            Action::HideColumns(columns) => {
                self.doc.apply("Hide columns", |p| {
                    for id in &columns {
                        if let Some(c) = p.column_mut(*id) {
                            c.hidden = true;
                        }
                    }
                });
                // The hidden columns are no longer on screen, so nothing of them stays selected.
                if let Some(book) = columns.first().and_then(|c| self.doc.project().locate(*c)).map(|(b, ..)| b.id)
                    && let Some(state) = self.books.get_mut(&book)
                {
                    state.clear_selection();
                }
            }
            Action::UnhideColumns(book) => {
                self.doc.apply("Unhide columns", |p| {
                    if let Some(b) = p.workbook_mut(book) {
                        for c in &mut b.sheet_mut().columns {
                            c.hidden = false;
                        }
                    }
                });
            }
            Action::SetCategorical(columns) => {
                let all = columns.iter().all(|id| self.doc.project().column(*id).is_some_and(|c| c.categorical));
                self.doc.apply("Set as categorical", |p| {
                    for id in &columns {
                        if let Some(c) = p.column_mut(*id) {
                            c.categorical = !all;
                        }
                    }
                });
                self.say(if all { "Categorical mark removed" } else { "Set as categorical" });
            }
            Action::AddSparklines(columns) => {
                self.doc.apply("Add or Update Sparklines", |p| {
                    for id in &columns {
                        if let Some(c) = p.column_mut(*id) {
                            c.sparkline = true;
                        }
                    }
                    let place = columns.first().and_then(|id| {
                        let (book, sheet, _) = p.locate(*id)?;
                        Some((book.id, book.sheets.iter().position(|s| std::ptr::eq(s, sheet))?))
                    });
                    if let Some((book, sheet)) = place
                        && let Some(s) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet))
                    {
                        s.view.sparklines = true;
                    }
                });
                self.say("Added sparklines");
            }
            Action::SetDesignation { columns, designation } => {
                self.doc.apply("Set column designation", |p| {
                    for id in &columns {
                        if let Some(c) = p.column_mut(*id) {
                            c.designation = designation;
                        }
                    }
                });
            }
            Action::Recalculate(columns) => {
                let columns: Vec<ColumnId> = columns
                    .into_iter()
                    .filter(|c| self.doc.project().column(*c).is_some_and(|c| c.is_locked() || c.analysis.is_some()))
                    .collect();
                let result = self.doc.edit("Recalculate", |p| {
                    let mut done: Vec<usize> = Vec::new();
                    for c in &columns {
                        // The result columns of an analysis run again as a whole, once.
                        if let Some(link) = p.analysis_link_of(*c) {
                            if !done.contains(&link) {
                                p.recalculate_analysis(link).map_err(|e| e.to_string())?;
                                done.push(link);
                            }
                        } else {
                            p.recalculate(*c).map_err(|e| e.to_string())?;
                        }
                    }
                    Ok::<(), String>(())
                });
                match result {
                    Ok(()) if columns.is_empty() => self.warn("No selected column recalculates"),
                    Ok(()) => self.say("Recalculated"),
                    Err(e) => self.warn(format!("Could not recalculate: {e}")),
                }
            }
            Action::SetCell { column, .. } if self.doc.project().column(column).is_some_and(|c| c.is_locked()) => {
                self.warn("That column is calculated from a formula; change the formula in Set Column Values");
            }
            // A text starting with `=` makes a cell formula (T448).
            Action::SetCell { column, row, text } if text.trim_start().starts_with('=') && text.trim().len() > 1 => {
                let formula = text.trim_start()[1..].to_string();
                let done = self.doc.edit("Cell Formula", |p| p.set_cell_formula(column, row, &formula));
                if let Err(e) = done {
                    self.warn(format!("That cell formula cannot be read: {e}"));
                }
            }
            Action::SetCell { column, row, text } => {
                let beyond_end = self.doc.project().column(column).is_none_or(|c| row >= c.len());
                if !(beyond_end && text.trim().is_empty()) {
                    let mut understood = true;
                    self.doc.apply("Edit cell", |p| {
                        // Typing into a linked cell replaces its value and ends the link (T211), and the formula of a
                        // formula cell (T448).
                        p.drop_cell_link(column, row);
                        p.drop_cell_formula(column, row);
                        if let Some(c) = p.column_mut(column) {
                            understood = c.set_cell_text(row, &text);
                        }
                    });
                    if !understood {
                        self.warn(format!("'{text}' is not a number; the cell was left empty"));
                    }
                }
                // Flash Fill as you type (T602): a pattern in the typed text examples is offered for the other rows.
                self.flash_hint = suggest_flash_fill(self.doc.project(), column).map(|fill| (column, fill));
            }
            Action::SelectSheet { book, sheet } => {
                let changed = self.doc.project().workbook(book).is_some_and(|b| b.active_sheet != sheet);
                if changed && let Some(state) = self.books.get_mut(&book) {
                    state.clear_selection();
                }
                self.doc.adjust_view(|p| {
                    if let Some(b) = p.workbook_mut(book) {
                        b.active_sheet = sheet;
                    }
                });
            }
            Action::Cells { book, op } => self.cell_op(book, op, ctx),
            Action::SetLabel { column, row, text } => {
                self.doc.apply("Edit label", |p| {
                    if let Some(c) = p.column_mut(column) {
                        match row {
                            LabelRow::LongName => c.long_name = text,
                            LabelRow::Units => c.units = text,
                            LabelRow::Comments => c.comments = text,
                            LabelRow::Formula
                            | LabelRow::SamplingInterval
                            | LabelRow::Sparklines
                            | LabelRow::Categories
                            | LabelRow::Filter => {}
                            LabelRow::Param(name) => {
                                c.params.insert(name, text);
                            }
                        }
                    }
                });
            }
            Action::Sheet { book, op } => self.sheet_op(book, op),
            Action::ColumnProperties(column) => {
                self.column_props = ColumnPropsDialog::new(self.doc.project(), column);
            }
            Action::FlashFill(column) => match self.doc.project().flash_fill(column) {
                Ok(fill) => {
                    self.flash_fill =
                        Some(crate::dialogs::flash_fill::FlashFillDialog::new(self.doc.project(), column, fill));
                }
                Err(e) => self.warn(e.to_string()),
            },
            Action::SetColumnValues(column) => {
                self.set_values = SetValuesDialog::new(self.doc.project(), column);
            }
            Action::SetMultipleColumnsValues(columns) => {
                self.set_values = SetValuesDialog::new_multiple(self.doc.project(), &columns);
                if self.set_values.is_none() {
                    self.say("Select two or more columns of one sheet first");
                }
            }
            Action::PlotColumns { book, columns, template } => self.plot_columns(book, columns, template),
            Action::GroupedHistogram { book, columns } => {
                match crate::dialogs::grouped_hist::GroupedHistDialog::new(self.doc.project(), book, &columns) {
                    Some(d) => self.grouped_hist = Some(d),
                    None => self.warn("A grouped histogram needs a numeric column and a group column".to_string()),
                }
            }
            Action::ParetoBinned { columns } => self.open_pareto_bin(&columns),
            Action::RunChart { book, columns } => {
                let project = self.doc.project();
                let numeric = |id: &ColumnId| project.column(*id).is_some_and(|c| c.data.is_numeric());
                let column = columns.iter().copied().find(numeric).or_else(|| {
                    let b = project.workbook(book)?;
                    b.sheets
                        .get(b.active_sheet)?
                        .columns
                        .iter()
                        .find(|c| c.designation == argos_core::Designation::Y && c.data.is_numeric())
                        .map(|c| c.id)
                });
                match column.and_then(|c| crate::dialogs::run_chart::RunChartDialog::new(project, c)) {
                    Some(d) => self.run_chart = Some(d),
                    None => self.warn("Select a numeric column for the run chart".to_string()),
                }
            }
            Action::PlotYError { book, columns, x } => self.plot_y_error(book, columns, x),
            Action::PlotPanels { book, columns, rows, cols } => self.plot_panels(book, columns, rows, cols),
            Action::StackPanels { book, columns } => {
                let columns = self.plot_y_columns(book, columns, Template::Line);
                let rows = self.selected_sort_rows(book).map(|r| (r.start, r.end));
                self.stack_panels = StackPanelsDialog::new(self.doc.project(), book, columns, rows);
                if self.stack_panels.is_none() {
                    self.warn("Select at least one numeric Y column to stack.");
                }
            }
            Action::MergeGraphs => {
                let project = self.doc.project();
                if project.graphs().next().is_none() {
                    self.warn("Choose a source graph to merge");
                } else {
                    self.merge_graphs =
                        Some(MergeGraphsDialog::new(project, &self.panels.explorer.folder, self.active));
                }
            }
            Action::LabelPanels { book, columns } => {
                let columns = self.plot_y_columns(book, columns, Template::Line);
                let rows = self.selected_sort_rows(book).map(|r| (r.start, r.end));
                self.label_panels = LabelPanelsDialog::new(self.doc.project(), book, columns, rows);
                if self.label_panels.is_none() {
                    self.warn("Select at least one numeric Y column to plot by label.");
                }
            }
            Action::MultiYAxes { book, columns } => {
                let columns = self.plot_y_columns(book, columns, Template::DoubleY);
                if columns.is_empty() {
                    self.warn("Nothing to plot: select one or more numeric Y columns");
                } else {
                    self.multi_y = Some(MultiYDialog::new(columns));
                }
            }
            Action::ComparisonPlot { book, sheet } => {
                let sheet = sheet.or_else(|| self.doc.project().workbook(book).map(|b| b.active_sheet));
                match sheet {
                    Some(sheet) if self.doc.project().can_comparison_plot(book, sheet) => {
                        self.comparison_plot = Some(ComparisonPlotDialog::new(book, sheet));
                    }
                    _ => self.warn(
                        "Open the report sheet of a one-way ANOVA or rank test with its comparisons, or of a two-sample t-test, first.",
                    ),
                }
            }
            Action::Analyze { book, columns, kind } => self.open_analysis(book, columns, kind),
            Action::InterpolateFromColumn { book, columns } => {
                self.open_analysis(book, columns, AnalysisKind::Interpolate);
                if let Some(d) = &mut self.analysis {
                    d.set_interp_from_column();
                }
            }
            Action::InterpolateWith { book, columns, method } => {
                self.open_analysis(book, columns, AnalysisKind::Interpolate);
                if let Some(d) = &mut self.analysis {
                    d.set_interp_method(method);
                }
            }
            Action::Fit { book, column, kind } => {
                let column = column.filter(|c| self.doc.project().column(*c).is_some_and(|c| c.data.is_numeric()));
                self.fit = FitDialog::new(self.doc.project(), book, column, kind);
                if self.fit.is_none() {
                    self.warn("Nothing to fit: choose a column that holds numbers and is set as Y".to_string());
                }
            }
            Action::FitMore { book, column, kind } => {
                let column = column.filter(|c| self.doc.project().column(*c).is_some_and(|c| c.data.is_numeric()));
                self.fit_more = FitMoreDialog::new(self.doc.project(), book, column, kind);
                if self.fit_more.is_none() {
                    self.warn("Nothing to fit: choose a column that holds numbers and is set as Y".to_string());
                }
            }
            Action::SimulateCurve { book } => self.simulate = Some(SimulateDialog::new(self.doc.project(), book)),
            Action::SimulateSurface { book } => {
                self.simulate_surface = Some(SimulateSurfaceDialog::new(self.doc.project(), book));
            }
            Action::SortSheet { column, descending } => self.sort_sheet(column, descending),
            Action::SortRange { columns, descending } => self.sort_selected(columns, descending, true),
            Action::SortColumns { columns, descending } => self.sort_selected(columns, descending, false),
            Action::SortCustom { book, columns } => {
                let rows = if columns.is_empty() { None } else { self.selected_sort_rows(book) };
                self.sort = SortDialog::nested_in_rows(self.doc.project(), book, columns, rows);
            }
            Action::PivotTable { book, columns } => self.pivot = PivotDialog::new(&self.doc, book, columns),
            Action::ExtractRegion { graph, layer, shape } => self.extract_region(graph, layer, vec![shape]),
            Action::MaskRegion { graph, layer, shape, mask } => self.mask_region(graph, layer, vec![shape], mask),
            Action::ExtractAllRegions { graph, layer } => {
                let shapes = argos_plot::region::region_shapes(self.doc.project(), graph, layer);
                self.extract_region(graph, layer, shapes)
            }
            Action::MaskAllRegions { graph, layer, mask } => {
                let shapes = argos_plot::region::region_shapes(self.doc.project(), graph, layer);
                self.mask_region(graph, layer, shapes, mask)
            }
            Action::DeleteRegionData { graph, layer, shape } => self.delete_region_data(graph, layer, vec![shape]),
            Action::DeleteAllRegionsData { graph, layer } => {
                let shapes = argos_plot::region::region_shapes(self.doc.project(), graph, layer);
                self.delete_region_data(graph, layer, shapes)
            }
            Action::ExtractContourLines { graph, layer } => self.extract_contour_lines(graph, layer),
            Action::MultiPeakFit { graph, y, layer } => {
                let graph = match graph {
                    Some(g) => Some(g),
                    // From a worksheet: a line graph of the column first, as Origin makes one.
                    None => self
                        .doc
                        .edit("Plot", |p| p.plot_columns(argos_core::template::Template::Line, &[y]))
                        .map_err(|e| self.warn(e.to_string()))
                        .ok(),
                };
                if let Some(graph) = graph {
                    self.multi_peak = MultiPeakDialog::new(self.doc.project(), graph, y, layer);
                    if self.multi_peak.is_none() {
                        self.warn("The graph has no plot of that column");
                    }
                }
            }
            Action::IntegrateRangesPick { graph, y, layer } => {
                self.range_pick = RangePickDialog::new(self.doc.project(), graph, y, layer);
                if self.range_pick.is_none() {
                    self.warn("The graph has no plot of that column");
                } else {
                    self.graphs.entry(graph).or_default().reader = true;
                    self.focus(graph);
                }
            }
            Action::CvChargePick { graph, y, layer } => {
                let rate = argos_core::analysis::CvChargeSpec::default().scan_rate;
                self.cv_pick = CvPickDialog::new(self.doc.project(), graph, y, layer, rate);
                if self.cv_pick.is_none() {
                    self.warn("The graph has no plot of that column");
                } else {
                    self.graphs.entry(graph).or_default().reader = true;
                    self.focus(graph);
                }
            }
            Action::SubtractLinePick { graph, y, layer } => {
                self.subtract_pick = SubtractPickDialog::new(self.doc.project(), graph, y, layer);
                if self.subtract_pick.is_none() {
                    self.warn("The graph has no plot of that column");
                } else {
                    self.graphs.entry(graph).or_default().reader = true;
                    self.focus(graph);
                }
            }
            Action::Reshape { book, columns, kind } => {
                self.reshape = ReshapeDialog::new(&self.doc, book, kind, columns);
            }
            Action::AppendSheets { book } => self.append = AppendSheetsDialog::new(&self.doc, book),
            Action::SortByLabel(book) => self.sort = Some(SortDialog::by_label(book)),
            Action::ClearWorksheet(book) => {
                if let Some(sheet) = self.doc.project().workbook(book).map(|b| b.active_sheet) {
                    let mut n = 0;
                    self.doc.apply("Clear worksheet", |p| n = p.clear_sheet(book, sheet));
                    let columns = self.doc.project().workbook(book).map_or(0, |b| b.sheets[sheet].columns.len());
                    if n < columns {
                        self.warn(format!("{} calculated column(s) were left alone; {n} cleared", columns - n));
                    } else {
                        self.say(format!("Cleared {n} column(s); Edit > Undo brings the values back"));
                    }
                }
            }
            Action::ReverseColumns(columns) => {
                let mut locked = 0;
                self.doc.apply("Reverse order", |p| locked = p.reverse_columns(&columns));
                if locked > 0 {
                    self.warn(format!("{locked} column(s) calculated from a formula were left alone"));
                }
            }
            Action::AddErrorBars { graph, layer } => self.add_error_bars(graph, layer),
            Action::Trendline { graph, layer, plot, edit } => {
                self.trendline = TrendlineDialog::new(&self.doc, graph, layer, plot, edit);
            }
            Action::EditTrendline { graph, layer, plot, trendline, revision } => {
                if self.doc.revision() == revision {
                    self.trendline = TrendlineDialog::edit_at(&self.doc, graph, layer, plot, trendline);
                }
            }
            Action::Refresh(active) => self.refresh(active),
            Action::RowFilterDialog { book, column } => {
                self.row_filter = RowFilterDialog::new(&self.doc, book, column);
            }
            Action::MaskColor => self.doc.apply("Change mask color", |p| p.cycle_mask_color()),
            Action::ToggleMasking => {
                self.doc.apply("Disable or enable masking", |p| {
                    let now = p.masking_disabled();
                    p.set_masking_disabled(!now);
                });
            }
            Action::ToggleHideMasked => {
                self.doc.apply("Hide or show masked points", |p| p.hide_masked = !p.hide_masked);
            }
            Action::MaskByConditionDialog { book, columns } => {
                self.mask_condition = MaskConditionDialog::new(&self.doc, book, columns);
            }
            Action::ToggleRowFilter(book) => {
                let sheet = self.doc.project().workbook(book).map(|b| b.active_sheet);
                let has = sheet.is_some_and(|s| {
                    self.doc.project().workbook(book).and_then(|b| b.sheets.get(s)).is_some_and(|s| s.filter.is_some())
                });
                if has {
                    self.doc.apply("Enable or disable filter", |p| {
                        if let Some(f) = p.workbook_mut(book).and_then(|b| b.sheet_mut().filter.as_mut()) {
                            f.enabled = !f.enabled;
                        }
                    });
                } else {
                    self.warn("This sheet has no filter: use Add or Remove Filter first");
                }
            }
            Action::CondFormatDialog { book, kind } => {
                let range = self.cond_range(book);
                match range {
                    Ok(range) => self.cond_format = CondFormatDialog::new(&self.doc, book, kind, range),
                    Err(why) => self.warn(why),
                }
            }
            Action::WorksheetFontsDialog(book) => {
                self.worksheet_fonts = WorksheetFontsDialog::new(&self.doc, book, self.books.get(&book));
            }
            Action::UpdateWorksheetViewport { book, sheet, minimum_rows, fitted } => {
                // The grid retries after Properties closes, keeping its draft on the same revision.
                if self.worksheet_fonts.is_some() {
                    return;
                }
                let Some(worksheet) = self
                    .doc
                    .project()
                    .workbook(book)
                    .filter(|workbook| workbook.active_sheet == sheet)
                    .and_then(|workbook| workbook.sheets.get(sheet))
                else {
                    return;
                };
                let grow = worksheet.view.automatic_rows() && minimum_rows > grid::shown_rows(worksheet);
                let fitted = fitted.filter(|_| worksheet.view.fit_sheet_to_window);
                if grow || fitted.is_some() {
                    self.doc.adjust_view(|project| {
                        let worksheet = &mut project.workbook_mut(book).unwrap().sheets[sheet];
                        if grow {
                            worksheet.view.allocated_rows = Some(minimum_rows);
                            worksheet.view.auto_add_rows = Some(true);
                        }
                        if let Some(cells) = fitted {
                            worksheet.view.fitted_cells = cells;
                            if cells.column_width().is_some() {
                                for column in worksheet.columns.iter_mut().filter(|column| !column.hidden) {
                                    column.width = None;
                                }
                            }
                        }
                    });
                    ctx.request_repaint();
                }
            }
            Action::SetRowSizes { book, sheet, sizes, font_sizes, label } => {
                self.set_row_sizes(book, sheet, sizes, font_sizes, label);
            }
            Action::FormatCellsDialog(book) => match self.format_target(book) {
                Ok(target) => self.cell_format = CellFormatDialog::new(&self.doc, book, target),
                Err(why) => self.warn(why),
            },
            Action::NoteDialog(book) => match self.note_cell(book) {
                Ok((column, row)) => self.cell_note = CellNoteDialog::new(&self.doc, book, column, row),
                Err(why) => self.warn(why),
            },
            Action::DeleteNote(book) => match self.note_cell(book) {
                Ok((column, row)) => {
                    let has = self.doc.project().workbook(book).is_some_and(|b| b.sheet().note(column, row).is_some());
                    if has {
                        self.doc.apply("Delete note", |p| {
                            if let Some(b) = p.workbook_mut(book) {
                                b.sheet_mut().remove_note(column, row);
                            }
                        });
                    } else {
                        self.warn("The selected cell has no note");
                    }
                }
                Err(why) => self.warn(why),
            },
            Action::CondFormatManager(book) => self.cond_manager = CondManagerDialog::new(&self.doc, book),
            Action::RemoveCondFormat(book) => match self.cond_range(book) {
                Ok(range) => {
                    let has = self
                        .doc
                        .project()
                        .workbook(book)
                        .is_some_and(|b| b.sheet().cond_formats.iter().any(|r| r.range.intersects(&range)));
                    if has {
                        self.doc.apply("Remove conditional format", |p| {
                            if let Some(b) = p.workbook_mut(book) {
                                b.sheet_mut().cond_formats.retain(|r| !r.range.intersects(&range));
                            }
                        });
                    } else {
                        self.warn("No conditional format touches the selection");
                    }
                }
                Err(why) => self.warn(why),
            },
            Action::FreezePanes(book) => {
                let Some(sheet) = self.doc.project().workbook(book).map(|b| b.sheet()) else { return };
                let (next, label) = if sheet.frozen.is_none() {
                    match self.books.get(&book).map(|s| grid::freeze_counts(s, sheet)) {
                        Some(Ok(frozen)) => (frozen, "Freeze panes"),
                        Some(Err(why)) => {
                            self.warn(why);
                            return;
                        }
                        None => return,
                    }
                } else {
                    (argos_core::Frozen::default(), "Unfreeze panes")
                };
                self.doc.apply(label, |p| {
                    if let Some(b) = p.workbook_mut(book) {
                        b.sheet_mut().frozen = next;
                    }
                });
            }
            Action::ReapplyRowFilter(book) => {
                let sheet = self.doc.project().workbook(book).map(|b| b.active_sheet).unwrap_or(0);
                match self.doc.edit("Reapply filter", |p| p.reapply_row_filter(book, sheet)) {
                    Ok(()) => self.say("Filter applied again"),
                    Err(e) => self.warn(format!("Could not apply the filter: {e}")),
                }
            }
            Action::FilterRows(book) => {
                self.filter = FilterDialog::new(self.doc.project(), book);
            }
            Action::PlotSetup { graph, layer } => {
                let token = self.token();
                self.plot_setup =
                    Some(crate::dialogs::plot_setup::PlotSetupDialog::new(graph, layer, token, self.doc.project()));
                self.focus(graph);
            }
            Action::AddPlotToLayer { graph, layer, kind } => {
                let token = self.token();
                self.layer_contents =
                    Some(crate::dialogs::layer_contents::LayerContentsDialog::new(graph, layer, token).with_kind(kind));
                self.focus(graph);
                self.graphs.entry(graph).or_default().active_layer = layer;
            }
            Action::LayerContents { graph, layer } => {
                let token = self.token();
                self.layer_contents =
                    Some(crate::dialogs::layer_contents::LayerContentsDialog::new(graph, layer, token));
                self.focus(graph);
                self.graphs.entry(graph).or_default().active_layer = layer;
            }
            Action::FitPageToPrinter { graph } => self.fit_page_to_printer(graph),
            Action::FitPageToLayers { graph } => {
                self.fit_page = Some(crate::dialogs::fit_page::FitPageDialog::new(graph));
                self.focus(graph);
            }
            Action::LayerManagement { graph, layer } => {
                self.layer_management =
                    crate::dialogs::layer_management::LayerManagementDialog::new(self.doc.project(), graph, layer);
                if self.layer_management.is_some() {
                    self.focus(graph);
                } else {
                    self.warn("Layer Management needs a graph with layers");
                }
            }
            Action::Axis3d { graph, layer, dim } => self.open_axis3d(graph, layer, dim),
            Action::Rotate3d { graph, layer, azimuth, elevation } => {
                if crate::dialogs::axis3d::set_view(&mut self.doc, graph, layer, (azimuth, elevation)).is_ok() {
                    if let Some(d) = &mut self.axis3d {
                        d.turned_to(graph, layer, (azimuth, elevation));
                    }
                    self.say("Rotate 3D view");
                }
            }
            // The X and Y Axis windows of a 3D layer are the 3D Axis window (T164): the layer's own
            // axes are the hidden frame of the view.
            Action::GraphProperties { graph, layer, tab: tab @ (PropsTab::XAxis | PropsTab::YAxis), plot: None }
                if self
                    .doc
                    .project()
                    .graph(graph)
                    .and_then(|g| g.layers.get(layer))
                    .is_some_and(|l| l.coords.space3d().is_some()) =>
            {
                self.open_axis3d(graph, layer, if tab == PropsTab::XAxis { 0 } else { 1 });
            }
            Action::GraphProperties { graph, layer, tab, plot } => {
                let token = self.token();
                let mut dialog = GraphPropsDialog::new(graph, layer, tab, token);
                if let Some(plot) = plot {
                    dialog.select_plot(plot);
                }
                self.graph_props = Some(dialog);
                self.focus(graph);
                self.graphs.entry(graph).or_default().active_layer = layer;
            }
            Action::AddLayerDialog { graph, layer } => {
                self.add_layer_dialog = crate::dialogs::add_layer::AddLayerDialog::new(&self.doc, graph, layer);
                if self.add_layer_dialog.is_some() {
                    self.focus(graph);
                }
            }
            Action::GraphEdit { graph, op } => self.edit_graph(graph, op),
            Action::ActivateLayer { graph, layer } => {
                self.graphs.entry(graph).or_default().active_layer = layer;
            }
            Action::GraphTool { graph, tool } => {
                // Mark Data Range puts the markers on the active layer's first plot before its tool starts.
                if tool == GraphTool::Data(DataTool::MarkRange) {
                    let layer = self.graphs.get(&graph).map_or(0, |s| s.active_layer);
                    let op = crate::actions::MarkerOp::Mark { plot: 0 };
                    self.edit_graph(graph, GraphOp::DataMarkers { layer, op });
                }
                let state = self.graphs.entry(graph).or_default();
                state.reader = tool == GraphTool::Reader;
                state.reader_reports = state.reader;
                state.text_tool = tool == GraphTool::Text;
                state.slope_tool = tool == GraphTool::Slope;
                state.slope_first = None;
                state.zoom_in_tool = tool == GraphTool::ZoomIn;
                state.pan_tool = tool == GraphTool::Pan;
                state.scale.tool = match tool {
                    GraphTool::ScaleIn => Some(ScaleTool::In),
                    GraphTool::ScaleOut => Some(ScaleTool::Out),
                    _ => None,
                };
                state.shape_tool = match tool {
                    GraphTool::Draw(kind) => Some(kind),
                    _ => None,
                };
                state.data_tool = match tool {
                    GraphTool::Data(t) => Some(t),
                    _ => None,
                };
                // Any tool starts with masking; Unmask Range sets its own choice after this (MaskTool).
                state.set_mask_unmasking(false);
                state.reader_point = None;
                match tool {
                    GraphTool::Reader => {
                        self.data_info.start(self.doc.project(), graph, state.active_layer);
                        self.say("Data Reader: click a data point; Left and Right step through the rows; Esc ends")
                    }
                    GraphTool::Text => self.say("Text: click where the text goes; Esc ends"),
                    GraphTool::Slope => self.say("Slope: click near a data point; Esc cancels"),
                    GraphTool::Draw(kind) => {
                        self.say(format!("{}: drag on the graph (Shift constrains); Esc ends", kind.name()))
                    }
                    GraphTool::Data(tool) => self.say(crate::data_tools::hint(tool)),
                    GraphTool::ZoomIn => self.say("Zoom In: click the page where to zoom; Esc ends"),
                    GraphTool::Pan => self.say("Pan: drag the page to move the view; Esc ends"),
                    GraphTool::ScaleIn => self.say("Scale In: drag a rectangle to magnify the axes; Esc ends"),
                    GraphTool::ScaleOut => self.say("Scale Out: click to step back to the previous axes; Esc ends"),
                    GraphTool::Pointer | GraphTool::Rotate3d => {}
                }
            }
            Action::ReadDataInfo { graph, point } => self.data_info.select(graph, point),
            Action::ToggleDataInfo(graph) => {
                let layer = self.graphs.get(&graph).map_or(0, |state| state.active_layer);
                self.data_info.toggle(self.doc.project(), graph, layer);
            }
            Action::GraphView { graph, op } => {
                let state = self.graphs.entry(graph).or_default();
                match op {
                    ViewOp::ZoomOut => state.zoom_out(),
                    ViewOp::SetZoom(percent) => state.set_zoom_percent(percent),
                    ViewOp::WholePage => state.whole_page(),
                    ViewOp::ZoomAll => state.zoom_all(),
                }
                let percent = (state.zoom.factor * 100.0).round();
                self.say(format!("Zoom {percent}%"));
            }
            Action::ScaleIn { graph, layer, x, y } => {
                let state = &mut self.graphs.entry(graph).or_default().scale;
                if graph_scale::scale_in(&mut self.doc, state, graph, layer, x, y) {
                    self.say("Scale In");
                }
            }
            Action::ScaleOut { graph, layer } => {
                let state = &mut self.graphs.entry(graph).or_default().scale;
                if graph_scale::scale_out(&mut self.doc, state, graph, layer) {
                    self.say("Scale Out");
                } else {
                    self.say("Scale Out: no earlier scale to go back to");
                }
            }
            Action::SetViewMode { graph, mode } => {
                if self.doc.project().graph(graph).is_some() && self.doc.project().view_mode(graph) != mode {
                    self.doc.adjust_view(|p| p.set_view_mode(graph, mode));
                }
            }
            Action::SetShowElements { graph, labels, data } => {
                let what = if labels.is_some() { "Show Labels" } else { "Show Data" };
                self.doc.apply(what, |p| {
                    if let Some(g) = p.graph_mut(graph) {
                        for l in &mut g.layers {
                            if let Some(on) = labels {
                                l.display.show_labels = on;
                            }
                            if let Some(on) = data {
                                l.display.show_data = on;
                            }
                        }
                    }
                });
            }
            Action::SetPageSwitch { graph, switch, on } => {
                use crate::actions::PageSwitch;
                let label = match switch {
                    PageSwitch::ActivateByIconOnly => "Set Active Layer By Layer Icon Only",
                    PageSwitch::IconDoubleClickPlotSetup => "Double click to open Plot Setup",
                    PageSwitch::ActiveLayerIndicator => "Show Active Layer Indicator",
                    PageSwitch::AxisLayerIcons => "Show Axis Layer Icons",
                    PageSwitch::ObjectGrid => "Show Object Grid",
                    PageSwitch::LayerGrid => "Show Layer Grid",
                    PageSwitch::SnapObjects => "Snap Objects to Grid",
                    PageSwitch::SnapLayers => "Snap Layers to Grid",
                    PageSwitch::MasterItemsOnScreen => "Show Master Items on Screen",
                };
                self.doc.apply(label, |p| {
                    if let Some(g) = p.graph_mut(graph) {
                        match switch {
                            PageSwitch::ActivateByIconOnly => g.page.style.activate_by_icon_only = on,
                            PageSwitch::IconDoubleClickPlotSetup => g.page.style.icon_double_click_plot_setup = on,
                            PageSwitch::ActiveLayerIndicator => g.page.style.active_layer_indicator = on,
                            PageSwitch::AxisLayerIcons => g.page.style.axis_layer_icons = on,
                            PageSwitch::ObjectGrid => {
                                g.page.style.grid = if on { PageGrid::Object } else { PageGrid::Off }
                            }
                            PageSwitch::LayerGrid => {
                                g.page.style.grid = if on { PageGrid::Layer } else { PageGrid::Off }
                            }
                            PageSwitch::SnapObjects => g.page.style.snap_objects = on,
                            PageSwitch::SnapLayers => g.page.style.snap_layers = on,
                            PageSwitch::MasterItemsOnScreen => g.page.style.master_items_on_screen = on,
                        }
                    }
                });
            }
            Action::SetLockPosition { graph, position } => {
                if self.doc.project().graph(graph).is_some_and(|g| g.page.style.lock_position != position) {
                    self.doc.apply("Lock position", |p| {
                        if let Some(g) = p.graph_mut(graph) {
                            g.page.style.lock_position = position;
                        }
                    });
                }
            }
            Action::SetLayerIcons { graph, on } => {
                self.doc.apply("Show Layer Icons", |p| {
                    if let Some(g) = p.graph_mut(graph) {
                        g.page.style.layer_icons = on;
                    }
                });
            }
            Action::SetLayerFrame { graph, layer, on } => {
                self.doc.apply("Show Frame", |p| {
                    if let Some(layer) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer))
                        && layer.coords.is_cartesian()
                    {
                        layer.display.show_frame = on;
                    }
                });
            }
            Action::FullScreen(graph) if self.full_screen.is_none() => {
                self.full_screen = Some(crate::view_modes::FullScreen::new(graph, !self.full_screen_reminder_off));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
            }
            Action::FullScreen(_) => {}
            Action::SlideShow(columns) if self.full_screen.is_none() => {
                let graphs = crate::view_modes::dependent_graphs(self.doc.project(), &columns);
                if graphs.is_empty() {
                    self.warn("No graph plots the selected column");
                } else {
                    self.full_screen = Some(crate::view_modes::FullScreen::slide_show(graphs));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                }
            }
            Action::SlideShow(_) => {}
            Action::AddFavorite(id) => {
                if self.doc.project().favorites.contains(&id) {
                    self.say("The window is in Favorites already".to_string());
                } else {
                    let _ = self.doc.edit("Add shortcut to Favorites", |p| Ok::<_, String>(p.add_favorite(id)));
                }
            }
            Action::AuditLog => self.audit_log = true,
            Action::SampleProjects => {
                self.sample_projects.get_or_insert_with(Default::default);
            }
            Action::OpenSample(name) => {
                self.pending_sample = Some(name);
                if self.doc.dirty {
                    self.pending = Some(Pending::Sample);
                } else {
                    self.do_pending(Pending::Sample, ctx);
                }
            }
            Action::FitBuilder => {
                self.fit_builder.get_or_insert_with(Default::default);
            }
            Action::RemoveFavorite(id) => {
                let _ = self.doc.edit("Remove from Favorites", |p| Ok::<_, String>(p.remove_favorite(id)));
            }
            Action::DataEdit(edit) => self.data_edit(edit),
            Action::MaskTool { graph, unmask } => {
                self.apply(Action::GraphTool { graph, tool: GraphTool::Data(DataTool::Mask) }, ctx);
                self.graphs.entry(graph).or_default().set_mask_unmasking(unmask);
            }
            Action::SwapPlotMask(column) => match self.doc.swap_plot_mask(column) {
                Ok(report) => self.say(format!("{} cell(s) changed", report.changed)),
                Err(e) => self.warn(e.to_string()),
            },
            Action::AddText { graph, layer, at } => {
                let state = self.graphs.entry(graph).or_default();
                state.text_tool = false;
                let layer = layer.unwrap_or(state.active_layer);
                self.text_dialog = TextDialog::new_label(&self.doc, graph, layer, at.unwrap_or((0.5, 0.5)));
            }
            Action::EditText { graph, layer, label } => {
                // A table (T136) is edited cell by cell.
                let table = self
                    .doc
                    .project()
                    .graph(graph)
                    .and_then(|g| g.layers.get(layer))
                    .and_then(|l| l.labels.get(label))
                    .filter(|l| l.table)
                    .map(|l| l.cells());
                match table {
                    Some(cells) => {
                        let target = TableTarget::Graph { graph, layer, label: Some(label) };
                        self.table_editor = Some(TableEditor::edit(target, cells));
                    }
                    None => self.text_dialog = TextDialog::edit(&self.doc, graph, layer, label),
                }
            }
            Action::NewTable { graph, layer } => {
                self.table_editor = Some(TableEditor::new_table(TableTarget::Graph { graph, layer, label: None }));
            }
            Action::EditTitle { graph, layer, vertical } => {
                self.text_dialog = TextDialog::axis_title(&self.doc, graph, layer, vertical);
            }
            Action::EditLegendText { graph, layer } => {
                self.text_dialog = TextDialog::legend(&self.doc, graph, layer);
            }
            Action::AddLegendTitle { graph, layer } => {
                self.text_dialog = TextDialog::legend_title(&self.doc, graph, layer);
            }
            Action::AddShape { graph, layer, shape } => {
                self.doc.apply("Add drawn object", |p| {
                    if let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) {
                        l.shapes.push(shape);
                    }
                });
            }
            Action::ArrangeObjects { graph, op } => {
                let changes = self
                    .graphs
                    .get(&graph)
                    .and_then(|s| s.arrange_members(self.doc.project(), graph))
                    .map(|(reference, others)| crate::obj_align::plan(op, &reference, &others));
                match changes {
                    None => self.say("Select two or more drawn objects or text labels first (Shift+click adds one)"),
                    Some(c) if c.is_empty() => self.say("The objects already match"),
                    Some(c) => self.doc.apply(op.undo_label(), |p| crate::obj_align::apply(p, graph, &c)),
                }
            }
            Action::GroupObjects { graph, ungroup } => {
                let selection = self.graphs.get(&graph).map(|s| s.multi_selection()).unwrap_or_default();
                let Some(g) = self.doc.project().graph(graph) else { return };
                if ungroup && crate::obj_align::can_ungroup(g, &selection) {
                    self.doc.apply("Ungroup objects", |p| crate::obj_align::ungroup(p, graph, &selection));
                } else if !ungroup && crate::obj_align::can_group(g, &selection) {
                    self.doc.apply("Group objects", |p| crate::obj_align::group(p, graph, &selection));
                }
            }
            Action::MoveObjects { graph, changes } => {
                self.doc.apply("Move objects", |p| crate::obj_align::apply(p, graph, &changes));
            }
            Action::DuplicateObjects { graph, changes } => {
                let shapes = self.shape_dialog_shapes();
                let made = self.doc.apply("Copy objects", |p| crate::obj_align::duplicate(p, graph, &changes));
                self.close_shape_dialog_if_changed(shapes);
                // The copies are the selection, so that a second Ctrl+drag copies them again.
                if let Some(state) = self.graphs.get_mut(&graph)
                    && !made.is_empty()
                {
                    crate::graph_view::GraphUi::select_all(&mut state.selected, &mut state.also, made);
                }
            }
            Action::MoveShape { graph, layer, shape, dx, dy } => {
                self.doc.apply("Move drawn object", |p| {
                    if let Some(s) =
                        p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)).and_then(|l| l.shapes.get_mut(shape))
                    {
                        s.translate(dx, dy);
                    }
                });
            }
            Action::AddSlope { graph, layer, slope } => {
                self.doc.apply("Add slope annotation", |p| {
                    if let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) {
                        l.slopes.push(slope);
                    }
                });
                self.say("Slope annotation added");
            }
            Action::EditSlope { graph, layer, slope } => {
                self.slope_dialog = SlopeDialog::edit(&self.doc, graph, layer, slope);
            }
            Action::AddStraightLine { graph, layer } => {
                self.straight_line_dialog = StraightLineDialog::new_line(&self.doc, graph, layer);
            }
            Action::EditStraightLine { graph, layer, line } => {
                self.straight_line_dialog = StraightLineDialog::edit(&self.doc, graph, layer, line);
            }
            Action::ScaleProperties { graph, layer, scale } => {
                self.color_scale_control = ColorScaleControl::edit(&self.doc, graph, layer, scale);
                if self.color_scale_control.is_none() {
                    let tab = crate::dialogs::graph_props::PropsTab::Plots;
                    self.apply(Action::GraphProperties { graph, layer, tab, plot: None }, ctx);
                }
            }
            Action::EditScaleTitle { graph, layer, scale } => {
                self.scale_title_dialog = ScaleTitleDialog::edit(&self.doc, graph, layer, scale);
            }
            Action::MoveStraightLine { graph, layer, line, revision, value } => {
                if self.doc.revision() == revision && value.is_finite() {
                    self.doc.apply("Move straight line", |p| {
                        if let Some(s) = p
                            .graph_mut(graph)
                            .and_then(|g| g.layers.get_mut(layer))
                            .and_then(|l| l.straight_lines.get_mut(line))
                            && s.selectable
                            && s.movable
                        {
                            s.value = value;
                        }
                    });
                }
            }
            Action::PlaceLayer { graph, layer, revision, frame, resize } => {
                if self.doc.revision() == revision {
                    let label = if resize { "Resize layer" } else { "Move layer" };
                    let done = self.doc.edit(label, |p| match p.graph_mut(graph) {
                        Some(g) => g.place_layer(layer, frame).map_err(|e| e.to_string()),
                        None => Err("The graph is gone".to_string()),
                    });
                    if let Err(e) = done {
                        self.warn(e);
                    }
                }
            }
            Action::MoveLayerScale { graph, layer, scale, revision, position } => {
                if self.doc.revision() == revision && position.0.is_finite() && position.1.is_finite() {
                    self.doc.apply("Move scale", |p| {
                        if let Some(scale) = p
                            .graph_mut(graph)
                            .and_then(|g| g.layers.get_mut(layer))
                            .and_then(|l| l.scales.get_mut(scale))
                        {
                            scale.position = Some(position);
                        }
                    });
                }
            }
            Action::Hint(text) => self.say(text),
            Action::ResizeShape { graph, layer, shape, before, after } => {
                let dialogs = self.shape_dialog_shapes();
                self.doc.apply("Resize drawn object", |p| {
                    if let Some(s) =
                        p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)).and_then(|l| l.shapes.get_mut(shape))
                        && *s == before
                    {
                        *s = after;
                    }
                });
                self.close_shape_dialog_if_changed(dialogs);
            }
            Action::EditShape { graph, layer, shape } => {
                self.shape_dialog = ShapeDialog::edit(&self.doc, graph, layer, shape);
            }
            Action::MoveLabel { graph, layer, label, x, y } => {
                self.doc.apply("Move text", |p| {
                    if let Some(l) =
                        p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)).and_then(|l| l.labels.get_mut(label))
                    {
                        l.x = x;
                        l.y = y;
                    }
                });
            }
            Action::MoveAxisTitle { graph, layer, y, dx, dy } => {
                self.doc.apply("Move axis title", |p| {
                    if let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) {
                        let axis = if y { &mut l.y_axis } else { &mut l.x_axis };
                        axis.title_offset_pt = (axis.title_offset_pt.0 + dx, axis.title_offset_pt.1 + dy);
                    }
                });
            }
            Action::MoveLegend { graph, layer, position } => {
                self.doc.apply("Move legend", |p| {
                    if let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) {
                        l.legend.position = position;
                    }
                });
            }
            Action::CopyPage(id) if self.doc.project().layout(id).is_some() => self.copy_layout_page(id, ctx),
            Action::CopyPage(graph) => self.copy_page(graph, ctx),
            Action::CopyGraphFormat { graph, part } => {
                if crate::format_clip_ui::copy_graph(&self.doc, graph, part) {
                    self.say("Format copied");
                }
            }
            Action::EditCopyFormat { graph, part } => {
                use argos_core::format_clip::{AxisPart, GraphPart};
                let axis = crate::format_clip_ui::selected_axis(self.graphs.get(&graph).and_then(|s| s.selected));
                if let Some((layer, y)) = axis {
                    // Origin copies an axis format here; only the parts an axis holds are measured.
                    let part = match part {
                        GraphPart::All => Some(AxisPart::All),
                        GraphPart::AllStyle => Some(AxisPart::Styles),
                        GraphPart::Scales => Some(AxisPart::Scales),
                        _ => None,
                    };
                    if let Some(part) = part {
                        self.apply(Action::CopyAxisFormat { graph, layer, y, part }, ctx);
                    }
                } else {
                    self.apply(Action::CopyGraphFormat { graph, part }, ctx);
                }
            }
            Action::CopyAxisFormat { graph, layer, y, part } => {
                if crate::format_clip_ui::copy_axis(&self.doc, graph, layer, y, part) {
                    self.say("Format copied");
                }
            }
            Action::PasteGraphFormat { graph } => {
                // Every group the clipboard holds (a Page Background copy holds only the page colour).
                crate::format_clip_ui::paste_graph(&mut self.doc, graph, argos_core::format_clip::EVERY_GROUP);
            }
            Action::PasteAxesFormat { graph, targets, part } => {
                crate::format_clip_ui::paste_axes(&mut self.doc, graph, targets, part);
            }
            Action::PasteAxisFormat { graph, layer, y, part } => {
                crate::format_clip_ui::paste_axis(&mut self.doc, graph, layer, y, part);
            }
            Action::CopyLegendStyles { graph, layer } => {
                if crate::format_clip_ui::copy_legend_styles(&self.doc, graph, layer) {
                    self.say("Format copied");
                }
            }
            Action::CopyLegendFormat { graph, layer, part } => {
                if crate::format_clip_ui::copy_legend(&self.doc, graph, layer, part) {
                    self.say("Format copied");
                }
            }
            Action::PasteLegendFormat { graph, layer, part } => {
                crate::format_clip_ui::paste_legend(&mut self.doc, graph, layer, part);
            }
            Action::PasteLegendAxis { graph, layer, y, kind } => {
                crate::format_clip_ui::paste_legend_onto_axis(&mut self.doc, graph, layer, y, kind);
            }
            Action::PasteLegendOntoPage { graph, kind } => {
                crate::format_clip_ui::paste_legend_onto_page(&mut self.doc, graph, kind);
            }
            Action::PastePlotFormat { graph, layer, plot, kind } => {
                crate::format_clip_ui::paste_onto_plot(&mut self.doc, graph, layer, plot, kind);
            }
            Action::CopyPlotFormat { graph, layer, plot } => {
                if crate::format_clip_ui::copy_plot(&self.doc, graph, layer, plot) {
                    self.say("Format copied");
                }
            }
            Action::PastePlotPart { graph, at, part } => {
                crate::format_clip_ui::paste_plot(&mut self.doc, graph, at, part);
            }
            Action::PasteAllLegends { graph, part } => {
                crate::format_clip_ui::paste_all_legends(&mut self.doc, graph, part);
            }
            Action::PasteFormatDialog { graph } => {
                self.apply_formats = Some(crate::format_clip_ui::ApplyFormats::new(graph));
            }
            Action::StartIntegrate { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::Integrate),
            Action::StartRiseTime { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::RiseTime),
            Action::StartIntersect { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::Intersect),
            Action::StartQuickPeaks { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::QuickPeaks),
            Action::StartSigmoid { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::Sigmoid),
            Action::StartFft { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::Fft),
            Action::StartStatisticsGadget { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::Statistics),
            Action::StartQuickFit { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::QuickFit),
            Action::StartDifferentiate { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::Differentiate),
            Action::StartInterpolate { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::Interpolate),
            Action::StartCluster { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::Cluster),
            Action::StartIntegrate2d { graph } => self.start_gadget(graph, crate::gadget::GadgetKind::Integrate2d),
            Action::StartVerticalCursor { graph } => {
                self.start_gadget(graph, crate::gadget::GadgetKind::VerticalCursor)
            }
            Action::Gadget { graph, op } => self.gadget(graph, op),
            Action::ExportGraph(graph) => {
                self.export = Some(self.export_dialog(graph, self.folder()));
            }
            Action::SendGraphsToPowerPoint(graph) => {
                let p = self.doc.project();
                let name = p.graph(graph).map(|g| g.name.clone()).unwrap_or_default();
                let all = p.graphs().map(|g| g.id).collect();
                self.send_ppt = Some(crate::dialogs::send_ppt::SendPptDialog::new((graph, name), all));
            }
            Action::SendFolderGraphsToPowerPoint(path) => {
                let p = self.doc.project();
                let graphs: Vec<WindowId> =
                    explorer::windows_in(p, &path).into_iter().filter(|id| p.graph(*id).is_some()).collect();
                // A folder that has no graph (or that is gone) opens nothing.
                if !graphs.is_empty() {
                    let name = if path.is_empty() {
                        explorer::root_label(p, &project_name_of(self.path.as_deref()))
                    } else {
                        explorer::folder_at(&p.root, &path).map(|f| f.name.clone()).unwrap_or_default()
                    };
                    let all = p.graphs().map(|g| g.id).collect();
                    self.send_ppt = Some(crate::dialogs::send_ppt::SendPptDialog::for_folder(&name, graphs, all));
                }
            }
            Action::WriteGraphDocument { graphs, path } => {
                // 300 dpi pictures, as Export Graphs' default resolution.
                let project = self.doc.project();
                let pictures = graphs
                    .iter()
                    .map(|&g| {
                        let png = argos_plot::render_png(project, g, 300.0).map_err(|e| e.to_string())?;
                        let name = project.graph(g).map(|g| g.name.clone()).unwrap_or_default();
                        Ok((png, name))
                    })
                    .collect::<Result<Vec<_>, String>>();
                let word = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("docx"));
                let written = pictures
                    .and_then(|p| {
                        if word {
                            let p: Vec<_> =
                                p.into_iter().map(|(png, name)| argos_io::docx::DocxPicture { png, name }).collect();
                            let page = argos_io::docx::DocxPage::from_setup(&project.page_setup);
                            argos_io::docx::docx_bytes(&p, &page)
                        } else {
                            let p: Vec<_> =
                                p.into_iter().map(|(png, name)| argos_io::pptx::PptxSlide { png, name }).collect();
                            argos_io::pptx::pptx_bytes(&p)
                        }
                    })
                    .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()));
                match written {
                    Ok(()) => {
                        let n = graphs.len();
                        let s = if n == 1 { "" } else { "s" };
                        self.say(format!("Sent {n} graph{s} to {}", path.display()));
                    }
                    Err(e) => self.warn(format!("Could not write {}: {e}", path.display())),
                }
            }
            Action::ExportProjectGraphs(what) => {
                use crate::dialogs::export::ExportFormat;
                use crate::menus::ProjectGraphsExport;
                // The graph that was active last starts the window (it names the first file), else the first.
                let graphs: Vec<WindowId> = self.doc.project().graphs().map(|g| g.id).collect();
                let Some(&first) = graphs.first() else {
                    self.warn("The project has no graph to export");
                    return;
                };
                let start = self.workspace.recent_order(&graphs).into_iter().next().unwrap_or(first);
                let (format, multipage) = match what {
                    ProjectGraphsExport::Graphs | ProjectGraphsExport::Image => (ExportFormat::Png, false),
                    ProjectGraphsExport::MultiPagePdf => (ExportFormat::Pdf, true),
                };
                self.export = Some(self.export_dialog(start, self.folder()).for_all_graphs(format, multipage));
            }
            Action::ExportData(book) => self.export_data(book),
            Action::ExportExcel(book) => {
                if let Some(b) = self.doc.project().workbook(book) {
                    self.export_excel = Some(ExcelExportDialog::new(book, b.sheets.len(), self.folder()));
                }
            }
            Action::Print(graph) => self.print_graph(graph),
            Action::PrintPreview(graph) => self.print_preview = Some(PrintPreview::new(graph)),
            Action::PageSetup(kind) => {
                self.page_setup = Some(PageSetupDialog::new(self.doc.project().page_setup, kind))
            }
            Action::Focus(id) => self.focus(id),
            Action::OpenSwitcher => self.open_switcher(ctx, false, true),
            Action::HideWindow(id) => self.workspace.hide(id),
            Action::AppendProject(path) => {
                let path = path.or_else(|| {
                    let mut chooser = crate::file_dialog::FileDialog::new().set_title("Append project").add_filter(
                        "Projects and window files",
                        &[
                            project_file::EXTENSION,
                            "opj",
                            "opju",
                            WindowFileKind::Book.extension(),
                            WindowFileKind::Graph.extension(),
                        ],
                    );
                    if let Some(dir) = self.folder() {
                        chooser = chooser.set_directory(dir);
                    }
                    chooser.pick_file()
                });
                if let Some(path) = path {
                    self.append_project_file(&path);
                }
            }
            Action::SaveWindowAs(id) => self.save_window_as(id),
            Action::SaveTemplateAs(window) => {
                use argos_io::user_templates::TemplateKind;
                let project = self.doc.project();
                let (kind, name, existing) = if let Some(b) = project.workbook(window) {
                    (TemplateKind::Workbook, b.name.clone(), &self.user_book_templates)
                } else if let Some(g) = project.graph(window) {
                    (TemplateKind::Graph, g.name.clone(), &self.user_templates)
                } else {
                    return;
                };
                self.template_prompt = Some(crate::dialogs::user_templates::SaveTemplatePrompt::new(
                    window,
                    kind,
                    &name,
                    existing.clone(),
                ));
            }
            Action::SaveAnalysisTemplateAs(book) => {
                let Some(name) = self.doc.project().workbook(book).map(|b| b.name.clone()) else { return };
                self.template_prompt = Some(crate::dialogs::user_templates::SaveTemplatePrompt::analysis(
                    book,
                    &name,
                    self.user_book_templates.clone(),
                ));
            }
            Action::BatchPeaks { book, columns } => self.open_batch_peaks(book, columns),
            Action::BatchProcessing => {
                // T233: each template's sheet names, for the Summary Sheet list.
                let dir = self.startup.templates_dir.clone();
                let templates = self
                    .user_book_templates
                    .iter()
                    .map(|name| {
                        let sheets = dir
                            .as_deref()
                            .and_then(|d| argos_io::user_templates::load_book(d, name).ok())
                            .map(|t| t.book.sheets.iter().map(|s| s.name.clone()).collect())
                            .unwrap_or_default();
                        (name.clone(), sheets)
                    })
                    .collect();
                let mut dialog = crate::dialogs::batch_process::BatchDialog::new(templates);
                // T583: the Notes windows whose report can be written for each file.
                dialog.set_reports(
                    self.doc
                        .project()
                        .notes()
                        .map(|n| (n.id, n.title(), argos_core::report::first_book(&n.text).unwrap_or_default()))
                        .collect(),
                );
                self.batch = Some(dialog);
            }
            Action::ManageTemplates => {
                self.template_manager = Some(crate::dialogs::user_templates::TemplateManager::new(
                    self.user_templates.clone(),
                    self.user_book_templates.clone(),
                ));
            }
            Action::PlotUserTemplate { book, columns, name } => self.plot_user_template(book, columns, &name),
            Action::FillPattern { kind, columns } => {
                let rows = columns
                    .first()
                    .and_then(|c| self.doc.project().locate(*c))
                    .map_or(0, |(_, sheet, _)| sheet.row_count());
                self.fill_pattern = Some(crate::dialogs::fill_pattern::FillPatternDialog::new(kind, columns, rows));
            }
            Action::CopyShape { graph, layer, shape, cut } => {
                if self.among_several_selected(graph, layer, argos_plot::scene::ObjectKind::Shape(shape)) {
                    self.apply(Action::CopyObjects { graph, cut }, ctx);
                } else {
                    let copied =
                        self.doc.project().graph(graph).is_some_and(|g| crate::shape_clip::copy(g, layer, shape));
                    if copied && cut {
                        self.edit_graph(graph, crate::actions::GraphOp::DeleteShape { layer, shape });
                    }
                }
            }
            Action::CopyObjects { graph, cut } => {
                let selection = self.graphs.get(&graph).map(|s| s.multi_selection()).unwrap_or_default();
                let copied =
                    self.doc.project().graph(graph).is_some_and(|g| crate::shape_clip::copy_all(g, &selection));
                if copied && cut {
                    let shapes = self.shape_dialog_shapes();
                    self.doc.apply("Cut objects", |p| {
                        if let Some(g) = p.graph_mut(graph) {
                            crate::shape_clip::remove_all(g, &selection);
                        }
                    });
                    self.close_shape_dialog_if_changed(shapes);
                    if let Some(state) = self.graphs.get_mut(&graph) {
                        state.selected = None;
                        state.also.clear();
                    }
                }
            }
            Action::ObjectProperties { graph } => {
                if let Some((layer, kind)) = self.graphs.get(&graph).and_then(|s| s.selected) {
                    self.apply(graph_view::properties_of(graph, layer, kind), ctx);
                }
            }
            Action::GraphClipboard { graph, op } => {
                use crate::menus::GraphClip;
                use argos_plot::scene::ObjectKind as K;
                let Some(state) = self.graphs.get_mut(&graph) else { return };
                match op {
                    GraphClip::Cut | GraphClip::Copy => {
                        let cut = op == GraphClip::Cut;
                        let several = state.multi_selection().len() > 1;
                        let next = match state.selected {
                            _ if several => Some(Action::CopyObjects { graph, cut }),
                            Some((layer, K::Shape(shape))) => Some(Action::CopyShape { graph, layer, shape, cut }),
                            Some((layer, K::Label(label))) => Some(Action::CopyLabel { graph, layer, label, cut }),
                            Some((layer, K::Legend)) => Some(Action::CopyLegend { graph, layer, cut }),
                            Some((layer, K::XTitle)) => Some(Action::CopyTitle { graph, layer, y: false, cut }),
                            Some((layer, K::YTitle)) => Some(Action::CopyTitle { graph, layer, y: true, cut }),
                            _ => None,
                        };
                        // A group of objects is cleared by its own Cut, which reads the selection first.
                        if cut && !several && next.is_some() {
                            state.selected = None;
                        }
                        if let Some(next) = next {
                            self.apply(next, ctx);
                        }
                    }
                    GraphClip::Clear => {
                        if let Some(op) = state.delete_selected() {
                            self.edit_graph(graph, op);
                        }
                    }
                    GraphClip::Paste => {
                        let layer = state.active_layer;
                        if let Some(page) = self.graph_paste_point(graph, layer) {
                            self.apply(Action::PasteShape { graph, layer, page }, ctx);
                        }
                    }
                }
            }
            Action::CopyTitle { graph, layer, y, cut } => {
                let project = self.doc.project();
                let copied = argos_plot::axis_title(project, graph, layer, y).ok().is_some_and(|text| {
                    project.graph(graph).is_some_and(|g| crate::shape_clip::copy_title(g, layer, y, text))
                });
                if copied && cut {
                    self.edit_graph(graph, crate::actions::GraphOp::HideTitle { layer, y });
                }
            }
            Action::CopyLegend { graph, layer, cut } => {
                let project = self.doc.project();
                let copied = argos_plot::legend_text(project, graph, layer).ok().is_some_and(|text| {
                    project.graph(graph).is_some_and(|g| {
                        let text = g.layers[layer].legend.titled(&text);
                        crate::shape_clip::copy_legend(g, layer, text)
                    })
                });
                if copied && cut {
                    self.edit_graph(graph, crate::actions::GraphOp::HideLegend { layer });
                }
            }
            Action::CopyLabel { graph, layer, label, cut } => {
                if self.among_several_selected(graph, layer, argos_plot::scene::ObjectKind::Label(label)) {
                    self.apply(Action::CopyObjects { graph, cut }, ctx);
                } else {
                    let copied =
                        self.doc.project().graph(graph).is_some_and(|g| crate::shape_clip::copy_label(g, layer, label));
                    if copied && cut {
                        self.edit_graph(graph, crate::actions::GraphOp::DeleteLabel { layer, label });
                    }
                }
            }
            Action::PickGraphImage { graph, layer, page } => self.pick_graph_images(graph, layer, page, ctx),
            Action::InsertGraphImage { graph, layer, page, pictures } => {
                self.put_graph_pictures(graph, layer, page, pictures)
            }
            Action::PasteShape { graph, layer, page } => {
                use crate::shape_clip::Pasted;
                let pasted = self
                    .doc
                    .project()
                    .graph(graph)
                    .map(|g| crate::shape_clip::placed_all(g, layer, page))
                    .unwrap_or_default();
                if !pasted.is_empty() {
                    let what = match pasted.as_slice() {
                        [Pasted::Shape(_)] => "Paste drawn object",
                        [Pasted::Label(_)] => "Paste text",
                        _ => "Paste objects",
                    };
                    self.doc.apply(what, |p| {
                        if let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) {
                            for item in pasted {
                                match item {
                                    Pasted::Shape(s) => l.shapes.push(s),
                                    Pasted::Label(t) => l.labels.push(t),
                                }
                            }
                        }
                    });
                }
            }
            Action::QuickFill { kind, columns } => {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(1, |t| t.as_nanos() as u64);
                // T63: a selected cell range is filled on its rows only, as Origin 2016 does.
                let range = columns
                    .first()
                    .and_then(|c| self.doc.project().locate(*c))
                    .and_then(|(b, _, _)| self.books.get(&b.id))
                    .and_then(|s| s.cell_rows());
                let filled = self.doc.edit("Fill column", |p| {
                    let mut rows = 0;
                    for (k, c) in columns.iter().enumerate() {
                        let seed = seed.wrapping_add(k as u64);
                        rows = match &range {
                            Some(r) => p.fill_quick_rows(*c, kind, r.clone(), seed)?,
                            None => p.fill_quick(*c, kind, seed)?,
                        };
                    }
                    Ok::<usize, argos_core::fill_pattern::FillError>(rows)
                });
                match filled {
                    Ok(rows) => self.say(format!("{}: {} column(s), {rows} rows each", kind.label(), columns.len())),
                    Err(e) => self.logs.warn(e.to_string()),
                }
            }
            Action::SetSamplingInterval { columns } => {
                let current =
                    columns.first().and_then(|c| self.doc.project().column(*c)).and_then(|c| c.sampling.as_ref());
                let mut dialog = crate::dialogs::sampling::SamplingDialog::new(columns.clone(), current);
                dialog.from_x = columns.first().and_then(|c| sampling_from_x(self.doc.project(), *c));
                self.sampling = Some(dialog);
            }
            Action::ShowXColumn { columns } => {
                self.show_x = Some(crate::dialogs::sampling::ShowXDialog::new(columns));
            }
            Action::ReloadRecent => {
                self.recent.reload();
                ctx.request_repaint();
            }
            Action::OpenRecent(path, kind) => self.follow_recent(path, kind),
            Action::ImportRecent(path) => self.follow_recent(path, RecentKind::Imports),
            Action::ClearRecent(kind) => {
                let failed = match kind {
                    RecentKind::Projects => self.recent.clear_projects(),
                    RecentKind::Imports => self.recent.clear_imports(),
                    RecentKind::Books => self.recent.clear_books(),
                    RecentKind::Graphs => self.recent.clear_graphs(),
                };
                if let Some(why) = failed {
                    self.logs.warn(why);
                }
            }
            Action::UsedCommand { menu, cmd } => {
                let kind = self.menu_context().kind;
                if let Some(key) = crate::mru::key_of(crate::menus::bar(kind), menu, &cmd)
                    && let Some(why) = self.recent.push_command(&menu.list_name(), &key)
                {
                    self.logs.warn(why);
                }
            }
            Action::OpenRecentExport(entry) => self.open_recent_export(&entry),
            Action::ClearRecentExports => {
                if let Some(why) = self.recent.clear_exports() {
                    self.logs.warn(why);
                }
            }
            Action::DuplicateWindow(id) => {
                let mut new = None;
                self.doc.apply("Duplicate window", |p| new = p.duplicate_window(id));
                if let Some(new) = new {
                    self.focus(new);
                }
            }
            Action::MoveWindow { window, folder } => {
                if explorer::home(&self.doc.project().root, window) != folder
                    && explorer::folder_at(&self.doc.project().root, &folder).is_some()
                {
                    self.doc.apply("Move window", |p| {
                        explorer::unlist(&mut p.root, window);
                        if let Some(f) = explorer::folder_at_mut(&mut p.root, &folder) {
                            f.windows.push(window);
                        }
                    });
                }
            }
            Action::NewFolder(path) => {
                let mut made = None;
                self.doc.apply("New folder", |p| {
                    if let Some(f) = explorer::folder_at_mut(&mut p.root, &path) {
                        let name = (1..)
                            .map(|n| format!("Folder{n}"))
                            .find(|n| !f.folders.iter().any(|c| c.name.eq_ignore_ascii_case(n)))
                            .expect("the name sequence is unbounded");
                        f.folders.push(Folder { name, ..Folder::default() });
                        made = Some(f.folders.len() - 1);
                    }
                });
                if let Some(i) = made {
                    let mut selected = path;
                    selected.push(i);
                    self.panels.explorer.folder = selected;
                }
            }
            Action::RenameFolder(path) => {
                if let Some(f) = explorer::folder_at(&self.doc.project().root, &path).filter(|_| !path.is_empty()) {
                    self.rename = Some(RenameDialog {
                        window: WindowId(0),
                        long_name: f.name.clone(),
                        short_name: String::new(),
                        error: None,
                        folder: Some(path),
                        comments: String::new(),
                    });
                }
            }
            Action::DeleteFolder(path) => {
                if !path.is_empty()
                    && let Some(f) = explorer::folder_at(&self.doc.project().root, &path)
                {
                    let windows = explorer::subtree_windows(f);
                    let (last, parent) = path.split_last().expect("the path is not empty");
                    let (last, parent) = (*last, parent.to_vec());
                    self.doc.apply("Delete folder", |p| {
                        for id in windows {
                            let columns: Vec<ColumnId> = p
                                .workbook(id)
                                .map(|b| b.sheets.iter().flat_map(|s| s.columns.iter().map(|c| c.id)).collect())
                                .unwrap_or_default();
                            delete_columns(p, &columns);
                            p.remove_window(id);
                        }
                        if let Some(f) = explorer::folder_at_mut(&mut p.root, &parent)
                            && last < f.folders.len()
                        {
                            f.folders.remove(last);
                        }
                    });
                    self.panels.explorer.folder = parent;
                }
            }
            Action::SetPlotVisible { graph, layer, plot, visible } => {
                let label = if visible { "Show plot" } else { "Hide plot" };
                self.doc.apply(label, |p| objects::set_plot_visible(p, graph, layer, plot, visible));
            }
            Action::SetLayerVisible { graph, layer, visible } => {
                let label = if visible { "Show layer" } else { "Hide layer" };
                self.doc.apply(label, |p| objects::set_layer_visible(p, graph, layer, visible));
            }
            Action::SelectPlot { graph, layer, plot } => {
                self.panels.objects.selected = Some((layer, Some(plot)));
                self.graphs.entry(graph).or_default().active_layer = layer;
                if let Some(d) = &mut self.graph_props
                    && d.layer == layer
                    && d.graph == graph
                {
                    d.select_plot(plot);
                }
            }
            Action::TogglePanel(id) => self.panels.toggle(id),
            Action::ClearLog(PanelId::Results) => self.logs.results.clear(),
            Action::ClearLog(_) => self.logs.messages.clear(),
            Action::DeleteWindow(id) => {
                self.doc.apply("Delete window", |p| {
                    let columns: Vec<ColumnId> = p
                        .workbook(id)
                        .map(|b| b.sheets.iter().flat_map(|s| s.columns.iter().map(|c| c.id)).collect())
                        .unwrap_or_default();
                    delete_columns(p, &columns);
                    p.remove_window(id);
                });
            }
            Action::AddStickyNote { window, sheet } => {
                use argos_core::sticky::NoteTarget;
                let target = match self.doc.project().workbook(window) {
                    Some(b) if sheet => NoteTarget::Sheet(window, b.active_sheet.min(b.sheets.len().saturating_sub(1))),
                    _ => NoteTarget::Window(window),
                };
                if let Err(e) = self.doc.edit("Add Sticky Note", |p| p.add_sticky_note(target)) {
                    self.warn(e.to_string());
                }
            }
            Action::EditStickyNote { target, change } => {
                use crate::actions::StickyChange;
                let done = match change {
                    StickyChange::Text(text) => {
                        self.doc.apply_merging("Edit Sticky Note", crate::sticky_view::typing_token(target), |p| {
                            p.edit_sticky_note(target, |n| n.text = text)
                        })
                    }
                    StickyChange::Color(c) => {
                        self.doc.edit("Sticky Note Color", |p| p.edit_sticky_note(target, |n| n.color = c))
                    }
                    StickyChange::Collapsed(on) => {
                        self.doc.edit(if on { "Collapse Sticky Note" } else { "Expand Sticky Note" }, |p| {
                            p.edit_sticky_note(target, |n| n.collapsed = on)
                        })
                    }
                };
                if let Err(e) = done {
                    self.warn(e.to_string());
                }
            }
            Action::RemoveStickyNote { target } => {
                let _ = self
                    .doc
                    .edit("Delete Sticky Note", |p| Ok::<_, std::convert::Infallible>(p.remove_sticky_note(target)));
            }
            Action::RenameWindow(id) => {
                if let Some(w) = self.doc.project().window(id) {
                    let long_name = match w {
                        Window::Workbook(b) => b.long_name.clone(),
                        Window::Graph(g) => g.long_name.clone(),
                        Window::Notes(n) => n.long_name.clone(),
                        Window::Matrix(m) => m.long_name.clone(),
                        Window::Layout(l) => l.long_name.clone(),
                    };
                    let short_name = w.name().to_string();
                    let comments = self.doc.project().window_comments(id).to_string();
                    self.rename =
                        Some(RenameDialog { window: id, long_name, short_name, error: None, folder: None, comments });
                }
            }
            Action::Cascade => self.workspace.cascade(),
            Action::TileHorizontally => self.workspace.tile_horizontally(),
            Action::TileVertically => self.workspace.tile_vertically(),
            Action::ArrangeIcons => match self.workspace.arrange_icons() {
                0 => self.say("Arrange Icons: no window is minimised"),
                n => self.say(format!("Arrange Icons: {n} minimised window(s) lined up along the bottom")),
            },
            Action::About => self.about = true,
            Action::CheckForUpdates => match self.update_run.as_mut() {
                // The check at start is running: its answer is shown when it ends.
                Some(run) => run.0 = true,
                None => self.check_for_updates(true),
            },
            Action::OpenSafetyFolder(which) => self.open_safety_folder(which),
            Action::Toolbars => self.toolbars.dialog = true,
            Action::Options => {
                let s = &self.startup;
                let settings_dir = s.settings_path.as_ref().and_then(|p| p.parent().map(std::path::Path::to_path_buf));
                let locations = vec![
                    ("Settings", settings_dir),
                    ("Autosave", s.recovery_dir.clone()),
                    ("Project Backup", s.copy_dirs.as_ref().map(|d| d.backup.clone())),
                    ("Unsaved Files", s.copy_dirs.as_ref().map(|d| d.unsaved.clone())),
                    ("User templates", s.templates_dir.clone()),
                    ("Graph themes", s.graph_themes_dir.clone()),
                    ("Dialog themes", s.themes_dir.clone()),
                    ("Fitting functions", s.fit_functions_dir.clone()),
                ];
                let update_check = self.startup.update_install.as_ref().map(|_| self.startup.update_check_at_start);
                self.options = Some(crate::dialogs::options::OptionsDialog::new(
                    self.autosave.settings,
                    self.autosave.has_session(),
                    self.startup.copy_dirs.is_some(),
                    locations,
                    update_check,
                ));
            }
            Action::Autosave => {
                self.autosave_dialog = Some(AutosaveDialog::new(self.autosave.settings, self.autosave.has_session()));
            }
            Action::ToggleStatusBar => self.status_bar_hidden = !self.status_bar_hidden,
            Action::ToggleFormulaBar => self.show_formula_bar = !self.show_formula_bar,
            Action::ToggleActivePlots => {
                let wait = !self.doc.project().plots_wait;
                self.doc.apply("Actively Update Plots", |p| p.plots_wait = wait);
                if wait {
                    self.say(crate::plot_hold::TURNED_OFF);
                }
            }
            Action::FillFormulaDown { column, row } => {
                let last = self.doc.project().locate(column).map_or(0, |(_, s, _)| s.row_count()).saturating_sub(1);
                if last <= row {
                    self.say("There are no rows with data below this cell to fill".to_string());
                } else {
                    match self.doc.edit("Fill Down", |p| p.fill_cell_formula_down(column, row, last)) {
                        Ok(n) => self.say(format!("Filled the formula into {n} cell(s) below")),
                        Err(e) => self.warn(e.to_string()),
                    }
                }
            }
            Action::FillFormulaRight { column, row } => {
                match self.doc.edit("Fill Right", |p| p.fill_cell_formula_right(column, row)) {
                    Ok(0) => self.say("There are no columns on the right of this cell to fill".to_string()),
                    Ok(n) => self.say(format!("Filled the formula into {n} cell(s) on the right")),
                    Err(e) => self.warn(e.to_string()),
                }
            }
            Action::FillFormulaBlock { column, row, last_row, last_column } => {
                match self.doc.edit("Fill Block", |p| p.fill_cell_formula_block(column, row, last_row, last_column)) {
                    Ok(n) => self.say(format!("Filled the formula into {n} cell(s) of the block")),
                    Err(e) => self.warn(e.to_string()),
                }
            }
            Action::ToggleAiLink => self.set_link(!self.live.active()),
            Action::Quit => {
                if self.doc.dirty {
                    self.pending = Some(Pending::Quit);
                } else {
                    self.do_pending(Pending::Quit, ctx);
                }
            }
        }
    }

    fn do_pending(&mut self, pending: Pending, ctx: &egui::Context) {
        match pending {
            Pending::New => {
                self.doc.replace(Project::made_now());
                self.path = None;
                self.recovered_from = None;
                self.foreign_source = None;
                self.reset_views();
                self.say("New project".to_string());
            }
            Pending::OpenFile => {
                if let Some(path) = self.pending_path.take() {
                    let windows = std::mem::take(&mut self.pending_windows);
                    if self.load_project(path) {
                        self.append_window_files(&windows);
                    }
                }
            }
            Pending::DuplicateNoData => self.duplicate_project_without_data(),
            Pending::Sample => {
                let name = self.pending_sample.take().unwrap_or_default();
                match argos_core::samples::sample_project(&name) {
                    Some(mut project) => {
                        project.date_new_project(argos_core::folder_info::now_day());
                        self.doc.replace(project);
                        self.path = None;
                        self.recovered_from = None;
                        self.foreign_source = None;
                        self.reset_views();
                        self.say(format!("Opened the sample project {name}"));
                    }
                    None => self.warn(format!("There is no sample project {name}")),
                }
            }
            Pending::Recover => self.recover_newest(),
            Pending::Quit => {
                self.quit_confirmed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Copy, cut, paste and clear on the selected cells of a workbook. Cut, paste and clear
    /// are one undo step each.
    fn cell_op(&mut self, book: WindowId, op: CellOp, ctx: &egui::Context) {
        if let Some(Sel::Label { column, row }) = self.books.get(&book).map(|s| s.sel.clone()) {
            if row == LabelRow::SamplingInterval && !matches!(op, CellOp::Copy(_)) {
                self.warn("Change the interval in Set Sampling Interval");
                return;
            }
            if row == LabelRow::Sparklines {
                self.warn("Sparklines are drawn from the column's values");
                return;
            }
            if row == LabelRow::Categories && !matches!(op, CellOp::Copy(_)) {
                self.warn("The categories come from the column's values");
                return;
            }
            if row == LabelRow::Filter && !matches!(op, CellOp::Copy(_)) {
                self.warn("Change the condition in Column > Filter > Add or Remove Filter");
                return;
            }
            let Some((_, sheet, c)) = self.doc.project().locate(column) else { return };
            let original = grid::sheet_label_text(sheet, c, &row);
            let replacement = match op {
                CellOp::Copy(_) | CellOp::Cut => {
                    self.worksheet_clipboard.write_plain(ctx, original.clone());
                    self.copied = original;
                    self.copied_formulas = None;
                    // A label is no cell to link to, and the cells copied before are no longer the copy.
                    crate::cell_link_clip::set(None);
                    if op == CellOp::Cut { Some(String::new()) } else { None }
                }
                CellOp::Clear => Some(String::new()),
                CellOp::Paste => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                    None
                }
                CellOp::PasteText(text) | CellOp::Fill(text) => Some(text),
                _ => {
                    self.warn("Select data cells to insert, delete, or mask worksheet data");
                    None
                }
            };
            if let Some(text) = replacement {
                if row == LabelRow::Formula {
                    self.warn("Change the formula in Set Column Values");
                } else {
                    self.apply(Action::SetLabel { column, row, text }, ctx);
                }
            }
            return;
        }
        let Some(b) = self.doc.project().workbook(book) else {
            return;
        };
        let sheet_index = b.active_sheet.min(b.sheets.len().saturating_sub(1));
        let Some(sheet) = b.sheets.get(sheet_index) else {
            return;
        };
        let target = self.books.get(&book).and_then(|s| s.target(sheet));
        let Some(t) = target else {
            if matches!(op, CellOp::Paste | CellOp::PasteTranspose | CellOp::PasteText(_)) {
                self.warn("Click a cell first: the pasted text starts there".to_string());
            }
            return;
        };
        match op {
            CellOp::Copy(_) | CellOp::Cut => {
                let kind = if let CellOp::Copy(k) = op { k } else { CopyKind::Plain };
                let part = if let CopyKind::Part(p) = kind { p } else { argos_core::clipboard::CopyPart::Values };
                let options = CopyOptions {
                    // Copy never drops digits: a copy and paste inside Argos must give back the same numbers.
                    full_precision: true,
                    label_rows: kind == CopyKind::WithLabels,
                    part,
                };
                let text = sheet.copy_text(&t.columns, t.rows.clone(), options);
                // T492: the formulas of the copied cells stay inside Argos; a Cut, a copy with label rows or of
                // another part has none.
                self.copied_formulas = (matches!(op, CellOp::Copy(_))
                    && part == argos_core::clipboard::CopyPart::Values
                    && !options.label_rows)
                    .then(|| sheet.copied_formulas(book, &t.columns, t.rows.clone(), &text))
                    .flatten();
                let external = sheet.copy_external_text(
                    &t.columns,
                    t.rows.clone(),
                    CopyOptions {
                        full_precision: kind == CopyKind::FullPrecision,
                        label_rows: options.label_rows,
                        part,
                    },
                );
                self.worksheet_clipboard.write(ctx, &external, &text);
                self.copied = text;
                // Paste Link (T211) links to the copied cells; a Cut leaves nothing to link to.
                crate::cell_link_clip::set((!matches!(op, CellOp::Cut)).then(|| {
                    (t.columns.iter().filter_map(|&i| sheet.columns.get(i).map(|c| c.id)).collect(), t.rows.clone())
                }));
                let what = format!("{} row(s) of {} column(s)", t.rows.len(), t.columns.len());
                if matches!(op, CellOp::Cut) {
                    self.clear_cells(book, sheet_index, &t, "Cut cells");
                    self.say(format!("Cut {what}"));
                } else {
                    self.say(format!("Copied {what}"));
                }
            }
            CellOp::Clear => self.clear_cells(book, sheet_index, &t, "Clear cells"),
            CellOp::PasteLink(transpose) => {
                let Some((sources, rows)) = crate::cell_link_clip::get() else {
                    self.warn("Copy cells first: Paste Link links to the cells last copied".to_string());
                    return;
                };
                if !crate::cell_link_clip::available(self.doc.project()) {
                    self.warn(crate::cell_link_clip::GONE);
                    return;
                }
                let (anchor_col, anchor_row) = (t.columns.first().copied().unwrap_or(0), t.rows.start);
                let mut links = Vec::new();
                let mut left_out = 0;
                for (i, src_row) in rows.clone().enumerate() {
                    for (j, src) in sources.iter().enumerate() {
                        let (dc, dr) = if transpose { (i, j) } else { (j, i) };
                        match sheet.columns.get(anchor_col + dc) {
                            Some(c) if !c.is_locked() => links.push(argos_core::cell_links::CellLink {
                                column: c.id,
                                row: anchor_row + dr,
                                source: *src,
                                source_row: src_row,
                            }),
                            _ => left_out += 1,
                        }
                    }
                }
                let label = if transpose { "Paste Link Transpose" } else { "Paste Link" };
                let n = links.len();
                self.doc.apply(label, |p| {
                    if let Some(ws) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet_index)) {
                        ws.set_cell_links(links);
                    }
                });
                if left_out > 0 {
                    self.warn(format!(
                        "{n} cell(s) linked; {left_out} left out (past the last column, or a column calculated from a formula)"
                    ));
                } else {
                    self.say(format!("{n} cell(s) linked"));
                }
            }
            CellOp::RemoveLinks => {
                let ids: Vec<ColumnId> = t.columns.iter().filter_map(|&i| sheet.columns.get(i).map(|c| c.id)).collect();
                let mut removed = 0;
                self.doc.apply("Remove Links", |p| {
                    if let Some(ws) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet_index)) {
                        removed = ws.remove_cell_links(&ids, Some(t.rows.clone()));
                    }
                });
                self.say(format!("{removed} link(s) removed; the cells keep their values"));
            }
            CellOp::Fill(text) => {
                let (mut locked, mut not_understood) = (0, 0);
                self.doc.apply("Fill cells", |p| {
                    let Some(ws) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet_index)) else { return };
                    for c in &t.columns {
                        let Some(column) = ws.columns.get_mut(*c) else { continue };
                        if column.is_locked() {
                            locked += 1;
                            continue;
                        }
                        for row in t.rows.clone() {
                            if !column.set_cell_text(row, &text) {
                                not_understood += 1;
                            }
                        }
                        // Links and formulas end, also where the value is the one the cell shows already.
                        let id = column.id;
                        ws.cells_written(&[id], Some(t.rows.clone()));
                    }
                });
                if locked > 0 {
                    self.warn(format!(
                        "{locked} column(s) calculated from a formula were left alone; change the formula in Set Column Values"
                    ));
                } else if not_understood > 0 {
                    self.warn(format!("'{text}' is not a number; {not_understood} cell(s) were left empty"));
                }
            }
            CellOp::Mask(m) => {
                let mut changed = 0;
                self.doc.apply("Mask cells", |p| {
                    if let Some(ws) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet_index)) {
                        changed = ws.mask_cells(&t.columns, t.rows.clone(), m);
                    }
                });
                self.say(format!("{changed} cell(s) changed"));
            }
            CellOp::Insert | CellOp::Delete => self.insert_or_delete(book, sheet_index, &t, op == CellOp::Insert),
            CellOp::SetRangeEnd(which) => {
                let ids: Vec<ColumnId> = t.columns.iter().filter_map(|&i| sheet.columns.get(i).map(|c| c.id)).collect();
                let row = match which {
                    argos_core::data_range::RangeEnd::Begin => t.rows.start,
                    argos_core::data_range::RangeEnd::End => t.rows.end.saturating_sub(1),
                };
                let label = match which {
                    argos_core::data_range::RangeEnd::Begin => "Set as begin",
                    argos_core::data_range::RangeEnd::End => "Set as end",
                };
                match self.doc.edit(label, |p| p.set_data_range_end(&ids, which, row)) {
                    Ok(()) => self.say(format!(
                        "Row {} is the {} of {} column(s)",
                        row + 1,
                        if label == "Set as begin" { "first row" } else { "last row" },
                        ids.len()
                    )),
                    Err(e) => self.warn(e.to_string()),
                }
            }
            CellOp::Paste | CellOp::PasteTranspose => {
                // The system answers with the text in a later frame (an `Event::Paste`).
                self.paste_transposed = op == CellOp::PasteTranspose;
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
            CellOp::PasteText(text) => {
                let text = self.worksheet_clipboard.for_paste(text);
                let copied = self.copied_formulas.clone().filter(|c| c.is_copy_of(&text));
                let (col, row) = t.top_left;
                let transposed = std::mem::take(&mut self.paste_transposed);
                let label = if transposed { "Paste transpose" } else { "Paste" };
                match self.doc.edit(label, |p| match (&copied, transposed) {
                    (Some(c), _) => p.paste_copied(book, sheet_index, col, row, c, transposed),
                    (None, true) => p.paste_text_transposed(book, sheet_index, col, row, &text),
                    (None, false) => p.paste_text(book, sheet_index, col, row, &text),
                }) {
                    Ok(report) => {
                        let mut status = format!("Pasted {} row(s) of {} column(s)", report.rows, report.columns);
                        if report.columns_added > 0 {
                            status.push_str(&format!(", {} new column(s)", report.columns_added));
                        }
                        if report.locked_columns > 0 {
                            status.push_str(&format!(
                                "; {} column(s) calculated from a formula were left alone",
                                report.locked_columns
                            ));
                        }
                        if report.not_numbers > 0 {
                            status.push_str(&format!(
                                "; {} value(s) are not numbers and were left empty",
                                report.not_numbers
                            ));
                        }
                        if report.formulas > 0 {
                            status.push_str(&format!("; {} cell formula(s)", report.formulas));
                        }
                        self.say(status);
                        // The pasted block becomes the selection.
                        let project = self.doc.project();
                        if let Some(sheet) = project.workbook(book).and_then(|b| b.sheets.get(sheet_index))
                            && report.rows > 0
                            && let Some(state) = self.books.get_mut(&book)
                        {
                            let last = col + report.columns.max(1) - 1;
                            state.select_cells(sheet, (col, row), (last, row + report.rows - 1));
                        }
                    }
                    Err(e) => self.message = Some(("Could not paste".to_string(), e.to_string())),
                }
            }
        }
    }

    /// Edit > Insert and Edit > Delete on the selection: whole columns are inserted (left of the
    /// first selected one) or deleted; rows and blocks of cells insert blank cells or remove
    /// cells, moving the cells below them, in the columns the selection covers.
    fn insert_or_delete(&mut self, book: WindowId, sheet_index: usize, t: &grid::Target, insert: bool) {
        let by_columns = self.books.get(&book).is_some_and(|s| s.sel == grid::Sel::Columns);
        if by_columns {
            let ids: Vec<ColumnId> = self
                .doc
                .project()
                .workbook(book)
                .and_then(|b| b.sheets.get(sheet_index))
                .map(|s| t.columns.iter().filter_map(|i| s.columns.get(*i).map(|c| c.id)).collect())
                .unwrap_or_default();
            if insert {
                let (at, count) = (t.columns.first().copied().unwrap_or(0), t.columns.len());
                let mut added = Vec::new();
                self.doc.apply("Insert columns", |p| {
                    added = p.insert_columns(book, sheet_index, at, count).unwrap_or_default();
                });
                if let Some(state) = self.books.get_mut(&book) {
                    state.selected = added;
                }
                self.say(format!("Inserted {count} column(s)"));
            } else {
                self.doc.apply("Delete columns", |p| delete_columns(p, &ids));
            }
            return;
        }
        let mut locked = 0;
        let rows = t.rows.clone();
        let label = if insert { "Insert rows" } else { "Delete rows" };
        self.doc.apply(label, |p| {
            // T629, T637: through the project, so other sheets' and other books' cell formulas follow the rows too.
            locked = if insert {
                p.insert_rows(book, sheet_index, &t.columns, rows.start, rows.len())
            } else {
                p.delete_rows(book, sheet_index, &t.columns, rows.clone())
            };
            let _ = p.reapply_row_filter(book, sheet_index);
        });
        if locked > 0 {
            self.warn(format!("{locked} column(s) calculated from a formula were left alone"));
        } else {
            let what = if insert { "Inserted" } else { "Deleted" };
            self.say(format!("{what} {} row(s) in {} column(s)", rows.len(), t.columns.len()));
        }
    }

    fn clear_cells(&mut self, book: WindowId, sheet: usize, t: &grid::Target, label: &str) {
        let mut locked = 0;
        self.doc.apply(label, |p| {
            if let Some(ws) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet)) {
                locked = ws.clear_cells(&t.columns, t.rows.clone());
            }
        });
        if locked > 0 {
            self.warn(format!("{locked} column(s) calculated from a formula were left alone"));
        }
    }

    /// Adds `count` Y columns at the end of the workbook's active sheet in one undo step (T305).
    fn add_columns(&mut self, book: WindowId, count: usize) {
        let label = if count == 1 { "Add column" } else { "Add columns" };
        self.doc.apply(label, |p| {
            let sheet = p.workbook(book).map(|b| b.active_sheet).unwrap_or(0);
            for _ in 0..count {
                let _ = p.add_column(book, sheet, Designation::Y, ColumnData::default());
            }
        });
    }

    /// Add, insert, delete, duplicate and rename sheets of a workbook (the sheet tab's menu).
    fn sheet_op(&mut self, book: WindowId, op: SheetOp) {
        use argos_core::Worksheet;
        let Some(b) = self.doc.project().workbook(book) else {
            return;
        };
        let active = b.active_sheet.min(b.sheets.len().saturating_sub(1));
        let free_name = |sheets: &[Worksheet], base: &str| -> String {
            let mut n = sheets.len() + 1;
            loop {
                let name = format!("{base}{n}");
                if !sheets.iter().any(|s| s.name == name) {
                    return name;
                }
                n += 1;
            }
        };
        match op {
            SheetOp::Add | SheetOp::Insert => {
                let at = if op == SheetOp::Add { b.sheets.len() } else { active };
                let name = free_name(&b.sheets, "Sheet");
                self.doc.apply(if op == SheetOp::Add { "Add sheet" } else { "Insert sheet" }, |p| {
                    if let Some(b) = p.workbook_mut(book) {
                        b.sheets.insert(at, Worksheet::new(name));
                        b.active_sheet = at;
                    }
                    // As a new workbook's sheet (T212): columns A(X) and B(Y) to type into.
                    let _ = p.add_column(book, at, Designation::X, ColumnData::default());
                    let _ = p.add_column(book, at, Designation::Y, ColumnData::default());
                });
                if let Some(state) = self.books.get_mut(&book) {
                    state.clear_selection();
                }
            }
            SheetOp::Delete => {
                if b.sheets.len() < 2 {
                    self.warn("A workbook keeps at least one sheet".to_string());
                    return;
                }
                let ids: Vec<ColumnId> = b.sheets[active].columns.iter().map(|c| c.id).collect();
                self.doc.apply("Delete sheet", |p| {
                    delete_columns(p, &ids);
                    if let Some(b) = p.workbook_mut(book) {
                        b.sheets.remove(active);
                        b.active_sheet = active.min(b.sheets.len() - 1);
                    }
                });
                if let Some(state) = self.books.get_mut(&book) {
                    state.clear_selection();
                }
            }
            SheetOp::Duplicate => {
                // T93: after the last sheet, named as Origin 2016's copies, and active.
                if let Err(e) = self.doc.edit("Duplicate sheet", |p| {
                    let at = p.duplicate_sheet(book, active)?;
                    if let Some(b) = p.workbook_mut(book) {
                        b.active_sheet = at;
                    }
                    Ok::<_, argos_core::project::ProjectError>(())
                }) {
                    self.warn(e.to_string());
                }
                if let Some(state) = self.books.get_mut(&book) {
                    state.clear_selection();
                }
            }
            SheetOp::Mirror => {
                let source = b.sheets[active].name.clone();
                match self.doc.edit("Mirror sheet", |p| p.mirror_sheet(book, active)) {
                    Ok(at) => {
                        if let Some(state) = self.books.get_mut(&book) {
                            state.clear_selection();
                        }
                        let name =
                            self.doc.project().workbook(book).and_then(|b| b.sheets.get(at)).map(|s| s.name.clone());
                        self.say(format!("{} follows {source}", name.unwrap_or_default()));
                    }
                    Err(e) => self.warn(e),
                }
            }
            SheetOp::DuplicateWithoutData => {
                match self.doc.edit("Duplicate sheet without data", |p| p.duplicate_sheet_without_data(book, active)) {
                    Ok(_) => {
                        if let Some(state) = self.books.get_mut(&book) {
                            state.clear_selection();
                        }
                    }
                    Err(e) => self.warn(e.to_string()),
                }
            }
            SheetOp::ActivateInFolder => {
                // T277: the books of the folder the book is in (not its subfolders), the book too.
                let project = self.doc.project();
                let folder = crate::panels::explorer::home(&project.root, book);
                let books: Vec<WindowId> = crate::panels::explorer::windows_in(project, &folder)
                    .into_iter()
                    .filter(|id| project.workbook(*id).is_some())
                    .collect();
                let name = b.sheets[active].name.clone();
                let mut changed = Vec::new();
                self.doc.adjust_view(|p| changed = p.activate_sheet_named(&books, &name));
                for id in &changed {
                    if let Some(state) = self.books.get_mut(id) {
                        state.clear_selection();
                    }
                }
                let without = books.iter().filter(|id| {
                    self.doc
                        .project()
                        .workbook(**id)
                        .is_some_and(|b| !b.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(&name)))
                });
                let without = without.count();
                let mut msg = format!("Sheet {name} is active in {} more workbook(s) of the folder", changed.len());
                if without > 0 {
                    msg.push_str(&format!("; {without} workbook(s) have no sheet of that name"));
                }
                self.say(msg);
            }
            SheetOp::Navigate => {
                self.sheet_navigate = Some(crate::dialogs::sheet_navigate::SheetNavigateDialog::new(book, active));
            }
            SheetOp::ToggleView(switch) => {
                self.doc.apply("Worksheet view", |p| {
                    if let Some(s) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(active)) {
                        s.toggle_view_switch(switch);
                    }
                });
            }
            SheetOp::ShowName(label) => {
                if b.sheets[active].tab_label != label {
                    self.doc.apply("Sheet name to show", |p| {
                        if let Some(s) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(active)) {
                            s.tab_label = label;
                        }
                    });
                }
            }
            SheetOp::AddGraph => {
                let project = self.doc.project();
                let graphs: Vec<(WindowId, String)> =
                    project.graphs().map(|g| (g.id, Window::Graph(g.clone()).title())).collect();
                self.graph_sheet_picker = Some(crate::dialogs::graph_sheet::GraphSheetPicker::new(
                    crate::dialogs::graph_sheet::PickTarget::Sheet(book),
                    graphs,
                ));
            }
            SheetOp::AddParamRow => self.param_row = Some((book, active, String::new(), None)),
            SheetOp::AddNotes => {
                self.doc.apply("Add Notes as Sheet", |p| {
                    if let Some(b) = p.workbook_mut(book) {
                        b.add_notes_sheet();
                    }
                });
                if let Some(state) = self.books.get_mut(&book) {
                    state.clear_selection();
                }
            }
            SheetOp::RenameDialog => {
                let sheet = &b.sheets[active];
                self.sheet_name = Some(SheetNameDialog {
                    book,
                    sheet: active,
                    name: sheet.name.clone(),
                    long_name: sheet.long_name.clone(),
                    comments: sheet.comments.clone(),
                });
            }
        }
    }

    fn open_find(&mut self, book: WindowId, replacing: bool) {
        let text = self
            .books
            .get(&book)
            .and_then(|state| state.active_cell())
            .and_then(|(column, row)| {
                let workbook = self.doc.project().workbook(book)?;
                workbook.sheets.get(workbook.active_sheet)?.columns.get(column).map(|column| column.shown_text(row))
            })
            .unwrap_or_default();
        let mut dialog = if replacing { FindDialog::replace(book) } else { FindDialog::new(book) };
        if let Some(selection) = self.books.get(&book).and_then(|state| {
            if matches!(state.sel, Sel::Cells { anchor, end } if anchor == end) {
                return None;
            }
            let workbook = self.doc.project().workbook(book)?;
            state.target(workbook.sheets.get(workbook.active_sheet)?)
        }) {
            dialog = dialog.in_selection(selection.columns, selection.rows);
        }
        self.find = Some(dialog.initial_text(text));
    }

    fn open_go_to(&mut self, book: WindowId) {
        let can_extend = self
            .books
            .get(&book)
            .is_some_and(|b| matches!(b.sel, Sel::Cells { .. } | Sel::Columns | Sel::Rows { .. } | Sel::All));
        if let Some(sheet) = self.doc.project().workbook(book).and_then(|b| b.sheets.get(b.active_sheet)) {
            let state = self.books.entry(book).or_default();
            let current = state.target(sheet).map(|t| t.top_left);
            self.go_to = Some(GoToDialog::new(book, can_extend, state.row_capacity(sheet), current));
        }
    }

    /// The columns a plot command takes: the numeric Y columns among the selected ones, or the
    /// columns a plot of the active sheet would show when none is selected.
    fn plot_y_columns(&self, book: WindowId, columns: Vec<ColumnId>, template: Template) -> Vec<ColumnId> {
        let project = self.doc.project();
        if columns.is_empty() {
            let sheet = project.workbook(book).map(|b| b.active_sheet).unwrap_or(0);
            return project.default_plot_columns(book, sheet, template);
        }
        columns
            .into_iter()
            .filter(|id| {
                project.column(*id).is_some_and(|c| {
                    c.data.is_numeric()
                        && matches!(c.designation, Designation::Y | Designation::Z | Designation::Disregard)
                })
            })
            .collect()
    }

    /// Plot > Statistics > Pareto Chart - Binned Data (T319): the category column, then its count column, makes the
    /// ParetoBin sheet and its chart; any other selection is refused with a message.
    fn plot_pareto_binned(&mut self, columns: &[ColumnId]) {
        let [data, counts] = columns[..] else {
            self.warn("Select the category column, then its count column, for the binned Pareto chart".to_string());
            return;
        };
        match self.doc.edit("Plot columns", |p| p.plot_pareto_binned(data, counts)) {
            Ok(_) => self.say("Plotted a Pareto chart of binned data".to_string()),
            Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
        }
    }

    /// Plot > Statistics > Pareto Chart - Binned Data (T319): the category and count columns open the window, where
    /// Combine Smaller Values is chosen; any other selection is refused with a message.
    fn open_pareto_bin(&mut self, columns: &[ColumnId]) {
        let [data, counts] = columns[..] else {
            self.warn("Select the category column, then its count column, for the binned Pareto chart".to_string());
            return;
        };
        let project = self.doc.project();
        let (Some(d), Some(c)) = (project.column(data), project.column(counts)) else {
            return;
        };
        let names = (d.display_name().to_string(), c.display_name().to_string());
        self.pareto_bin = Some(crate::dialogs::pareto_bin::ParetoBinDialog::new(data, counts, names));
    }

    /// The Pareto Chart - Binned Data window (T319): OK makes the ParetoBin sheet and chart, one undo step.
    fn show_pareto_bin(&mut self, ctx: &egui::Context) {
        use crate::dialogs::pareto_bin::ParetoBinOutcome;
        let Some(d) = &mut self.pareto_bin else { return };
        match d.show(ctx) {
            ParetoBinOutcome::Open => {}
            ParetoBinOutcome::Closed => self.pareto_bin = None,
            ParetoBinOutcome::Make { data, counts, combine } => {
                self.pareto_bin = None;
                match self.doc.edit("Plot columns", |p| p.plot_pareto_binned_with(data, counts, combine)) {
                    Ok(_) => self.say("Plotted a Pareto chart of binned data".to_string()),
                    Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
                }
            }
        }
    }

    fn plot_columns(&mut self, book: WindowId, columns: Vec<ColumnId>, template: Template) {
        // Line Series (T82) makes its helper sheet and undo step itself.
        if template == Template::LineSeries {
            return self.plot_line_series(book, columns);
        }
        // An UpSet plot (T403): the selected columns are the sets (else the 0/1 columns of the active sheet).
        if template == Template::UpSet {
            let project = self.doc.project();
            let sets = if columns.len() >= 2 {
                columns
            } else {
                project
                    .workbook(book)
                    .and_then(|b| b.sheets.get(b.active_sheet))
                    .map(argos_core::project::flag_columns)
                    .unwrap_or_default()
            };
            match self.doc.edit("Plot columns", |p| p.plot_upset(&sets)) {
                Ok(_) => self.say(format!("UpSet plot of {} sets", sets.len())),
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            }
            return;
        }
        // A network plot (T383) or a chord diagram (T402): the first two selected columns of text are the ends of
        // the edges (else the first two of the active sheet), the last selected numeric one weighs them (else every
        // row counts 1).
        if matches!(template, Template::Network | Template::Chord) {
            let project = self.doc.project();
            let is_text = |id: &ColumnId| project.column(*id).is_some_and(|c| !c.data.is_numeric());
            let mut ends: Vec<ColumnId> = columns.iter().copied().filter(is_text).collect();
            if ends.len() < 2 {
                ends = project
                    .workbook(book)
                    .and_then(|b| b.sheets.get(b.active_sheet))
                    .map(|s| s.columns.iter().filter(|c| !c.data.is_numeric()).map(|c| c.id).collect())
                    .unwrap_or_default();
            }
            let weight = columns.iter().rev().copied().find(|id| project.numeric(*id).is_some());
            // T506: one text column and two or more numeric ones selected make a chord diagram of a flow matrix.
            let selected_text: Vec<ColumnId> = columns.iter().copied().filter(is_text).collect();
            let selected_numbers: Vec<ColumnId> =
                columns.iter().copied().filter(|id| project.numeric(*id).is_some()).collect();
            if template == Template::Chord && selected_text.len() == 1 && selected_numbers.len() >= 2 {
                let (labels, flows) = (selected_text[0], selected_numbers);
                match self.doc.edit("Plot columns", |p| p.plot_chord_matrix(labels, &flows)) {
                    Ok(_) => self.say(template.label().to_string()),
                    Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
                }
                return;
            }
            let made = match ends[..] {
                [source, target, ..] if template == Template::Chord => {
                    self.doc.edit("Plot columns", |p| p.plot_chord(source, target, weight))
                }
                [source, target, ..] => self.doc.edit("Plot columns", |p| p.plot_network(source, target, weight)),
                _ => Err(argos_core::project::ProjectError::NetworkColumns),
            };
            match made {
                Ok(_) => self.say(template.label().to_string()),
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            }
            return;
        }
        // An alluvial diagram (T381): the selected columns of text are the stages (else every text column of the
        // active sheet), the last selected numeric one weights the rows (else every row counts 1).
        if template == Template::Alluvial {
            let project = self.doc.project();
            let is_text = |id: &ColumnId| project.column(*id).is_some_and(|c| !c.data.is_numeric());
            let mut stages: Vec<ColumnId> = columns.iter().copied().filter(is_text).collect();
            if stages.len() < 2 {
                stages = project
                    .workbook(book)
                    .and_then(|b| b.sheets.get(b.active_sheet))
                    .map(|s| s.columns.iter().filter(|c| !c.data.is_numeric()).map(|c| c.id).collect())
                    .unwrap_or_default();
            }
            let value = columns.iter().rev().copied().find(|id| project.numeric(*id).is_some());
            let n = stages.len();
            match self.doc.edit("Plot columns", |p| p.plot_alluvial(&stages, value)) {
                Ok(_) => self.say(format!("Alluvial diagram of {n} stages")),
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            }
            return;
        }
        // A cause-and-effect diagram (T375): the selected columns, of any kind, are the categories (else every
        // column of the active sheet); the effect text is edited on the graph afterwards.
        if template == Template::Fishbone {
            let categories: Vec<ColumnId> = if columns.is_empty() {
                let project = self.doc.project();
                project
                    .workbook(book)
                    .and_then(|b| b.sheets.get(b.active_sheet))
                    .map(|s| s.columns.iter().map(|c| c.id).collect())
                    .unwrap_or_default()
            } else {
                columns
            };
            let n = categories.len();
            match self.doc.edit("Plot columns", |p| p.plot_fishbone(&categories, argos_core::fishbone::DEFAULT_EFFECT))
            {
                Ok(_) => self.say(format!("Cause-and-effect diagram of {n} categories")),
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            }
            return;
        }
        // A Parallel Index is grouped by the selected column of text (else the first text column of the sheet).
        let group = if template == Template::ParallelIndex {
            columns.iter().copied().find(|id| self.doc.project().column(*id).is_some_and(|c| !c.data.is_numeric()))
        } else {
            None
        };
        // A Treemap (or Sunburst plot) nests by the selected columns of text (in selection order; else every text column of the
        // sheet) and sizes by the last numeric one.
        let categories: Vec<ColumnId> = if matches!(template, Template::Treemap | Template::Sunburst | Template::Sankey)
        {
            let project = self.doc.project();
            columns.iter().copied().filter(|id| project.column(*id).is_some_and(|c| !c.data.is_numeric())).collect()
        } else {
            Vec::new()
        };
        // An X bar R chart asks for the subgroup size of the one selected numeric column first (T111).
        if template == Template::QcXbarR {
            let project = self.doc.project();
            let numeric: Vec<ColumnId> =
                columns.iter().copied().filter(|id| project.column(*id).is_some_and(|c| c.data.is_numeric())).collect();
            match numeric[..] {
                [column] => self.qc_chart = crate::dialogs::qc_chart::QcDialog::new(project, column),
                _ => self.warn("Select one numeric column for the X bar R chart".to_string()),
            }
            return;
        }
        // A scatter matrix takes every selected column, whatever its designation (else the sheet's numeric Y
        // columns), refuses columns of text, and asks for its options first (T114).
        if template == Template::ScatterMatrix {
            let project = self.doc.project();
            if columns.iter().any(|id| project.column(*id).is_some_and(|c| !c.data.is_numeric())) {
                self.warn("A scatter matrix plots numbers: leave the text columns out of the selection".to_string());
                return;
            }
            let numeric: Vec<ColumnId> =
                if columns.is_empty() { self.plot_y_columns(book, columns, template) } else { columns };
            let max = argos_core::scatter_matrix::MAX_VARIABLES;
            if (2..=max).contains(&numeric.len()) {
                self.scatter_matrix = Some(crate::dialogs::scatter_matrix::ScatterMatrixDialog::new(project, numeric));
            } else {
                self.warn(format!("Select 2 to {max} numeric columns for the scatter matrix"));
            }
            return;
        }
        // A 2D kernel density takes one Y column and asks for its settings first (T782).
        if template == Template::Kde2d {
            let ys = self.plot_y_columns(book, columns, template);
            if ys.len() == 1 {
                match crate::dialogs::kde2d::Kde2dDialog::new(self.doc.project(), &ys) {
                    Ok(d) => self.kde2d = Some(d),
                    Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
                }
            } else {
                self.warn("Select one numeric Y column for the 2D kernel density".to_string());
            }
            return;
        }
        // Wind Rose - Raw Data takes one speed column and asks for its settings first (T807).
        if template == Template::WindRoseRaw {
            let ys = self.plot_y_columns(book, columns, template);
            match crate::dialogs::wind_rose::WindRoseDialog::new(self.doc.project(), &ys) {
                Ok(d) => self.wind_rose = Some(d),
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            }
            return;
        }
        // A Pareto chart counts the cells of the one selected column, text or numbers (Origin's Raw Data); with
        // two columns selected, the first holds the categories and the second their counts (Binned Data, T319).
        if template == Template::Pareto {
            if columns.len() == 2 {
                return self.plot_pareto_binned(&columns);
            }
            let [column] = columns[..] else {
                self.warn("Select one column whose values are counted, or a category and a count column, for the Pareto chart".to_string());
                return;
            };
            match self.doc.edit("Plot columns", |p| p.plot_pareto(column)) {
                Ok(_) => self.say("Plotted a Pareto chart".to_string()),
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            }
            return;
        }
        // A marginal plot (T110): a selected text column, or one designated Group, splits the one selected numeric Y
        // column into groups, as `--group` on the command line does.
        if template.is_marginal() {
            let project = self.doc.project();
            let groups: Vec<ColumnId> = columns
                .iter()
                .copied()
                .filter(|id| {
                    project.column(*id).is_some_and(|c| !c.data.is_numeric() || c.designation == Designation::Group)
                })
                .collect();
            // The Y columns are those the ungrouped plot takes (Y, Z or Disregard), so an X column is no data.
            let ys: Vec<ColumnId> = self
                .plot_y_columns(book, columns.clone(), template)
                .into_iter()
                .filter(|id| !groups.contains(id))
                .collect();
            if groups.len() > 1 {
                self.warn("Select one group column for a grouped marginal plot".to_string());
                return;
            }
            if let ([y], [group]) = (ys.as_slice(), groups.as_slice()) {
                let (y, group) = (*y, *group);
                match self.doc.edit("Plot columns", |p| p.plot_marginal_by_group(template, y, group)) {
                    Ok(_) => self.say("Plotted 1 column by group".to_string()),
                    Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
                }
                return;
            }
        }
        // Grouped columns / grouped box charts of indexed data: the one numeric Y column is the data, the other
        // selected columns (one or two) are the groups, in selection order.
        if matches!(template, Template::GroupedColumns | Template::GroupedBox) {
            let project = self.doc.project();
            let is_data = |id: &ColumnId| {
                project.column(*id).is_some_and(|c| c.data.is_numeric() && c.designation == Designation::Y)
            };
            let data = columns.iter().filter(|id| is_data(id)).count();
            let groups = columns.len() - data;
            if data != 1 || groups == 0 {
                self.warn("Select one or two group columns and one data column (a numeric group column must be designated X or Group)".to_string());
                return;
            }
            match self.doc.edit("Plot columns", |p| p.plot_columns(template, &columns)) {
                Ok(_) => self.say(format!("Plotted {} by {} group column(s)", data, groups)),
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            }
            return;
        }
        // Split Violin (T805): the data columns, then the column of two levels last; the selection order is kept
        // and the refusal of the project says what is missing.
        if template == Template::SplitViolin {
            if columns.is_empty() {
                self.warn("Select the data columns, then a text column with two levels last".to_string());
                return;
            }
            match self.doc.edit("Plot columns", |p| p.plot_columns(template, &columns)) {
                Ok(_) => self.say(format!("Plotted {} split violin(s)", columns.len().saturating_sub(1))),
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            }
            return;
        }
        // The columns of names in the selection: a Piper diagram's sample names (T389). They are no Y columns.
        let text_names: Vec<ColumnId> = if template == Template::Piper {
            let project = self.doc.project();
            columns.iter().copied().filter(|id| project.column(*id).is_some_and(|c| c.data.is_names())).collect()
        } else {
            Vec::new()
        };
        let mut ys = self.plot_y_columns(book, columns, template);
        ys.retain(|id| !text_names.contains(id));
        // Text columns only: a nested frequency treemap or sunburst counts the rows (T392).
        if ys.is_empty() && matches!(template, Template::Treemap | Template::Sunburst) && !categories.is_empty() {
            match self.doc.edit("Plot columns", |p| p.plot_columns(template, &categories)) {
                Ok(_) => self.say(format!("Counted the rows of {} category column(s)", categories.len())),
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            }
            return;
        }
        if ys.is_empty() {
            let what = if matches!(template, Template::Treemap | Template::Sunburst | Template::Sankey) {
                "Nothing to plot: select one or more text category columns and a numeric value column"
            } else {
                "Nothing to plot: select one or more numeric Y columns"
            };
            self.warn(what.to_string());
            return;
        }
        // A Piper diagram takes the selected text column as its sample names for the legend (T389).
        if template == Template::Piper {
            if text_names.len() > 1 {
                self.warn("Select one text column of sample names for the Piper diagram".to_string());
                return;
            }
            let sample = text_names.first().copied();
            match self.doc.edit("Plot columns", |p| p.plot_piper_named(&ys, sample)) {
                Ok(_) => self.say("Plotted a Piper diagram".to_string()),
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            }
            return;
        }
        let made = self.doc.edit("Plot columns", |p| match group {
            Some(g) => p.plot_parallel(template, &ys, Some(g)),
            None if matches!(template, Template::Treemap | Template::Sunburst | Template::Sankey) => {
                p.plot_columns(template, &[categories.as_slice(), &ys].concat())
            }
            None => p.plot_columns(template, &ys).inspect(|g| argos_plot::place_zoom_regions(p, *g)),
        });
        match made {
            Ok(graph) => {
                if template == Template::HistogramProbabilities {
                    self.log_histogram_probabilities(graph);
                }
                self.say(format!("Plotted {} column(s)", ys.len()));
            }
            Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
        }
    }

    /// Report the finite observations read by the new histogram (T85).
    fn log_histogram_probabilities(&mut self, graph: WindowId) {
        let project = self.doc.project();
        let Some(plot) = project.graph(graph).and_then(|g| g.layers.first()).and_then(|l| l.plots.first()) else {
            return;
        };
        let Some((book, sheet, column)) = project.locate(plot.y) else { return };
        let Some(numbers) = column.numeric() else { return };
        let (start, end) = argos_core::stack::row_range(plot, numbers.len());
        let (start, end) = column.data_range.map_or((start, end), |r| r.clip(start, end));
        let filters = project.plot_row_filters(plot);
        let mask = column.active_mask().filter(|_| project.hide_masked);
        let values: Vec<_> = (start..end)
            .filter(|r| !mask.is_some_and(|m| m.contains(r)) && filters.iter().all(|f| f.passes(*r)))
            .map(|r| numbers[r])
            .filter(|v| v.is_finite())
            .collect();
        let stats = argos_calc::stats::row_stats(&values);
        let number = |v: f64| if v.is_finite() { argos_core::format::format_general(v, 8) } else { "--".to_string() };
        let lines = vec![
            format!("Mean     {}", number(stats.mean)),
            format!("SD       {}", number(stats.sd)),
            format!("Maximum  {}", number(stats.max)),
            format!("Minimum  {}", number(stats.min)),
            format!("Size     {}", values.len()),
        ];
        let source = if book.sheets.len() == 1 {
            format!("{} col({})", book.name, column.short_name)
        } else {
            format!("[{}]{}!col({})", book.name, sheet.name, column.short_name)
        };
        self.logs.result(format!("Histogram and Probabilities for {source}"), lines);
        self.panels.reveal(PanelId::Results);
    }

    /// Plot > User Templates > a saved template: the selected Y columns in its look (T56,
    /// graphing.md 24). The template is read from its file at the time of the click.
    /// File > New > From Template (T103): an empty graph in a user template's look, one undo step.
    fn new_from_template(&mut self, name: Option<String>) {
        let template = match name {
            Some(name) => {
                let Some(dir) = self.startup.templates_dir.clone() else { return };
                argos_io::user_templates::load(&dir, &name).map_err(|e| e.to_string())
            }
            None => {
                use argos_io::user_templates::{BOOK_EXTENSION, EXTENSION, TemplateKind};
                let mut chooser = crate::file_dialog::FileDialog::new()
                    .set_title("New from template")
                    .add_filter("Argos template", &[EXTENSION, BOOK_EXTENSION])
                    .add_filter("Argos graph template", &[EXTENSION])
                    .add_filter("Argos workbook template", &[BOOK_EXTENSION]);
                if let Some(dir) = self.startup.templates_dir.as_deref().filter(|d| d.is_dir()) {
                    chooser = chooser.set_directory(dir);
                }
                let Some(path) = chooser.pick_file() else { return };
                if argos_io::user_templates::kind_of_file(&path) == Some(TemplateKind::Workbook) {
                    match argos_io::user_templates::load_book_file(&path) {
                        Ok(t) => self.new_book_from_template(&t),
                        Err(e) => self.message = Some(("Could not read the template".to_string(), e.to_string())),
                    }
                    return;
                }
                argos_io::user_templates::load_file(&path).map_err(|e| e.to_string())
            }
        };
        let template = match template {
            Ok(t) => t,
            Err(e) => {
                self.message = Some(("Could not read the template".to_string(), e));
                return;
            }
        };
        match self.doc.edit("New graph from template", |p| p.plot_with_user_template(&template, &[])) {
            Ok(id) => {
                self.focus(id);
                self.say(format!("New graph from the template {}", template.name));
            }
            Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
        }
    }

    /// File > New > From Template with a workbook template (T160): an empty workbook built like the
    /// template, one undo step.
    fn new_book_from_template(&mut self, template: &argos_core::BookTemplate) {
        let id = self.doc.apply("New workbook from template", |p| p.new_workbook_from_template(template));
        self.focus(id);
        self.say(format!("New workbook from the template {}", template.name));
    }

    fn plot_user_template(&mut self, book: WindowId, columns: Vec<ColumnId>, name: &str) {
        let Some(dir) = self.startup.templates_dir.clone() else { return };
        let template = match argos_io::user_templates::load(&dir, name) {
            Ok(t) => t,
            Err(e) => {
                self.message = Some(("Could not read the template".to_string(), e.to_string()));
                return;
            }
        };
        let ys = self.plot_y_columns(book, columns, Template::Line);
        if ys.is_empty() {
            self.warn("Nothing to plot: select one or more numeric Y columns".to_string());
            return;
        }
        match self.doc.edit("Plot columns", |p| p.plot_with_user_template(&template, &ys)) {
            Ok(_) => self.say(format!("Plotted {} column(s) with the template {}", ys.len(), template.name)),
            Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
        }
    }

    /// After the active folder or View Windows changed: when the active window is no longer shown, the
    /// most recent window of the folder comes forward (as Origin brings the folder's window up).
    fn follow_folder(&mut self) {
        let Some(shown) = explorer::shown_windows(self.doc.project(), &self.panels.explorer.folder) else { return };
        if self.active.is_some_and(|a| shown.contains(&a)) {
            return;
        }
        let recent = self.workspace.recent_order(&shown);
        if let Some(id) = recent.into_iter().find(|id| self.workspace.contains(*id)) {
            self.focus(id);
        }
    }

    /// Save Format as Theme and the Theme Organizer (T102).
    fn show_graph_themes(&mut self, ctx: &egui::Context) {
        use crate::dialogs::graph_themes::{OrganizerOutcome, SaveThemeOutcome};
        let dir = self.startup.graph_themes_dir.clone();
        if let Some((d, clip)) = &mut self.save_theme {
            match d.show(ctx) {
                SaveThemeOutcome::Open => {}
                SaveThemeOutcome::Closed => self.save_theme = None,
                SaveThemeOutcome::Save { name, description } => {
                    let theme = argos_io::graph_themes::GraphTheme {
                        name,
                        description,
                        saved: String::new(),
                        format: clip.clone(),
                    };
                    match dir.as_deref().map(|dir| argos_io::graph_themes::save(dir, theme)) {
                        Some(Ok(path)) => {
                            self.save_theme = None;
                            self.say(format!("Saved the theme {}", path.display()));
                        }
                        Some(Err(e)) => d.error = Some(e),
                        None => self.save_theme = None,
                    }
                }
            }
        }
        let Some(o) = &mut self.theme_organizer else { return };
        match o.show(ctx) {
            OrganizerOutcome::Open => {}
            OrganizerOutcome::Closed => self.theme_organizer = None,
            OrganizerOutcome::Delete(name) => {
                if let Some(dir) = dir.as_deref() {
                    argos_io::graph_themes::delete(dir, &name);
                    o.entries = argos_io::graph_themes::list(dir);
                    o.selected = None;
                }
            }
            OrganizerOutcome::Apply(name) => {
                let Some(graph) = self.active.filter(|a| self.doc.project().graph(*a).is_some()) else { return };
                let theme = dir
                    .as_deref()
                    .ok_or_else(|| "no theme folder".to_string())
                    .and_then(|d| argos_io::graph_themes::load(d, &name));
                match theme {
                    Ok(t) => {
                        self.doc.apply("Apply theme", |p| {
                            if let Some(g) = p.graph_mut(graph) {
                                apply_graph_theme(g, &t.format);
                            }
                        });
                        self.say(format!("Applied the theme {name}"));
                    }
                    Err(e) => self.warn(e),
                }
            }
        }
    }

    /// Folder Properties: OK and Apply give the folder its name, comments and User Tree, one undo step;
    /// Previous and Next also make that folder the active one.
    fn show_folder_props(&mut self, ctx: &egui::Context) {
        use crate::dialogs::folder_props::{FolderOutcome, FolderPropsDialog};
        let root_name = explorer::root_label(self.doc.project(), &project_name_of(self.path.as_deref()));
        let Some(d) = &mut self.folder_props else { return };
        match d.show(ctx, self.doc.project(), &root_name) {
            FolderOutcome::Open => {}
            FolderOutcome::Closed => self.folder_props = None,
            FolderOutcome::Set { path, name, comments, user_tree, close } => {
                if close {
                    self.folder_props = None;
                }
                self.doc.apply("Folder properties", |p| {
                    if let Some(f) = explorer::folder_at_mut(&mut p.root, &path) {
                        if !path.is_empty() && !name.trim().is_empty() {
                            f.name = name.trim().to_string();
                        }
                        f.comments = comments;
                        f.user_tree = user_tree;
                    }
                });
                // the fields show what the folder now has (a trimmed name, say)
                if let Some(d) = &mut self.folder_props
                    && let Some(f) = explorer::folder_at(&self.doc.project().root, &d.path)
                {
                    d.name = f.name.clone();
                }
            }
            FolderOutcome::Go(path) => {
                if let Some(f) = explorer::folder_at(&self.doc.project().root, &path) {
                    let tab = d.tab;
                    let mut next = FolderPropsDialog::new(path.clone(), f);
                    next.tab = tab;
                    self.folder_props = Some(next);
                    self.panels.explorer.folder = path;
                }
            }
            FolderOutcome::Window(id) => {
                self.folder_props = None;
                self.apply(Action::RenameWindow(id), ctx);
            }
        }
    }

    /// Duplicate (Batch Plotting): OK makes the copies, one undo step, and brings the last forward.
    /// File > Open Sample Projects (T133): Open closes the window and opens the chosen sample.
    fn show_sample_projects(&mut self, ctx: &egui::Context) {
        use crate::dialogs::sample_projects::SampleOutcome;
        let Some(d) = &mut self.sample_projects else { return };
        match d.show(ctx) {
            SampleOutcome::Open => {}
            SampleOutcome::Closed => self.sample_projects = None,
            SampleOutcome::Load(name) => {
                self.sample_projects = None;
                self.apply(Action::OpenSample(name), ctx);
            }
        }
    }

    /// Tools > Fitting Function Builder (T132): Save writes `<name>.FDF` into the fitting-function folder.
    fn show_fit_builder(&mut self, ctx: &egui::Context) {
        use crate::dialogs::fit_builder::BuilderOutcome;
        let Some(b) = &mut self.fit_builder else { return };
        match b.show(ctx) {
            BuilderOutcome::Open => {}
            BuilderOutcome::Closed => self.fit_builder = None,
            BuilderOutcome::Save { name, text } => {
                let Some(dir) = self.startup.fit_functions_dir.clone() else {
                    self.warn("Argos has no folder for fitting functions".to_string());
                    return;
                };
                let path = dir.join(format!("{name}.FDF"));
                let written = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text));
                match written {
                    Ok(()) => self.say(format!(
                        "Saved {}; Analysis > Fitting > Nonlinear Curve Fit loads it with the .FDF category",
                        path.display()
                    )),
                    Err(e) => self.warn(format!("Could not save {}: {e}", path.display())),
                }
            }
        }
    }

    /// Tools > Protection > Audit Log (T131): the switch and the list of logged changes.
    fn show_audit_log(&mut self, ctx: &egui::Context) {
        if !self.audit_log {
            return;
        }
        let mut open = true;
        let mut on = self.doc.project().audit.is_some();
        let was = on;
        egui::Window::new("Audit Log").id(egui::Id::new("audit_log")).collapsible(false).open(&mut open).show(
            ctx,
            |ui| {
                ui.checkbox(&mut on, "Record the changes made to this project");
                ui.separator();
                match &self.doc.project().audit {
                    None => {
                        ui.weak("The audit log is off.");
                    }
                    Some(log) => {
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            egui::Grid::new("audit_log_grid").striped(true).num_columns(2).show(ui, |ui| {
                                ui.strong("Time (UTC)");
                                ui.strong("Change");
                                ui.end_row();
                                for e in &log.entries {
                                    ui.label(argos_core::audit::format_time(e.time));
                                    ui.label(&e.change);
                                    ui.end_row();
                                }
                            });
                        });
                    }
                }
            },
        );
        if on != was {
            self.doc.set_audit(on);
        }
        if !open {
            self.audit_log = false;
        }
    }

    /// Graph > Add Function Graph... (T119): OK adds the curve; an expression error keeps the window open.
    fn show_auto_refresh(&mut self, ctx: &egui::Context) {
        use crate::dialogs::auto_refresh::RefreshOutcome;
        let Some(d) = &mut self.auto_refresh else { return };
        match d.show(ctx) {
            RefreshOutcome::Open => {}
            RefreshOutcome::Closed => self.auto_refresh = None,
            RefreshOutcome::Set { book, refresh, skip_data } => {
                self.auto_refresh = None;
                // A new setting starts its timer afresh.
                self.refresh_clock.remove(&book);
                match self.doc.edit("Auto Refresh", |p| {
                    p.set_auto_refresh(book, refresh)?;
                    if let Some(b) = p.workbook_mut(book) {
                        b.skip_saving_data = skip_data;
                    }
                    Ok::<_, argos_core::project::ProjectError>(())
                }) {
                    Ok(()) => self.say(match refresh {
                        Some(r) if r.paused => "Auto refresh is paused".to_string(),
                        Some(r) => format!("The workbook re-imports its file every {} s", r.every_seconds),
                        None => "Auto refresh stopped".to_string(),
                    }),
                    Err(e) => self.warn(e.to_string()),
                }
            }
        }
    }

    /// Auto Refresh (T442) at `now` (seconds of the UI clock): re-imports each refreshing workbook whose check is
    /// due, when its file changed (or always, as set). A failed read pauses the book's refresh. Returns the
    /// seconds until the next check, when any book refreshes.
    pub(crate) fn run_auto_refresh(&mut self, now: f64) -> Option<f64> {
        let books = self.doc.project().refreshing_books();
        self.refresh_clock.retain(|id, _| books.iter().any(|(b, _)| b == id));
        let modified = |project: &argos_core::Project, book: WindowId| {
            let path = project.workbook(book)?.source.as_ref()?.path.clone();
            std::fs::metadata(path).and_then(|m| m.modified()).ok()
        };
        let mut due = Vec::new();
        for &(book, r) in &books {
            let every = f64::from(r.every_seconds);
            let mtime = modified(self.doc.project(), book);
            let clock = self.refresh_clock.entry(book).or_insert((now + every, mtime));
            if now >= clock.0 {
                clock.0 = now + every;
                if !r.only_when_changed || mtime != clock.1 {
                    clock.1 = mtime;
                    due.push((book, r));
                }
            }
        }
        for (book, r) in due {
            let Some(b) = self.doc.project().workbook(book) else { continue };
            let Some((source, kind)) = b.source.clone().zip(reimport_kind(b)) else { continue };
            match reimport_book(&mut self.doc, book, Path::new(&source.path), kind) {
                Ok(rep) => {
                    self.say(format!("Auto refresh: {}", reimport_status(Path::new(&source.path), &rep)));
                }
                Err(e) => {
                    let paused = Some(argos_core::auto_refresh::AutoRefresh { paused: true, ..r });
                    let _ = self.doc.edit("Auto Refresh", |p| p.set_auto_refresh(book, paused));
                    self.warn(format!("Auto refresh paused: could not read {}: {e}", source.path));
                }
            }
        }
        self.refresh_clock.values().map(|c| c.0 - now).reduce(f64::min)
    }

    /// The Flash Fill Suggestion window (T602): Fill Suggested Rows applies the fill in one undo step, No Thanks
    /// (or Escape) closes it.
    fn show_flash_hint(&mut self, ctx: &egui::Context) {
        let Some((column, fill)) = &self.flash_hint else { return };
        let column = *column;
        let name = self.doc.project().column(column).map(|c| c.short_name.clone()).unwrap_or_default();
        let rows = fill_rows(self.doc.project(), column, fill);
        let (mut accept, mut close) = (false, false);
        egui::Window::new("Flash Fill Suggestion")
            .id(egui::Id::new("flash_hint"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -40.0))
            .show(ctx, |ui| {
                ui.label(format!("Fill {rows} more row(s) of column {name} by the pattern of your examples?"));
                if let Some(f) = &fill.formula {
                    ui.label(egui::RichText::new(f).monospace().small());
                }
                let preview: Vec<&str> = (0..fill.values.len())
                    .filter(|r| !fill.examples.contains(r) && !fill.values[*r].is_empty())
                    .take(3)
                    .map(|r| fill.values[r].as_str())
                    .collect();
                ui.label(egui::RichText::new(format!("{} ...", preview.join(", "))).weak());
                ui.horizontal(|ui| {
                    accept = ui.push_button("Fill Suggested Rows").clicked();
                    close = ui.push_button("No Thanks").clicked();
                });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if accept {
            let (column, fill) = self.flash_hint.take().expect("shown above");
            match self.doc.edit("Flash Fill", |p| p.apply_flash_fill(column, &fill)) {
                Ok(()) => self.say(format!("Flash Fill: filled {rows} row(s) of column {name}")),
                Err(e) => self.warn(e.to_string()),
            }
        } else if close {
            self.flash_hint = None;
        }
    }

    /// The Data Connector window (T625).
    fn show_data_connector(&mut self, ctx: &egui::Context) {
        use crate::dialogs::data_connector::ConnectorOutcome;
        let Some(d) = &self.data_connector else { return };
        let book = d.book;
        let outcome = d.show(ctx, self.doc.project());
        if matches!(outcome, ConnectorOutcome::Open) {
            return;
        }
        self.data_connector = None;
        let source = self.doc.project().workbook(book).and_then(|b| b.source.clone());
        match outcome {
            ConnectorOutcome::Open | ConnectorOutcome::Closed => {}
            ConnectorOutcome::ChangeSubset => match source {
                Some(s) if s.importer == "pdf" => {
                    let pages = s
                        .options
                        .as_deref()
                        .and_then(|o| serde_json::from_str::<argos_io::pdf_tables::PdfOptions>(o).ok())
                        .map(|o| o.pages)
                        .unwrap_or_default();
                    self.pdf_pages = Some(crate::dialogs::pdf_pages::PdfPagesDialog {
                        files: vec![PathBuf::from(&s.path)],
                        pages,
                        reimport_into: Some(book),
                    });
                }
                // Text, CH Instruments and Excel books (T98, T626): the import window from their saved settings.
                Some(s) if matches!(s.importer.as_str(), "ascii" | "chi" | "excel") => {
                    self.reimport_with_options(book, PathBuf::from(&s.path));
                }
                _ => self.warn("Only text, CH Instruments, Excel and PDF sources reopen their settings"),
            },
            ConnectorOutcome::RefreshNow => self.apply(Action::Reimport { book, choose: false }, ctx),
            ConnectorOutcome::AutoRefresh => self.apply(Action::AutoRefresh { book }, ctx),
            ConnectorOutcome::Disconnect => {
                // The book keeps its data, now saved with the project, and stops refreshing.
                self.doc.apply("Disconnect Data Connector", |p| {
                    if let Some(b) = p.workbook_mut(book) {
                        b.source = None;
                        b.refresh = None;
                        b.skip_saving_data = false;
                    }
                });
                self.say("Disconnected: the workbook keeps its data and no longer reads its source file".to_string());
            }
        }
    }

    fn show_pdf_pages(&mut self, ctx: &egui::Context) {
        use crate::dialogs::pdf_pages::PdfPagesOutcome;
        let Some(d) = &mut self.pdf_pages else { return };
        match d.show(ctx) {
            PdfPagesOutcome::Open => {}
            PdfPagesOutcome::Closed => self.pdf_pages = None,
            PdfPagesOutcome::Import { files, pages } => {
                let into = d.reimport_into;
                self.pdf_pages = None;
                match into {
                    // Data Connector > Change Subset... (T625): the chosen pages replace the book's data.
                    Some(book) => {
                        let options = argos_io::pdf_tables::PdfOptions { pages };
                        let (mut items, mut errors) = (Vec::new(), Vec::new());
                        match files.first().map(|f| argos_io::import_pdf(f, &options)) {
                            Some(Ok(i)) => items.push(i),
                            Some(Err(e)) => errors.push(e.to_string()),
                            None => {}
                        }
                        let request = ImportRequest {
                            items,
                            errors,
                            plot: false,
                            template: None,
                            mode: ImportMode::NewBook,
                            place: PlaceOptions::default(),
                        };
                        self.finish_reimport(book, request);
                    }
                    None => self.import_pdf_pages(files, pages),
                }
            }
        }
    }

    fn show_data_set(&mut self, ctx: &egui::Context) {
        use crate::dialogs::data_set::DataSetOutcome;
        let Some(d) = &mut self.data_set else { return };
        match d.show(ctx) {
            DataSetOutcome::Open => {}
            DataSetOutcome::Closed => self.data_set = None,
            DataSetOutcome::Group { columns, name, survival } => {
                self.data_set = None;
                let done = self.doc.edit("Group Data Set", |p| {
                    if survival { p.group_survival_set(&columns, &name) } else { p.group_data_set(&columns, &name) }
                });
                match done {
                    Ok(()) => self.say(format!("{} column(s) are now data set {name}", columns.len())),
                    Err(e) => self.warn(e.to_string()),
                }
            }
        }
    }

    fn show_op_params(&mut self, ctx: &egui::Context) {
        use crate::dialogs::op_params::ParamsOutcome;
        let Some(d) = &mut self.op_params else { return };
        match d.show(ctx) {
            ParamsOutcome::Open => {}
            ParamsOutcome::Closed => self.op_params = None,
            ParamsOutcome::Apply { index, tool } => {
                match self.doc.edit("Operation Parameters", |p| p.set_operation_tool(index, *tool)) {
                    Ok(()) => {
                        self.op_params = None;
                        self.say("The operation ran again with its new settings".to_string());
                    }
                    Err(e) => {
                        if let Some(d) = &mut self.op_params {
                            d.error = Some(e.to_string());
                        }
                    }
                }
            }
        }
    }

    fn show_project_browser(&mut self, ctx: &egui::Context) {
        use crate::dialogs::project_browser::BrowserOutcome;
        let Some(d) = &mut self.project_browser else { return };
        match d.show(ctx, &self.doc) {
            BrowserOutcome::Open => {}
            BrowserOutcome::Closed => self.project_browser = None,
            // The browser stays open, as Find in Project does.
            BrowserOutcome::GoTo(target) => self.go_to_found(target, ctx),
            BrowserOutcome::Set { items, field, value } => {
                let label = format!("Set {}", field.name());
                let n = self.doc.apply(&label, |p| p.set_metadata(&items, field, &value));
                self.say(format!("Set the {} of {n} item(s)", field.name()));
            }
        }
    }

    fn show_flash_fill(&mut self, ctx: &egui::Context) {
        use crate::dialogs::flash_fill::FlashOutcome;
        let Some(d) = &mut self.flash_fill else { return };
        match d.show(ctx, self.doc.project()) {
            FlashOutcome::Open => {}
            FlashOutcome::Closed => self.flash_fill = None,
            FlashOutcome::Fill { column, fill } => {
                self.flash_fill = None;
                match self.doc.edit("Flash Fill", |p| p.apply_flash_fill(column, &fill)) {
                    Ok(()) => self.say("Flash Fill filled the column".to_string()),
                    Err(e) => self.warn(e.to_string()),
                }
            }
            FlashOutcome::Formula { column, formula } => {
                self.flash_fill = None;
                let mode = argos_core::column::RecalcMode::Auto;
                match self.doc.edit("Flash Fill", |p| p.set_column_values_with(column, &formula, None, mode)) {
                    Ok(()) => self.say(format!("Flash Fill set the formula {formula}")),
                    Err(e) => self.warn(e.to_string()),
                }
            }
        }
    }

    fn show_browser_graph(&mut self, ctx: &egui::Context) {
        use crate::dialogs::browser_graph::BrowserOutcome;
        let Some(d) = &mut self.browser_graph else { return };
        match d.show(ctx) {
            BrowserOutcome::Open => {}
            BrowserOutcome::Closed => self.browser_graph = None,
            BrowserOutcome::Apply { graph, layer, plot, by, all } => {
                match self.doc.edit("Browser Graph", |p| p.set_graph_browser_all(graph, layer, plot, by, all)) {
                    Ok(n) => {
                        self.browser_graph = None;
                        self.say(format!("The graph browses {n} datasets"));
                    }
                    Err(e) => self.warn(e.to_string()),
                }
            }
            BrowserOutcome::Remove { graph } => {
                self.browser_graph = None;
                let _ = self
                    .doc
                    .edit("Remove Browser", |p| Ok::<_, std::convert::Infallible>(p.clear_graph_browser(graph)));
                self.say("Removed the graph browser".to_string());
            }
        }
    }

    fn show_graph_slicer(&mut self, ctx: &egui::Context) {
        use crate::dialogs::graph_slicer::SlicerOutcome;
        let Some(d) = &mut self.graph_slicer else { return };
        match d.show(ctx, self.doc.project()) {
            SlicerOutcome::Open => {}
            SlicerOutcome::Closed => self.graph_slicer = None,
            SlicerOutcome::Apply { graph, columns, layer, plot, extract } => {
                let label = if extract { "Extract Slice" } else { "Graph Slicer" };
                let done = self.doc.edit(label, |p| {
                    p.set_graph_slicer_columns(graph, columns)?;
                    p.set_graph_slicer_layer(graph, layer)?;
                    p.set_graph_slicer_plot(graph, plot)?;
                    if extract { p.extract_slice(graph).map(Some) } else { Ok(None) }
                });
                match done {
                    Ok(book) => {
                        self.graph_slicer = None;
                        match book {
                            Some(b) => {
                                self.apply(Action::Focus(b), ctx);
                                self.say("Copied the rows the slicer shows to a new workbook".to_string());
                            }
                            None => self.say("Sliced the graph".to_string()),
                        }
                    }
                    Err(e) => self.warn(e.to_string()),
                }
            }
            SlicerOutcome::Remove { graph } => {
                self.graph_slicer = None;
                let _ = self
                    .doc
                    .edit("Remove Graph Slicer", |p| Ok::<_, std::convert::Infallible>(p.clear_graph_slicer(graph)));
                self.say("Removed the graph slicer".to_string());
            }
        }
    }

    fn show_function_graph(&mut self, ctx: &egui::Context) {
        use crate::dialogs::function_graph::{Curve, FunctionOutcome};
        let Some(d) = &mut self.function_graph else { return };
        let FunctionOutcome::Add { graph, layer, curve, points, kind } = (match d.show(ctx) {
            FunctionOutcome::Open => return,
            FunctionOutcome::Closed => {
                self.function_graph = None;
                self.function_graph_new = false;
                return;
            }
            add => add,
        }) else {
            return;
        };
        let new = std::mem::take(&mut self.function_graph_new);
        let label = if new { "New function plot" } else { "Add function graph" };
        let said = match &curve {
            Curve::Function { expr, .. } => format!("Added y = {expr}"),
            Curve::Parametric { x, y, .. } => format!("Added x = {x}, y = {y}"),
        };
        let made = self.doc.edit(label, |p| -> Result<WindowId, argos_core::project::ProjectError> {
            let graph = if new { p.add_graph(argos_core::template::Template::default()) } else { graph };
            match &curve {
                Curve::Function { expr, from, to } => {
                    p.add_function_graph(graph, layer, expr, (*from, *to), points)?;
                }
                Curve::Parametric { x, y, from, to } => {
                    p.add_parametric_function(graph, layer, x, y, (*from, *to), points)?;
                }
            }
            if let Some(plot) =
                p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)).and_then(|l| l.plots.last_mut())
            {
                plot.kind = kind;
            }
            Ok(graph)
        });
        match made {
            Ok(graph) => {
                self.function_graph = None;
                if new {
                    self.focus(graph);
                }
                self.say(said);
            }
            Err(e) => {
                self.function_graph_new = new;
                self.warn(e.to_string());
            }
        }
    }

    /// Plot > Statistics > QC (X bar R) Chart's subgroup prompt (T111).
    fn show_qc_chart(&mut self, ctx: &egui::Context) {
        use crate::dialogs::qc_chart::QcOutcome;
        let Some(d) = &mut self.qc_chart else { return };
        let (column, size, sigma) = match d.show(ctx) {
            QcOutcome::Open => return,
            QcOutcome::Closed => {
                self.qc_chart = None;
                return;
            }
            QcOutcome::Make { column, size, sigma } => (column, size, sigma),
        };
        let prompt = self.qc_chart.take();
        match self.doc.edit("QC (X bar R) Chart", |p| p.plot_qc_xbar_r_sigma(column, size, sigma)) {
            Ok((_, graph)) => {
                self.focus(graph);
                self.say(format!("Made an X bar R chart in subgroups of {size}"));
            }
            // A refused Num Sigma: the prompt stays open with the message, to type another.
            Err(e @ argos_core::project::ProjectError::QcLimits) => {
                self.qc_chart = prompt.map(|mut d| {
                    d.error = Some(e.to_string());
                    d
                });
            }
            Err(e) => self.warn(e.to_string()),
        }
    }

    /// Plot > Statistics > Run Chart's window (T270): OK makes the workbook and graph, one undo step.
    fn show_run_chart(&mut self, ctx: &egui::Context) {
        use crate::dialogs::run_chart::RunChartOutcome;
        let Some(d) = &mut self.run_chart else { return };
        let (column, groups, stat, points, how) = match d.show(ctx) {
            RunChartOutcome::Open => return,
            RunChartOutcome::Closed => {
                self.run_chart = None;
                return;
            }
            RunChartOutcome::Make { column, groups, stat, points } => {
                let how = match groups {
                    argos_core::runchart::RunGroups::Size(size) => format!("of {size}"),
                    argos_core::runchart::RunGroups::Column(g) => format!("by column {}", d.group_name(g)),
                };
                (column, groups, stat, points, how)
            }
        };
        self.run_chart = None;
        match self.doc.edit("Run Chart", |p| p.plot_run_chart(column, groups, stat, points)) {
            Ok((_, graph)) => {
                self.focus(graph);
                self.say(format!("Made a run chart in subgroups {how}"));
            }
            Err(e) => self.warn(e.to_string()),
        }
    }

    /// Plot > Statistics > Grouped Histogram's window (T271): OK makes the workbook and graph, one undo step.
    fn show_grouped_hist(&mut self, ctx: &egui::Context) {
        use crate::dialogs::grouped_hist::GroupedHistOutcome;
        let Some(d) = &mut self.grouped_hist else { return };
        let (data, group, separate) = match d.show(ctx) {
            GroupedHistOutcome::Open => return,
            GroupedHistOutcome::Closed => {
                self.grouped_hist = None;
                return;
            }
            GroupedHistOutcome::Make { data, group, separate } => (data, group, separate),
        };
        self.grouped_hist = None;
        match self.doc.edit("Grouped Histogram", |p| p.plot_grouped_histogram(data, group, separate)) {
            Ok((_, graph)) => {
                self.focus(graph);
                self.say("Made a grouped histogram".to_string());
            }
            Err(e) => self.warn(e.to_string()),
        }
    }

    /// Plot > Statistics > Scatter Matrix's options (T114): OK makes the graph, one undo step.
    fn show_scatter_matrix(&mut self, ctx: &egui::Context) {
        use crate::dialogs::scatter_matrix::ScatterMatrixOutcome;
        let Some(d) = &mut self.scatter_matrix else { return };
        let (columns, options) = match d.show(ctx) {
            ScatterMatrixOutcome::Open => return,
            ScatterMatrixOutcome::Closed => {
                self.scatter_matrix = None;
                return;
            }
            ScatterMatrixOutcome::Make { columns, options } => (columns, options),
        };
        self.scatter_matrix = None;
        let made = self.doc.edit("Scatter Matrix", |p| {
            let graph = p.plot_scatter_matrix(&columns, &options)?;
            argos_plot::fit_scatter_matrix_labels(p, graph);
            Ok::<_, argos_core::project::ProjectError>(graph)
        });
        match made {
            Ok(graph) => {
                self.focus(graph);
                self.say(format!("Plotted a scatter matrix of {} columns", columns.len()));
            }
            Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
        }
    }

    /// Plot > Statistics > 2D Kernel Density's settings (T782): OK makes the graph, one undo step.
    fn show_kde2d(&mut self, ctx: &egui::Context) {
        use crate::dialogs::kde2d::Kde2dOutcome;
        let Some(d) = &mut self.kde2d else { return };
        match d.show(ctx) {
            Kde2dOutcome::Open => {}
            Kde2dOutcome::Closed => self.kde2d = None,
            Kde2dOutcome::Make => match self.doc.edit("2D Kernel Density", |p| d.make(p)) {
                Ok(graph) => {
                    self.kde2d = None;
                    self.focus(graph);
                    self.say("Plotted a 2D kernel density".to_string());
                }
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            },
        }
    }

    /// Plot > Specialized > Wind Rose - Raw Data's settings (T807): OK makes the graph and its sheet, one undo step.
    fn show_wind_rose(&mut self, ctx: &egui::Context) {
        use crate::dialogs::wind_rose::WindRoseOutcome;
        let Some(d) = &mut self.wind_rose else { return };
        match d.show(ctx) {
            WindRoseOutcome::Open => {}
            WindRoseOutcome::Closed => self.wind_rose = None,
            WindRoseOutcome::Make => match self.doc.edit("Wind Rose", |p| d.make(p)) {
                Ok(graph) => {
                    self.wind_rose = None;
                    self.focus(graph);
                    self.say("Plotted a wind rose".to_string());
                }
                Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
            },
        }
    }

    /// Plot > Graph Maker... (T640): Create Graph makes the graph in one undo step and shows it.
    fn show_graph_maker(&mut self, ctx: &egui::Context) {
        use crate::dialogs::graph_maker::GraphMakerOutcome;
        let Some(d) = &mut self.graph_maker else { return };
        match d.show(ctx, &self.doc) {
            GraphMakerOutcome::Open => {}
            GraphMakerOutcome::Closed => self.graph_maker = None,
            GraphMakerOutcome::Create(spec) => match self.doc.edit("Graph Maker", |p| p.graph_maker(&spec)) {
                Ok(graph) => {
                    self.graph_maker = None;
                    self.focus(graph);
                    self.say("Made the graph with the Graph Maker".to_string());
                }
                Err(e) => self.warn(e.to_string()),
            },
        }
    }

    fn show_batch_plot(&mut self, ctx: &egui::Context) {
        use crate::dialogs::batch_plot::BatchOutcome;
        let Some(d) = &mut self.batch_plot else { return };
        let made = match d.show(ctx) {
            BatchOutcome::Open => return,
            BatchOutcome::Closed => {
                self.batch_plot = None;
                return;
            }
            BatchOutcome::Sheets { graph, sheets, by, names } => self.doc.edit("Duplicate (batch plotting)", |p| {
                p.batch_plot_sheets(graph, &sheets, by).inspect(|ids| names.apply(p, ids))
            }),
            BatchOutcome::Books { graph, books, sheets, by, names } => {
                self.doc.edit("Duplicate (batch plotting)", |p| {
                    p.batch_plot_books(graph, &books, sheets, by).inspect(|ids| names.apply(p, ids))
                })
            }
            BatchOutcome::Columns { graph, columns, associated_x, names } => {
                self.doc.edit("Duplicate (batch plotting)", |p| {
                    p.batch_plot_columns(graph, &columns, associated_x).inspect(|ids| names.apply(p, ids))
                })
            }
        };
        self.batch_plot = None;
        match made {
            Ok(ids) => {
                for id in &ids {
                    self.focus(*id);
                }
                self.say(format!("Made {} graph(s)", ids.len()));
            }
            Err(e) => self.warn(e.to_string()),
        }
    }

    /// Activates what a Find in Project hit or a Project Browser row leads to: its folder, window, sheet or column.
    fn go_to_found(&mut self, target: crate::project_find::FindTarget, ctx: &egui::Context) {
        use crate::project_find::FindTarget;
        if let Some(window) = target.window_id() {
            let project = self.doc.project();
            if project.window(window).is_none() {
                return;
            }
            if explorer::shown_windows(project, &self.panels.explorer.folder)
                .is_some_and(|shown| !shown.contains(&window))
            {
                let folder = explorer::home(&project.root, window);
                self.apply(Action::GoToFolder(folder), ctx);
            }
            self.apply(Action::Focus(window), ctx);
        }
        match target {
            FindTarget::Folder(path) => self.apply(Action::GoToFolder(path), ctx),
            FindTarget::Window(_) => {}
            FindTarget::Sheet { book, sheet } => self.apply(Action::SelectSheet { book, sheet }, ctx),
            // Origin 2016 shows the sheet and selects nothing in it (measured, workbook-model 13j).
            FindTarget::Column { book, sheet, .. } => self.apply(Action::SelectSheet { book, sheet }, ctx),
            FindTarget::Cell { book, sheet, column, row } => {
                self.apply(Action::SelectSheet { book, sheet }, ctx);
                if let Some(sheet) = self.doc.project().workbook(book).and_then(|b| b.sheets.get(sheet))
                    && let Some(col) = sheet.column_index(column)
                    && !sheet.columns[col].hidden
                    && sheet.row_shown(row)
                    && sheet.note(column, row).is_some()
                {
                    self.books.entry(book).or_default().go_to(sheet, col, row);
                }
            }
        }
    }

    /// Find in Project stays open when a hit activates its folder, window, sheet or column.
    fn show_find_project(&mut self, ctx: &egui::Context) {
        use crate::dialogs::find_project::FindProjectOutcome;
        let Some(d) = &mut self.find_project else { return };
        let outcome = d.show(ctx, self.doc.project(), &self.panels.explorer.folder);
        self.find_spec = d.spec.clone();
        match outcome {
            FindProjectOutcome::Open => {}
            FindProjectOutcome::Closed => self.find_project = None,
            FindProjectOutcome::Go(target) => self.go_to_found(target, ctx),
        }
    }

    /// Navigate Worksheets can activate a sheet or commit the displayed tab order.
    fn show_sheet_navigate(&mut self, ctx: &egui::Context) {
        use crate::dialogs::sheet_navigate::NavigateOutcome;
        let Some(mut dialog) = self.sheet_navigate.take() else { return };
        // Other dialogs may still hold worksheet indices from the current order.
        let can_reorder = !self.dialog_open();
        match dialog.show(ctx, self.doc.project(), can_reorder) {
            NavigateOutcome::Open => self.sheet_navigate = Some(dialog),
            NavigateOutcome::Closed => {}
            NavigateOutcome::Go { book, sheet } => {
                self.apply(Action::SelectSheet { book, sheet }, ctx);
            }
            NavigateOutcome::Reorder { book, order } => {
                if self.doc.apply("Reorder worksheets", |project| {
                    project.workbook_mut(book).is_some_and(|workbook| workbook.reorder_sheets(&order))
                }) {
                    dialog.reordered(&order);
                }
                self.sheet_navigate = Some(dialog);
            }
            NavigateOutcome::Act { book, sheets, action } => {
                self.navigate_action(book, &sheets, action, &mut dialog, ctx);
                self.sheet_navigate = Some(dialog);
            }
        }
    }

    /// An item of Navigate Worksheets' Actions menu (T180, T93) on `sheets`; each is one undo step. As in
    /// Origin 2016, Duplicate, Duplicate Without Data and Clear All Data keep the active sheet and the
    /// dialog's selection (the copies go after the last sheet).
    fn navigate_action(
        &mut self,
        book: WindowId,
        sheets: &[usize],
        action: crate::dialogs::sheet_navigate::NavAction,
        dialog: &mut crate::dialogs::sheet_navigate::SheetNavigateDialog,
        ctx: &egui::Context,
    ) {
        use crate::dialogs::sheet_navigate::NavAction;
        let Some(b) = self.doc.project().workbook(book) else { return };
        let count = b.sheets.len();
        let sheets: Vec<usize> = sheets.iter().copied().filter(|&s| s < count).collect();
        if sheets.is_empty() {
            return;
        }
        match action {
            NavAction::Activate => {
                self.apply(Action::SelectSheet { book, sheet: sheets[0] }, ctx);
                dialog.reset(sheets[0]);
                return;
            }
            NavAction::Move(to) => {
                let order = b.moved_order(&sheets, to);
                if self.doc.apply("Move worksheets", |p| p.workbook_mut(book).is_some_and(|w| w.reorder_sheets(&order)))
                {
                    dialog.reordered(&order);
                }
                return;
            }
            NavAction::Duplicate | NavAction::DuplicateWithoutData => {
                let (label, with_data) = if action == NavAction::Duplicate {
                    ("Duplicate sheets", true)
                } else {
                    ("Duplicate sheets without data", false)
                };
                let active = b.active_sheet;
                if let Err(e) = self.doc.edit(label, |p| {
                    for &s in &sheets {
                        if with_data {
                            p.duplicate_sheet(book, s)?;
                        } else {
                            p.duplicate_sheet_without_data(book, s)?;
                        }
                    }
                    if let Some(w) = p.workbook_mut(book) {
                        w.active_sheet = active;
                    }
                    Ok::<_, argos_core::project::ProjectError>(())
                }) {
                    self.warn(e.to_string());
                }
                return;
            }
            NavAction::MoveToNewBook | NavAction::DuplicateToNewBook => {
                let moving = action == NavAction::MoveToNewBook;
                let (label, done) = if moving {
                    ("Move sheets to new book", "Moved")
                } else {
                    ("Duplicate sheets to new book", "Copied")
                };
                match self.doc.edit(label, |p| {
                    if moving {
                        p.move_sheets_to_new_book(book, &sheets)
                    } else {
                        p.duplicate_sheets_to_new_book(book, &sheets)
                    }
                }) {
                    Ok(new) => {
                        let name = self.doc.project().workbook(new).map(|w| w.name.clone()).unwrap_or_default();
                        self.say(format!("{done} {} sheet(s) to {name}", sheets.len()));
                    }
                    Err(e) => {
                        self.warn(e.to_string());
                        return;
                    }
                }
            }
            NavAction::MoveToBook(to) => {
                match self.doc.edit("Move sheets to book", |p| p.move_sheets_to_book(book, &sheets, to)) {
                    Ok(()) => {
                        let name = self.doc.project().workbook(to).map(|w| w.name.clone()).unwrap_or_default();
                        self.say(format!("Moved {} sheet(s) to {name}", sheets.len()));
                    }
                    Err(e) => {
                        self.warn(e.to_string());
                        return;
                    }
                }
            }
            NavAction::ExcludeFromPlotting => {
                let all = sheets.iter().all(|&s| b.sheets[s].exclude_from_plotting);
                self.doc.apply("Exclude from plotting dialogs", |p| {
                    if let Some(w) = p.workbook_mut(book) {
                        for &s in &sheets {
                            w.sheets[s].exclude_from_plotting = !all;
                        }
                    }
                });
                return;
            }
            NavAction::ClearData => {
                self.doc.apply("Clear worksheet data", |p| {
                    for &s in &sheets {
                        p.clear_sheet(book, s);
                    }
                });
                if let Some(state) = self.books.get_mut(&book) {
                    state.clear_selection();
                }
                return;
            }
            NavAction::Delete => {
                // Origin 2016 deletes the workbook when every sheet is deleted (measured 2026-12-02).
                if sheets.len() >= count {
                    self.apply(Action::DeleteWindow(book), ctx);
                    return;
                }
                let ids: Vec<ColumnId> =
                    sheets.iter().flat_map(|&s| b.sheets[s].columns.iter().map(|c| c.id)).collect();
                self.doc.apply("Delete sheets", |p| {
                    delete_columns(p, &ids);
                    if let Some(w) = p.workbook_mut(book) {
                        let active = w.active_sheet;
                        for &s in sheets.iter().rev() {
                            w.sheets.remove(s);
                        }
                        // The active sheet stays active when it is kept; else the sheet now in its place.
                        let before = sheets.iter().filter(|&&s| s < active).count();
                        w.active_sheet = if sheets.contains(&active) {
                            active.saturating_sub(before).min(w.sheets.len() - 1)
                        } else {
                            active - before
                        };
                    }
                });
            }
        }
        if let Some(state) = self.books.get_mut(&book) {
            state.clear_selection();
        }
        let active = self.doc.project().workbook(book).map_or(0, |w| w.active_sheet);
        dialog.reset(active);
    }

    /// Copy Columns to: OK copies the columns, one undo step.
    fn show_copy_columns(&mut self, ctx: &egui::Context) {
        use crate::dialogs::copy_columns::CopyColumnsOutcome;
        let Some(d) = &mut self.copy_columns else { return };
        match d.show(ctx, self.doc.project()) {
            CopyColumnsOutcome::Open => {}
            CopyColumnsOutcome::Closed => self.copy_columns = None,
            CopyColumnsOutcome::Copy { columns, dest, parts } => {
                match self.doc.edit("Copy columns", |p| p.copy_columns_to(&columns, dest, parts)) {
                    Ok((book, ids)) => {
                        self.copy_columns = None;
                        let name = self.doc.project().workbook(book).map(|b| b.name.clone()).unwrap_or_default();
                        self.say(format!("Copied {} column(s) to {name}", ids.len()));
                    }
                    Err(e) => d.set_problem(e.to_string()),
                }
            }
            CopyColumnsOutcome::Mirror { columns, dest, parts } => {
                match self.doc.edit("Mirror columns", |p| p.mirror_columns_to(&columns, dest, parts)) {
                    Ok((book, ids)) => {
                        self.copy_columns = None;
                        let name = self.doc.project().workbook(book).map(|b| b.name.clone()).unwrap_or_default();
                        self.say(format!("Mirrored {} column(s) in {name}; they follow their sources", ids.len()));
                    }
                    Err(e) => d.set_problem(e),
                }
            }
        }
    }

    /// Set Sampling Interval and Show X Column: OK changes every chosen column, one undo step.
    fn show_sampling(&mut self, ctx: &egui::Context) {
        use crate::dialogs::sampling::{SamplingOutcome, ShowXOutcome};
        if let Some(d) = &mut self.sampling {
            match d.show(ctx) {
                SamplingOutcome::Open => {}
                SamplingOutcome::Closed => self.sampling = None,
                SamplingOutcome::Set { columns, x0, inc, long_name, units } => {
                    let set = self.doc.edit("Set sampling interval", |p| {
                        p.set_sampling_interval(&columns, x0, inc, &long_name, &units)
                    });
                    match set {
                        Ok(()) => {
                            self.sampling = None;
                            let what = if x0 == 1.0 && inc == 1.0 {
                                "Cleared the sampling interval"
                            } else {
                                "Set the sampling interval"
                            };
                            self.say(format!("{what} of {} column(s)", columns.len()));
                        }
                        Err(e) => d.set_problem(e.to_string()),
                    }
                }
            }
        }
        if let Some(d) = &mut self.show_x {
            match d.show(ctx) {
                ShowXOutcome::Open => {}
                ShowXOutcome::Closed => self.show_x = None,
                ShowXOutcome::Show { columns, clear } => {
                    let shown = self.doc.edit("Show X column", |p| {
                        for c in &columns {
                            p.show_x_column(*c, clear)?;
                        }
                        Ok::<(), argos_core::sampling::SamplingError>(())
                    });
                    match shown {
                        Ok(()) => {
                            self.show_x = None;
                            self.say(format!("Showed the X of {} column(s)", columns.len()));
                        }
                        Err(e) => d.set_problem(e.to_string()),
                    }
                }
            }
        }
    }

    /// The Fill Column With pattern window: OK fills every chosen column, one undo step.
    fn show_fill_pattern(&mut self, ctx: &egui::Context) {
        use crate::dialogs::fill_pattern::FillOutcome;
        let Some(d) = &mut self.fill_pattern else { return };
        match d.show(ctx) {
            FillOutcome::Open => {}
            FillOutcome::Closed => self.fill_pattern = None,
            FillOutcome::Fill(columns, pattern) => {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(1, |t| t.as_nanos() as u64);
                let filled = self.doc.edit("Fill column", |p| {
                    let mut rows = 0;
                    for (k, c) in columns.iter().enumerate() {
                        rows = p.fill_pattern(*c, &pattern, seed.wrapping_add(k as u64))?;
                    }
                    Ok::<usize, argos_core::fill_pattern::FillError>(rows)
                });
                match filled {
                    Ok(rows) => {
                        self.fill_pattern = None;
                        self.say(format!("Filled {} column(s), {rows} rows each", columns.len()));
                    }
                    Err(e) => d.set_problem(e.to_string()),
                }
            }
        }
    }

    /// Reads the template names again after a change.
    fn refresh_user_templates(&mut self) {
        use argos_io::user_templates::{TemplateKind, names_of};
        let dir = self.startup.templates_dir.as_deref();
        self.user_templates = dir.map(|d| names_of(d, TemplateKind::Graph)).unwrap_or_default();
        self.user_book_templates = dir.map(|d| names_of(d, TemplateKind::Workbook)).unwrap_or_default();
    }

    /// The Save Template As prompt and the Manage window.
    /// Batch Peak Analysis Using Theme... (T169): the window on the given curves, or the curves a plot of
    /// the active sheet would show; columns without numbers are left out.
    fn open_batch_peaks(&mut self, book: WindowId, columns: Vec<ColumnId>) {
        let project = self.doc.project();
        let columns: Vec<ColumnId> = if columns.is_empty() {
            let sheet = project.workbook(book).map(|b| b.active_sheet).unwrap_or(0);
            project.default_plot_columns(book, sheet, Template::Line)
        } else {
            columns.into_iter().filter(|id| project.column(*id).is_some_and(|c| c.data.is_numeric())).collect()
        };
        let names: Vec<String> =
            columns.iter().filter_map(|id| project.column(*id).map(|c| c.short_name.clone())).collect();
        let themes_path = self.startup.peak_themes_path.as_deref();
        let themes = themes_path.map(argos_io::peak_themes::list).unwrap_or_default();
        let problem = themes_path.and_then(argos_io::peak_themes::problem);
        self.batch_peaks =
            Some(crate::dialogs::batch_peaks::BatchPeaksDialog::new(themes, columns, names.join(", "), problem));
    }

    fn show_batch_peaks(&mut self, ctx: &egui::Context) {
        use crate::dialogs::batch_peaks::BatchPeaksOutcome;
        let Some(d) = &mut self.batch_peaks else { return };
        match d.show(ctx) {
            BatchPeaksOutcome::Open => {}
            BatchPeaksOutcome::Closed => self.batch_peaks = None,
            BatchPeaksOutcome::Run(name) => {
                let columns = d.columns.clone();
                let theme =
                    self.startup.peak_themes_path.as_deref().and_then(|p| argos_io::peak_themes::load(p, &name));
                let Some(theme) = theme else {
                    d.set_error(format!("The theme {name} is no longer saved"));
                    return;
                };
                let request = argos_core::analysis::Request {
                    columns,
                    rows: argos_core::analysis::RowRange::All,
                    tool: argos_core::analysis::Tool::PeakChain(theme.spec),
                };
                let made = self.doc.edit("Batch peak analysis", |p| {
                    p.analyze_to(&request, &argos_core::analysis::OutputTarget::default())
                });
                match made {
                    Ok(report) => {
                        self.batch_peaks = None;
                        self.say(format!("Batch peak analysis with the theme {}: {}", theme.name, report.message));
                    }
                    Err(e) => {
                        if let Some(d) = &mut self.batch_peaks {
                            d.set_error(e.to_string());
                        }
                    }
                }
            }
        }
    }

    /// A data cell's Insert Sparklines... (T200): the column picker.
    fn show_cell_sparkline_picker(&mut self, ctx: &egui::Context) {
        use crate::dialogs::cell_sparkline::CellSparklineOutcome;
        let Some(p) = &mut self.cell_sparkline_picker else { return };
        match p.show(ctx) {
            CellSparklineOutcome::Open => {}
            CellSparklineOutcome::Closed => self.cell_sparkline_picker = None,
            CellSparklineOutcome::Pick(source) => {
                let (column, row) = (p.column, p.row);
                self.cell_sparkline_picker = None;
                self.apply(Action::SetCellSparkline { column, row, source: Some(source) }, ctx);
            }
        }
    }

    /// Add Graph as Sheet... (T190): the graph picker.
    fn show_graph_sheet_picker(&mut self, ctx: &egui::Context) {
        use crate::dialogs::graph_sheet::GraphSheetOutcome;
        let Some(p) = &mut self.graph_sheet_picker else { return };
        match p.show(ctx) {
            GraphSheetOutcome::Open => {}
            GraphSheetOutcome::Closed => self.graph_sheet_picker = None,
            GraphSheetOutcome::Pick(graph) => {
                let target = p.target;
                self.graph_sheet_picker = None;
                use crate::dialogs::graph_sheet::PickTarget;
                let action = match target {
                    PickTarget::Sheet(book) => Action::AddGraphSheet { book, graph },
                    PickTarget::Cell { column, row } => Action::SetCellGraph { column, row, graph: Some(graph) },
                };
                self.apply(action, ctx);
            }
        }
    }

    /// Worksheet > Name Manager... (T434).
    fn show_name_manager(&mut self, ctx: &egui::Context) {
        use crate::dialogs::name_cell::NameManagerOutcome;
        let Some(m) = &mut self.name_manager else { return };
        let Some(w) = self.doc.project().workbook(m.book) else {
            self.name_manager = None;
            return;
        };
        let names: Vec<(String, String)> = w
            .names
            .iter()
            .map(|n| (n.name.clone(), w.name_reference(n).unwrap_or_else(|| "(its column is gone)".to_string())))
            .collect();
        let title = w.name.clone();
        let book = m.book;
        match m.show(ctx, &title, &names) {
            NameManagerOutcome::Open => {}
            NameManagerOutcome::Closed => self.name_manager = None,
            NameManagerOutcome::Delete(name) => self.apply(Action::DeleteName { book, name }, ctx),
            NameManagerOutcome::Change { old, name, reference } => {
                self.apply(Action::ChangeName { book, old, name, reference }, ctx)
            }
        }
    }

    /// A data cell's Define Name... (T396).
    fn show_name_cell(&mut self, ctx: &egui::Context) {
        use crate::dialogs::name_cell::NameCellOutcome;
        let Some(d) = &mut self.name_cell else { return };
        match d.show(ctx) {
            NameCellOutcome::Open => {}
            NameCellOutcome::Closed => self.name_cell = None,
            NameCellOutcome::Define(name) => {
                let (column, row, last, last_column) = (d.column, d.row, d.last, d.last_column);
                self.apply(Action::SetCellName { column, row, last, last_column, name }, ctx);
            }
        }
    }

    /// The first and last selected rows when the selection is several cells of `column` alone and holds
    /// `row` (T400).
    fn selected_block_of(&self, column: ColumnId, row: usize) -> Option<(ColumnId, ColumnId, usize, usize)> {
        // T432: the selected block of cells when it holds this cell and is more than one cell: its first and last
        // columns and rows.
        let project = self.doc.project();
        let (book, _, _) = project.locate(column)?;
        let sheet = book.sheets.get(book.active_sheet)?;
        let index = sheet.column_index(column)?;
        let target = self.books.get(&book.id)?.target(sheet)?;
        let rows = target.rows;
        let (lo, hi) = (*target.columns.iter().min()?, *target.columns.iter().max()?);
        let contiguous = target.columns.len() == hi - lo + 1;
        let inside = contiguous && (lo..=hi).contains(&index) && rows.contains(&row);
        let more = rows.len() > 1 || hi > lo;
        (inside && more).then(|| (sheet.columns[lo].id, sheet.columns[hi].id, rows.start, rows.end - 1))
    }

    /// Send Graphs to PowerPoint... (T232): the window, then the file picker and the file.
    fn show_send_ppt(&mut self, ctx: &egui::Context) {
        use crate::dialogs::send_ppt::SendPptOutcome;
        let Some(d) = &mut self.send_ppt else { return };
        match d.show(ctx) {
            SendPptOutcome::Open => {}
            SendPptOutcome::Closed => self.send_ppt = None,
            SendPptOutcome::Send { graphs, word } => {
                self.send_ppt = None;
                let (filter, ext) = if word { ("Word document", "docx") } else { ("PowerPoint presentation", "pptx") };
                let picked = crate::file_dialog::FileDialog::new()
                    .set_title("Send Graphs to PowerPoint")
                    .add_filter(filter, &[ext])
                    .set_file_name(format!("Graphs.{ext}"))
                    .save_file();
                if let Some(path) = picked {
                    self.apply(Action::WriteGraphDocument { graphs, path }, ctx);
                }
            }
        }
    }

    /// File > Batch Processing... (T165): the window, its file picker and the run.
    fn show_batch(&mut self, ctx: &egui::Context) {
        use crate::dialogs::batch_process::BatchOutcome;
        let Some(d) = &mut self.batch else { return };
        match d.show(ctx) {
            BatchOutcome::Open => {}
            BatchOutcome::Closed => self.batch = None,
            BatchOutcome::AddFiles => {
                if let Some(files) =
                    crate::file_dialog::FileDialog::new().set_title("Batch Processing: data files").pick_files()
                {
                    d.add_files(files);
                }
            }
            BatchOutcome::Run { template, files, summary, report } => {
                match self.run_batch(&template, &files, summary.as_ref(), report.as_ref()) {
                    Ok(()) => self.batch = None,
                    Err(e) => {
                        if let Some(d) = &mut self.batch {
                            d.set_error(e);
                        }
                    }
                }
            }
        }
    }

    /// Reads every file and makes one book per file from the workbook template `name`, then with a
    /// `summary` (T233) the summary book (and deletes the books made when asked), all in one undo
    /// step ("Batch processing"). Files that cannot be read are skipped and named in the status
    /// line; an error only when no book could be made.
    pub(crate) fn run_batch(
        &mut self,
        name: &str,
        files: &[PathBuf],
        summary: Option<&crate::dialogs::batch_process::BatchSummary>,
        report: Option<&crate::dialogs::batch_process::BatchReport>,
    ) -> Result<(), String> {
        let dir = self.startup.templates_dir.clone().ok_or("there is no template folder")?;
        let template = argos_io::user_templates::load_book(&dir, name).map_err(|e| e.to_string())?;
        let mut read = Vec::new();
        let mut failed = Vec::new();
        for path in files {
            match argos_io::import_file(path, argos_io::ImportKind::Auto, &Default::default(), &Default::default()) {
                Ok(imported) => {
                    let title = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    read.push((title, imported.workbook));
                }
                Err(e) => failed.push(format!("{}: {e}", path.display())),
            }
        }
        if read.is_empty() {
            return Err(format!("No file could be read. {}", failed.join("; ")));
        }
        let request = summary.map(|s| argos_core::BatchSummaryRequest {
            sheet: s.sheet.clone(),
            identifier: s.identifier.clone(),
            delete_books: s.delete_books,
        });
        let run = self.doc.apply("Batch processing", |p| p.batch_process(&template, &read, request.as_ref()));
        let (made, summary_book) = (run.books, run.summary);
        if let Some(book) = summary_book.or(made.last().map(|m| m.book)) {
            self.focus(book);
        }
        let problems: Vec<String> = made.iter().flat_map(|m| m.problems.iter().cloned()).collect();
        let mut text = format!("Batch processing: {} workbook(s) from the template {}", made.len(), template.name);
        if let Some(s) = summary {
            match summary_book.and_then(|b| self.doc.project().workbook(b)) {
                Some(b) if s.delete_books => {
                    text.push_str(&format!("; summary of {} in {} (the books were deleted)", s.sheet, b.name));
                }
                Some(b) => text.push_str(&format!("; summary of {} in {}", s.sheet, b.name)),
                None => text.push_str(&format!("; no book has the sheet {}, so there is no summary", s.sheet)),
            }
        }
        // T583: the linked report, re-pointed at each book made, written for each file.
        let mut report_problems = Vec::new();
        if let Some(r) = report {
            let project = self.doc.project();
            match project.notes_window(r.notes) {
                None => report_problems.push("the report's Notes window is gone".to_string()),
                Some(notes) => {
                    let made_books: Vec<(argos_core::WindowId, String)> =
                        made.iter().zip(&read).map(|(m, (title, _))| (m.book, title.clone())).collect();
                    let file_reports = argos_ops::report::FileReports {
                        text: &notes.text,
                        book: &r.book,
                        folder: &r.folder,
                        markdown: r.markdown,
                    };
                    let (written, problems) =
                        argos_ops::report::write_file_reports(project, &file_reports, &made_books);
                    report_problems.extend(problems);
                    text.push_str(&format!("; {written} report(s) in {}", r.folder.display()));
                }
            }
        }
        if !report_problems.is_empty() {
            text.push_str(&format!("; report problems: {}", report_problems.join("; ")));
        }
        if !failed.is_empty() {
            text.push_str(&format!("; not read: {}", failed.join("; ")));
        }
        if !problems.is_empty() {
            text.push_str(&format!("; analysis problems: {}", problems.join("; ")));
        }
        if failed.is_empty()
            && problems.is_empty()
            && report_problems.is_empty()
            && (summary.is_none() || summary_book.is_some())
        {
            self.say(text);
        } else {
            self.warn(text);
        }
        Ok(())
    }

    fn show_template_windows(&mut self, ctx: &egui::Context) {
        use crate::dialogs::user_templates::{ManagerOutcome, PromptOutcome};
        let dir = self.startup.templates_dir.clone();
        if let Some(prompt) = &mut self.template_prompt {
            match prompt.show(ctx) {
                PromptOutcome::Open => {}
                PromptOutcome::Closed => self.template_prompt = None,
                PromptOutcome::Save(name) => {
                    let window = prompt.window;
                    let book = prompt.kind == argos_io::user_templates::TemplateKind::Workbook;
                    let analysis = prompt.analysis;
                    let mut runs = 0;
                    let project = self.doc.project();
                    let made =
                        dir.as_deref().ok_or_else(|| "there is no template folder".to_string()).and_then(|dir| {
                            if book {
                                let b = project.workbook(window).ok_or("the workbook was closed")?;
                                let t = if analysis {
                                    argos_core::BookTemplate::analysis_from_workbook(&name, project, window)
                                        .ok_or("the workbook was closed")?
                                } else {
                                    argos_core::BookTemplate::from_workbook(&name, b)
                                };
                                runs = t.links.len();
                                argos_io::user_templates::save_book(dir, &t).map_err(|e| e.to_string())
                            } else {
                                let g = project.graph(window).ok_or("the graph was closed")?;
                                let t = argos_core::UserTemplate::from_graph(&name, g).map_err(|e| e.to_string())?;
                                argos_io::user_templates::save(dir, &t).map_err(|e| e.to_string())
                            }
                        });
                    match made {
                        Ok(saved) => {
                            self.template_prompt = None;
                            self.refresh_user_templates();
                            let verb = if saved.replaced { "Replaced" } else { "Saved" };
                            let place = if book { "File > New > From Template" } else { "Plot > User Templates" };
                            if analysis {
                                self.say(format!(
                                    "{verb} the analysis template {} with {runs} recalculating analysis run(s) ({place})",
                                    saved.name
                                ));
                            } else {
                                self.say(format!("{verb} the template {} ({place})", saved.name));
                            }
                        }
                        Err(e) => prompt.set_error(e),
                    }
                }
            }
        }
        if let Some(m) = &mut self.template_manager {
            let outcome = m.show(ctx, dir.as_deref());
            let Some(dir) = dir else { return };
            match outcome {
                ManagerOutcome::Open => {}
                ManagerOutcome::Closed => self.template_manager = None,
                ManagerOutcome::Rename { kind, from, to } => {
                    match argos_io::user_templates::rename_of(&dir, &from, &to, kind) {
                        Ok(new) => {
                            self.refresh_user_templates();
                            if let Some(m) = &mut self.template_manager {
                                m.set_names(self.user_templates.clone(), self.user_book_templates.clone());
                                m.select(kind, &new);
                            }
                        }
                        Err(e) => m.set_error(e.to_string()),
                    }
                }
                ManagerOutcome::Delete(kind, name) => match argos_io::user_templates::delete_of(&dir, &name, kind) {
                    Ok(_) => {
                        self.refresh_user_templates();
                        if let Some(m) = &mut self.template_manager {
                            m.set_names(self.user_templates.clone(), self.user_book_templates.clone());
                        }
                    }
                    Err(e) => m.set_error(e.to_string()),
                },
            }
        }
    }

    /// Plot > Line + Symbol > Line Series (T82): the selected Y columns (else the sheet's), two or more.
    fn plot_line_series(&mut self, book: WindowId, columns: Vec<ColumnId>) {
        let ys = self.plot_y_columns(book, columns, Template::LineSeries);
        let made = self.doc.edit("Line Series", |p| p.plot_line_series(&ys));
        match made {
            Ok(_) => self.say(format!("Line Series of {} column(s)", ys.len())),
            Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
        }
    }

    /// Plot > Symbol > Y Error: a scatter plot; the error bars come from the Y error column that
    /// follows each Y column (Column > Set As > Y Error).
    fn plot_y_error(&mut self, book: WindowId, columns: Vec<ColumnId>, x: bool) {
        let ys = self.plot_y_columns(book, columns, Template::Scatter);
        if ys.is_empty() {
            self.warn("Nothing to plot: select one or more numeric Y columns".to_string());
            return;
        }
        let project = self.doc.project();
        let count = |xerr: bool| {
            ys.iter()
                .filter(|y| {
                    project.locate(**y).is_some_and(|(_, sheet, _)| {
                        sheet.column_index(**y).is_some_and(|i| {
                            if xerr { sheet.x_error_for(i).is_some() } else { sheet.y_error_for(i).is_some() }
                        })
                    })
                })
                .count()
        };
        let (with_y, with_x) = (count(false), if x { count(true) } else { 0 });
        let what = if x { "X or Y error" } else { "Y error" };
        let made = self.doc.edit("Plot error bars", |p| {
            let graph = p.plot_columns(Template::Scatter, &ys)?;
            if !x {
                // Y Error shows no X error bars even when the sheet has an X error column.
                if let Some(g) = p.graph_mut(graph) {
                    g.layers.iter_mut().flat_map(|l| l.plots.iter_mut()).for_each(|pl| pl.x_error = None);
                }
            }
            Ok::<_, argos_core::project::ProjectError>(graph)
        });
        match made {
            Ok(_) if with_y + with_x == 0 => {
                self.warn(format!("Plotted without error bars: no {what} column follows the selected columns"))
            }
            Ok(_) => {
                self.say(format!("Plotted {} column(s), {with_y} with Y and {with_x} with X error bars", ys.len()))
            }
            Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
        }
    }

    /// Plot > Multi-Panel > Vertical 2 Panel, Horizontal 2 Panel, 4 Panel, 9 Panel: one panel per
    /// Y column, in a grid of `rows` x `cols` panels (more columns than panels wrap around).
    fn plot_panels(&mut self, book: WindowId, columns: Vec<ColumnId>, rows: usize, cols: usize) {
        let ys = self.plot_y_columns(book, columns, Template::Line);
        if ys.is_empty() {
            self.warn("Nothing to plot: select one or more numeric Y columns".to_string());
            return;
        }
        let frame = Template::Line.new_graph(WindowId(0), "").layers[0].frame;
        let layout = argos_core::panels::PanelLayout::grid(rows, cols, &frame);
        let groups: Vec<Vec<ColumnId>> = ys.iter().map(|y| vec![*y]).collect();
        match self.doc.edit("Plot panels", |p| p.plot_panels(Template::Line, &groups, &layout)) {
            Ok(_) => self.say(format!("Plotted {} column(s) in a {rows} x {cols} grid of panels", ys.len())),
            Err(e) => self.message = Some(("Could not make the graph".to_string(), e.to_string())),
        }
    }

    /// Graph > Add Error Bars: choose a plot and an existing error column, without changing
    /// any other plot of the layer.
    fn add_error_bars(&mut self, graph: WindowId, layer: usize) {
        let selected = self.graphs.get(&graph).and_then(|state| match state.selected {
            Some((l, argos_plot::scene::ObjectKind::Plot(i))) if l == layer => Some(i),
            _ => None,
        });
        self.error_bars = ErrorBarsDialog::new(self.doc.project(), graph, layer, selected);
        if self.error_bars.is_none() {
            self.warn("No error bars added: the active layer has no plots");
        }
    }

    /// Window > Refresh: recalculates the columns of the active workbook that wait for it.
    fn refresh(&mut self, active: Option<WindowId>) {
        // Pictures that wait (Actively Update Plots off, T816) are drawn now.
        for state in self.graphs.values_mut() {
            state.wait.redraw = true;
        }
        let Some(book) = active.filter(|id| self.doc.project().workbook(*id).is_some()) else {
            self.say("Refreshed");
            return;
        };
        let sheets = self.doc.project().workbook(book).map(|b| b.sheets.len()).unwrap_or(0);
        let pending = self.doc.project().workbook(book).is_some_and(|b| {
            b.sheets.iter().any(|s| {
                s.columns.iter().any(|c| {
                    c.formula_state == argos_core::column::FormulaState::Pending
                        || c.analysis.is_some_and(|m| m.state != argos_core::column::FormulaState::Current)
                })
            })
        });
        if !pending {
            self.say("Refreshed");
            return;
        }
        let (problems, analysis_problems) = self.doc.apply("Refresh", |p| {
            let formulas = (0..sheets).flat_map(|s| p.recalculate_pending(book, s)).collect::<Vec<_>>();
            (formulas, p.recalculate_pending_analyses(book))
        });
        match (problems.first(), analysis_problems.first()) {
            (Some(first), _) => self.warn(format!("Refreshed; a column could not be recalculated: {}", first.message)),
            (None, Some(first)) => self.warn(format!("Refreshed; an analysis could not be recalculated: {first}")),
            (None, None) => self.say("Refreshed and recalculated"),
        }
    }

    fn selected_sort_rows(&self, book: WindowId) -> Option<std::ops::Range<usize>> {
        let state = self.books.get(&book)?;
        if !matches!(state.sel, grid::Sel::Cells { .. } | grid::Sel::Rows { .. }) {
            return None;
        }
        let sheet = self.doc.project().workbook(book)?.sheet();
        state.target(sheet).map(|t| t.rows)
    }

    /// Worksheet > Sort Range (`range`: the rows of the selected columns move together, ordered
    /// by the leftmost of them) and Sort Columns (each selected column is sorted on its own).
    fn sort_selected(&mut self, columns: Vec<ColumnId>, descending: bool, range: bool) {
        let project = self.doc.project();
        let Some(first) = columns.first().and_then(|c| project.locate(*c)) else { return };
        let (book_id, sheet) = (first.0.id, first.1);
        let rows = self.selected_sort_rows(book_id).unwrap_or(0..usize::MAX);
        let Some(sheet_index) = first.0.sheets.iter().position(|s| std::ptr::eq(s, sheet)) else { return };
        let mut on_sheet: Vec<(usize, ColumnId)> =
            columns.iter().filter_map(|c| Some((sheet.column_index(*c)?, *c))).collect();
        on_sheet.sort();
        let ids: Vec<ColumnId> = on_sheet.iter().map(|(_, c)| *c).collect();
        let Some(&key) = ids.first() else { return };
        let order = if descending { "descending" } else { "ascending" };
        let result = self.doc.edit(if range { "Sort range" } else { "Sort columns" }, |p| {
            if range {
                p.sort_range_in_rows(book_id, sheet_index, key, &ids, descending, rows)
            } else {
                p.sort_columns_in_rows(book_id, sheet_index, &ids, descending, rows)
            }
        });
        match result {
            Ok(()) if range => self.say(format!("Sorted {} column(s) as a range, {order}", ids.len())),
            Ok(()) => self.say(format!("Sorted {} column(s), each on its own, {order}", ids.len())),
            Err(e) => self.message = Some(("Could not sort".to_string(), e.to_string())),
        }
    }

    /// Opens the window of an analysis tool. With no columns given, the tool gets the columns a
    /// plot of the active sheet would show; columns that hold text are left out.
    fn open_analysis(&mut self, book: WindowId, columns: Vec<ColumnId>, kind: AnalysisKind) {
        let project = self.doc.project();
        // The proportion tests read no data: one column of the sheet only says where the results go.
        let host_only = matches!(
            kind,
            AnalysisKind::PropTestOne
                | AnalysisKind::PropTestTwo
                | AnalysisKind::PoissonOne
                | AnalysisKind::PoissonTwo
                | AnalysisKind::FactorialDesign
                | AnalysisKind::MixtureDesign
                | AnalysisKind::MonteCarlo
                | AnalysisKind::SplitPlotDesign
        );
        // The proportion tests also take the selected columns of the raw form (T26): up to two of them.
        let proportion = matches!(kind, AnalysisKind::PropTestOne | AnalysisKind::PropTestTwo);
        let columns: Vec<ColumnId> = if host_only && proportion && !columns.is_empty() {
            columns.into_iter().take(2).collect()
        } else if host_only {
            let sheet = project.workbook(book).map(|b| b.active_sheet).unwrap_or(0);
            let all = project.workbook(book).and_then(|b| b.sheets.get(sheet)).map(|s| &s.columns);
            let first = columns.first().copied().or_else(|| all.and_then(|c| c.first()).map(|c| c.id));
            first.into_iter().collect()
        } else if columns.is_empty() {
            let sheet = project.workbook(book).map(|b| b.active_sheet).unwrap_or(0);
            if kind == AnalysisKind::Crosstab {
                // Categorical columns are not Y columns: start with the first two of the sheet.
                let all = project.workbook(book).and_then(|b| b.sheets.get(sheet)).map(|s| &s.columns);
                all.map(|c| c.iter().take(2).map(|c| c.id).collect()).unwrap_or_default()
            } else if kind == AnalysisKind::Gage {
                // Part, operator and measurement (T795): the first three columns of the sheet, which may be text.
                let all = project.workbook(book).and_then(|b| b.sheets.get(sheet)).map(|s| &s.columns);
                all.map(|c| c.iter().take(3).map(|c| c.id).collect()).unwrap_or_default()
            } else if matches!(
                kind,
                AnalysisKind::RandomForest | AnalysisKind::Qpcr | AnalysisKind::Western | AnalysisKind::Discriminant
            ) {
                // The response (last) may be a text column of classes, which an import makes a Label column: every
                // Y and Label column of the sheet, in order (T377).
                let all = project.workbook(book).and_then(|b| b.sheets.get(sheet)).map(|s| &s.columns);
                // Discriminant Analysis chooses its group in the window, so a text group may be the X column (T778).
                let text = |c: &argos_core::Column| kind == AnalysisKind::Discriminant && !c.data.is_numeric();
                let wanted =
                    |c: &&argos_core::Column| matches!(c.designation, Designation::Y | Designation::Label) || text(c);
                all.map(|c| c.iter().filter(wanted).map(|c| c.id).collect()).unwrap_or_default()
            } else {
                project.default_plot_columns(book, sheet, Template::Line)
            }
        } else {
            // These tools read categorical columns (factors, subjects), which may hold text.
            let any_type = matches!(
                kind,
                AnalysisKind::Crosstab
                    | AnalysisKind::Anova3
                    | AnalysisKind::RmAnova1
                    | AnalysisKind::RmAnova2
                    | AnalysisKind::RandomForest
                    | AnalysisKind::Qpcr
                    | AnalysisKind::Western
                    | AnalysisKind::Discriminant
                    | AnalysisKind::Gage
            );
            // A text column and one of numbers are the factor and the data of an indexed one-way ANOVA (T773).
            let any_type = any_type
                || (kind == AnalysisKind::Anova
                    && columns.len() == 2
                    && project.locate(columns[0]).is_some_and(|(_, sheet, _)| {
                        crate::dialogs::anova_options::indexed_start(sheet, &columns).is_some()
                    }));
            // So are they for the nonparametric tests that take indexed data (T791).
            let any_type = any_type
                || columns
                    .first()
                    .and_then(|c| project.locate(*c))
                    .is_some_and(|(_, sheet, _)| crate::dialogs::rank_options::keeps_text(kind, sheet, &columns));
            columns
                .into_iter()
                .filter(|id| project.column(*id).is_some_and(|c| any_type || c.data.is_numeric()))
                .collect()
        };
        if columns.is_empty() {
            self.warn("Nothing to analyze: select one or more columns that hold numbers".to_string());
            return;
        }
        self.analysis = AnalysisDialog::new(project, kind, columns);
        if let Some(d) = &mut self.analysis {
            d.peak_themes = self.startup.peak_themes_path.clone();
        }
    }

    fn sort_sheet(&mut self, column: ColumnId, descending: bool) {
        let project = self.doc.project();
        let Some((book, _, c)) = project.locate(column) else {
            return;
        };
        let (book_id, name) = (book.id, c.short_name.clone());
        let Some(sheet) = book.sheets.iter().position(|s| s.column(column).is_some()) else {
            return;
        };
        match self.doc.edit("Sort sheet", |p| p.sort_sheet(book_id, sheet, column, descending)) {
            Ok(()) => {
                let order = if descending { "descending" } else { "ascending" };
                self.say(format!("Sorted the sheet by column {name}, {order}"));
            }
            Err(e) => self.message = Some(("Could not sort the sheet".to_string(), e.to_string())),
        }
    }

    /// Shows a sheet of a workbook (a result sheet that a tool just added).
    /// The range of the selection of a workbook's grid, for conditional formatting.
    fn cond_range(&self, book: WindowId) -> Result<argos_core::condformat::CondRange, &'static str> {
        let sheet = self.doc.project().workbook(book).map(|b| b.sheet()).ok_or("This workbook no longer exists")?;
        let state = self.books.get(&book).ok_or("Select cells, rows or columns of the data first")?;
        grid::cond_range(state, sheet)
    }

    fn format_target(&self, book: WindowId) -> Result<argos_core::cellformat::FormatTarget, &'static str> {
        let sheet = self.doc.project().workbook(book).map(|b| b.sheet()).ok_or("This workbook no longer exists")?;
        let state = self.books.get(&book).ok_or("Select cells first")?;
        grid::format_target(state, sheet)
    }

    fn note_cell(&self, book: WindowId) -> Result<(ColumnId, usize), &'static str> {
        let sheet = self.doc.project().workbook(book).map(|b| b.sheet()).ok_or("This workbook no longer exists")?;
        let state = self.books.get(&book).ok_or("Select a cell first")?;
        grid::note_cell(state, sheet)
    }

    /// Multiple Peak Fit: while picking, the graph's Data Reader is on and its pinned point becomes a
    /// peak centre on a double-click (outside the Get Points window) or Enter.
    fn multi_peak_frame(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.multi_peak else { return };
        if d.picking {
            let (enter, double) = ctx.input(|i| {
                let double = i.pointer.button_double_clicked(egui::PointerButton::Primary)
                    && i.pointer.interact_pos().is_some_and(|p| !d.window_rect.is_some_and(|r| r.contains(p)));
                (i.key_pressed(egui::Key::Enter), double)
            });
            let state = self.graphs.entry(d.graph).or_default();
            state.reader = true;
            if (enter || double)
                && let Some(point) = state.reader_point
            {
                d.pick(self.doc.project(), point);
            }
        }
        let graph = d.graph;
        match d.show(ctx, &mut self.doc) {
            MultiPeakOutcome::Open => {}
            MultiPeakOutcome::StartPicking => {
                self.graphs.entry(graph).or_default().reader = true;
                self.focus(graph);
            }
            MultiPeakOutcome::Closed => {
                self.multi_peak = None;
                if let Some(s) = self.graphs.get_mut(&graph) {
                    s.reader = false;
                    s.reader_point = None;
                }
            }
            MultiPeakOutcome::Done(report) => {
                self.multi_peak = None;
                if let Some(s) = self.graphs.get_mut(&graph) {
                    s.reader = false;
                    s.reader_point = None;
                }
                if let Some(sheet) = report.new_sheet {
                    self.show_sheet(report.book, sheet);
                }
                self.focus(graph);
                self.logs.result(report.message.clone(), report.notes.clone());
                self.panels.reveal(PanelId::Results);
                self.say(report.message);
            }
        }
    }

    /// Sets the points a picking window draws on `graph` (T353). Nothing is drawn while another graph is
    /// the active window: the marks go when that graph becomes active.
    fn set_pick_marks(&mut self, graph: WindowId, marks: Option<crate::reader::PickMarks>) {
        let other_graph_active =
            self.workspace.active().is_some_and(|w| w != graph && self.doc.project().graph(w).is_some());
        let state = self.graphs.entry(graph).or_default();
        state.pick_marks = marks.filter(|_| !other_graph_active);
    }

    /// Subtract Straight Line on a graph (T348): the Data Reader is on and its pinned point becomes an end of the
    /// line on a double-click (outside the window) or Enter.
    fn subtract_pick_frame(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.subtract_pick else { return };
        let (enter, double) = ctx.input(|i| {
            let double = i.pointer.button_double_clicked(egui::PointerButton::Primary)
                && i.pointer.interact_pos().is_some_and(|p| !d.window_rect.is_some_and(|r| r.contains(p)));
            (i.key_pressed(egui::Key::Enter), double)
        });
        let state = self.graphs.entry(d.graph).or_default();
        state.reader = true;
        if (enter || double)
            && let Some(point) = state.reader_point
        {
            d.pick(self.doc.project(), point);
        }
        let graph = d.graph;
        let outcome = d.show(ctx, &mut self.doc);
        let marks = matches!(outcome, SubtractPickOutcome::Open).then(|| d.marks(self.doc.project()));
        self.set_pick_marks(graph, marks);
        if !matches!(outcome, SubtractPickOutcome::Open) {
            self.subtract_pick = None;
            if let Some(s) = self.graphs.get_mut(&graph) {
                s.reader = false;
                s.reader_point = None;
            }
        }
        if let SubtractPickOutcome::Done(report) = outcome {
            self.focus(graph);
            self.logs.result(report.message.clone(), report.notes.clone());
            self.panels.reveal(PanelId::Results);
            self.say(report.message);
        }
    }

    /// CV Charge on a graph (T349): the Data Reader is on and its pinned point becomes a foot of the peak on a
    /// double-click (outside the window) or Enter.
    fn cv_pick_frame(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.cv_pick else { return };
        let (enter, double) = ctx.input(|i| {
            let double = i.pointer.button_double_clicked(egui::PointerButton::Primary)
                && i.pointer.interact_pos().is_some_and(|p| !d.window_rect.is_some_and(|r| r.contains(p)));
            (i.key_pressed(egui::Key::Enter), double)
        });
        let state = self.graphs.entry(d.graph).or_default();
        state.reader = true;
        if (enter || double)
            && let Some(point) = state.reader_point
        {
            d.pick(self.doc.project(), point);
        }
        let graph = d.graph;
        let outcome = d.show(ctx, &mut self.doc);
        let marks = matches!(outcome, CvPickOutcome::Open).then(|| d.marks(self.doc.project()));
        self.set_pick_marks(graph, marks);
        if !matches!(outcome, CvPickOutcome::Open) {
            self.cv_pick = None;
            if let Some(s) = self.graphs.get_mut(&graph) {
                s.reader = false;
                s.reader_point = None;
            }
        }
        if let CvPickOutcome::Done(report) = outcome {
            self.focus(graph);
            self.logs.result(report.message.clone(), report.notes.clone());
            self.panels.reveal(PanelId::Results);
            self.say(report.message);
        }
    }

    /// The Peak Analyzer's "Pick on the graph" anchors (T351): while the window picks, the Data Reader of a graph
    /// that plots the input is on and its pinned point becomes an anchor on a double-click (outside the window)
    /// or Enter; the reader goes off again when the picking stops or the window closes.
    fn anchor_pick_frame(&mut self, ctx: &egui::Context) {
        let picking = self.analysis.as_ref().and_then(|d| d.anchor_column().filter(|_| d.anchor_picking));
        let Some(y) = picking else {
            if let Some(g) = self.anchor_graph.take() {
                self.set_pick_marks(g, None);
                if let Some(s) = self.graphs.get_mut(&g) {
                    s.reader = false;
                    s.reader_point = None;
                }
            }
            return;
        };
        let project = self.doc.project();
        let shows = |g: &argos_core::graph::Graph| {
            g.layers.iter().enumerate().find_map(|(l, layer)| layer.plots.iter().position(|p| p.y == y).map(|i| (l, i)))
        };
        let target = self
            .anchor_graph
            .and_then(|id| project.graph(id))
            .or_else(|| project.graphs().find(|g| shows(g).is_some()))
            .and_then(|g| shows(g).map(|(l, i)| (g.id, l, i)));
        // The marks go when the picked plot is gone (T353): the remembered graph's marks are cleared.
        let Some((graph, layer, plot)) = target else {
            if let Some(s) = self.anchor_graph.and_then(|g| self.graphs.get_mut(&g)) {
                s.pick_marks = None;
            }
            return;
        };
        if let Some(s) = self.anchor_graph.filter(|&old| old != graph).and_then(|old| self.graphs.get_mut(&old)) {
            s.pick_marks = None;
        }
        self.anchor_graph = Some(graph);
        let rect = self.analysis.as_ref().and_then(|d| d.window_rect);
        let (enter, double) = ctx.input(|i| {
            let double = i.pointer.button_double_clicked(egui::PointerButton::Primary)
                && i.pointer.interact_pos().is_some_and(|p| !rect.is_some_and(|r| r.contains(p)));
            (i.key_pressed(egui::Key::Enter), double)
        });
        let state = self.graphs.entry(graph).or_default();
        state.reader = true;
        if (enter || double)
            && let Some(point) = state.reader_point.filter(|p| p.layer == layer && p.plot == plot)
            && let Some((xs, ys)) = crate::gadget::plot_xy(project, graph, layer, plot)
            && let (Some(&x), Some(&v)) = (xs.get(point.row), ys.get(point.row))
            && let Some(d) = &mut self.analysis
        {
            d.pick_anchor(x, v);
        }
        // The anchors picked so far, drawn on the graph (T353); the line joins them only for the Line method.
        let marks = self.analysis.as_ref().filter(|d| d.anchor_picking).map(|d| {
            let (points, linear) = d.anchor_marks();
            let mut lifted: Vec<(f64, f64)> =
                crate::reader::lifted_all(project, graph, layer, plot, &points).into_iter().flatten().collect();
            let mut marks = crate::reader::PickMarks { layer, plot, points: lifted.clone(), ..Default::default() };
            if linear {
                lifted.sort_by(|a, b| a.0.total_cmp(&b.0));
                marks.lines = lifted.windows(2).map(|w| [w[0], w[1]]).collect();
            }
            marks
        });
        self.set_pick_marks(graph, marks);
    }

    /// Integrate Ranges on a graph (T353): the Data Reader is on and its pinned point becomes a range limit on a
    /// double-click (outside the window) or Enter.
    fn range_pick_frame(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.range_pick else { return };
        let (enter, double) = ctx.input(|i| {
            let double = i.pointer.button_double_clicked(egui::PointerButton::Primary)
                && i.pointer.interact_pos().is_some_and(|p| !d.window_rect.is_some_and(|r| r.contains(p)));
            (i.key_pressed(egui::Key::Enter), double)
        });
        let state = self.graphs.entry(d.graph).or_default();
        state.reader = true;
        if (enter || double)
            && let Some(point) = state.reader_point
        {
            d.pick(self.doc.project(), point);
        }
        let graph = d.graph;
        let outcome = d.show(ctx, &mut self.doc);
        let marks = matches!(outcome, RangePickOutcome::Open).then(|| d.marks(self.doc.project()));
        self.set_pick_marks(graph, marks);
        if !matches!(outcome, RangePickOutcome::Open) {
            self.range_pick = None;
            if let Some(s) = self.graphs.get_mut(&graph) {
                s.reader = false;
                s.reader_point = None;
            }
        }
        if let RangePickOutcome::Done(report) = outcome {
            self.focus(graph);
            self.logs.result(report.message.clone(), report.notes.clone());
            self.panels.reveal(PanelId::Results);
            self.say(report.message);
        }
    }

    /// Mask / Unmask Data in Region (T413): the Y cells of the layer's data points inside the drawn rectangle or
    /// ellipse are masked (or unmasked), as one undo step.
    fn mask_region(&mut self, graph: WindowId, layer: usize, shapes: Vec<usize>, mask: bool) {
        let found = match argos_plot::region::points_in_shapes(self.doc.project(), graph, layer, &shapes) {
            Ok(Some(found)) => found,
            Ok(None) => return self.warn("Only a rectangle or an ellipse marks a region"),
            Err(e) => return self.warn(e.to_string()),
        };
        let Some(l) = self.doc.project().graph(graph).and_then(|g| g.layers.get(layer)) else { return };
        let cells: Vec<(ColumnId, Vec<usize>)> = found.iter().map(|f| (l.plots[f.plot].y, f.rows.clone())).collect();
        let changed: usize = cells
            .iter()
            .map(|(y, rows)| {
                let masked = self.doc.project().column(*y).map(|c| rows.iter().filter(|r| c.mask.contains(r)).count());
                let masked = masked.unwrap_or(0);
                if mask { rows.len() - masked } else { masked }
            })
            .sum();
        if changed == 0 {
            let what = if found.is_empty() { "No data points inside the object" } else { "Nothing to change" };
            return self.say(what.to_string());
        }
        let label = if mask { "Mask data in region" } else { "Unmask data in region" };
        self.doc.apply(label, |p| {
            for (y, rows) in &cells {
                if let Some(c) = p.column_mut(*y) {
                    for r in rows {
                        if mask {
                            c.mask.insert(*r);
                        } else {
                            c.mask.remove(r);
                        }
                    }
                }
            }
        });
        self.say(format!("{} {changed} data point(s) in the region", if mask { "Masked" } else { "Unmasked" }));
    }

    /// Delete Data in Region (T422, T355): the Y cells of the points inside the drawn objects become missing values
    /// and the rows stay, in one undo step named "Delete data in region". Only the raw points of a line, scatter or
    /// line-and-symbol plot are deleted, and only those the plot shows: `points_in_shapes` skips the rows a filter,
    /// the slicer or Set As Begin / End leaves out, and a masked point is kept while Hide Masked Points is on, as is
    /// the mask in force (a column with Disable Masking has none). A statistic or another kind of plot is left alone,
    /// and so is a stacked or 3D layer, whose points are drawn at places the search does not read. Cells of a
    /// formula column are left alone too; all of this is said in the status bar.
    fn delete_region_data(&mut self, graph: WindowId, layer: usize, shapes: Vec<usize>) {
        const KIND_NOTE: &str = "only points of line, scatter and line-and-symbol plots can be deleted";
        let project = self.doc.project();
        let Some(l) = project.graph(graph).and_then(|g| g.layers.get(layer)) else { return };
        if l.stack != argos_core::graph::Stack::None {
            return self
                .warn("Delete Data in Region does not work on a stacked layer: its points are drawn at offset places");
        }
        if !matches!(l.coords, argos_core::graph::Coords::Cartesian) {
            return self.warn("Delete Data in Region works on Cartesian layers only");
        }
        let found = match argos_plot::region::points_in_shapes(project, graph, layer, &shapes) {
            Ok(Some(found)) => found,
            Ok(None) => return self.warn("Only a rectangle or an ellipse marks a region"),
            Err(e) => return self.warn(e.to_string()),
        };
        let mut cells = Vec::new();
        let mut refused = false;
        for f in &found {
            let plot = &l.plots[f.plot];
            // A statistic (a histogram's cumulative curve, an interval plot's means) or a bar, box or other kind of
            // plot does not draw the raw values at their rows: its points are refused, with a reason.
            if plot.stat.is_some()
                || !matches!(
                    plot.kind,
                    argos_core::graph::PlotKind::Line
                        | argos_core::graph::PlotKind::Scatter
                        | argos_core::graph::PlotKind::LineSymbol
                )
            {
                refused = true;
                continue;
            }
            let active = project.column(plot.y).and_then(|c| c.active_mask());
            for &r in &f.rows {
                let masked = active.is_some_and(|m| m.contains(&r));
                if !(project.hide_masked && masked) {
                    cells.push(argos_core::DataCell::new(plot.y, r));
                }
            }
        }
        if cells.is_empty() {
            if refused {
                return self.warn(KIND_NOTE);
            }
            return self.say("No data points inside the object".to_string());
        }
        let report = match self.doc.clear_points("Delete data in region", &cells) {
            Ok(report) => report,
            Err(e) => return self.warn(format!("Could not change the data: {e}")),
        };
        // One status line says everything that happened, so that a warning does not hide the count (T422).
        let mut notes = Vec::new();
        if report.locked > 0 {
            notes.push(format!("{} column(s) calculated from a formula were left alone", report.locked));
        }
        if refused {
            notes.push(KIND_NOTE.to_string());
        }
        if report.changed > 0 {
            let mut text = format!("Deleted {} data point(s) in the region", report.changed);
            for note in &notes {
                text.push_str("; ");
                text.push_str(note);
            }
            self.say(text);
        } else if notes.is_empty() {
            self.say("Nothing to change".to_string());
        } else {
            self.warn(format!("Nothing deleted: {}", notes.join("; ")));
        }
    }

    /// Extract Contour Lines (T784): the lines drawn at each level of a contour plot, as X and Y columns of a new
    /// workbook, one level per pair of columns, one undo step.
    fn extract_contour_lines(&mut self, graph: WindowId, layer: usize) {
        let levels = match argos_plot::contour_lines(self.doc.project(), graph, layer) {
            Ok(levels) => levels,
            Err(e) => return self.warn(e),
        };
        let columns = argos_plot::contour_columns(&levels);
        let lines: usize = levels.iter().map(|l| l.lines.len()).sum();
        if lines == 0 {
            return self.say("The contour has no lines at its levels");
        }
        let made = self.doc.edit("Extract contour lines", |p| {
            let book = p.add_workbook("Contour lines");
            for (level, xs, ys) in columns {
                let comment = format!("Contour level {level}");
                for (designation, name, values) in [(Designation::X, "X", xs), (Designation::Y, "Y", ys)] {
                    let id =
                        p.add_column(book, 0, designation, ColumnData::numeric(values)).map_err(|e| e.to_string())?;
                    if let Some(c) = p.column_mut(id) {
                        c.long_name = name.to_string();
                        c.comments = comment.clone();
                    }
                }
            }
            Ok::<_, String>(book)
        });
        match made {
            Ok(book) => {
                self.focus(book);
                self.say(format!("{lines} contour line(s) copied to a new workbook"));
            }
            Err(e) => self.warn(e),
        }
    }

    /// Extract Data in Region (T355): the data points of the layer inside the drawn rectangle or ellipse go to a
    /// new workbook, three columns per plot with points inside (X, Y and the source row), as one undo step.
    fn extract_region(&mut self, graph: WindowId, layer: usize, shapes: Vec<usize>) {
        let found = match argos_plot::region::points_in_shapes(self.doc.project(), graph, layer, &shapes) {
            Ok(Some(found)) => found,
            Ok(None) => return self.warn("Only a rectangle or an ellipse marks a region"),
            Err(e) => return self.warn(e.to_string()),
        };
        if found.is_empty() {
            return self.say("No data points inside the object");
        }
        let project = self.doc.project();
        let Some(l) = project.graph(graph).and_then(|g| g.layers.get(layer)) else { return };
        let names: Vec<(String, String, String, String)> = found
            .iter()
            .map(|f| {
                let plot = &l.plots[f.plot];
                let y = project.column(plot.y);
                let x = plot.x.and_then(|x| project.column(x));
                // A Y column with a sampling interval stands at the interval's X, not at the X column.
                let (x_name, x_units) = match (y.and_then(|c| c.sampling.as_ref()), x) {
                    (Some(s), _) if s.long_name.is_empty() => ("X".to_string(), s.units.clone()),
                    (Some(s), _) => (s.long_name.clone(), s.units.clone()),
                    (None, Some(c)) => (c.display_name().to_string(), c.units.clone()),
                    (None, None) => ("Row".to_string(), String::new()),
                };
                (
                    x_name,
                    x_units,
                    y.map_or(String::new(), |c| c.display_name().to_string()),
                    y.map_or(String::new(), |c| c.units.clone()),
                )
            })
            .collect();
        let labels: Vec<String> = found.iter().map(|f| project.plot_label(&l.plots[f.plot])).collect();
        let total: usize = found.iter().map(|f| f.rows.len()).sum();
        let made = self.doc.edit("Extract data in region", |p| {
            let book = p.add_workbook("Extracted from region");
            for ((f, (xn, xu, yn, yu)), label) in found.iter().zip(&names).zip(&labels) {
                let comment = format!("in the region of {label}");
                let columns = [
                    (Designation::X, xn.clone(), xu.clone(), f.x.clone()),
                    (Designation::Y, yn.clone(), yu.clone(), f.y.clone()),
                    (
                        Designation::Disregard,
                        "Source row".to_string(),
                        String::new(),
                        f.rows.iter().map(|r| (r + 1) as f64).collect(),
                    ),
                ];
                for (designation, name, units, values) in columns {
                    let id =
                        p.add_column(book, 0, designation, ColumnData::numeric(values)).map_err(|e| e.to_string())?;
                    if let Some(c) = p.column_mut(id) {
                        c.long_name = name;
                        c.units = units;
                        c.comments = comment.clone();
                    }
                }
            }
            Ok::<_, String>(book)
        });
        match made {
            Ok(book) => {
                self.focus(book);
                self.say(format!("{total} data point(s) in the region copied to a new workbook"));
            }
            Err(e) => self.warn(e),
        }
    }

    /// The curve the Find X/Y window of a Quick Fit or Quick Sigmoidal Fit gadget is made from: the fit of the
    /// gadget's range, with the Y column of its plot. `None` where the gadget shows no fit.
    fn gadget_fit_source(
        &self,
        graph: WindowId,
    ) -> Option<(
        argos_core::fitting::FitModel,
        argos_core::fitting::find_xy::SavedCurve,
        argos_fit::find_xy::DataRange,
        argos_core::ColumnId,
    )> {
        let g = self.graphs.get(&graph)?.gadget?;
        let project = self.doc.project();
        let (x, y) = crate::gadget::gadget_xy(project, graph, g.layer, g.plot)?;
        let column = project.graph(graph)?.layers.get(g.layer)?.plots.get(g.plot)?.y;
        let (model, curve, range) = g.find_curve(&x, &y)?;
        Some((model, curve, range, column))
    }

    /// Find X/Y... of a Quick Fit or Quick Sigmoidal Fit gadget: opens the window for the fit of the rows in the range.
    /// Without a fit (too few rows, or one the gadget refuses) it says so and opens nothing.
    fn open_gadget_find(&mut self, graph: WindowId) {
        let Some(g) = self.graphs.get(&graph).and_then(|s| s.gadget) else { return };
        match self.gadget_fit_source(graph) {
            Some((model, _, _, _)) => {
                let (name, line) = Self::find_name_and_line(&model);
                self.gadget_find = Some(crate::dialogs::gadget_find_xy::GadgetFind::new(graph, name, line));
            }
            None => {
                let what = match g.kind {
                    crate::gadget::GadgetKind::Sigmoid => "Quick Sigmoidal Fit",
                    _ => "Quick Fit",
                };
                self.warn(format!("{what}: no fit in the range, so there is nothing to find"));
            }
        }
    }

    /// The name the Find X/Y window shows for a fitted function, and whether it is a straight line.
    fn find_name_and_line(model: &argos_core::fitting::FitModel) -> (String, bool) {
        let line = matches!(model, argos_core::fitting::FitModel::Linear);
        let name = match model {
            argos_core::fitting::FitModel::Linear => "Linear".to_string(),
            argos_core::fitting::FitModel::Polynomial { order } => format!("Polynomial, order {order}"),
            argos_core::fitting::FitModel::BuiltIn(name) => name.clone(),
            _ => "fit".to_string(),
        };
        (name, line)
    }

    /// The function a Quick Fit or Quick Sigmoidal Fit gadget of `graph` fits, read from its settings alone: the
    /// sigmoid fit is too slow to repeat every frame. `None` for any other gadget.
    fn gadget_model(&self, graph: WindowId) -> Option<argos_core::fitting::FitModel> {
        let g = self.graphs.get(&graph)?.gadget?;
        match g.kind {
            crate::gadget::GadgetKind::QuickFit => Some(match g.fit_order() {
                1 => argos_core::fitting::FitModel::Linear,
                order => argos_core::fitting::FitModel::Polynomial { order: usize::from(order) },
            }),
            crate::gadget::GadgetKind::Sigmoid => {
                Some(argos_core::fitting::FitModel::BuiltIn(g.sigmoid_function().to_string()))
            }
            _ => None,
        }
    }

    /// The OK of the Find X/Y window: the two tables for the fit of the range as it is now, as one undo step.
    fn find_xy_gadget_ok(&mut self) {
        let Some(find) = self.gadget_find.as_mut() else { return };
        let graph = find.graph;
        let options = (find.find_x.options(true), find.find_y.options(true));
        let (find_x, find_y) = match options {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => {
                find.problem = Some(e);
                return;
            }
        };
        if find_x.is_none() && find_y.is_none() {
            find.problem = Some("Tick Find X from Y or Find Y from X.".to_string());
            return;
        }
        let Some((model, curve, range, y)) = self.gadget_fit_source(graph) else {
            if let Some(f) = self.gadget_find.as_mut() {
                f.problem = Some("There is no fit in the range.".to_string());
            }
            return;
        };
        let name = self.doc.project().column(y).map(|c| c.short_name.clone()).unwrap_or_default();
        let request = argos_core::fitting::find_xy::FindRequest {
            y,
            model,
            curve,
            range,
            comment: format!("Quick fit of {name}"),
            find_x,
            find_y,
        };
        match self.doc.edit("Find X/Y", |p| p.add_find_xy(&request)) {
            Ok((book, x, yy)) => {
                self.gadget_find = None;
                let names: Vec<String> = [x, yy]
                    .into_iter()
                    .flatten()
                    .filter_map(|i| self.doc.project().workbook(book)?.sheets.get(i).map(|s| s.name.clone()))
                    .collect();
                self.say(format!("Find X/Y: added {}", names.join(", ")));
            }
            Err(e) => {
                if let Some(f) = self.gadget_find.as_mut() {
                    f.problem = Some(e.to_string());
                }
            }
        }
    }

    /// The Find X/Y window of a gadget (T779). It closes with its gadget, and when the gadget becomes another kind.
    /// With no fit in the range it stays open and OK says so; the name it shows follows the gadget's function.
    fn gadget_find_frame(&mut self, ctx: &egui::Context) {
        let Some(graph) = self.gadget_find.as_ref().map(|f| f.graph) else { return };
        let Some(model) = self.gadget_model(graph) else {
            self.gadget_find = None;
            return;
        };
        let (name, line) = Self::find_name_and_line(&model);
        let Some(find) = &mut self.gadget_find else { return };
        find.name = name;
        find.line = line;
        let (done, open) = crate::dialogs::gadget_find_xy::show(ctx, find);
        match done {
            Some(crate::dialogs::frame::DialogButton::Ok) => self.find_xy_gadget_ok(),
            Some(crate::dialogs::frame::DialogButton::Cancel) => self.gadget_find = None,
            _ if !open => self.gadget_find = None,
            _ => {}
        }
    }

    /// The Integrate gadget's Preferences window (T357): X From and To, the baseline and the area type; OK applies
    /// them to the gadget (a view setting, not an undo step).
    fn gadget_prefs_frame(&mut self, ctx: &egui::Context) {
        use crate::gadget::GadgetKind;
        let kind = self.gadget_prefs.and_then(|p| self.graphs.get(&p.graph).and_then(|s| s.gadget)).map(|g| g.kind);
        let fft = kind == Some(GadgetKind::Fft);
        let differentiate = kind == Some(GadgetKind::Differentiate);
        let interpolate = kind == Some(GadgetKind::Interpolate);
        let Some(p) = &mut self.gadget_prefs else { return };
        let mut open = true;
        let mut done = None;
        // Differentiate and Interpolate (T145, measured): Origin's settings window titles.
        let title = if differentiate {
            "Differentiate: addtool_curve_deriv"
        } else if interpolate {
            "Interpolate: addtool_curve_interp"
        } else if fft {
            "FFT Preferences"
        } else {
            "Integrate Gadget Preferences"
        };
        egui::Window::new(title)
            .id(egui::Id::new("integrate_gadget_prefs"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("integrate_gadget_prefs_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("X From");
                    ui.add(egui::DragValue::new(&mut p.from).speed(0.01));
                    ui.end_row();
                    ui.label("X To");
                    ui.add(egui::DragValue::new(&mut p.to).speed(0.01));
                    ui.end_row();
                    if differentiate {
                        ui.label("Derivative Order");
                        egui::ComboBox::from_id_salt("deriv_order").selected_text(p.di.order.to_string()).show_ui(
                            ui,
                            |ui| {
                                for n in 1..=9usize {
                                    ui.selectable_value(&mut p.di.order, n, n.to_string());
                                }
                            },
                        );
                        ui.end_row();
                        ui.label("Savitzky-Golay Smooth");
                        ui.checkbox(&mut p.di.smooth, "");
                        ui.end_row();
                        ui.add_enabled_ui(p.di.smooth, |ui| ui.label("Polynomial Order"));
                        ui.add_enabled_ui(p.di.smooth, |ui| {
                            egui::ComboBox::from_id_salt("deriv_poly").selected_text(p.di.poly.to_string()).show_ui(
                                ui,
                                |ui| {
                                    for n in 1..=9usize {
                                        ui.selectable_value(&mut p.di.poly, n, n.to_string());
                                    }
                                },
                            );
                        });
                        ui.end_row();
                        ui.add_enabled_ui(p.di.smooth, |ui| ui.label("Points of Window"));
                        ui.add_enabled(p.di.smooth, egui::DragValue::new(&mut p.di.window).range(3..=1000));
                        ui.end_row();
                    }
                    if interpolate {
                        ui.label("Method");
                        egui::ComboBox::from_id_salt("interp_method").selected_text(p.di.method.name()).show_ui(
                            ui,
                            |ui| {
                                for m in crate::gadget::InterpKind::ALL {
                                    ui.selectable_value(&mut p.di.method, m, m.name());
                                }
                            },
                        );
                        ui.end_row();
                        ui.label("Number of Points");
                        ui.add(egui::DragValue::new(&mut p.di.npts).range(2..=100_000));
                        ui.end_row();
                    }
                    if !fft && !differentiate && !interpolate {
                        ui.label("Baseline");
                        ui.vertical(|ui| {
                            ui.radio_value(&mut p.baseline, false, "Zero (Y = 0)");
                            ui.radio_value(&mut p.baseline, true, "Straight line through the end points");
                        });
                        ui.end_row();
                        ui.label("Area Type");
                        ui.vertical(|ui| {
                            ui.radio_value(&mut p.absolute, false, "Mathematical Area");
                            ui.radio_value(&mut p.absolute, true, "Absolute Area");
                        });
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                done = crate::dialogs::frame::button_row(ui, false);
            });
        let p = *p;
        match done {
            Some(crate::dialogs::frame::DialogButton::Ok)
                if p.from != p.to && p.from.is_finite() && p.to.is_finite() =>
            {
                if let Some(g) = self.graphs.get_mut(&p.graph).and_then(|s| s.gadget.as_mut()) {
                    (g.x0, g.x1, g.end_point_baseline, g.absolute) = (p.from, p.to, p.baseline, p.absolute);
                    g.di = p.di;
                }
                self.gadget_prefs = None;
            }
            Some(crate::dialogs::frame::DialogButton::Ok) => self.warn("X From and X To must differ"),
            Some(crate::dialogs::frame::DialogButton::Cancel) => self.gadget_prefs = None,
            _ if !open => self.gadget_prefs = None,
            _ => {}
        }
        // Cancelling the settings window that came before the gadget leaves no gadget (Origin starts it from OK).
        if self.gadget_prefs.is_none()
            && p.starting
            && matches!(done, Some(crate::dialogs::frame::DialogButton::Cancel) | None)
            && let Some(s) = self.graphs.get_mut(&p.graph)
        {
            s.gadget = None;
        }
    }

    /// Column > Add Column to All Sheets... (T359): one column, with an optional formula, at the end of every sheet
    /// of the workbook (or of every workbook), as one undo step.
    fn column_across_frame(&mut self, ctx: &egui::Context) {
        // Every sheet of every workbook, for choosing them one by one (T418).
        let all_sheets: Vec<((WindowId, usize), String)> = self
            .doc
            .project()
            .workbooks()
            .flat_map(|b| {
                b.sheets.iter().enumerate().map(move |(i, s)| ((b.id, i), format!("{} / {}", b.name, s.name)))
            })
            .collect();
        let Some(d) = &mut self.column_across else { return };
        let mut open = true;
        let mut pressed = None;
        egui::Window::new("Add Column to All Sheets")
            .id(egui::Id::new("column_across"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("column_across_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Long Name");
                    ui.text_edit_singleline(&mut d.long_name);
                    ui.end_row();
                    ui.label("Units");
                    ui.text_edit_singleline(&mut d.units);
                    ui.end_row();
                    ui.label("Formula");
                    ui.text_edit_singleline(&mut d.formula).on_hover_text(
                        "Optional Set Column Values formula, run in each sheet against that sheet's columns, for example col(B)*2",
                    );
                    ui.end_row();
                    ui.label("Recalculate");
                    ui.horizontal(|ui| {
                        use argos_core::column::RecalcMode;
                        ui.radio_value(&mut d.recalc, RecalcMode::None, "None");
                        ui.radio_value(&mut d.recalc, RecalcMode::Auto, "Auto");
                        ui.radio_value(&mut d.recalc, RecalcMode::Manual, "Manual");
                    });
                    ui.end_row();
                    ui.label("After Column");
                    ui.text_edit_singleline(&mut d.after).on_hover_text(
                        "Optional short or long name: the column goes right after it in each sheet that has it, \
                         else at the end",
                    );
                    ui.end_row();
                    ui.label("Sheets");
                    ui.vertical(|ui| {
                        let chosen = d.chosen.is_some();
                        if ui.radio(!chosen && !d.project && !d.folder, "Every sheet of this workbook").clicked() {
                            (d.project, d.folder, d.chosen) = (false, false, None);
                        }
                        if ui.radio(!chosen && d.folder, "Every sheet of every workbook in this folder").clicked() {
                            (d.project, d.folder, d.chosen) = (false, true, None);
                        }
                        if ui.radio(!chosen && d.project && !d.folder, "Every sheet of every workbook").clicked() {
                            (d.project, d.folder, d.chosen) = (true, false, None);
                        }
                        if ui.radio(chosen, "Only the ticked sheets").clicked() && !chosen {
                            // Start from the sheets of this workbook.
                            let book = d.book;
                            d.chosen = Some(all_sheets.iter().map(|(k, _)| *k).filter(|(b, _)| *b == book).collect());
                        }
                        if let Some(list) = &mut d.chosen {
                            egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                                for (key, label) in &all_sheets {
                                    let mut on = list.contains(key);
                                    if ui.checkbox(&mut on, label).changed() {
                                        if on {
                                            list.push(*key);
                                        } else {
                                            list.retain(|k| k != key);
                                        }
                                    }
                                }
                            });
                        }
                    });
                    ui.end_row();
                });
                if let Some(p) = &d.problem {
                    ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p);
                }
                ui.add_space(6.0);
                pressed = crate::dialogs::frame::button_row(ui, false);
            });
        match pressed {
            Some(crate::dialogs::frame::DialogButton::Ok) => {
                let d = d.clone();
                let spec = argos_core::across::AcrossColumn {
                    long_name: d.long_name.trim().to_string(),
                    units: d.units.trim().to_string(),
                    formula: Some(d.formula.trim().to_string()).filter(|f| !f.is_empty()),
                    recalc: d.recalc,
                    after: Some(d.after.trim().to_string()).filter(|a| !a.is_empty()),
                    ..Default::default()
                };
                let scope = if let Some(list) = &d.chosen {
                    argos_core::across::AcrossScope::Sheets(list.clone())
                } else if d.folder {
                    argos_core::across::AcrossScope::Folder(self.doc.project().folder_of(d.book))
                } else if d.project {
                    argos_core::across::AcrossScope::Project
                } else {
                    argos_core::across::AcrossScope::Workbook(d.book)
                };
                match self.doc.edit("Add column to all sheets", |p| p.add_column_across_sheets(scope, &spec)) {
                    Ok(made) => {
                        self.column_across = None;
                        self.say(format!("A column was added to {} sheet(s)", made.len()));
                    }
                    Err(e) => {
                        if let Some(d) = &mut self.column_across {
                            d.problem = Some(e.to_string());
                        }
                    }
                }
            }
            Some(crate::dialogs::frame::DialogButton::Cancel) => self.column_across = None,
            _ if !open => self.column_across = None,
            _ => {}
        }
    }

    /// Analysis > Repeat Last Analysis (T360): the last tool run from its window, with the same options, on the
    /// chosen columns (the active sheet's Y columns when none is chosen), as one undo step named after the tool.
    fn repeat_analysis(&mut self, book: WindowId, columns: Vec<ColumnId>) {
        let Some((tool, label)) = self.last_analysis.clone() else {
            return self.say("No analysis to repeat yet: run one from its window first");
        };
        let columns = if columns.is_empty() {
            let Some(sheet) = self.doc.project().workbook(book).map(|b| b.sheet()) else { return };
            sheet.columns.iter().filter(|c| c.designation == Designation::Y).map(|c| c.id).collect()
        } else {
            columns
        };
        if columns.is_empty() {
            return self.warn("Choose the columns to repeat the analysis on");
        }
        let request =
            argos_core::analysis::Request { columns, rows: argos_core::analysis::RowRange::All, tool: tool.clone() };
        match self.doc.edit(tool.name(), |p| p.analyze(&request)) {
            Ok(report) => {
                if let Some(sheet) = report.new_sheet {
                    self.show_sheet(report.book, sheet);
                }
                if let Some(graph) = report.new_graph {
                    self.focus(graph);
                }
                self.logs.result(report.message.clone(), report.notes.clone());
                self.panels.reveal(PanelId::Results);
                self.say(format!("{} repeated: {}", label.trim_end_matches("..."), report.message));
            }
            Err(e) => self.warn(format!("Could not repeat {}: {e}", label.trim_end_matches("..."))),
        }
    }

    /// Conditional Format Manager (T122): while a range is being edited there, a new selection on the format's sheet
    /// becomes the range in the editor. A selection made before the edit began, or on another sheet, changes nothing.
    /// A click on a sheet gives the keyboard to its grid; the editor gets it back when the button goes up, so that
    /// Enter applies what was clicked.
    fn pick_cond_range(&mut self, ctx: &egui::Context) {
        let target = self.cond_manager.as_ref().and_then(|d| Some((d.book, d.picking()?)));
        if let Some(d) = self.cond_manager.as_mut().filter(|_| target.is_some())
            && !ctx.input(|i| i.pointer.any_down())
        {
            let focused = ctx.memory(|m| m.focused());
            if focused.is_none_or(|id| self.books.keys().any(|b| grid::grid_id(*b) == id)) {
                d.focus_range();
            }
        }
        let now = target.and_then(|(book, sheet)| {
            let state = self.books.get(&book)?;
            let active = self.doc.project().workbook(book)?.active_sheet;
            Some((book, sheet, active, state.sel.clone(), state.selected.clone()))
        });
        let before = std::mem::replace(&mut self.cond_range_pick, now.clone());
        let (Some(before), Some(now)) = (before, now) else { return };
        // Changing the sheet tab also changes the selection: that is not a pick.
        if before == now || (before.0, before.1, before.2) != (now.0, now.1, now.2) || now.1 != now.2 {
            return;
        }
        let Ok(range) = self.cond_range(now.0) else { return };
        let Some(sheet) = self.doc.project().workbook(now.0).and_then(|b| b.sheets.get(now.1)) else { return };
        if let Some(d) = &mut self.cond_manager {
            d.pick_range(sheet, &range);
        }
    }

    /// Interactive formula references (T423): while Set Column Values is open, a new selection in a sheet (one
    /// column, one cell, or cells of one column) is inserted into the formula at its cursor as `col(B)`, `col(B)[3]`
    /// or `col(B)[2:5]`, with `Sheet2!` or `[Book2]Sheet1!` in front when it is not on the window's sheet.
    fn pick_formula_reference(&mut self, ctx: &egui::Context) {
        let Some(d) = &self.set_values else {
            self.formula_pick = None;
            return;
        };
        let now: std::collections::HashMap<WindowId, (crate::grid::Sel, Vec<ColumnId>, usize)> = self
            .books
            .iter()
            .map(|(id, b)| {
                let sheet = self.doc.project().workbook(*id).map_or(0, |w| w.active_sheet);
                (*id, (b.sel.clone(), b.selected.clone(), sheet))
            })
            .collect();
        let Some(before) = self.formula_pick.replace(now.clone()) else { return };
        let target = d.target();
        let project = self.doc.project();
        let Some((home_book, home_sheet, _)) = project.locate(target) else { return };
        let home = (home_book.id, home_sheet as *const argos_core::Worksheet);
        let mut picked: Option<String> = None;
        for (book, (sel, selected, sheet_index)) in &now {
            if before.get(book) == Some(&(sel.clone(), selected.clone(), *sheet_index)) {
                continue;
            }
            let Some(wb) = project.workbook(*book) else { continue };
            let Some(sheet) = wb.sheets.get(*sheet_index) else { continue };
            let (column, rows) = match sel {
                crate::grid::Sel::Columns if selected.len() == 1 => (sheet.column(selected[0]), None),
                crate::grid::Sel::Cells { anchor, end } if anchor.0 == end.0 => {
                    let (lo, hi) = (anchor.1.min(end.1), anchor.1.max(end.1));
                    (sheet.columns.get(anchor.0), Some((lo + 1, hi + 1)))
                }
                _ => continue,
            };
            let Some(column) = column else { continue };
            let mut text = String::new();
            if (wb.id, sheet as *const argos_core::Worksheet) != home {
                if wb.id != home.0 {
                    text.push_str(&format!("[{}]", wb.name));
                }
                text.push_str(&format!("{}!", sheet.name));
            }
            text.push_str(&format!("col({})", column.short_name));
            match rows {
                Some((a, b)) if a == b => text.push_str(&format!("[{a}]")),
                Some((a, b)) => text.push_str(&format!("[{a}:{b}]")),
                None => {}
            }
            picked = Some(text);
        }
        if let (Some(text), Some(d)) = (picked, &mut self.set_values) {
            d.insert_reference(ctx, &text);
        }
    }

    /// Analysis > Repeat Last Analysis on All Sheets (T414): the last tool, with the same options, on the Y columns of
    /// every sheet the workbook has when the command starts (not the sheets the runs add), as one undo step. A sheet
    /// without Y columns, or where the tool fails, is skipped and named.
    fn repeat_analysis_all_sheets(&mut self, book: WindowId) {
        let Some((tool, label)) = self.last_analysis.clone() else {
            return self.say("No analysis to repeat yet: run one from its window first");
        };
        let Some(b) = self.doc.project().workbook(book) else { return };
        let sheets: Vec<(String, Vec<ColumnId>)> = b
            .sheets
            .iter()
            .map(|s| {
                let ys = s.columns.iter().filter(|c| c.designation == Designation::Y).map(|c| c.id).collect();
                (s.name.clone(), ys)
            })
            .collect();
        let name = label.trim_end_matches("...").to_string();
        let mut skipped: Vec<String> = Vec::new();
        let result = self.doc.edit(tool.name(), |p| {
            let mut runs = 0;
            for (sheet, columns) in &sheets {
                if columns.is_empty() {
                    skipped.push(format!("{sheet} (no Y columns)"));
                    continue;
                }
                let request = argos_core::analysis::Request {
                    columns: columns.clone(),
                    rows: argos_core::analysis::RowRange::All,
                    tool: tool.clone(),
                };
                match p.analyze(&request) {
                    Ok(_) => runs += 1,
                    Err(e) => skipped.push(format!("{sheet} ({e})")),
                }
            }
            if runs == 0 { Err(format!("{name} ran on no sheet")) } else { Ok(runs) }
        });
        match result {
            Ok(runs) => {
                self.panels.reveal(PanelId::Results);
                let mut msg = format!("{name} repeated on {runs} sheet(s)");
                if !skipped.is_empty() {
                    msg.push_str(&format!("; skipped: {}", skipped.join(", ")));
                }
                self.say(msg);
            }
            Err(e) => {
                let detail = if skipped.is_empty() { String::new() } else { format!(": {}", skipped.join(", ")) };
                self.warn(format!("Could not repeat {name}: {e}{detail}"));
            }
        }
    }

    /// File > Find in Project Files... (T361): Open closes the window and opens the chosen project.
    fn find_files_frame(&mut self, ctx: &egui::Context) {
        // The project opened from the window (T449): go to its first hit, as Find in Project's Go does.
        if let Some(spec) = self.jump_now.take() {
            let spec = crate::project_find::FindSpec { within: crate::project_find::FindScope::EntireProject, ..spec };
            let hits = crate::project_find::find_in_project(self.doc.project(), &spec, &[]);
            if let Some(first) = hits.first() {
                let (n, what) = (hits.len(), format!("{} {} {}", first.element, first.attribute, first.range));
                self.go_to_found(first.target.clone(), ctx);
                self.say(format!("{n} hit(s) for \"{}\"; the first: {what}", spec.text));
            }
        }
        let Some(d) = &mut self.find_files else { return };
        match d.show(ctx) {
            crate::dialogs::find_files::FindFilesOutcome::Open => {}
            crate::dialogs::find_files::FindFilesOutcome::Closed => self.find_files = None,
            crate::dialogs::find_files::FindFilesOutcome::OpenFile(path) => {
                let spec = self.find_files.as_ref().map(|d| d.spec.clone());
                self.find_files = None;
                self.jump_after_open = spec.map(|s| (path.clone(), s));
                self.open_picked(path);
            }
        }
    }

    fn show_sheet(&mut self, book: WindowId, sheet: usize) {
        self.doc.adjust_view(|p| {
            if let Some(b) = p.workbook_mut(book) {
                b.active_sheet = sheet.min(b.sheets.len().saturating_sub(1));
            }
        });
        if let Some(state) = self.books.get_mut(&book) {
            state.clear_selection();
        }
        self.focus(book);
    }

    /// Puts the files an export wrote into Recent Exports, each with the short name of its window (unique, and unchanged by a
    /// rename of the long name or title display).
    fn record_exports(&mut self, kind: ExportKind, files: Vec<(WindowId, PathBuf)>) {
        for (id, path) in files.into_iter().rev() {
            let Some(window) = self.doc.project().windows.iter().find(|w| w.id() == id).map(|w| w.name().to_string())
            else {
                continue;
            };
            if let Some(why) = self.recent.push_export(&ExportEntry { path, kind, window }) {
                self.logs.warn(why);
            }
        }
    }

    /// Export Graphs on `graph`, its files going to `folder`. The Explorer folder and the open graphs come before
    /// the themes: a saved folder choice needs them (T250).
    fn export_dialog(&self, graph: WindowId, folder: Option<PathBuf>) -> ExportDialog {
        ExportDialog::new(graph, folder)
            .with_explorer_folder(self.doc.project(), &self.panels.explorer.folder)
            .with_open_graphs(self.doc.project(), &self.workspace)
            .with_themes(self.startup.themes_dir.clone())
    }

    /// File > Export > Recent Exports: opens the export that wrote the file again, on the window it
    /// was made from and in the file's folder. A window that is not in the project any more is
    /// reported and nothing opens (Argos's choice, docs/spec/recent-lists.md 3).
    fn open_recent_export(&mut self, entry: &ExportEntry) {
        let title = "Recent Exports".to_string();
        let project = self.doc.project();
        let Some(id) = project.windows.iter().find(|w| w.name() == entry.window).map(|w| w.id()) else {
            let text = format!("The window '{}' is not in this project, so its export cannot be opened.", entry.window);
            self.message = Some((title, text));
            return;
        };
        let folder = entry.path.parent().map(Path::to_path_buf).or_else(|| self.folder());
        match entry.kind {
            ExportKind::Graph if project.graph(id).is_some() => {
                self.export = Some(self.export_dialog(id, folder));
            }
            ExportKind::Sheet if project.workbook(id).is_some() => {
                self.export_sheet = Some(SheetExportDialog::new(id, folder));
            }
            ExportKind::Excel if project.workbook(id).is_some() => {
                let sheets = project.workbook(id).map_or(0, |b| b.sheets.len());
                self.export_excel = Some(ExcelExportDialog::new(id, sheets, folder));
            }
            _ => {
                let text = format!("'{}' is not the kind of window that wrote {}.", entry.window, entry.path.display());
                self.message = Some((title, text));
                return;
            }
        }
        self.focus(id);
    }

    /// Copies the selected cells of a matrix window as tab-separated text (T192), as the worksheet's Copy does:
    /// the lossless text goes to the private copy, the displayed text to other programs. Paste is not here.
    fn matrix_copy(&mut self, ctx: &egui::Context, id: WindowId) {
        let Some(block) = self.matrices.get(&id).and_then(|m| m.selection()) else {
            self.say("Select cells of the matrix first");
            return;
        };
        let Ok(sheet) = self.doc.project().matrix_sheet(id, block.sheet) else { return };
        if !block.fits(sheet) {
            return;
        }
        let (rows, cols) = (block.rows().count(), block.cols().count());
        if rows * cols > crate::matrix_view::MAX_COPY_CELLS {
            self.warn(format!("Select at most {} cells to copy", crate::matrix_view::MAX_COPY_CELLS));
            return;
        }
        let external = crate::matrix_view::copy_text(sheet, &block, false);
        let lossless = crate::matrix_view::copy_text(sheet, &block, true);
        self.worksheet_clipboard.write(ctx, &external, &lossless);
        self.copied = lossless;
        // A copy of matrix cells is no worksheet cells to formulas or to link to (T492, Paste Link, T211).
        self.copied_formulas = None;
        crate::cell_link_clip::set(None);
        self.say(format!("Copied {rows} row(s) of {cols} column(s)"));
    }

    /// The Matrix menu (T192 slice 3): the operations without settings run at once as one undo step;
    /// the others open their window.
    fn matrix_cmd(&mut self, id: WindowId, cmd: crate::menus::MatrixCmd) {
        use crate::dialogs::matrix_ops::{Form, MatrixOpDialog};
        use crate::menus::MatrixCmd as M;
        use argos_core::matrix::{FlipDirection, Rotation};
        use argos_core::matrix_project::MatrixOp;
        let Some(sheet) = self.doc.project().matrix_book(id).map(|b| b.active_sheet) else { return };
        let form = match cmd {
            M::SetValues => Some(Form::Values { formula: String::new() }),
            M::Dimensions => Some(Form::Dimensions { cols: 0, rows: 0, x: (0.0, 0.0), y: (0.0, 0.0) }),
            M::Expand => Some(Form::Expand { cols: 2, rows: 2 }),
            M::Shrink => Some(Form::Shrink { cols: 2, rows: 2 }),
            M::SpecialFilter => Some(Form::special_filter()),
            M::CustomFilter => {
                // The other matrix books, for a kernel taken from one of them (T755), as Subtract lists them.
                let choices: Vec<(WindowId, String)> =
                    self.doc.project().matrix_books().filter(|m| m.id != id).map(|m| (m.id, m.name.clone())).collect();
                Some(Form::custom_filter(choices))
            }
            M::Dwt2 => Some(Form::Wavelet2d { wavelet: argos_core::analysis::Wavelet::Haar, inverse: false }),
            M::Idwt2 => Some(Form::Wavelet2d { wavelet: argos_core::analysis::Wavelet::Haar, inverse: true }),
            M::Replace => Some(Form::replace()),
            M::Interpolate => Some(Form::interpolate()),
            M::ExportAscii => Some(Form::export_ascii()),
            _ => None,
        };
        if let Some(form) = form {
            self.matrix_dialog = MatrixOpDialog::new(&self.doc, id, form);
            return;
        }
        if cmd == M::Integrate {
            // Origin's 2D Volume Integrate runs at once and reports in the log (T835).
            let name = self.doc.project().matrix_book(id).map(|b| b.name.clone()).unwrap_or_default();
            let result = self
                .doc
                .project()
                .matrix_sheet(id, sheet)
                .map_err(|e| e.to_string())
                .and_then(|s| argos_core::matrix_tools::volume(s).map_err(|e| e.to_string()));
            match result {
                Ok((volume, 0)) => {
                    self.say(format!("Volume under {name}: {}", argos_core::format::format_origin_digits(volume, 10)))
                }
                Ok((volume, left)) => self.say(format!(
                    "Volume under {name}: {} ({left} cells with a missing corner left out)",
                    argos_core::format::format_origin_digits(volume, 10)
                )),
                Err(e) => self.warn(e),
            }
            return;
        }
        if cmd == M::Statistics {
            // Origin's mstats (T192): the seven numbers go to the Results Log; NaN shows as `--`.
            let (book, sheet_name) = match self.doc.project().matrix_book(id) {
                Some(b) => (b.name.clone(), b.sheets.get(sheet).map(|s| s.name.clone()).unwrap_or_default()),
                None => return,
            };
            match self.doc.project().matrix_stats(id, sheet) {
                Ok(s) => {
                    let g = |v: f64| {
                        if v.is_nan() { "--".to_string() } else { argos_core::format::format_general(v, 6) }
                    };
                    let lines = vec![
                        format!("N\t{}", s.n),
                        format!("Missing\t{}", s.missing),
                        format!("Mean\t{}", g(s.mean)),
                        format!("SD\t{}", g(s.sd)),
                        format!("Minimum\t{}", g(s.min)),
                        format!("Maximum\t{}", g(s.max)),
                        format!("Sum\t{}", g(s.sum)),
                    ];
                    self.logs.result(format!("Matrix Statistics of [{book}]{sheet_name}"), lines);
                    self.say(format!(
                        "N = {}, Mean = {}, SD = {}; the rest is in the Results Log",
                        s.n,
                        g(s.mean),
                        g(s.sd)
                    ));
                }
                Err(e) => self.warn(e.to_string()),
            }
            return;
        }
        let op = match cmd {
            M::Transpose => MatrixOp::Transpose,
            M::RotateCcw => MatrixOp::Rotate(Rotation::Ccw90),
            M::RotateCw => MatrixOp::Rotate(Rotation::Cw90),
            M::Rotate180 => MatrixOp::Rotate(Rotation::Half),
            M::FlipHorizontal => MatrixOp::Flip { direction: FlipDirection::Horizontal, coordinates: false },
            M::FlipVertical => MatrixOp::Flip { direction: FlipDirection::Vertical, coordinates: false },
            M::SurfaceFit => {
                // The active sheet becomes X, Y and Z columns, then Origin's surface-fit window opens
                // on them (T221).
                use argos_core::matrix_convert::{M2wMethod, XyzOrder};
                let method = M2wMethod::Xyz { order: XyzOrder::XConstFirst, skip_missing: true };
                match self.doc.edit("Matrix to XYZ for surface fit", |p| p.matrix_to_worksheet(id, sheet, &method)) {
                    Ok(book) => {
                        self.fit =
                            FitDialog::new(self.doc.project(), book, None, crate::dialogs::fit::FitKind::Surface);
                        if self.fit.is_none() {
                            self.warn("The matrix has no numbers to fit");
                        }
                    }
                    Err(e) => self.warn(e.to_string()),
                }
                return;
            }
            M::Fft2 | M::Ifft2 => {
                let inverse = cmd == M::Ifft2;
                let label = if inverse { "2D IFFT" } else { "2D FFT" };
                match self.doc.edit(label, |p| p.matrix_fft2(id, sheet, inverse)) {
                    Ok(_) => self.say(format!("{label}: the result is in a new matrix book")),
                    Err(e) => self.warn(e.to_string()),
                }
                return;
            }
            M::Inverse => {
                match self.doc.edit("Matrix Inverse", |p| p.matrix_inverse(id, sheet)) {
                    Ok((_, false)) => self.say("Inverted the matrix into a new matrix book".to_string()),
                    // Origin warns in a message box; Argos on the status bar.
                    Ok((_, true)) => self.warn(
                        "The matrix is not square or not of full rank: its pseudoinverse is in a new matrix book"
                            .to_string(),
                    ),
                    Err(e) => self.warn(e.to_string()),
                }
                return;
            }
            M::ToWorksheet => {
                use argos_core::matrix_convert::{LabelSource, M2wMethod, XyLayout};
                let method = M2wMethod::Direct {
                    layout: XyLayout::None,
                    labels: LabelSource::None,
                    coords_in_first_column: false,
                };
                if let Err(e) = self.doc.edit("Convert to Worksheet", |p| p.matrix_to_worksheet(id, sheet, &method)) {
                    self.warn(e.to_string());
                }
                return;
            }
            _ => return,
        };
        if let Err(e) = crate::dialogs::matrix_ops::apply(&mut self.doc, id, sheet, &op) {
            self.warn(e);
        }
    }

    /// The Image menu (T207): the spatial filters run at once; the others open their window.
    fn image_cmd(&mut self, id: WindowId, cmd: crate::menus::ImageCmd) {
        use crate::dialogs::matrix_ops::{Form, ImageForm, MatrixOpDialog};
        use crate::menus::ImageCmd as I;
        use argos_core::matrix::{FlipDirection, Rotation};
        use argos_core::matrix_image::{ImageOp, MathOp};
        let Some(b) = self.doc.project().matrix_book(id) else { return };
        let sheet = b.active_sheet;
        let mean = b.sheets.get(sheet).map_or(0.0, |s| {
            let v: Vec<f64> = s.values().iter().copied().filter(|x| x.is_finite()).collect();
            v.iter().sum::<f64>() / v.len().max(1) as f64
        });
        let max = b.sheets.get(sheet).and_then(|s| s.z_range()).map_or(mean, |r| r.1);
        let form = match cmd {
            I::Brightness => ImageForm::Brightness(10.0),
            I::Contrast => ImageForm::Contrast(1.5),
            I::Gamma => ImageForm::Gamma(1.5),
            I::Math => ImageForm::Math(MathOp::Add, 0.0),
            I::ToBinary => ImageForm::ToBinary(mean, max),
            I::Rotate => ImageForm::Rotate(Rotation::Ccw90),
            I::Flip => ImageForm::Flip(FlipDirection::Horizontal),
            // Origin 2016's imgMedian default window is 2 (T284).
            I::Median => ImageForm::Median(2),
            I::Levels => {
                let (lo, hi) = b.sheets.get(sheet).and_then(|s| s.z_range()).unwrap_or((0.0, 255.0));
                ImageForm::Levels { input: (lo, hi), output: (0.0, 255.0) }
            }
            I::Crop => {
                let (rows, cols) = b.sheets.get(sheet).map_or((1, 1), |s| (s.rows.max(1), s.cols.max(1)));
                ImageForm::Crop { rows: (1, rows), cols: (1, cols) }
            }
            I::Resize => {
                let (rows, cols) = b.sheets.get(sheet).map_or((1, 1), |s| (s.rows.max(1), s.cols.max(1)));
                ImageForm::Resize { rows, cols, bilinear: false }
            }
            I::Subtract => {
                let choices: Vec<(WindowId, String)> =
                    self.doc.project().matrix_books().filter(|m| m.id != id).map(|m| (m.id, m.name.clone())).collect();
                ImageForm::Subtract { choices, pick: 0 }
            }
            I::ColorToGray | I::RgbSplit => {
                use argos_core::matrix_image::{color_to_gray, rgb_sheets};
                let split = cmd == I::RgbSplit;
                let book_name = b.name.clone();
                let Some(rgb) = rgb_sheets(&b.sheets).map(|s| s.map(|x| x.clone())) else {
                    self.warn("This matrix book has no Red, Green and Blue sheets of a colour picture");
                    return;
                };
                let label = if split { "RGB Split" } else { "Color to Gray" };
                let _ = self.doc.edit(label, |p| {
                    if split {
                        for s in &rgb {
                            p.adopt_matrix_book(&format!("{} of {book_name}", s.name), vec![s.clone()]);
                        }
                    } else {
                        let [r, g, bl] = &rgb;
                        p.adopt_matrix_book(&format!("Gray of {book_name}"), vec![color_to_gray([r, g, bl])]);
                    }
                    Ok::<_, String>(())
                });
                return;
            }
            // Origin's imgEdge threshold defaults to 0 (T285); its default filter (Laplace) is not built.
            I::EdgeDetection => ImageForm::Edge(argos_core::matrix_image::EdgeFilter::SobelBoth, 0.0),
            I::Smooth | I::Sharpen => {
                let op = if cmd == I::Smooth { ImageOp::Smooth } else { ImageOp::Sharpen };
                if let Err(e) = crate::dialogs::matrix_ops::apply_image(&mut self.doc, id, sheet, &op) {
                    self.warn(e);
                }
                return;
            }
        };
        self.matrix_dialog = MatrixOpDialog::new(&self.doc, id, Form::Image(form));
    }

    /// File > Import > Re-Import Directly and Re-Import... (T98): reads the book's source file (or, for
    /// Re-Import..., a file picked starting from it) again and replaces the data, one undo step.
    fn reimport(&mut self, book: WindowId, choose: bool) {
        let Some(b) = self.doc.project().workbook(book) else { return };
        let Some((source, kind)) = b.source.clone().zip(reimport_kind(b)) else {
            self.warn("This workbook was not imported from a file");
            return;
        };
        if let Err(e) = self.doc.project().check_reimport(book) {
            self.message = Some(("Could not re-import".to_string(), e.to_string()));
            return;
        }
        let mut path = PathBuf::from(&source.path);
        // Origin's Re-Import... opens the reader's own window on the recorded file (T98); the file dialog comes
        // first only for a reader without one, or when that file is gone.
        let windowed = matches!(source.importer.as_str(), "ascii" | "chi" | "excel");
        if choose && !(windowed && path.is_file()) {
            let mut chooser = crate::file_dialog::FileDialog::new().set_title("Re-Import");
            if let Some(dir) = path.parent().filter(|d| d.is_dir()) {
                chooser = chooser.set_directory(dir);
            }
            if let Some(name) = path.file_name() {
                chooser = chooser.set_file_name(name.to_string_lossy());
            }
            let Some(picked) = chooser.pick_file() else { return };
            path = picked;
        }
        if choose && windowed {
            self.reimport_with_options(book, path);
            return;
        }
        match reimport_book(&mut self.doc, book, &path, kind) {
            Ok(r) => self.say(reimport_status(&path, &r)),
            Err(e) => self.message = Some(("Could not re-import".to_string(), e)),
        }
    }

    /// Re-Import... by changing options (T98, Origin's `reimport dialog:=options`): the reader's window on `path`,
    /// started from the book's saved settings (not `<last used>`); its OK replaces the book's data.
    fn reimport_with_options(&mut self, book: WindowId, path: PathBuf) {
        let Some(source) = self.doc.project().workbook(book).and_then(|b| b.source.clone()) else { return };
        let (chi, ascii, mut excel) = match argos_io::saved_options(&source) {
            Ok(saved) => saved,
            Err(e) => {
                self.message = Some(("Could not re-import".to_string(), e.to_string()));
                return;
            }
        };
        if source.importer == "excel" {
            // The sheets of the last import stay ticked, by name: not sheets the file gained since, and not whatever
            // now stands where one saved by number was.
            let read: Vec<&str> = source.imported.iter().filter(|s| !s.skipped).map(|s| s.name.as_str()).collect();
            if !read.is_empty() {
                excel.sheets = read.iter().map(|&name| argos_io::excel::SheetRef::Name(name.to_string())).collect();
            }
            let mut d = self.excel_dialog(vec![path]);
            d.start_from_saved(excel, book);
            // The excluded columns are saved by the place of their sheet among those read. The window may read
            // others (one lost, renamed or empty now), so each goes to the sheet of its name.
            if source.imported.is_empty() {
                d.restore_columns(source.excluded_columns.clone());
            } else {
                let named = |(&k, columns): (&usize, &Vec<usize>)| Some((*read.get(k)?, columns.clone()));
                d.restore_columns_by_sheet(source.excluded_columns.iter().filter_map(named));
            }
            self.import_excel = Some(d);
            return;
        }
        let mut d = ImportDialog::new(vec![path]);
        let kind = if source.importer == "chi" { argos_io::ImportKind::Chi } else { argos_io::ImportKind::Ascii };
        d.start_from(kind, ascii, chi);
        d.restore_columns(source.excluded_columns.clone());
        d.reimport_into = Some(book);
        self.import = Some(d);
    }

    /// The import window's OK for Re-Import... (T98): the first file read with the window's settings replaces the
    /// data of `book`, one undo step, and its source (with the settings) is kept for the next re-import.
    fn finish_reimport(&mut self, book: WindowId, request: crate::dialogs::import::ImportRequest) {
        let Some(mut item) = request.items.into_iter().next() else {
            self.message = Some(("Could not re-import".to_string(), request.errors.join("\n")));
            return;
        };
        let path = item.workbook.source.as_ref().map_or_else(PathBuf::new, |s| PathBuf::from(&s.path));
        if let Err(e) = self.doc.project().check_reimport(book) {
            self.message = Some(("Could not re-import".to_string(), e.to_string()));
            return;
        }
        let source = self.doc.project().workbook(book).and_then(|b| b.source.as_ref());
        if let Some(source) = source.filter(|s| s.importer == "excel")
            && let Err(e) = argos_io::keep_empty_ticked_sheets(&mut item.workbook, &source.imported)
        {
            self.message = Some(("Could not re-import".to_string(), e.to_string()));
            return;
        }
        let r = self.doc.edit("Re-import", |p| p.replace_book_sheets(book, &item.workbook));
        match r {
            Ok(r) => self.say(reimport_status(&path, &r)),
            Err(e) => self.message = Some(("Could not re-import".to_string(), e.to_string())),
        }
    }

    fn export_data(&mut self, book: WindowId) {
        if self.doc.project().workbook(book).is_some() {
            // T247: the active sheet's selection, for Selected cells only.
            let selection = self.doc.project().workbook(book).and_then(|b| {
                let t = self.books.get(&book)?.target(b.sheet())?;
                Some((t.columns, t.rows))
            });
            self.export_sheet = Some(SheetExportDialog::new(book, self.folder()).with_selection(selection));
        }
    }

    // ----- drawing -------------------------------------------------------

    /// What the menus need to know about the program right now.
    fn menu_context(&self) -> MenuContext<'_> {
        let project = self.doc.project();
        let book = self.active.filter(|id| project.workbook(*id).is_some());
        let graph = self.active.filter(|id| project.graph(*id).is_some());
        let kind = match (book, graph) {
            (Some(_), _) => WindowKind::Workbook,
            (_, Some(_)) => WindowKind::Graph,
            _ if self.active.is_some_and(|id| project.matrix_book(id).is_some()) => WindowKind::Matrix,
            _ if self.active.is_some_and(|id| project.layout(id).is_some()) => WindowKind::Layout,
            _ => WindowKind::None,
        };
        let selected: &[ColumnId] = book.and_then(|b| self.books.get(&b)).map(|s| s.selected.as_slice()).unwrap_or(&[]);
        let layer = graph.and_then(|g| self.graphs.get(&g)).map_or(0, |s| s.active_layer);
        MenuContext {
            kind,
            book,
            graph,
            active: self.active,
            selected,
            sorting_columns: book
                .and_then(|id| {
                    let sheet = project.workbook(id)?.sheet();
                    let target = self.books.get(&id)?.target(sheet)?;
                    Some(target.columns.iter().map(|&i| sheet.columns[i].id).collect())
                })
                .unwrap_or_default(),
            cells: book.and_then(|b| self.books.get(&b)).is_some_and(|s| s.sel != Sel::None),
            whole_columns: book
                .and_then(|b| self.books.get(&b))
                .is_some_and(|s| matches!(s.sel, Sel::Columns | Sel::All)),
            imported: book.and_then(|b| project.workbook(b)).is_some_and(|b| reimport_kind(b).is_some()),
            import_menu: Some(&self.import_menu),
            undo: self.doc.undo_label(),
            redo: self.doc.redo_label(),
            undo_ai: self.can_undo_ai_changes(),
            windows: {
                let shown = explorer::shown_windows(project, &self.panels.explorer.folder);
                project
                    .windows
                    .iter()
                    .filter(|w| shown.as_ref().is_none_or(|s| s.contains(&w.id())))
                    .map(|w| (w.id(), w.title()))
                    .collect()
            },
            folders: explorer::folder_list(&project.root),
            folder: self.panels.explorer.folder.clone(),
            view_windows: project.view_windows,
            open: self.open_menu.as_deref(),
            recent_projects: self.recent.projects(),
            recent_imports: self.recent.imports(),
            recent_books: self.recent.books(),
            recent_graphs: self.recent.graphs(),
            recent_commands: self.recent.commands(),
            recent_exports: self.recent.exports(),
            user_templates: &self.user_templates,
            user_book_templates: &self.user_book_templates,
            templates: self.startup.templates_dir.is_some(),
            safety_folders: self.startup.recovery_dir.is_some() && self.startup.copy_dirs.is_some(),
            panels: self.panels.shown_flags(),
            ai_link: self.live.active(),
            layer,
            tool: graph.and_then(|g| self.graphs.get(&g)).map_or(GraphTool::Pointer, |s| s.tool()),
            mask_unmasking: graph.and_then(|g| self.graphs.get(&g)).is_some_and(|s| s.mask_unmasking()),
            curve: graph.and_then(|g| self.graph_curve(g)),
            graph_pick: graph.and_then(|g| self.graphs.get(&g)).and_then(|s| s.selected).map(|(_, k)| k),
            graph_paste: crate::shape_clip::has(),
            layout: self.layout_menu(),
            link_cells: graph.and_then(|g| project.graph(g)).is_some_and(|g| !g.layers.is_empty())
                && crate::cell_link_clip::available(project),
            layer_curves: graph.map(|g| self.graph_layer_curves(g)).unwrap_or_default(),
            stack: graph.and_then(|g| {
                let layer = self.graphs.get(&g).map_or(0, |s| s.active_layer);
                project.graph(g)?.layers.get(layer).map(|l| l.stack)
            }),
            selected_shape: graph.and_then(|g| {
                let (layer, argos_plot::scene::ObjectKind::Shape(shape)) = self.graphs.get(&g)?.selected? else {
                    return None;
                };
                Some((layer, shape, project.graph(g)?.layers.get(layer)?.shapes.len()))
            }),
            multi_selected: graph.and_then(|g| self.graphs.get(&g)).map_or(0, |s| s.multi_selection().len()),
            can_group: graph.is_some_and(|g| {
                let selection = self.graphs.get(&g).map(|s| s.multi_selection()).unwrap_or_default();
                project.graph(g).is_some_and(|gr| crate::obj_align::can_group(gr, &selection))
            }),
            can_ungroup: graph.is_some_and(|g| {
                let selection = self.graphs.get(&g).map(|s| s.multi_selection()).unwrap_or_default();
                project.graph(g).is_some_and(|gr| crate::obj_align::can_ungroup(gr, &selection))
            }),
            view_mode: graph.map(|g| project.view_mode(g)).unwrap_or_default(),
            layer_icons: graph.and_then(|g| project.graph(g)).is_none_or(|g| g.page.style.layer_icons),
            active_layer_indicator: graph
                .and_then(|g| project.graph(g))
                .is_some_and(|g| g.page.style.active_layer_indicator),
            axis_layer_icons: graph.and_then(|g| project.graph(g)).is_some_and(|g| g.page.style.axis_layer_icons),
            page_grid: graph.and_then(|g| project.graph(g)).map(|g| g.page.style.grid).unwrap_or_default(),
            snap_objects: graph.and_then(|g| project.graph(g)).is_some_and(|g| g.page.style.snap_objects),
            snap_layers: graph.and_then(|g| project.graph(g)).is_some_and(|g| g.page.style.snap_layers),
            master_items_on_screen: graph.and_then(|id| {
                let g = project.graph(id)?;
                project.master_graph_for(g).map(|_| g.page.style.master_items_on_screen)
            }),
            show_frame: graph
                .and_then(|g| project.graph(g)?.layers.get(layer))
                .filter(|l| l.coords.is_cartesian())
                .map(|l| l.display.show_frame),
            show_data_info: self.data_info.enabled,
            lock_position: graph.and_then(|g| project.graph(g)).map(|g| g.page.style.lock_position).unwrap_or_default(),
            active_plots: !project.plots_wait,
            page_breaks: book
                .and_then(|b| project.workbook(b))
                .and_then(|b| b.sheets.get(b.active_sheet))
                .is_some_and(|s| s.view.page_breaks),
            activate_by_icon_only: graph
                .and_then(|g| project.graph(g))
                .is_some_and(|g| g.page.style.activate_by_icon_only),
            icon_double_click_plot_setup: graph
                .and_then(|g| project.graph(g))
                .is_some_and(|g| g.page.style.icon_double_click_plot_setup),
            show_labels: graph
                .and_then(|g| project.graph(g))
                .is_none_or(|g| g.layers.iter().all(|l| l.display.show_labels)),
            show_data: graph
                .and_then(|g| project.graph(g))
                .is_none_or(|g| g.layers.iter().all(|l| l.display.show_data)),
            active_layer_only: graph.and_then(|id| {
                let g = project.graph(id)?;
                let layer = self.graphs.get(&id).map_or(0, |s| s.active_layer);
                if g.layers.len() < 2 || layer >= g.layers.len() {
                    return None;
                }
                Some(g.layers.iter().enumerate().all(|(i, l)| l.display.hidden == (i != layer)))
            }),
            space3d: graph.is_some_and(|g| {
                let layer = self.graphs.get(&g).map_or(0, |s| s.active_layer);
                project.graph(g).and_then(|gr| gr.layers.get(layer)).is_some_and(|l| l.coords.space3d().is_some())
            }),
            can_color_scale: graph.is_some_and(|g| {
                let layer = self.graphs.get(&g).map_or(0, |s| s.active_layer);
                project.graph(g).and_then(|gr| gr.layers.get(layer)).is_some_and(|l| {
                    argos_core::layer_scale::LayerScale::applies(l, argos_core::layer_scale::LayerScaleKind::Color)
                })
            }),
            legend_layer: graph.and_then(|g| {
                let layer = self.graphs.get(&g).map_or(0, |s| s.active_layer);
                crate::dialogs::text_object::legend_layer(project.graph(g)?, layer)
            }),
            can_cumulate: graph.is_some_and(|g| {
                let layer = self.graphs.get(&g).map_or(0, |s| s.active_layer);
                project.graph(g).and_then(|gr| gr.layers.get(layer)).is_some_and(argos_core::stack::layer_cumulates)
            }),
        }
    }

    /// The data the Analysis menu works on in graph `g` (see `MenuContext::curve`): the selected
    /// plot, or else the first visible plot of numbers in the active layer; with the workbook that
    /// holds its Y column.
    fn graph_curve(&self, g: WindowId) -> Option<(WindowId, ColumnId)> {
        let project = self.doc.project();
        let graph = project.graph(g)?;
        let state = self.graphs.get(&g);
        let selected = state.and_then(|s| match s.selected {
            Some((layer, argos_plot::scene::ObjectKind::Plot(i))) => graph.layers.get(layer)?.plots.get(i).map(|p| p.y),
            _ => None,
        });
        let layer = state.map_or(0, |s| s.active_layer);
        let y = selected.or_else(|| {
            graph.layers.get(layer)?.plots.iter().find(|p| p.visible && project.numeric(p.y).is_some()).map(|p| p.y)
        })?;
        let (book, _, _) = project.locate(y)?;
        Some((book.id, y))
    }

    /// The Y columns of the visible plots of numbers in the active layer of graph `g` that sit in the
    /// same worksheet as the plot the Analysis menu works on (see `MenuContext::layer_curves`); that
    /// plot comes first.
    fn graph_layer_curves(&self, g: WindowId) -> Vec<ColumnId> {
        let project = self.doc.project();
        let (Some(graph), Some((_, first))) = (project.graph(g), self.graph_curve(g)) else {
            return Vec::new();
        };
        let layer = self.graphs.get(&g).map_or(0, |s| s.active_layer);
        let sheet_of = |y: ColumnId| {
            project.locate(y).and_then(|(b, s, _)| b.sheets.iter().position(|w| std::ptr::eq(w, s)).map(|i| (b.id, i)))
        };
        let here = sheet_of(first);
        let mut out = vec![first];
        if let Some(l) = graph.layers.get(layer) {
            for p in &l.plots {
                if p.visible
                    && p.y != first
                    && project.numeric(p.y).is_some()
                    && sheet_of(p.y) == here
                    && !out.contains(&p.y)
                {
                    out.push(p.y);
                }
            }
        }
        out
    }

    /// Cell-format keys take precedence over graph-only keys such as Ctrl+I.
    fn worksheet_format_keys(&mut self, ctx: &egui::Context) {
        use crate::text_format::Change;
        while let Some((index, key)) = ctx.input(|i| {
            i.events.iter().enumerate().find_map(|(index, event)| match event {
                egui::Event::Key { key, pressed: true, modifiers, .. }
                    if matches!(key, egui::Key::B | egui::Key::I | egui::Key::U)
                        && modifiers.command
                        && !modifiers.shift
                        && !modifiers.alt =>
                {
                    Some((index, *key))
                }
                _ => None,
            })
        }) {
            let Some(state) = self.text_format().filter(|s| s.worksheet.is_some()) else { break };
            // Consume individual presses so repeated/different shortcuts keep their event order.
            ctx.input_mut(|i| {
                i.events.remove(index);
            });
            let change = match key {
                egui::Key::B => Change::Bold(!state.font.bold),
                egui::Key::I => Change::Italic(!state.font.italic),
                egui::Key::U => Change::Underline(!state.worksheet.expect("worksheet key target").underline),
                _ => unreachable!(),
            };
            self.apply(Action::FormatText(state.request(change)), ctx);
        }
    }

    /// Menu shortcuts and contextual worksheet cell-format keys.
    fn shortcuts(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        // Alt with the letter of a menu of the bar opens that menu; its text is not typed (T844).
        menus::take_alt_menu_text(ctx, self.menu_context().kind);
        // A widget with the keyboard is a text field, except the grid itself (it takes the
        // keyboard when a cell is clicked so that Tab and the arrows stay with it).
        self.switcher_keys(ctx, actions);
        let grids: HashSet<egui::Id> = self.books.keys().map(|b| grid::grid_id(*b)).collect();
        let typing = ctx.memory(|m| m.focused()).is_some_and(|id| !grids.contains(&id));
        // Delete on a graph removes its selected object (a legend, a title, a text label). Not while the
        // table window is open: it names its table by its index.
        if !typing
            && self.table_editor.is_none()
            && let Some(graph) = self.active.filter(|id| self.doc.project().graph(*id).is_some())
            && let Some(state) = self.graphs.get_mut(&graph)
            && state.selected.is_some()
            && ctx.input(|i| i.key_pressed(egui::Key::Delete))
        {
            if let Some(op) = state.delete_selected() {
                actions.push(Action::GraphEdit { graph, op });
            }
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete));
        }
        // Delete on a layout page removes its selected item (T237 slice 2), unless a window works on the page
        // or the Project Explorer has the keyboard.
        if !typing
            && !self.dialog_open()
            && !self.panels.explorer.focus
            && let Some(layout) = self.active.filter(|id| self.doc.project().layout(*id).is_some())
            && let Some(state) = self.layouts.get_mut(&layout)
            && let Some(index) = state.selected
            && ctx.input(|i| i.key_pressed(egui::Key::Delete))
        {
            state.selected = None;
            actions.push(Action::LayoutDeleteItem { layout, index });
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete));
        }
        // Ctrl+X, Ctrl+C and Ctrl+V on a graph cut, copy and paste its selected object (T149); they
        // reach the program as events of their own.
        if !typing && !self.dialog_open() && self.active.is_some_and(|id| self.doc.project().graph(id).is_some()) {
            for event in ctx.input(|i| i.events.clone()) {
                let op = match event {
                    egui::Event::Cut => menus::GraphClip::Cut,
                    egui::Event::Copy => menus::GraphClip::Copy,
                    egui::Event::Paste(_) => menus::GraphClip::Paste,
                    _ => continue,
                };
                if let Ok(action) = menus::resolve(&menus::Cmd::GraphClipboard(op), &self.menu_context()) {
                    actions.push(action);
                }
            }
        }
        self.layout_clipboard_keys(ctx, typing, actions);
        // F2, Delete and Ctrl+A belong to the Project Explorer while it has the keyboard.
        if !typing && !self.dialog_open() {
            explorer::handle_keys(ctx, &mut self.panels.explorer, self.doc.project(), actions);
        }
        if !typing && !self.panels.explorer.focus && !egui::Popup::is_any_open(ctx) && !self.dialog_open() {
            self.worksheet_format_keys(ctx);
        }
        // The cursor keys, Tab, Enter and typing belong to the cells of the active worksheet,
        // unless a text field, a menu or a dialog has the keyboard.
        if !typing
            && !self.panels.explorer.focus
            && !egui::Popup::is_any_open(ctx)
            && !self.dialog_open()
            && let Some(book) = self.active.filter(|id| self.doc.project().workbook(*id).is_some())
            && let Some(state) = self.books.get_mut(&book)
        {
            grid::handle_keys(ctx, &self.doc, book, state, actions);
        }
        let menu_ctx = self.menu_context();
        // Ctrl+C, Ctrl+X and Ctrl+V reach the program as events of their own, not as keys. They
        // belong to the cells unless a text field has the keyboard.
        if !typing && let Some(book) = menu_ctx.book {
            let events = ctx.input(|i| i.events.clone());
            // winit consumes Ctrl+Alt+C and Ctrl+Shift+C as Copy events too, without a C
            // key event. Keep Origin's variants reachable through the native shortcuts.
            let copy_kind = ctx.input(|i| {
                if i.modifiers.alt {
                    CopyKind::FullPrecision
                } else if i.modifiers.shift {
                    CopyKind::WithLabels
                } else {
                    CopyKind::Plain
                }
            });
            for event in events {
                let op = match event {
                    egui::Event::Copy => CellOp::Copy(copy_kind),
                    egui::Event::Cut => CellOp::Cut,
                    egui::Event::Paste(text) => CellOp::PasteText(text),
                    _ => continue,
                };
                if menu_ctx.cells {
                    actions.push(Action::Cells { book, op });
                }
            }
        }
        // Ctrl+C in a matrix window copies its selected cells (T192). While a cell is edited the
        // text field has the keyboard (`typing`) and copies its own text.
        if !typing
            && menu_ctx.kind == WindowKind::Matrix
            && let Some(id) = menu_ctx.active
            && !self.dialog_open()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy)))
        {
            actions.push(Action::MatrixCopy { id });
        }
        ctx.input_mut(|i| {
            for (keys, cmd) in menus::shortcuts() {
                if typing && !menus::works_while_typing(&cmd) {
                    continue;
                }
                // Ctrl+G is Go to in a workbook and Export Graphs in a graph, Ctrl+J Copy formula
                // and Copy Page (as in Origin): a key goes to the command that can run now.
                let shared = matches!(
                    cmd,
                    menus::Cmd::GoToCell
                        | menus::Cmd::ExportGraph
                        | menus::Cmd::CopyPage
                        | menus::Cmd::Copy(crate::actions::CopyKind::Part(argos_core::clipboard::CopyPart::Formula))
                );
                // Behind the table window Undo and Redo would change what it works on.
                if self.table_editor.is_some() && matches!(cmd, menus::Cmd::Undo | menus::Cmd::Redo) {
                    continue;
                }
                let action = menus::resolve(&cmd, &menu_ctx);
                if shared && action.is_err() {
                    continue;
                }
                if i.consume_shortcut(&keys)
                    && let Ok(action) = action
                {
                    actions.push(action);
                }
            }
        });
    }

    /// True while a dialog or a message box is open.
    fn dialog_open(&self) -> bool {
        self.table_editor.is_some()
            || self.import.is_some()
            || self.import_excel.is_some()
            || self.import_wizard.is_some()
            || self.graph_props.is_some()
            || self.layer_contents.is_some()
            || self.layer_management.is_some()
            || self.add_layer_dialog.is_some()
            || self.fit_page.is_some()
            || self.matrix_dialog.is_some()
            || self.expand_to_matrix.is_some()
            || self.kde2d.is_some()
            || self.wind_rose.is_some()
            || self.rise_prefs.is_some()
            || self.xyz_gridding.is_some()
            || self.interp_z.is_some()
            || self.layout_add_graph.is_some()
            || self.layout_page_setup.is_some()
            || self.layout_text.is_some()
            || self.layout_shape.is_some()
            || self.import_bin2d.is_some()
            || self.axis3d.is_some()
            || self.plot_setup.is_some()
            || self.error_bars.is_some()
            || self.trendline.is_some()
            || self.stack_panels.is_some()
            || self.merge_graphs.is_some()
            || self.label_panels.is_some()
            || self.simulate.is_some()
            || self.simulate_surface.is_some()
            || self.column_props.is_some()
            || self.text_dialog.is_some()
            || self.shape_dialog.is_some()
            || self.slope_dialog.is_some()
            || self.apply_formats.is_some()
            || self.straight_line_dialog.is_some()
            || self.scale_title_dialog.is_some()
            || self.color_scale_control.is_some()
            || self.comparison_plot.is_some()
            || self.multi_y.is_some()
            || self.set_values.is_some()
            || self.analysis.is_some()
            || self.fit.is_some()
            || self.fit_more.is_some()
            || self.filter.is_some()
            || self.row_filter.is_some()
            || self.mask_condition.is_some()
            || self.cond_format.is_some()
            || self.cond_manager.is_some()
            || self.cell_note.is_some()
            || self.cell_format.is_some()
            || self.worksheet_fonts.is_some()
            || self.worksheet_color.is_some()
            || self.reshape.is_some()
            || self.append.is_some()
            || self.pivot.is_some()
            || self.multi_peak.is_some()
            || self.subtract_pick.is_some()
            || self.cv_pick.is_some()
            || self.range_pick.is_some()
            || self.export.is_some()
            || self.export_sheet.is_some()
            || self.export_sheet_image.is_some()
            || self.export_excel.is_some()
            || self.page_setup.is_some()
            || self.print_preview.is_some()
            || self.rename.is_some()
            || self.go_to.is_some()
            || self.select_columns.is_some()
            || self.insert_variable.is_some()
            || self.template_prompt.is_some()
            || self.template_manager.is_some()
            || self.fill_pattern.is_some()
            || self.sampling.is_some()
            || self.copy_columns.is_some()
            || self.sheet_navigate.is_some()
            || self.find_project.is_some()
            || self.batch_plot.is_some()
            || self.graph_maker.is_some()
            || self.folder_props.is_some()
            || self.save_theme.is_some()
            || self.theme_organizer.is_some()
            || self.system_templates.is_some()
            || self.fit_organizer.is_some()
            || self.filter_manager.is_some()
            || self.import_menu_dialog.is_some()
            || self.show_x.is_some()
            || self.power.is_some()
            || self.estimation_size.is_some()
            || self.find.is_some()
            || self.sort.is_some()
            || self.sheet_name.is_some()
            || self.add_columns.is_some()
            || self.param_row.is_some()
            || self.about
            || self.licences
            || self.message.is_some()
            || self.pending.is_some()
            || self.autosave_dialog.is_some()
            || self.recovery_offer.is_some()
            || self.switcher.is_some()
            || self.name_cell.is_some()
            || self.name_manager.is_some()
            || self.find_files.is_some()
            || self.column_across.is_some()
            || self.gadget_prefs.is_some()
            || self.gadget_find.is_some()
            || self.batch.is_some()
            || self.graph_sheet_picker.is_some()
            || self.send_ppt.is_some()
            || self.cell_sparkline_picker.is_some()
            || self.batch_peaks.is_some()
            || self.qc_chart.is_some()
            || self.grouped_hist.is_some()
            || self.run_chart.is_some()
            || self.pareto_bin.is_some()
            || self.function_graph.is_some()
            || self.graph_slicer.is_some()
            || self.browser_graph.is_some()
            || self.flash_fill.is_some()
            || self.project_browser.is_some()
            || self.op_params.is_some()
            || self.data_set.is_some()
            || self.pdf_pages.is_some()
            || self.data_connector.is_some()
            || self.auto_refresh.is_some()
            || self.fit_builder.is_some()
            || self.sample_projects.is_some()
            || self.scatter_matrix.is_some()
            || self.acceptance.is_some()
            || self.options.is_some()
            || self.table_editor.is_some()
    }

    fn show_import_menu(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.import_menu_dialog else { return };
        match dialog.show(ctx) {
            ImportMenuOutcome::Open => return,
            ImportMenuOutcome::Cancel => {}
            ImportMenuOutcome::Ok(menu) => {
                let saved = import_menu_path(&self.startup).map_or(Ok(()), |path| menu.save(&path));
                if let Err(error) = saved {
                    self.warn(format!("Could not save the Import menu: {error}"));
                }
                self.import_menu = menu;
            }
        }
        self.import_menu_dialog = None;
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let menu_ctx = self.menu_context();
        menus::set_masking_disabled(ui.ctx(), self.doc.project().masking_disabled());
        menus::set_masked_hidden(ui.ctx(), self.doc.project().hide_masked);
        let mask = self.doc.project().mask_color_rgb();
        crate::grid::set_mask_color(ui.ctx(), egui::Color32::from_rgb(mask.r, mask.g, mask.b));
        menus::show_bar(ui, &menu_ctx, actions);
    }

    /// What the status bar says about the selected cells of the active workbook: the average, the
    /// sum and the count of its numbers.
    fn selection_stats(&self) -> Option<grid::Stats> {
        let book = self.doc.project().workbook(self.active?)?;
        let sheet = book.sheets.get(book.active_sheet.min(book.sheets.len().checked_sub(1)?))?;
        let target = self.books.get(&book.id)?.target(sheet)?;
        grid::selection_stats(sheet, &target)
    }

    /// The reference of the active object, as Origin writes it in the status bar.
    fn active_reference(&self) -> String {
        let project = self.doc.project();
        match self.active.and_then(|id| project.window(id)) {
            Some(Window::Workbook(b)) => {
                let sheet = b.sheets.get(b.active_sheet).map(|s| s.name.as_str()).unwrap_or_default();
                let part = b
                    .sheets
                    .get(b.active_sheet)
                    .and_then(|s| Some((s, self.books.get(&b.id)?.target(s)?)))
                    .map(|(s, t)| {
                        let name = |i: usize| s.columns.get(i).map(|c| c.short_name.clone()).unwrap_or_default();
                        let (first, last) =
                            (t.columns.first().copied().unwrap_or(0), t.columns.last().copied().unwrap_or(0));
                        let cols = if first == last { name(first) } else { format!("{}:{}", name(first), name(last)) };
                        if t.rows.is_empty() { cols } else { format!("{cols}[{}:{}]", t.rows.start + 1, t.rows.end) }
                    })
                    .unwrap_or_default();
                format!("1: [{}]{sheet}!{part}", b.name)
            }
            Some(Window::Graph(g)) => format!("1: [{}]1!", g.name),
            Some(Window::Notes(n)) => n.name.clone(),
            Some(Window::Matrix(m)) => format!("[{}]{}!", m.name, m.sheet().name),
            Some(Window::Layout(l)) => l.name.clone(),
            None => String::new(),
        }
    }

    /// The bar at the bottom: the hint of what the mouse is on (or the last message) at the left,
    /// then boxes for the statistics of the selected cells, the auto-update state, the active
    /// object and the angle unit.
    fn status_bar(&self, ui: &mut egui::Ui) {
        let hint = panels::take_hint(ui.ctx());
        let stats = self.selection_stats();
        let reference = self.active_reference();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let boxed = |ui: &mut egui::Ui, text: &str, tip: &str| {
                ui.add_space(4.0);
                ui.label(text).on_hover_text(tip);
                ui.add_space(4.0);
                ui.separator();
            };
            // Origin's trigonometric functions take radians, and so do ours (`sin`, `cos`, ...).
            boxed(ui, "Radian", "Angle unit of the trigonometric functions in formulas");
            if !self.live.clients().is_empty() {
                let text = format!("AI: connected ({})", self.live.clients().len());
                boxed(ui, &text, &live::tooltip(self.live.clients()));
            }
            if !reference.is_empty() {
                boxed(ui, &reference, "The active sheet or graph layer");
            }
            let auto_update = if self.doc.project().plots_wait {
                "Auto update: automatic columns follow changes of their data; graph windows that are not active \
                 may wait (View > Actively Update Plots is off)"
            } else {
                "Auto update: plots and automatic columns follow changes of their data"
            };
            boxed(ui, "AU : ON", auto_update);
            if let Some(s) = stats {
                let n = |v: f64| argos_core::format::format_general(v, 5);
                let text = format!("Average={} Sum={} Count={}", n(s.average()), n(s.sum), s.count);
                boxed(ui, &text, "Statistics of the selected cells");
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(hint.as_deref().unwrap_or(&self.status)).truncate());
            });
        });
    }

    /// An import window on `files`, started from `<last used>` (or `<default>`) of the saved settings.
    fn import_dialog(&self, files: Vec<PathBuf>) -> ImportDialog {
        let mut d = ImportDialog::new(files);
        d.attach_themes(self.startup.themes_dir.clone());
        d
    }

    fn excel_dialog(&self, files: Vec<PathBuf>) -> ExcelImportDialog {
        let mut d = ExcelImportDialog::new(files);
        d.attach_themes(self.startup.themes_dir.clone());
        d
    }

    fn wizard(&self, files: Vec<PathBuf>) -> ImportWizard {
        let mut w = ImportWizard::new(files);
        w.attach_themes(self.startup.themes_dir.clone());
        w
    }

    /// Opens the import dialog on `files`, or on what the user picks when there are none.
    fn start_import(&mut self, files: Option<Vec<PathBuf>>, pick: ImportPick) {
        let files = files.or_else(|| {
            let mut chooser = crate::file_dialog::FileDialog::new().set_title("Import data files");
            chooser = if pick == ImportPick::Excel {
                chooser.set_title("Import Excel workbooks").add_filter("Excel workbooks", &argos_io::excel::EXTENSIONS)
            } else if pick == ImportPick::Pdf {
                chooser.set_title("Import PDF tables").add_filter("PDF files", &["pdf"])
            } else {
                chooser.add_filter(
                    "Data files",
                    &[
                        "txt", "csv", "tsv", "dat", "asc", "prn", "bin", "jdx", "dx", "jcm", "wav", "spc", "nc", "edf",
                        "bdf", "rec", "isf", "ibw", "pxp", "mat", "spe", "tdms", "sav", "zsav", "mzxml", "mzml",
                        "mzdata", "0", "1", "raw", "qda", "qpc", "cdf", "mdf", "abf", "h5", "hdf5", "he5", "jnb",
                        "sas7bdat", "sie", "vms", "vamas", "idf", "ids",
                    ],
                )
            };
            chooser = chooser.add_filter("All files", &["*"]);
            if let Some(dir) = self.folder() {
                chooser = chooser.set_directory(dir);
            }
            match pick {
                ImportPick::Single => chooser.pick_file().map(|f| vec![f]),
                ImportPick::Multiple | ImportPick::Csv | ImportPick::Excel | ImportPick::Pdf => chooser.pick_files(),
            }
        });
        if let Some(files) = files {
            // PDFs (T463) are read at once.
            let (pdfs, files): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(|p| is_pdf(p));
            // From File > Import > PDF Tables the pages are asked for first (T601).
            if !pdfs.is_empty() && pick == ImportPick::Pdf {
                self.pdf_pages = Some(crate::dialogs::pdf_pages::PdfPagesDialog {
                    files: pdfs,
                    pages: String::new(),
                    reimport_into: None,
                });
            } else if !pdfs.is_empty() {
                self.import_now(pdfs, false);
            }
            // An Excel workbook chosen with an ASCII item still goes to the Excel window.
            let (workbooks, files) = split_excel(files);
            if !workbooks.is_empty() {
                self.import_excel = Some(self.excel_dialog(workbooks));
            }
            if !files.is_empty() {
                let mut dialog = self.import_dialog(files);
                if pick == ImportPick::Csv {
                    dialog.preset_comma();
                }
                self.import = Some(dialog);
            }
        }
    }

    fn welcome(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.28);
            ui.label(RichText::new(APP_NAME).size(30.0).strong());
            ui.label("Import instrument data, make figures, analyse.");
            ui.add_space(14.0);
            if ui.push_button("Import data files...").clicked() {
                actions.push(Action::Import(None));
            }
            if ui.push_button("Open a project...").clicked() {
                actions.push(Action::OpenProject);
            }
            if ui.push_button("New workbook").clicked() {
                actions.push(Action::NewWorkbook);
            }
            ui.add_space(10.0);
            ui.weak("You can also drop data files or a project onto this window.");
        });
    }

    /// The sheet that data is imported into when the import window is not set to "New book": the
    /// active sheet of the active workbook, with a label for the window.
    fn import_target(&self) -> Option<(Target, String)> {
        let id = self.active?;
        let book = self.doc.project().workbook(id)?;
        let sheet = book.active_sheet.min(book.sheets.len().checked_sub(1)?);
        Some((Target { book: id, sheet }, format!("{} / {}", book.name, book.sheets[sheet].name)))
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let import_target = self.import_target();
        if let Some(d) = &mut self.import {
            match d.show(ctx, import_target.as_ref().map(|t| t.1.as_str())) {
                ImportOutcome::Open => {}
                ImportOutcome::Cancelled => self.import = None,
                ImportOutcome::Done(request) => {
                    if let Some(warning) = d.take_theme_warning() {
                        self.logs.warn(warning);
                    }
                    let reimport = d.reimport_into;
                    self.import = None;
                    match reimport {
                        Some(book) => self.finish_reimport(book, request),
                        None => self.finish_import(request),
                    }
                }
            }
        }
        if let Some(d) = &mut self.import_excel {
            match d.show(ctx, import_target.as_ref().map(|t| t.1.as_str())) {
                ImportOutcome::Open => {}
                ImportOutcome::Cancelled => self.import_excel = None,
                ImportOutcome::Done(request) => {
                    if let Some(warning) = d.take_theme_warning() {
                        self.logs.warn(warning);
                    }
                    let into = d.reimport_into;
                    self.import_excel = None;
                    match into {
                        // Data Connector > Change Subset... (T626): the book's data is replaced.
                        Some(book) => self.finish_reimport(book, request),
                        None => self.finish_import(request),
                    }
                }
            }
        }
        if let Some(d) = &mut self.import_wizard {
            match d.show(ctx, import_target.as_ref().map(|t| t.1.as_str())) {
                ImportOutcome::Open => {}
                ImportOutcome::Cancelled => self.import_wizard = None,
                ImportOutcome::Done(request) => {
                    if let Some(warning) = d.take_theme_warning() {
                        self.logs.warn(warning);
                    }
                    self.import_wizard = None;
                    self.finish_import(request);
                }
            }
        }
        if let Some(d) = &mut self.graph_props
            && !d.show(ctx, &mut self.doc)
        {
            self.graph_props = None;
        }
        if let Some(d) = &mut self.layer_contents {
            use crate::dialogs::layer_contents::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.layer_contents = None,
                Outcome::LayerProperties(graph, layer) => {
                    let token = self.token();
                    self.graph_props = Some(GraphPropsDialog::new(graph, layer, PropsTab::Plots, token));
                }
                Outcome::PlotSetup(graph, layer) => {
                    // Origin replaces Layer Contents with Plot Setup.
                    self.layer_contents = None;
                    let token = self.token();
                    self.plot_setup =
                        Some(crate::dialogs::plot_setup::PlotSetupDialog::new(graph, layer, token, self.doc.project()));
                }
            }
        }
        if let Some(d) = &mut self.plot_setup
            && matches!(d.show(ctx, &mut self.doc), crate::dialogs::plot_setup::Outcome::Closed)
        {
            self.plot_setup = None;
        }
        if let Some(d) = &mut self.error_bars {
            match d.show(ctx, &mut self.doc) {
                ErrorBarsOutcome::Open => {}
                ErrorBarsOutcome::Closed => self.error_bars = None,
                ErrorBarsOutcome::Added => {
                    self.error_bars = None;
                    self.say("Updated Y error bars for the selected plot");
                }
            }
        }
        if let Some(d) = &mut self.trendline {
            match d.show(ctx, &mut self.doc) {
                TrendlineOutcome::Open => {}
                TrendlineOutcome::Closed => self.trendline = None,
                TrendlineOutcome::Done => self.trendline = None,
            }
        }
        if let Some(d) = &mut self.stack_panels {
            match d.show(ctx, &mut self.doc) {
                StackPanelsOutcome::Open => {}
                StackPanelsOutcome::Closed => self.stack_panels = None,
                StackPanelsOutcome::Created(graph) => {
                    self.stack_panels = None;
                    self.focus(graph);
                    self.say("Created stacked panels");
                }
            }
        }
        if let Some(d) = &mut self.axis3d {
            use crate::dialogs::axis3d::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.axis3d = None,
                Outcome::Done => {
                    self.axis3d = None;
                    self.say("Set the 3D axis scales");
                }
            }
        }
        if let Some(d) = &mut self.import_bin2d {
            use crate::dialogs::import_bin2d::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.import_bin2d = None,
                Outcome::Done(partial) => {
                    self.import_bin2d = None;
                    if partial {
                        // Origin fills the row the same way and reports the import as failed.
                        self.warn("The file ends inside the last row of the array; that row is left at 0".to_string());
                    } else {
                        self.say("Imported the binary 2D array".to_string());
                    }
                }
            }
        }
        if let Some(d) = &mut self.layout_shape {
            use crate::dialogs::layout_shape::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed | Outcome::Done => self.layout_shape = None,
            }
        }
        if let Some(d) = &mut self.layout_text {
            use crate::dialogs::layout_text::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed | Outcome::Done => self.layout_text = None,
                Outcome::Place(content) => {
                    self.layouts.entry(d.layout).or_default().placing = Some(content);
                    self.layout_text = None;
                }
            }
        }
        if let Some(d) = &mut self.layout_page_setup {
            use crate::dialogs::layout_page_setup::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed | Outcome::Done => self.layout_page_setup = None,
            }
        }
        if let Some(d) = &mut self.layout_add_graph {
            use crate::dialogs::layout_add_graph::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.layout_add_graph = None,
                Outcome::Place(content) => {
                    self.layouts.entry(d.layout).or_default().placing = Some(content);
                    self.layout_add_graph = None;
                }
            }
        }
        if let Some(d) = &mut self.matrix_dialog {
            use crate::dialogs::matrix_ops::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.matrix_dialog = None,
                Outcome::Done => {
                    let made = d.makes_window();
                    let message = d.message.take();
                    self.matrix_dialog = None;
                    if let Some(m) = message {
                        self.say(m);
                    }
                    if let Some(new) = made.then(|| self.doc.project().matrix_books().last().map(|b| b.id)).flatten() {
                        self.focus(new);
                    }
                }
            }
        }
        if let Some(d) = &mut self.expand_to_matrix {
            use crate::dialogs::expand_to_matrix::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.expand_to_matrix = None,
                Outcome::Done(report) => {
                    self.expand_to_matrix = None;
                    match report.notes() {
                        notes if notes.is_empty() => self.say("Converted to a matrix"),
                        notes => self.warn(format!("Converted to a matrix: {}", notes.join("; "))),
                    }
                }
            }
        }
        if let Some(d) = &mut self.interp_z {
            use crate::dialogs::interp_z::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.interp_z = None,
                Outcome::Done => {
                    self.interp_z = None;
                    self.say("Interpolated Z from XY: the column is at the end of the sheet".to_string());
                }
            }
        }
        if let Some(d) = &mut self.xyz_gridding {
            use crate::dialogs::xyz_gridding::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.xyz_gridding = None,
                Outcome::Done(method, empty) => {
                    self.xyz_gridding = None;
                    let done = format!("Converted to a matrix (gridding method: {})", method.label());
                    if empty {
                        self.warn(format!("{done}. Every cell of it is empty."));
                    } else {
                        self.say(done);
                    }
                }
            }
        }
        if let Some(d) = &mut self.fit_page {
            use crate::dialogs::fit_page::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.fit_page = None,
                Outcome::Done => {
                    self.fit_page = None;
                    self.say("Fitted the page to the layers");
                }
            }
        }
        if let Some(d) = &mut self.add_layer_dialog {
            use crate::dialogs::add_layer::Outcome;
            match d.show(ctx, &self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.add_layer_dialog = None,
                Outcome::Stale => {
                    self.add_layer_dialog = None;
                    self.warn("The project changed. Open New Layer (Axes) again.");
                }
                Outcome::Add { graph, layer, choice, activate, auto_offset } => {
                    self.add_layer_dialog = None;
                    self.add_layer(graph, layer, choice, activate, auto_offset);
                    self.focus(graph);
                }
            }
        }
        if let Some(d) = &mut self.layer_management {
            use crate::dialogs::layer_management::Outcome;
            match d.show(ctx, &mut self.doc) {
                Outcome::Open => {}
                Outcome::Closed => self.layer_management = None,
                Outcome::Applied => {
                    self.layer_management = None;
                    self.say("Updated the layers");
                }
            }
        }
        if let Some(d) = &mut self.merge_graphs {
            match d.show(ctx, &mut self.doc, &self.workspace) {
                MergeGraphsOutcome::Open => {}
                MergeGraphsOutcome::Closed => self.merge_graphs = None,
                MergeGraphsOutcome::Created(graph) => {
                    self.merge_graphs = None;
                    self.focus(graph);
                    self.say("Merged the graph windows");
                }
            }
        }
        if let Some(d) = &mut self.label_panels {
            match d.show(ctx, &mut self.doc) {
                LabelPanelsOutcome::Open => {}
                LabelPanelsOutcome::Closed => self.label_panels = None,
                LabelPanelsOutcome::Created(graph) => {
                    self.label_panels = None;
                    self.focus(graph);
                    self.say("Created panels by label");
                }
            }
        }
        if let Some(d) = &mut self.multi_y {
            match d.show(ctx, &mut self.doc) {
                MultiYOutcome::Open => {}
                MultiYOutcome::Closed => self.multi_y = None,
                MultiYOutcome::Created(graph) => {
                    self.multi_y = None;
                    self.focus(graph);
                    self.say("Created multiple Y axes graph");
                }
            }
        }
        if let Some(d) = &mut self.comparison_plot {
            match d.show(ctx, &mut self.doc) {
                ComparisonPlotOutcome::Open => {}
                ComparisonPlotOutcome::Closed => self.comparison_plot = None,
                ComparisonPlotOutcome::Created(graph) => {
                    self.comparison_plot = None;
                    self.focus(graph);
                    self.say("Created multiple comparisons plot");
                }
            }
        }
        if let Some(d) = &mut self.simulate {
            match d.show(ctx, &mut self.doc) {
                SimulateOutcome::Open => {}
                SimulateOutcome::Closed => self.simulate = None,
                SimulateOutcome::Done { book, graph, message } => {
                    self.simulate = None;
                    self.focus(book);
                    if let Some(graph) = graph {
                        self.focus(graph);
                    }
                    self.say(message);
                }
            }
        }
        if let Some(d) = &mut self.simulate_surface {
            match d.show(ctx, &mut self.doc) {
                SimulateSurfaceOutcome::Open => {}
                SimulateSurfaceOutcome::Closed => self.simulate_surface = None,
                SimulateSurfaceOutcome::Done { book, message } => {
                    self.simulate_surface = None;
                    self.focus(book);
                    self.say(message);
                }
            }
        }
        if let Some(column) = self.graph_props.as_mut().and_then(|d| d.take_show_workbook())
            && let Some((book, _, _)) = self.doc.project().locate(column)
        {
            let id = book.id;
            self.focus(id);
        }
        if let Some(d) = &mut self.column_props
            && !d.show(ctx, &mut self.doc)
        {
            self.column_props = None;
        }
        // Go To in the Mirror box (T615): the window stays open on the column it shows.
        if let Some(target) = self.column_props.as_mut().and_then(|d| d.go_to.take()) {
            self.apply(Action::GoToColumn(target), ctx);
        }
        if let Some(d) = &mut self.text_dialog
            && !d.show(ctx, &mut self.doc)
        {
            self.text_dialog = None;
        }
        if let Some(d) = &mut self.shape_dialog
            && !d.show(ctx, &mut self.doc)
        {
            self.shape_dialog = None;
        }
        if let Some(d) = &mut self.slope_dialog
            && !d.show(ctx, &mut self.doc)
        {
            self.slope_dialog = None;
        }
        if let Some(d) = &mut self.apply_formats {
            let graph = d.follow(self.active, self.doc.project());
            let selected = graph.and_then(|id| self.graphs.get(&id)).and_then(|s| s.selected);
            if !d.show(ctx, &mut self.doc, selected) {
                self.apply_formats = None;
            }
        }
        if let Some(d) = &mut self.straight_line_dialog
            && !d.show(ctx, &mut self.doc)
        {
            self.straight_line_dialog = None;
        }
        if let Some(d) = &mut self.color_scale_control
            && !d.show(ctx, &mut self.doc)
        {
            self.color_scale_control = None;
        }
        if let Some(d) = &mut self.scale_title_dialog
            && !d.show(ctx, &mut self.doc)
        {
            self.scale_title_dialog = None;
        }
        self.pick_formula_reference(ctx);
        self.pick_cond_range(ctx);
        if let Some(d) = &mut self.set_values
            && !d.show(ctx, &mut self.doc)
        {
            self.set_values = None;
        }
        if let Some(d) = &mut self.analysis {
            // OK closes the window; Apply leaves it open for the next run.
            let outcome = d.show(ctx, &mut self.doc);
            if matches!(outcome, AnalysisOutcome::Done(_) | AnalysisOutcome::Applied(_)) {
                self.last_analysis = d.repeat_tool();
            }
            let (report, close) = match outcome {
                AnalysisOutcome::Open => (None, false),
                AnalysisOutcome::Closed => (None, true),
                AnalysisOutcome::Done(report) => (Some(report), true),
                AnalysisOutcome::Applied(report) => (Some(report), false),
                AnalysisOutcome::AutoApplied(report) => {
                    // The tool ran again after an option changed: the status line says so, the
                    // sheet and the results panel stay as they are.
                    let message = report.message.clone();
                    self.say(message);
                    (None, false)
                }
            };
            if close {
                self.analysis = None;
            }
            if let Some(report) = report {
                if let Some(sheet) = report.new_sheet {
                    self.show_sheet(report.book, sheet);
                }
                if let Some(graph) = report.new_graph {
                    self.focus(graph);
                }
                self.logs.result(report.message.clone(), report.notes.clone());
                self.panels.reveal(PanelId::Results);
                self.say(report.message);
            }
        }
        if let Some(d) = &mut self.fit {
            match d.show(ctx, &mut self.doc) {
                FitDialogOutcome::Open => {}
                FitDialogOutcome::Closed => self.fit = None,
                FitDialogOutcome::Done(outcome, new_graph) => {
                    self.fit = None;
                    // Show the parameters; a graph made for the fit opens as its own tab.
                    self.show_sheet(outcome.book, outcome.param_sheet);
                    // The residual plots open now, behind the graph that is focused next.
                    self.sync_windows();
                    if let Some(g) = new_graph.or(outcome.graphs.first().copied()) {
                        self.focus(g);
                    }
                    self.logs.result(outcome.message.clone(), fit_lines(&outcome));
                    self.panels.reveal(PanelId::Results);
                    self.say(outcome.message);
                }
                FitDialogOutcome::DoneMulti(multi, new_graph) => {
                    self.fit = None;
                    let first = &multi.outcomes[0];
                    self.show_sheet(first.book, multi.summary_sheet.unwrap_or(first.param_sheet));
                    self.sync_windows();
                    if let Some(g) = new_graph.or(first.graphs.first().copied()) {
                        self.focus(g);
                    }
                    let mut lines = Vec::new();
                    for o in &multi.outcomes {
                        lines.push(o.message.clone());
                        lines.extend(fit_lines(o));
                    }
                    self.logs.result(multi.message.clone(), lines);
                    self.panels.reveal(PanelId::Results);
                    self.say(multi.message.clone());
                }
            }
        }
        if let Some(d) = &mut self.fit_more {
            match d.show(ctx, &mut self.doc) {
                FitMoreOutcome::Open => {}
                FitMoreOutcome::Closed => self.fit_more = None,
                FitMoreOutcome::Multiple(o) => {
                    self.fit_more = None;
                    self.show_sheet(o.book, o.param_sheet);
                    let mut lines = fit_report_lines(&o.report);
                    lines.extend(crate::dialogs::fit_residuals::result_lines(o.residuals.as_deref()));
                    self.logs.result(o.message.clone(), lines);
                    self.panels.reveal(PanelId::Results);
                    self.say(o.message);
                }
                FitMoreOutcome::Compare(o) => {
                    self.fit_more = None;
                    self.show_sheet(o.book, o.sheet);
                    let mut lines = o.comparison.warnings.clone();
                    lines.splice(0..0, o.reports.iter().flat_map(fit_report_lines));
                    self.logs.result(o.message.clone(), lines);
                    self.panels.reveal(PanelId::Results);
                    self.say(o.message);
                }
                FitMoreOutcome::CompareDatasets(o) => {
                    self.fit_more = None;
                    self.show_sheet(o.book, o.sheet);
                    let mut lines = o.comparison.warnings.clone();
                    lines.splice(0..0, o.reports.iter().flat_map(fit_report_lines));
                    self.logs.result(o.message.clone(), lines);
                    self.panels.reveal(PanelId::Results);
                    self.say(o.message);
                }
                FitMoreOutcome::Implicit(o) => {
                    self.fit_more = None;
                    self.show_sheet(o.book, o.param_sheet);
                    self.logs.result(o.message.clone(), fit_report_lines(&o.report));
                    self.panels.reveal(PanelId::Results);
                    self.say(o.message);
                }
                FitMoreOutcome::BestSubset(o) => {
                    self.fit_more = None;
                    self.show_sheet(o.book, o.sheet);
                    self.logs.result(o.message.clone(), Vec::new());
                    self.panels.reveal(PanelId::Results);
                    self.say(o.message);
                }
                FitMoreOutcome::Rank(o) => {
                    self.fit_more = None;
                    self.show_sheet(o.book, o.sheet);
                    let lines = o.skipped.iter().map(|(f, e)| format!("Skipped {f}: {e}")).collect();
                    self.logs.result(o.message.clone(), lines);
                    self.panels.reveal(PanelId::Results);
                    self.say(o.message);
                }
            }
        }
        self.multi_peak_frame(ctx);
        self.subtract_pick_frame(ctx);
        self.cv_pick_frame(ctx);
        self.find_files_frame(ctx);
        self.column_across_frame(ctx);
        self.gadget_prefs_frame(ctx);
        self.gadget_find_frame(ctx);
        self.rise_prefs_frame(ctx);
        self.range_pick_frame(ctx);
        self.anchor_pick_frame(ctx);
        if let Some(d) = &mut self.pivot {
            let book = d.book;
            match d.show(ctx, &mut self.doc) {
                ReshapeOutcome::Open => {}
                ReshapeOutcome::Closed => self.pivot = None,
                ReshapeOutcome::Done(sheet) => {
                    self.pivot = None;
                    self.show_sheet(book, sheet);
                }
            }
        }
        if let Some(d) = &mut self.reshape {
            let book = d.book;
            match d.show(ctx, &mut self.doc) {
                ReshapeOutcome::Open => {}
                ReshapeOutcome::Closed => self.reshape = None,
                ReshapeOutcome::Done(sheet) => {
                    self.reshape = None;
                    self.show_sheet(book, sheet);
                }
            }
        }
        if let Some(d) = &mut self.append {
            match d.show(ctx, &mut self.doc) {
                AppendOutcome::Open => {}
                AppendOutcome::Closed => self.append = None,
                AppendOutcome::Done { book, sheet, notes } => {
                    self.append = None;
                    let made = self.doc.project().workbook(book).and_then(|b| b.sheets.get(sheet));
                    let summary = made.map_or_else(String::new, |s| {
                        format!("Appended into {}: {} rows, {} columns", s.name, s.row_count(), s.columns.len())
                    });
                    let text = std::iter::once(summary).chain(notes).filter(|t| !t.is_empty()).collect::<Vec<_>>();
                    self.say(text.join(" "));
                    self.show_sheet(book, sheet);
                }
            }
        }
        if let Some(d) = &mut self.cond_manager {
            match d.show(ctx, &mut self.doc) {
                ManagerOutcome::Open => {}
                ManagerOutcome::Closed => self.cond_manager = None,
                ManagerOutcome::EditRule { sheet, index } => {
                    let book = d.book;
                    self.cond_format = CondFormatDialog::edit(&self.doc, book, sheet, index);
                }
            }
        }
        if let Some(d) = &mut self.cond_format
            && !d.show(ctx, &mut self.doc)
        {
            self.cond_format = None;
        }
        if let Some(d) = &mut self.cell_note
            && !d.show(ctx, &mut self.doc)
        {
            self.cell_note = None;
        }
        if let Some(d) = &mut self.cell_format
            && !d.show(ctx, &mut self.doc)
        {
            self.cell_format = None;
        }
        if let Some(d) = &mut self.worksheet_fonts
            && !d.show(ctx, &mut self.doc)
        {
            self.worksheet_fonts = None;
        }
        if let Some(d) = &mut self.worksheet_color {
            let (open, request) = d.show(ctx);
            if !open {
                self.worksheet_color = None;
            }
            if let Some(request) = request {
                self.apply(Action::FormatText(request), ctx);
            }
        }
        if let Some(d) = &mut self.row_filter
            && !d.show(ctx, &mut self.doc)
        {
            self.row_filter = None;
        }
        if let Some(d) = &mut self.mask_condition
            && !d.show(ctx, &mut self.doc)
        {
            self.mask_condition = None;
        }
        if let Some(d) = &mut self.filter {
            match d.show(ctx, &mut self.doc) {
                FilterOutcome::Open => {}
                FilterOutcome::Closed => self.filter = None,
                FilterOutcome::Done(kept, sheet) => {
                    let book = d.book;
                    self.filter = None;
                    self.show_sheet(book, sheet);
                    self.say(format!("Filter rows: {kept} row(s) kept"));
                }
            }
        }
        if let Some(d) = &mut self.export {
            let outcome = d.show(ctx, &self.doc);
            let written = d.take_written();
            self.record_exports(ExportKind::Graph, written);
            match outcome {
                ExportOutcome::Open => {}
                ExportOutcome::Closed => self.export = None,
                ExportOutcome::Saved(path) => {
                    self.say(format!("Wrote {}", path.display()));
                    self.export = None;
                }
                ExportOutcome::SavedWithNotes(path, _) => {
                    self.say(format!("Wrote {}", path.display()));
                    self.export = None;
                }
                ExportOutcome::Applied(text) => self.say(text),
                ExportOutcome::Failed(e) => self.message = Some(("Could not export the graph".to_string(), e)),
            }
        }
        if let Some(d) = &mut self.page_setup {
            match d.show(ctx) {
                PageSetupOutcome::Open => {}
                PageSetupOutcome::Closed => self.page_setup = None,
                PageSetupOutcome::Apply(setup) => {
                    self.page_setup = None;
                    if setup != self.doc.project().page_setup {
                        self.doc.apply("Page Setup", |p| p.page_setup = setup);
                    }
                }
            }
        }
        if let Some(d) = &mut self.print_preview {
            let graph = d.graph;
            match d.show(ctx, &self.doc) {
                PreviewOutcome::Open => {}
                PreviewOutcome::Closed => self.print_preview = None,
                PreviewOutcome::Print => {
                    self.print_preview = None;
                    self.print_graph(graph);
                }
                PreviewOutcome::Setup => {
                    let project = self.doc.project();
                    let kind = if project.workbook(graph).is_some() {
                        SetupKind::Sheet
                    } else if project.layout(graph).is_some() {
                        SetupKind::Layout
                    } else {
                        SetupKind::Graph
                    };
                    self.page_setup = Some(PageSetupDialog::new(project.page_setup, kind));
                }
            }
        }
        if let Some(d) = &mut self.export_sheet {
            let book = d.book;
            match d.show(ctx, &self.doc) {
                ExportOutcome::Open => {}
                ExportOutcome::Closed => self.export_sheet = None,
                ExportOutcome::Saved(path) => {
                    self.record_exports(ExportKind::Sheet, vec![(book, path.clone())]);
                    self.say(format!("Wrote {}", path.display()));
                    self.export_sheet = None;
                }
                ExportOutcome::SavedWithNotes(path, _) => {
                    self.record_exports(ExportKind::Sheet, vec![(book, path.clone())]);
                    self.say(format!("Wrote {}", path.display()));
                    self.export_sheet = None;
                }
                ExportOutcome::Applied(_) => {}
                ExportOutcome::Failed(e) => self.message = Some(("Could not export the worksheet".to_string(), e)),
            }
        }
        if let Some(dialog) = &mut self.export_sheet_image {
            match dialog.show(ctx, &self.doc) {
                ExportOutcome::Open | ExportOutcome::Applied(_) => {}
                ExportOutcome::Closed => self.export_sheet_image = None,
                ExportOutcome::Saved(path) => {
                    self.export_sheet_image = None;
                    self.say(format!("Exported the sheet to {}", path.display()));
                }
                ExportOutcome::SavedWithNotes(path, notes) => {
                    self.export_sheet_image = None;
                    let folder = path.parent().map(|d| d.display().to_string()).unwrap_or_default();
                    self.say(format!("Exported {} to {folder}", notes.join(", ")));
                }
                ExportOutcome::Failed(error) => self.message = Some(("Could not export the sheet".into(), error)),
            }
        }
        if let Some(d) = &mut self.export_excel {
            let book = d.book;
            match d.show(ctx, &self.doc) {
                ExportOutcome::Open | ExportOutcome::Applied(_) => {}
                ExportOutcome::Closed => self.export_excel = None,
                ExportOutcome::Saved(path) => {
                    self.record_exports(ExportKind::Excel, vec![(book, path.clone())]);
                    self.say(format!("Wrote {}", path.display()));
                    self.export_excel = None;
                }
                ExportOutcome::SavedWithNotes(path, notes) => {
                    self.record_exports(ExportKind::Excel, vec![(book, path.clone())]);
                    self.say(format!("Wrote {}", path.display()));
                    self.export_excel = None;
                    for note in &notes {
                        self.logs.warn(format!("Excel export: {note}"));
                    }
                    if !notes.is_empty() {
                        self.message = Some(("Export notes".to_string(), notes.join("\n\n")));
                    }
                }
                ExportOutcome::Failed(e) => self.message = Some(("Could not export to Excel".to_string(), e)),
            }
        }
        if let Some(d) = &mut self.acceptance {
            use crate::dialogs::acceptance::AcceptanceOutcome;
            match d.show(ctx, &mut self.doc) {
                AcceptanceOutcome::Open => {}
                AcceptanceOutcome::Closed => self.acceptance = None,
                AcceptanceOutcome::Done(report) => {
                    self.acceptance = None;
                    if let Some(sheet) = report.new_sheet {
                        self.show_sheet(report.book, sheet);
                    }
                    self.logs.result(report.message.clone(), report.notes.clone());
                    self.panels.reveal(PanelId::Results);
                    self.say(report.message);
                }
            }
        }
        if let Some(d) = &mut self.estimation_size {
            use crate::dialogs::estimation_size::EstimationSizeOutcome;
            match d.show(ctx, &mut self.doc) {
                EstimationSizeOutcome::Open => {}
                EstimationSizeOutcome::Closed => self.estimation_size = None,
                EstimationSizeOutcome::Done(report) => {
                    self.estimation_size = None;
                    if let Some(sheet) = report.new_sheet {
                        self.show_sheet(report.book, sheet);
                    }
                    self.logs.result(report.message.clone(), report.notes.clone());
                    self.panels.reveal(PanelId::Results);
                    self.say(report.message);
                }
            }
        }
        if let Some(d) = &mut self.power {
            match d.show(ctx, &mut self.doc) {
                PowerOutcome::Open => {}
                PowerOutcome::Closed => self.power = None,
                PowerOutcome::Done(report) => {
                    self.power = None;
                    if let Some(sheet) = report.new_sheet {
                        self.show_sheet(report.book, sheet);
                    }
                    self.logs.result(report.message.clone(), report.notes.clone());
                    self.panels.reveal(PanelId::Results);
                    self.say(report.message);
                }
            }
        }
        if let Some(d) = &mut self.go_to {
            let book = d.book;
            let outcome = d.show(ctx, self.doc.project());
            match outcome {
                GoToOutcome::Open => {}
                GoToOutcome::Closed => self.go_to = None,
                GoToOutcome::Go { column, row, extend } => {
                    if let (Some(sheet), Some(state)) = (
                        self.doc.project().workbook(book).and_then(|b| b.sheets.get(b.active_sheet)),
                        self.books.get_mut(&book),
                    ) {
                        state.go_to_selection(sheet, column, row, extend);
                    }
                    self.go_to = None;
                }
            }
        }
        self.show_select_columns(ctx);
        self.show_template_windows(ctx);
        self.show_batch(ctx);
        self.show_graph_sheet_picker(ctx);
        self.show_send_ppt(ctx);
        self.show_name_cell(ctx);
        self.show_insert_variable(ctx);
        self.show_name_manager(ctx);
        self.show_cell_sparkline_picker(ctx);
        self.show_batch_peaks(ctx);
        self.show_fill_pattern(ctx);
        self.show_sampling(ctx);
        self.show_copy_columns(ctx);
        self.show_sheet_navigate(ctx);
        self.show_find_project(ctx);
        self.show_batch_plot(ctx);
        self.show_graph_maker(ctx);
        self.show_qc_chart(ctx);
        self.show_grouped_hist(ctx);
        self.show_run_chart(ctx);
        self.show_pareto_bin(ctx);
        self.show_function_graph(ctx);
        self.show_graph_slicer(ctx);
        self.show_browser_graph(ctx);
        self.show_flash_fill(ctx);
        self.show_project_browser(ctx);
        self.show_op_params(ctx);
        self.show_data_set(ctx);
        self.show_pdf_pages(ctx);
        self.show_data_connector(ctx);
        self.show_flash_hint(ctx);
        self.show_auto_refresh(ctx);
        let now = ctx.input(|i| i.time);
        if let Some(wait) = self.run_auto_refresh(now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait.max(0.5)));
        }
        self.show_audit_log(ctx);
        self.show_fit_builder(ctx);
        self.show_sample_projects(ctx);
        self.show_scatter_matrix(ctx);
        self.show_kde2d(ctx);
        self.show_wind_rose(ctx);
        self.show_folder_props(ctx);
        self.show_graph_themes(ctx);
        if let Some(o) = &mut self.fit_organizer
            && !o.show(ctx)
        {
            self.fit_organizer = None;
        }
        // The customization window is above Filter Manager and takes its keys first.
        self.show_import_menu(ctx);
        if let Some(manager) = &mut self.filter_manager {
            match manager.show(ctx, &self.drop_import_settings, self.import_menu_dialog.is_some()) {
                FilterManagerOutcome::Open => {}
                FilterManagerOutcome::CustomizeMenu => {
                    self.import_menu_dialog = Some(ImportMenuDialog::new(self.import_menu.clone()));
                }
                FilterManagerOutcome::Close => self.filter_manager = None,
                FilterManagerOutcome::Apply(settings) => {
                    let saved = self.startup.import_filters_path.as_deref().map_or(Ok(()), |path| settings.save(path));
                    match saved {
                        Ok(()) => self.drop_import_settings = settings,
                        Err(error) => self.warn(format!("Could not save the import filters: {error}")),
                    }
                }
            }
        }
        if let Some(d) = &mut self.system_templates {
            use crate::dialogs::system_templates::SystemTemplatesOutcome;
            match d.show(ctx) {
                SystemTemplatesOutcome::Open => {}
                SystemTemplatesOutcome::Closed => self.system_templates = None,
                SystemTemplatesOutcome::Plot(template) => {
                    let (book, columns) = (d.book, d.columns.clone());
                    self.system_templates = None;
                    self.apply(Action::PlotColumns { book, columns, template }, ctx);
                }
            }
        }
        if self.panels.explorer.folder != self.last_folder {
            self.last_folder = self.panels.explorer.folder.clone();
            self.follow_folder();
        }
        if let Some(d) = &mut self.find {
            let book = d.book;
            match d.show(ctx) {
                FindOutcome::Open => {}
                FindOutcome::Closed => self.find = None,
                FindOutcome::Next => {
                    if let (Some(sheet), Some(state)) = (
                        self.doc.project().workbook(book).and_then(|b| b.sheets.get(b.active_sheet)),
                        self.books.get_mut(&book),
                    ) && let Some((column, row)) = d.search(sheet, state.active_cell())
                    {
                        state.go_to(sheet, column, row);
                    }
                }
                outcome @ (FindOutcome::Replace | FindOutcome::ReplaceAll) => {
                    let project = self.doc.project();
                    if let Some(sheet) = project.workbook(book).and_then(|b| b.sheets.get(b.active_sheet)) {
                        let cursor = self.books.get(&book).and_then(|s| s.active_cell());
                        let edits: Vec<(usize, usize, String)> = match outcome {
                            FindOutcome::ReplaceAll => d.replace_all(sheet),
                            _ => cursor
                                .and_then(|(c, r)| d.replaced(sheet, (c, r)).map(|t| (c, r, t)))
                                .into_iter()
                                .collect(),
                        };
                        // Columns kept up to date by a formula are left alone, as when typing.
                        let (edits, locked): (Vec<_>, Vec<_>) =
                            edits.into_iter().partition(|(c, _, _)| !sheet.columns[*c].is_locked());
                        let edits: Vec<(argos_core::ColumnId, usize, String)> =
                            edits.into_iter().map(|(c, r, t)| (sheet.columns[c].id, r, t)).collect();
                        if !edits.is_empty() {
                            let label = if edits.len() == 1 { "Replace" } else { "Replace all" };
                            self.doc.apply(label, |p| p.set_cell_texts(&edits));
                        }
                        if !locked.is_empty() {
                            self.warn(format!(
                                "{} cell(s) in columns calculated from a formula were left alone",
                                locked.len()
                            ));
                        }
                    }
                    if matches!(outcome, FindOutcome::Replace)
                        && let Some(d) = &mut self.find
                        && let (Some(sheet), Some(state)) = (
                            self.doc.project().workbook(book).and_then(|b| b.sheets.get(b.active_sheet)),
                            self.books.get_mut(&book),
                        )
                        && let Some((column, row)) = d.search(sheet, state.active_cell())
                    {
                        state.go_to(sheet, column, row);
                    }
                }
            }
        }
        if let Some(d) = &mut self.sort {
            match d.show(ctx, self.doc.project()) {
                SortOutcome::Open => {}
                SortOutcome::Closed => self.sort = None,
                SortOutcome::Nested { book, columns, keys, rows } => {
                    let sheet =
                        self.doc.project().workbook(book).map(|b| b.active_sheet.min(b.sheets.len().saturating_sub(1)));
                    if let Some(sheet) = sheet {
                        match self.doc.edit("Sort (nested)", |p| {
                            p.sort_nested_in_rows(book, sheet, &keys, &columns, rows.unwrap_or(0..usize::MAX))
                        }) {
                            Ok(()) => self.say(format!("Sorted by {} column(s)", keys.len())),
                            Err(e) => self.message = Some(("Could not sort".to_string(), e.to_string())),
                        }
                    }
                    self.sort = None;
                }
                SortOutcome::ByLabel { book, label, descending } => {
                    let mut moved = false;
                    self.doc.apply("Sort columns by label", |p| {
                        if let Some(b) = p.workbook_mut(book) {
                            moved = b.sheet_mut().sort_columns_by_label(label, descending);
                        }
                    });
                    if !moved {
                        self.say("The columns are already in that order");
                    }
                    self.sort = None;
                }
            }
        }
        let renaming_graph = self.rename.as_ref().is_some_and(|d| self.doc.project().graph(d.window).is_some());
        let mut go: Option<WindowId> = None;
        if let Some(d) = &mut self.rename {
            let mut open = true;
            let mut done = false;
            let (title, label) =
                if d.folder.is_some() { ("Rename folder", "Name") } else { ("Rename window", "Title") };
            egui::Window::new(title).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(&mut d.long_name).desired_width(260.0));
                });
                if d.folder.is_none() {
                    ui.horizontal(|ui| {
                        ui.label("Short Name");
                        ui.add(egui::TextEdit::singleline(&mut d.short_name).desired_width(200.0));
                    });
                    ui.weak(if renaming_graph {
                        "Letters, digits, _ and -, at most 24 characters (as in Origin)."
                    } else {
                        "Letters and digits, at most 13 characters (as in Origin)."
                    });
                    // T249: Origin's Window Properties have Comments.
                    ui.label("Comments");
                    ui.add(egui::TextEdit::multiline(&mut d.comments).desired_width(320.0).desired_rows(3));
                    // Dependents (T220): what uses this window, and the books a graph plots. Each name is a
                    // link that goes to that window; the caption keeps its plain accessible text.
                    let project = self.doc.project();
                    let linked = |ids: Vec<WindowId>| -> Vec<(WindowId, String)> {
                        ids.into_iter().filter_map(|w| project.window(w).map(|x| (w, x.name().to_string()))).collect()
                    };
                    let caption = if project.workbook(d.window).is_some() {
                        Some(("Dependents:", linked(project.dependents(d.window))))
                    } else if project.graph(d.window).is_some() {
                        Some(("Plots data of:", linked(project.plotted_books(d.window))))
                    } else {
                        None
                    };
                    if let Some((head, names)) = caption {
                        ui.horizontal_wrapped(|ui| {
                            if names.is_empty() {
                                ui.label(format!("{head} none"));
                            } else {
                                let full: Vec<&str> = names.iter().map(|(_, n)| n.as_str()).collect();
                                let text = format!("{head} {}", full.join(", "));
                                let label = ui.label(head);
                                label.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &text));
                                for (w, n) in &names {
                                    if ui.link(n).on_hover_text("Go to this window").clicked() {
                                        go = Some(*w);
                                    }
                                }
                            }
                        });
                    }
                    if let Some(e) = &d.error {
                        ui.colored_label(ui.visuals().error_fg_color, e);
                    }
                }
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        let (id, name) = (d.window, d.long_name.clone());
                        let short = d.short_name.clone();
                        let comments = d.comments.clone();
                        if let Some(path) = d.folder.clone() {
                            let name = name.trim().to_string();
                            if !name.is_empty() {
                                self.doc.apply("Rename folder", move |p| {
                                    if let Some(f) = explorer::folder_at_mut(&mut p.root, &path) {
                                        f.name = name;
                                    }
                                });
                            }
                            done = true;
                        } else {
                            // The short name first: a name another window has keeps the window open.
                            let result = self.doc.edit("Rename window", move |p| {
                                let current = p.window(id).map(|w| w.name().to_string()).unwrap_or_default();
                                if short.trim() != current {
                                    p.rename_window(id, &short)?;
                                }
                                if let Some(b) = p.workbook_mut(id) {
                                    b.long_name = name;
                                } else if let Some(g) = p.graph_mut(id) {
                                    g.long_name = name;
                                } else if let Some(n) = p.notes_mut(id) {
                                    n.long_name = name;
                                }
                                p.set_window_comments(id, &comments);
                                Ok::<(), String>(())
                            });
                            match result {
                                Ok(()) => done = true,
                                Err(e) => d.error = Some(e),
                            }
                        }
                    }
                    if ui.push_button("Cancel").clicked() {
                        done = true;
                    }
                });
            });
            if done || !open {
                self.rename = None;
            }
        }
        // T220: a Dependents or Plots link activates that window; the Properties window stays open.
        if let Some(id) = go {
            self.focus(id);
        }
        // T309: Add User Parameter Row asks the name of the new row.
        if let Some((book, sheet, name, renaming)) = &mut self.param_row {
            let (book, sheet, renaming) = (*book, *sheet, renaming.clone());
            let (mut open, mut close, mut add) = (true, false, None);
            let title = if renaming.is_some() { "Rename Parameter Row" } else { "Add User Parameter Row" };
            egui::Window::new(title).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let label = ui.label("Name of the row");
                    ui.add(egui::TextEdit::singleline(name).desired_width(160.0)).labelled_by(label.id);
                });
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        add = Some(name.clone());
                    }
                    if ui.push_button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
            if let Some(name) = add {
                let mut problem = None;
                let label = if renaming.is_some() { "Rename parameter row" } else { "Add parameter row" };
                self.doc.apply(label, |p| {
                    if let Some(ws) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet)) {
                        let done = match &renaming {
                            Some(old) => ws.rename_parameter_row(old, &name),
                            None => ws.add_parameter_row(&name),
                        };
                        if let Err(e) = done {
                            problem = Some(e);
                        }
                    }
                });
                match problem {
                    // The window stays open so that the name can be corrected.
                    Some(e) => {
                        self.logs.warn(&e);
                        self.status = e;
                    }
                    None => close = true,
                }
            }
            if close || !open {
                self.param_row = None;
            }
        }
        // T305: Origin's Add New Columns window, how many columns to add.
        if let Some((book, count)) = &mut self.add_columns {
            let (book, mut open, mut add) = (*book, true, None);
            let mut close = false;
            egui::Window::new("Add New Columns").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let label = ui.label("Number of columns to add");
                    ui.add(egui::DragValue::new(count).range(1..=MAX_ADDED_COLUMNS)).labelled_by(label.id);
                });
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        add = Some(*count);
                        close = true;
                    }
                    if ui.push_button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
            if close || !open {
                self.add_columns = None;
            }
            if let Some(n) = add {
                self.add_columns(book, n);
            }
        }
        if let Some(d) = &mut self.sheet_name {
            let mut open = true;
            let mut done = false;
            egui::Window::new("Name and Comments").open(&mut open).collapsible(false).resizable(false).show(
                ctx,
                |ui| {
                    egui::Grid::new("sheet_name_grid").num_columns(2).show(ui, |ui| {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(200.0));
                        ui.end_row();
                        ui.label("Long Name");
                        ui.add(egui::TextEdit::singleline(&mut d.long_name).desired_width(200.0));
                        ui.end_row();
                        let label = ui.label("Comments");
                        ui.add(egui::TextEdit::multiline(&mut d.comments).desired_width(200.0).desired_rows(4))
                            .labelled_by(label.id);
                        ui.end_row();
                    });
                    ui.horizontal(|ui| {
                        if ui.push_button("OK").clicked() {
                            let (book, sheet, name, long) =
                                (d.book, d.sheet, d.name.clone(), d.long_name.trim().to_string());
                            let name = name.trim().to_string();
                            let taken = self.doc.project().workbook(book).is_none_or(|b| {
                                b.sheets
                                    .iter()
                                    .enumerate()
                                    .any(|(i, s)| i != sheet && s.name.eq_ignore_ascii_case(&name))
                            });
                            if name.is_empty() || taken {
                                // Not `self.warn`: the window's own state is borrowed here.
                                let text = "A sheet needs a name that no other sheet of the workbook has";
                                self.logs.warn(text);
                                self.status = text.to_string();
                            } else {
                                let label = self
                                    .doc
                                    .project()
                                    .workbook(book)
                                    .and_then(|b| b.sheets.get(sheet))
                                    .filter(|s| s.name == name && s.long_name == long)
                                    .map_or("Rename sheet", |_| "Edit sheet comments");
                                let comments = d.comments.clone();
                                self.doc.apply(label, |p| {
                                    // T629: the book's cell formulas that name the sheet follow the new name.
                                    let old =
                                        p.workbook(book).and_then(|b| b.sheets.get(sheet)).map(|s| s.name.clone());
                                    if let Some(old) = old {
                                        p.rename_sheet_references(book, &old, &name);
                                    }
                                    if let Some(s) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet)) {
                                        s.name = name;
                                        s.long_name = long;
                                        s.comments = comments;
                                    }
                                });
                            }
                            done = true;
                        }
                        if ui.push_button("Cancel").clicked() {
                            done = true;
                        }
                    });
                },
            );
            if done || !open {
                self.sheet_name = None;
            }
        }
        if let Some(warning) = self.toolbars.show_dialog(ctx) {
            self.warn(warning);
        }
        let polled = self.update_run.as_ref().map(|(from_menu, rx)| (*from_menu, rx.try_recv()));
        match polled {
            None => {}
            Some((from_menu, Err(std::sync::mpsc::TryRecvError::Empty))) => {
                if from_menu {
                    egui::Window::new("Check for Updates")
                        .collapsible(false)
                        .resizable(false)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Checking for updates. A new version is downloaded and checked, which can take a few minutes.");
                            });
                        });
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
            Some((from_menu, result)) => {
                let outcome =
                    result.unwrap_or_else(|_| crate::updater::Outcome::Failed("The update stopped by itself.".into()));
                self.update_run = None;
                // The check at start speaks only when it has changed the program.
                if from_menu || outcome.is_news() {
                    let (title, text) = outcome.message();
                    self.message = Some((title.to_string(), text));
                }
            }
        }
        if self.about {
            egui::Window::new(format!("About {APP_NAME}"))
                .open(&mut self.about)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(RichText::new(format!("{APP_NAME} {}", env!("CARGO_PKG_VERSION"))).strong());
                    ui.label("Data analysis and graphing for lab data.");
                    ui.label("Reads CH Instruments text files and delimited text; exports PNG, SVG and PDF.");
                    if ui.push_button("Licences").clicked() {
                        self.licences = true;
                    }
                });
        }
        if self.licences {
            crate::licences::show(ctx, &mut self.licences);
        }
        if let Some((title, text)) = &self.message {
            let mut close = false;
            egui::Modal::new(egui::Id::new("message")).show(ctx, |ui| {
                ui.set_max_width(520.0);
                ui.label(RichText::new(title).strong());
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    ui.label(text);
                });
                ui.add_space(8.0);
                if ui.push_button("OK").clicked() {
                    close = true;
                }
            });
            if close {
                self.message = None;
            }
        }
        if let Some(d) = &mut self.table_editor {
            use crate::dialogs::table_editor::TableOutcome;
            match d.show(ctx) {
                TableOutcome::Open => {}
                TableOutcome::Closed => self.table_editor = None,
                TableOutcome::Apply { target: TableTarget::Layout { layout, index, at }, cells, opened } => {
                    self.table_editor = None;
                    self.set_layout_table(layout, index, at, &cells, &opened);
                }
                TableOutcome::Apply { target: TableTarget::Graph { graph, layer, label }, cells, .. } => {
                    self.table_editor = None;
                    let what = if label.is_some() { "Edit table" } else { "New table" };
                    let done = self.doc.edit(what, |p| {
                        let l = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)).ok_or("the layer is gone")?;
                        match label.and_then(|k| l.labels.get_mut(k)) {
                            Some(t) => t.text = argos_core::graph::table_text(&cells),
                            None => {
                                let font = l.new_label_font();
                                l.labels.push(argos_core::graph::TextLabel::table(&cells, 0.1, 0.1, font));
                            }
                        }
                        Ok::<_, &str>(())
                    });
                    if let Err(e) = done {
                        self.warn(e.to_string());
                    }
                }
            }
        }
        if let Some(d) = &mut self.options {
            use crate::dialogs::options::OptionsOutcome;
            match d.show(ctx) {
                OptionsOutcome::Open => {}
                OptionsOutcome::Cancelled => self.options = None,
                OptionsOutcome::Done(settings, update_check) => {
                    self.options = None;
                    self.apply_autosave_settings(settings);
                    if let Some(on) = update_check {
                        self.set_update_check_at_start(on);
                    }
                }
            }
        }
        if let Some(d) = &mut self.autosave_dialog {
            match d.show(ctx) {
                AutosaveOutcome::Open => {}
                AutosaveOutcome::Cancelled => self.autosave_dialog = None,
                AutosaveOutcome::Done(settings) => {
                    self.autosave_dialog = None;
                    self.apply_autosave_settings(settings);
                }
            }
        }
        // The offer waits while the question about unsaved changes is open.
        if self.pending.is_none()
            && let Some(offer) = &self.recovery_offer
        {
            match offer.show(ctx, std::time::SystemTime::now()) {
                RecoveryChoice::Open => {}
                RecoveryChoice::Later => {
                    self.recovery_offer = None;
                    self.say("The recovered project is kept for the next start");
                }
                RecoveryChoice::Discard => self.discard_newest(),
                RecoveryChoice::Recover => {
                    if self.doc.dirty {
                        self.pending = Some(Pending::Recover);
                    } else {
                        self.recover_newest();
                    }
                }
            }
        }
        if let Some(pending) = self.pending {
            let mut answer = None;
            egui::Modal::new(egui::Id::new("unsaved")).show(ctx, |ui| {
                ui.label(RichText::new("The project has unsaved changes.").strong());
                ui.label("Save them first?");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.push_button("Save").clicked() {
                        answer = Some(0);
                    }
                    if ui.push_button("Don't save").clicked() {
                        answer = Some(1);
                    }
                    if ui.push_button("Cancel").clicked() {
                        answer = Some(2);
                    }
                });
            });
            match answer {
                Some(0) => {
                    self.pending = None;
                    if self.save(false) {
                        self.do_pending(pending, ctx);
                    }
                }
                Some(1) => {
                    self.pending = None;
                    self.keep_unsaved_copy(pending);
                    self.do_pending(pending, ctx);
                }
                Some(_) => {
                    self.pending = None;
                    self.pending_windows.clear();
                }
                None => {}
            }
        }
    }

    // ----- checking the interface without a person ------------------------

    /// Opens the things named by `--show` on the command line.
    fn run_startup_show(&mut self, ctx: &egui::Context) {
        let shows = self.startup.show.clone();
        for what in shows {
            let (name, arg) = what.split_once(':').unwrap_or((what.as_str(), ""));
            let project = self.doc.project();
            let first_graph = project.graphs().next().map(|g| g.id);
            let first_column = project.workbooks().next().and_then(|b| b.sheet().columns.first()).map(|c| c.id);
            let named = project.window_by_name(arg).map(Window::id);
            match name {
                "menu" => self.open_menu = Some(arg.to_string()),
                // The Window Switcher, held open (as from the menu).
                "switcher" => self.open_switcher(ctx, false, true),
                // panel:explorer (slid out), panel:explorer-docked, panel:explorer-hidden; the
                // names are explorer, objects, messages and results.
                "panel" => {
                    let (panel, mode) = arg.split_once('-').unwrap_or((arg, ""));
                    if let Some(id) = PanelId::from_name(panel) {
                        match mode {
                            "docked" => self.panels.set_pinned(id, true),
                            "hidden" => self.panels.hide(id),
                            _ => self.panels.open(id),
                        }
                    }
                }
                "select-column" | "column-menu" => {
                    let book = project.workbooks().next();
                    let found = book.and_then(|b| b.sheet().column_by_name(arg).map(|c| (b.id, c.id)));
                    if let Some((book, column)) = found {
                        let state = self.books.entry(book).or_default();
                        state.selected = vec![column];
                        state.sel = Sel::Columns;
                        if name == "column-menu" {
                            state.open_header_menu = Some(arg.to_string());
                        }
                        self.focus(book);
                    }
                }
                // hide-plot:N hides the N-th plot (from 1) of the first graph's first layer.
                "hide-plot" => {
                    if let (Some(graph), Ok(n)) = (first_graph, arg.parse::<usize>()) {
                        self.doc
                            .apply("Hide plot", |p| objects::set_plot_visible(p, graph, 0, n.saturating_sub(1), false));
                    }
                }
                "zoom" => {
                    // the first graph's window zoomed by the factor, its view scrolled to the page's centre
                    if let (Some(graph), Ok(f)) = (first_graph, arg.parse::<f32>()) {
                        let page = self.doc.project().graph(graph).map(|g| (g.page.width_pt, g.page.height_pt));
                        let factor = f.clamp(1.0, 32.0);
                        let (w, h) = page.unwrap_or((0.0, 0.0));
                        // the view shows 1/factor of the page; this top left centres it
                        let k = (1.0 - 1.0 / factor) / 2.0;
                        let scroll = egui::vec2(w as f32 * k, h as f32 * k);
                        self.graphs.entry(graph).or_default().zoom = crate::graph_zoom::Zoom { factor, scroll };
                    }
                }
                // kde2d:B opens the window of the 2D kernel density of the first workbook's column B.
                "kde2d" => {
                    let book = project.workbooks().next();
                    if let Some(c) = book.and_then(|b| b.sheet().column_by_name(arg)) {
                        self.kde2d = crate::dialogs::kde2d::Kde2dDialog::new(project, &[c.id]).ok();
                    }
                }
                // windrose:B opens the window of Wind Rose - Raw Data of the first workbook's speed column B.
                "windrose" => {
                    let book = project.workbooks().next();
                    if let Some(c) = book.and_then(|b| b.sheet().column_by_name(arg)) {
                        self.wind_rose = crate::dialogs::wind_rose::WindRoseDialog::new(project, &[c.id]).ok();
                    }
                }
                "special-filter" => {
                    let first_matrix = project.matrix_books().next().map(|m| m.id);
                    if let Some(id) = first_matrix {
                        self.matrix_cmd(id, crate::menus::MatrixCmd::SpecialFilter);
                    }
                }
                // matrix-replace, matrix-interpolate or matrix-export open those windows on the first matrix (T835).
                "matrix-replace" | "matrix-interpolate" | "matrix-export" => {
                    use crate::menus::MatrixCmd;
                    let cmd = match name {
                        "matrix-replace" => MatrixCmd::Replace,
                        "matrix-interpolate" => MatrixCmd::Interpolate,
                        _ => MatrixCmd::ExportAscii,
                    };
                    let first_matrix = project.matrix_books().next().map(|m| m.id);
                    if let Some(id) = first_matrix {
                        self.matrix_cmd(id, cmd);
                    }
                }
                "expand-to-matrix" => {
                    use crate::dialogs::expand_to_matrix::ExpandToMatrixDialog;
                    self.expand_to_matrix =
                        project.workbooks().next().and_then(|b| ExpandToMatrixDialog::new(&self.doc, b.id, &[]));
                }
                "append-sheets" => {
                    self.append = project.workbooks().next().and_then(|b| AppendSheetsDialog::new(&self.doc, b.id));
                    // `append-sheets:row` opens the window already set to By Row (for a picture).
                    if arg == "row"
                        && let Some(d) = &mut self.append
                    {
                        d.choose_row();
                    }
                }
                "xyz-gridding" => {
                    use crate::dialogs::xyz_gridding::XyzGriddingDialog;
                    self.xyz_gridding =
                        project.workbooks().next().and_then(|b| XyzGriddingDialog::new(&self.doc, b.id, &[]));
                }
                "merge-graphs" if first_graph.is_some() => {
                    let active = self.active.filter(|&id| project.graph(id).is_some()).or(first_graph);
                    self.merge_graphs = Some(MergeGraphsDialog::new(project, &self.panels.explorer.folder, active));
                }
                "add-layer" => {
                    if let Some(graph) = first_graph {
                        self.add_layer_dialog = crate::dialogs::add_layer::AddLayerDialog::new(&self.doc, graph, 0);
                        self.focus(graph);
                    }
                }
                "layer-management" => {
                    if let Some(graph) = first_graph {
                        self.layer_management = crate::dialogs::layer_management::LayerManagementDialog::new(
                            self.doc.project(),
                            graph,
                            None,
                        );
                    }
                }
                "fit-page" => {
                    if let Some(graph) = first_graph {
                        self.fit_page = Some(crate::dialogs::fit_page::FitPageDialog::new(graph));
                    }
                }
                "autosave" => {
                    self.autosave_dialog =
                        Some(AutosaveDialog::new(self.autosave.settings, self.autosave.has_session()));
                }
                // Tools > Options; `options:locations` on its File Locations tab.
                "options" => {
                    self.apply(Action::Options, ctx);
                    if let Some(d) = self.options.as_mut().filter(|_| arg == "locations") {
                        d.tab = crate::dialogs::options::OptionsTab::FileLocations;
                    }
                }
                "focus" => {
                    if let Some(id) = named {
                        self.focus(id);
                    }
                }
                "reader" => {
                    if let Some(id) = first_graph {
                        let state = self.graphs.entry(id).or_default();
                        state.reader = true;
                        state.reader_point = Some(crate::reader::Point { layer: 0, plot: 0, row: 2 });
                    }
                }
                // data-tool:mask, data-tool:move or data-tool:remove turns that Data menu tool on in the
                // first graph; mask-points:1,2 masks those rows (from 1) of its first plot.
                "data-tool" => {
                    let tool = match arg {
                        "mask" => Some(DataTool::Mask),
                        "move" => Some(DataTool::Move),
                        "remove" => Some(DataTool::RemoveBad),
                        _ => None,
                    };
                    if let (Some(id), Some(tool)) = (first_graph, tool) {
                        self.graphs.entry(id).or_default().data_tool = Some(tool);
                        self.say(crate::data_tools::hint(tool));
                        self.focus(id);
                    }
                }
                "mask-points" => {
                    let y = first_graph
                        .and_then(|g| project.graph(g))
                        .and_then(|g| g.layers.first()?.plots.first())
                        .map(|p| p.y);
                    if let Some(y) = y {
                        let cells: Vec<_> = arg
                            .split(',')
                            .filter_map(|r| r.trim().parse::<usize>().ok())
                            .map(|r| argos_core::DataCell::new(y, r.saturating_sub(1)))
                            .collect();
                        self.data_edit(DataEdit::Mask { cells, masked: true });
                    }
                }
                // text:N opens label N; text:x/y/legend opens existing title/legend text.
                "text" => {
                    if let Some(id) = first_graph {
                        let object = match arg {
                            "x" | "y" => {
                                self.text_dialog = TextDialog::axis_title(&self.doc, id, 0, arg == "y");
                                Some(if arg == "y" {
                                    argos_plot::scene::ObjectKind::YTitle
                                } else {
                                    argos_plot::scene::ObjectKind::XTitle
                                })
                            }
                            "legend" => {
                                self.text_dialog = TextDialog::legend(&self.doc, id, 0);
                                Some(argos_plot::scene::ObjectKind::Legend)
                            }
                            _ => arg.parse::<usize>().ok().map(|n| {
                                let label = n.saturating_sub(1);
                                self.text_dialog = TextDialog::edit(&self.doc, id, 0, label);
                                argos_plot::scene::ObjectKind::Label(label)
                            }),
                        };
                        if let Some(object) = object {
                            self.graphs.entry(id).or_default().selected = Some((0, object));
                            self.focus(id);
                        }
                    }
                }
                // shape:N opens the properties window of the N-th drawn object (from 1) of the
                // first graph's first layer and selects it.
                "shape" => {
                    if let (Some(id), Ok(n)) = (first_graph, arg.parse::<usize>()) {
                        let shape = n.saturating_sub(1);
                        self.shape_dialog = ShapeDialog::edit(&self.doc, id, 0, shape);
                        self.graphs.entry(id).or_default().selected =
                            Some((0, argos_plot::scene::ObjectKind::Shape(shape)));
                        self.focus(id);
                    }
                }
                "integrate" => {
                    if let Some(id) = first_graph {
                        self.start_gadget(id, crate::gadget::GadgetKind::Integrate);
                    }
                }
                // rise-time opens the gadget with its settings window; rise-time:2 on
                // its second tab; rise-time:lines the gadget with every line.
                "rise-time" => {
                    if let Some(id) = first_graph {
                        self.start_gadget(id, crate::gadget::GadgetKind::RiseTime);
                        if arg == "lines"
                            && let Some(g) = self.graphs.get_mut(&id).and_then(|s| s.gadget.as_mut())
                        {
                            (g.rise.range_lines, g.rise.time_lines) = (true, true);
                            self.rise_prefs = None;
                        }
                        let tab = arg
                            .parse::<usize>()
                            .ok()
                            .and_then(|n| crate::gadget_rise::RiseTab::ALL.get(n.checked_sub(1)?));
                        if let (Some(tab), Some(p)) = (tab, &mut self.rise_prefs) {
                            p.tab = *tab;
                        }
                    }
                }
                "plot-setup" => {
                    if let Some(id) = first_graph {
                        self.plot_setup = Some(crate::dialogs::plot_setup::PlotSetupDialog::new(
                            id,
                            0,
                            1_000_000,
                            self.doc.project(),
                        ));
                        self.focus(id);
                    }
                }
                "layer-contents" => {
                    if let Some(id) = first_graph {
                        self.layer_contents =
                            Some(crate::dialogs::layer_contents::LayerContentsDialog::new(id, 0, 1_000_000));
                        self.focus(id);
                    }
                }
                "find" | "replace" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let Some(book) = book {
                        self.open_find(book, name == "replace");
                        self.focus(book);
                    }
                }
                "go-to" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let Some(book) = book {
                        self.open_go_to(book);
                        self.focus(book);
                    }
                }
                "select-columns" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let Some(book) = book {
                        self.focus(book);
                        self.select_columns = Some(crate::dialogs::select_columns::SelectColumnsDialog::new(book));
                    }
                }
                "insert-variables" => {
                    let book = project.workbooks().next();
                    if let Some((book, column)) = book.and_then(|b| Some((b.id, b.sheet().columns.get(1)?.id))) {
                        self.focus(book);
                        self.open_insert_variable(column, 1);
                    }
                }
                "stack-panels" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let Some(book) = book {
                        let columns = self.plot_y_columns(book, Vec::new(), Template::Line);
                        self.stack_panels = StackPanelsDialog::new(self.doc.project(), book, columns, None);
                        self.focus(book);
                    }
                }
                // simulate or simulate:FUNCTION opens Analysis > Fitting > Simulate Curve on the first workbook.
                "simulate" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    let mut d = SimulateDialog::new(self.doc.project(), book);
                    if !arg.is_empty() {
                        d.choose_function_named(arg);
                    }
                    self.simulate = Some(d);
                }
                // simulate-surface or simulate-surface:FUNCTION opens Analysis > Fitting > Simulate Surface.
                "simulate-surface" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    let mut d = SimulateSurfaceDialog::new(self.doc.project(), book);
                    if !arg.is_empty() {
                        d.choose_function_named(arg);
                    }
                    self.simulate_surface = Some(d);
                }
                "label-panels" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let Some(book) = book {
                        let columns = self.plot_y_columns(book, Vec::new(), Template::Line);
                        self.label_panels = LabelPanelsDialog::new(self.doc.project(), book, columns, None);
                        self.focus(book);
                    }
                }
                "error-bars" => {
                    if let Some(id) = first_graph {
                        self.add_error_bars(id, 0);
                        self.focus(id);
                    }
                }
                "graph-settings" => {
                    if let Some(id) = first_graph {
                        let tab = match arg {
                            "y" => PropsTab::YAxis,
                            "plots" => PropsTab::Plots,
                            "legend" => PropsTab::Legend,
                            "page" => PropsTab::Page,
                            _ => PropsTab::XAxis,
                        };
                        self.graph_props = Some(GraphPropsDialog::new(id, 0, tab, 1_000_000));
                        self.focus(id);
                    }
                }
                "column" => {
                    if let Some(c) = first_column {
                        self.column_props = ColumnPropsDialog::new(self.doc.project(), c);
                    }
                }
                "set-values" => {
                    if let Some(c) = first_column {
                        self.set_values = SetValuesDialog::new(self.doc.project(), c);
                    }
                }
                // set-values-multiple or set-values-multiple:B,C,D opens Set Multiple Columns Values
                // on those columns of the first workbook (every column but the first by default).
                "set-values-multiple" => {
                    if let Some(book) = project.workbooks().next() {
                        let sheet = book.sheet();
                        let columns: Vec<ColumnId> = if arg.is_empty() {
                            sheet.columns.iter().skip(1).map(|c| c.id).collect()
                        } else {
                            arg.split(',').filter_map(|n| sheet.column_by_name(n.trim())).map(|c| c.id).collect()
                        };
                        self.set_values = SetValuesDialog::new_multiple(self.doc.project(), &columns);
                    }
                }
                "analysis" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let (Some(book), Some(kind)) = (book, AnalysisKind::from_name(arg)) {
                        self.open_analysis(book, Vec::new(), kind);
                        self.focus(book);
                    }
                }
                // The same window with Auto Preview ticked (for pictures of the preview pane).
                "analysis-preview" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let (Some(book), Some(kind)) = (book, AnalysisKind::from_name(arg)) {
                        self.open_analysis(book, Vec::new(), kind);
                        if let Some(d) = &mut self.analysis {
                            d.tick_auto_preview();
                        }
                        self.focus(book);
                    }
                }
                "fit" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let (Some(book), Some(kind)) = (book, FitKind::from_name(arg)) {
                        self.fit = FitDialog::new(self.doc.project(), book, None, kind);
                        self.focus(book);
                    }
                }
                // The Fit window of Linear Fit with X Error on its Advanced page, with the method given (T832).
                "fit-xerr" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let Some(book) = book {
                        self.fit = FitDialog::new(self.doc.project(), book, None, FitKind::LinearXError);
                        if let Some(d) = &mut self.fit {
                            d.open_xerr_method_page(arg);
                        }
                        self.focus(book);
                    }
                }
                // The Fit window with every Y column of the first sheet joined (Concatenate Fit, T836).
                "fit-concat" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    let (kind_name, page) = arg.split_once(':').unwrap_or((arg, ""));
                    if let (Some(book), Some(kind)) = (book, FitKind::from_name(kind_name)) {
                        let ys: Vec<ColumnId> = project
                            .workbooks()
                            .next()
                            .and_then(|b| b.sheets.first())
                            .map(|s| {
                                s.columns.iter().filter(|c| c.designation == Designation::Y).map(|c| c.id).collect()
                            })
                            .unwrap_or_default();
                        self.fit = FitDialog::new(self.doc.project(), book, None, kind);
                        if let Some(d) = &mut self.fit {
                            d.join_columns(&ys);
                            match page {
                                "data" => d.open_data_page(),
                                "residuals" => d.open_residual_plots(),
                                _ => {}
                            }
                        }
                        self.focus(book);
                    }
                }
                // The same window on the page Residual Plots.
                "fit-residuals" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let (Some(book), Some(kind)) = (book, FitKind::from_name(arg)) {
                        self.fit = FitDialog::new(self.doc.project(), book, None, kind);
                        if let Some(d) = &mut self.fit {
                            d.open_residual_plots();
                        }
                        self.focus(book);
                    }
                }
                "fitmore" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let (Some(book), Some(kind)) = (book, FitMoreKind::from_name(arg)) {
                        self.fit_more = FitMoreDialog::new(self.doc.project(), book, None, kind);
                        self.focus(book);
                    }
                }
                "filter" => {
                    let book = project.workbooks().next().map(|b| b.id);
                    if let Some(book) = book {
                        self.filter = FilterDialog::new(self.doc.project(), book);
                        self.focus(book);
                    }
                }
                "export" => {
                    if let Some(id) = first_graph {
                        self.export = Some(self.export_dialog(id, None));
                    }
                }
                "import-wizard" => {
                    let files = if arg.is_empty() { Vec::new() } else { vec![PathBuf::from(arg)] };
                    self.import_wizard = Some(self.wizard(files));
                }
                // import-wizard-page:header, variables, file, data, selection or save (after import-wizard).
                "import-wizard-page" => {
                    let page = match arg {
                        "header" => WizardPage::HeaderLines,
                        "variables" => WizardPage::VariableExtraction,
                        "selection" => WizardPage::DataSelection,
                        "file" => WizardPage::FileNameOptions,
                        "data" => WizardPage::DataColumns,
                        "save" => WizardPage::SaveFilters,
                        _ => WizardPage::Source,
                    };
                    if let Some(w) = &mut self.import_wizard {
                        w.show_page(page);
                    }
                }
                // power:TwoVariances and so on, by the names of the kinds.
                "power" => {
                    if let Ok(kind) = serde_json::from_value(arg.into()) {
                        self.power = Some(PowerDialog::new(kind));
                    }
                }
                "estimation-size" => self.estimation_size = Some(Default::default()),
                "import-excel" => {
                    if !arg.is_empty() {
                        self.import_excel = Some(self.excel_dialog(vec![PathBuf::from(arg)]));
                    }
                }
                // import-excel-page:mode, header, columns, partial or misc (after import-excel).
                "import-excel-page" => {
                    if let Some(d) = &mut self.import_excel {
                        d.show_page(arg);
                    }
                }
                "export-excel" => {
                    if let Some(book) = project.workbooks().next().map(|b| (b.id, b.sheets.len())) {
                        self.export_excel = Some(ExcelExportDialog::new(book.0, book.1, None));
                    }
                }
                "import" | "import-data-options" => {
                    if !arg.is_empty() {
                        let mut d = self.import_dialog(vec![PathBuf::from(arg)]);
                        if name == "import-data-options" {
                            d.show_data_import_options();
                        }
                        self.import = Some(d);
                    }
                }
                _ => eprintln!("unknown --show item '{what}'"),
            }
        }
    }

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let Some(path) = self.startup.screenshot.clone() else {
            return;
        };
        ctx.request_repaint();
        if self.frame == 20 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let image = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
            let result = image::save_buffer(
                &path,
                &bytes,
                image.size[0] as u32,
                image.size[1] as u32,
                image::ExtendedColorType::Rgba8,
            );
            if let Err(e) = result {
                eprintln!("could not write the screenshot: {e}");
            }
            self.quit_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// The report of a fit as plain lines for the Results Log: the equation, the parameters with their
/// standard errors, the fit statistics and any warnings.
fn fit_lines(outcome: &argos_core::fitting::FitOutcome) -> Vec<String> {
    let n = |v: f64| argos_core::format::format_general(v, 6);
    let mut lines = fit_report_lines(&outcome.report);
    let at = lines.iter().position(|l| l.starts_with("  Note: ")).unwrap_or(lines.len());
    lines.splice(at..at, outcome.derived.iter().map(|(name, value)| format!("  {name} = {}", n(*value))));
    lines.extend(crate::dialogs::fit_residuals::result_lines(outcome.residuals.as_deref()));
    lines
}

/// The lines of [`fit_lines`] that come from the report alone.
fn fit_report_lines(r: &argos_core::fitting::Report) -> Vec<String> {
    let n = |v: f64| if v.is_finite() { argos_core::format::format_general(v, 6) } else { "--".to_string() };
    let mut lines = vec![format!("{}: {}", r.model, r.equation)];
    for p in &r.params {
        lines.push(if p.fixed {
            format!("  {} = {} (fixed)", p.name, n(p.value))
        } else {
            format!("  {} = {} +/- {}", p.name, n(p.value), n(p.std_error))
        });
    }
    let st = &r.stats;
    lines.push(format!(
        "  N = {}, R-Square (COD) = {}, Adj. R-Square = {}, Reduced Chi-Sqr = {}",
        st.n_points,
        n(st.r_squared),
        n(st.adj_r_squared),
        n(st.reduced_chi_sqr)
    ));
    lines.extend(r.warnings.iter().map(|w| format!("  Note: {w}")));
    lines
}

/// Removes columns from every sheet, and from every graph the plots that used them.
/// Duplicate: a copy of sheet `sheet` with its data right after it, active; its columns get new
/// ids (their formats, notes and conditional formats follow them).
pub(crate) fn delete_columns(project: &mut Project, columns: &[ColumnId]) {
    if columns.is_empty() {
        return;
    }
    // T629: cell formulas that read these columns get #REF! in place of the reference.
    project.break_column_references(columns);
    for w in &mut project.windows {
        match w {
            Window::Workbook(b) => {
                for s in &mut b.sheets {
                    s.columns.retain(|c| !columns.contains(&c.id));
                    s.remap_cond_format_columns(&|c| (!columns.contains(&c)).then_some(c));
                    s.remap_note_columns(&|c| (!columns.contains(&c)).then_some(c));
                    s.remap_format_columns(&|c| (!columns.contains(&c)).then_some(c));
                }
            }
            Window::Notes(_) => {}
            Window::Matrix(_) | Window::Layout(_) => {}
            Window::Graph(g) => {
                for l in &mut g.layers {
                    l.plots.retain(|p| !columns.contains(&p.y));
                    for p in &mut l.plots {
                        if p.x.is_some_and(|x| columns.contains(&x)) {
                            p.x = None;
                        }
                        if p.y_error.is_some_and(|e| columns.contains(&e)) {
                            p.y_error = None;
                        }
                        if p.error.minus_column.is_some_and(|e| columns.contains(&e)) {
                            p.error.minus_column = None;
                        }
                        if p.decor.colors.as_ref().and_then(|c| c.by).is_some_and(|c| columns.contains(&c)) {
                            p.decor.colors = None;
                        }
                        if p.x_error.is_some_and(|e| columns.contains(&e)) {
                            p.x_error = None;
                        }
                        if p.y_base.is_some_and(|b| columns.contains(&b)) {
                            p.y_base = None;
                        }
                        // A split violin whose split column is deleted is drawn unsplit, with no number left behind.
                        if p.decor.violin.split_by.is_some_and(|c| columns.contains(&c)) {
                            p.decor.violin.split_by = None;
                        }
                        // A Piper diagram whose column of sample names is deleted has no sample legend (T389).
                        if let Some(piper) = &mut p.decor.piper
                            && piper.sample_id.is_some_and(|c| columns.contains(&c))
                        {
                            piper.sample_id = None;
                        }
                        // Data labels that read a deleted column go back to the Y value.
                        if let LabelForm::Column { column } = p.decor.labels.form
                            && columns.contains(&column)
                        {
                            p.decor.labels.form = LabelForm::Y;
                        }
                    }
                    // Stack settings and tick labels that name a deleted column are dropped too.
                    l.plot_offsets.retain(|o| !columns.contains(&o.column));
                    for o in &mut l.plot_offsets {
                        if o.follows.is_some_and(|f| columns.contains(&f)) {
                            o.follows = None;
                        }
                    }
                    for axis in [&mut l.x_axis, &mut l.y_axis] {
                        if let TickLabelSource::Column { column } = axis.tick_label_source
                            && columns.contains(&column)
                        {
                            axis.tick_label_source = TickLabelSource::Auto;
                        }
                    }
                }
            }
        }
    }
}

impl eframe::App for ArgosApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame += 1;
        // The first frame is on the screen when the next one starts. The second call of `update` can still belong to
        // the first frame: egui runs a frame again when something asks it to discard the first try.
        if self.frame == 1 {
            self.first_frame_nr = ctx.cumulative_frame_nr();
        }
        if !self.first_frame_drawn {
            if ctx.cumulative_frame_nr() > self.first_frame_nr {
                self.first_frame_drawn = true;
                self.first_frame();
            } else {
                ctx.request_repaint();
            }
        }
        let mut actions: Vec<Action> = Vec::new();

        // Files dropped onto the window.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            let (allowed, skipped): (Vec<_>, Vec<_>) =
                dropped.into_iter().partition(|path| self.drop_import_settings.allows(path));
            self.open_paths(allowed, true);
            for path in skipped {
                self.warn(format!("Filter Manager skipped the dropped file {}", path.display()));
            }
        }
        if std::mem::take(&mut self.leave_full_screen) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        // Closing the window with unsaved changes asks first.
        if ctx.input(|i| i.viewport().close_requested()) && self.doc.dirty && !self.quit_confirmed {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Pending::Quit);
        }
        self.active = self.workspace.active();
        let full = self.full_screen.is_some();
        // Full Screen shows only the page: the editing shortcuts stay off while it is up.
        if !full {
            self.shortcuts(ctx, &mut actions);
        }

        if !full {
            egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| self.menu_bar(ui, &mut actions));
        }
        if !full {
            let c = self.menu_context();
            let format = self.text_format();
            let object = self.object_format();
            let tb = &self.toolbars;
            let bar_frame = || egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(3, 1));
            if tb.shown(Bar::Standard) {
                let zoom = c.graph.map(|id| self.graphs.get(&id).map_or(1.0, |state| state.zoom.factor));
                egui::TopBottomPanel::top("toolbar_standard")
                    .frame(bar_frame())
                    .show(ctx, |ui| toolbar::show_standard(ui, &c, zoom, &mut actions));
            }
            let second = [Bar::Edit, Bar::Format, Bar::Graph];
            if tb.any(&second) {
                egui::TopBottomPanel::top("toolbar_second").frame(bar_frame()).show(ctx, |ui| {
                    toolbar::show_row_with_format(ui, &second, tb, &c, format.as_ref(), object.as_ref(), &mut actions)
                });
            }
            if !self.status_bar_hidden {
                egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| self.status_bar(ui));
            }
            let bottom = [Bar::Graphs2D, Bar::Column, Bar::Mask];
            if tb.any(&bottom) {
                egui::TopBottomPanel::bottom("toolbar_2d_graphs")
                    .frame(bar_frame())
                    .show(ctx, |ui| toolbar::show_row(ui, &bottom, tb, &c, &mut actions));
            }
        }
        if !full {
            let data = panel_data(&self.doc, &self.logs, self.active, &self.path, &self.graph_props);
            self.panels.strips_and_docks(ctx, &data, &mut actions);
        }
        if !full {
            let c = self.menu_context();
            let tb = &self.toolbars;
            let side_frame = || egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(1, 3));
            if tb.shown(Bar::Tools) {
                egui::SidePanel::left("toolbar_tools").frame(side_frame()).resizable(false).exact_width(24.0).show(
                    ctx,
                    |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        toolbar::show_bar(ui, Bar::Tools, &c, &mut actions);
                    },
                );
            }
            if tb.shown(Bar::ObjectEdit) {
                egui::SidePanel::right("toolbar_object_edit")
                    .frame(side_frame())
                    .resizable(false)
                    .exact_width(24.0)
                    .show(ctx, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        toolbar::show_bar(ui, Bar::ObjectEdit, &c, &mut actions);
                    });
            }
        }
        if let Some(fs) = &mut self.full_screen {
            if fs.show(ctx, &self.doc) == crate::view_modes::Event::End {
                self.full_screen_reminder_off |= fs.never_remind;
                self.full_screen = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
        } else {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::WORKSPACE_GREY)).show(ctx, |ui| {
                if self.doc.project().windows.is_empty() {
                    self.welcome(ui, &mut actions);
                } else {
                    let doc = &self.doc;
                    crate::plot_hold::mark(doc.project(), self.workspace.active(), &mut self.graphs);
                    // Playback stops while its window is closed (T416): a closed graph is not drawn, so its
                    // clock would otherwise go on when the window is opened again.
                    for (id, g) in self.graphs.iter_mut() {
                        if !self.workspace.is_shown(*id) {
                            g.explorer_play = None;
                        }
                    }
                    let books = &mut self.books;
                    let formula_bars = &mut self.formula_bars;
                    let show_formula_bar = self.show_formula_bar;
                    let graphs = &mut self.graphs;
                    let notes = &mut self.notes;
                    let matrices = &mut self.matrices;
                    let layouts = &mut self.layouts;
                    let actions = &mut actions;
                    // View > View Windows: windows outside the active folder are not drawn (T100).
                    let shown = explorer::shown_windows(doc.project(), &self.panels.explorer.folder);
                    let info = |id: WindowId| {
                        if shown.as_ref().is_some_and(|s| !s.contains(&id)) {
                            return None;
                        }
                        doc.project()
                            .window(id)
                            .map(|w| WindowInfo { title: w.title(), graph: matches!(w, Window::Graph(_)) })
                    };
                    let mut content = |id: WindowId, ui: &mut egui::Ui| match doc.project().window(id) {
                        Some(Window::Workbook(b)) => {
                            // Sticky notes (T421): the book's, then the shown sheet's.
                            use argos_core::sticky::NoteTarget;
                            crate::sticky_view::strip(ui, doc, NoteTarget::Window(id), "Book note", actions);
                            let sheet = b.active_sheet;
                            crate::sticky_view::strip(ui, doc, NoteTarget::Sheet(id, sheet), "Sheet note", actions);
                            // The Formula Bar (T448), when View > Formula Bar is on.
                            if show_formula_bar {
                                let bar = formula_bars.entry(id).or_default();
                                crate::formula_bar::show(ui, doc, id, books.get(&id), bar, actions);
                            }
                            // The grid fills its ui's whole rectangle: give it only the room below the notes.
                            let rest = ui.available_rect_before_wrap();
                            ui.scope_builder(egui::UiBuilder::new().max_rect(rest), |ui| {
                                grid::show(ui, doc, id, books.entry(id).or_default(), actions);
                            });
                        }
                        Some(Window::Graph(_)) => {
                            use argos_core::sticky::NoteTarget;
                            crate::sticky_view::strip(ui, doc, NoteTarget::Window(id), "Note", actions);
                            graph_view::show(ui, doc, id, graphs.entry(id).or_default(), actions);
                        }
                        Some(Window::Notes(_)) => {
                            crate::notes_view::show(ui, doc, id, notes.entry(id).or_default(), actions);
                        }
                        // T192 slice 1 ports the matrix model, files, plots and command line; the
                        // matrix window itself comes with the next slice.
                        Some(Window::Matrix(_)) => {
                            // Sticky note (T460), then the matrix below it.
                            let target = argos_core::sticky::NoteTarget::Window(id);
                            crate::sticky_view::strip(ui, doc, target, "Note", actions);
                            let rest = ui.available_rect_before_wrap();
                            ui.scope_builder(egui::UiBuilder::new().max_rect(rest), |ui| {
                                crate::matrix_view::show(ui, doc, id, matrices.entry(id).or_default(), actions);
                            });
                        }
                        Some(Window::Layout(_)) => {
                            let target = argos_core::sticky::NoteTarget::Window(id);
                            crate::sticky_view::strip(ui, doc, target, "Note", actions);
                            let rest = ui.available_rect_before_wrap();
                            ui.scope_builder(egui::UiBuilder::new().max_rect(rest), |ui| {
                                crate::layout_view::show(ui, doc, id, layouts.entry(id).or_default(), actions);
                            });
                        }
                        None => {}
                    };
                    self.workspace.show(ui, doc.dirty, &info, &mut content);
                }
            });
        }

        if !full {
            self.data_info.show(ctx, self.doc.project());
            let data = panel_data(&self.doc, &self.logs, self.active, &self.path, &self.graph_props);
            self.panels.flyouts(ctx, &data, &mut actions);
        }
        self.panels.release_hidden_focus(full);
        self.dialogs(ctx);
        if let Some(s) = &mut self.switcher {
            match s.show(ctx) {
                Some(crate::switcher::Click::Window(id)) => {
                    actions.push(Action::Focus(id));
                    self.switcher = None;
                }
                Some(crate::switcher::Click::Dismiss) => self.switcher = None,
                None => {}
            }
        }
        for action in actions {
            self.apply(action, ctx);
        }
        self.tell_ended_links();
        self.live_step();
        self.sync_windows();
        self.autosave_step(ctx);
        if let Some(text) = crate::file_dialog::take_problem() {
            self.message = Some(("Could not open a file window".to_string(), text));
            ctx.request_repaint();
        }
        match &self.message {
            Some(m) if self.logged_message.as_ref() != Some(m) => {
                self.logs.warn(format!("{}: {}", m.0, m.1.replace('\n', " ")));
                self.logged_message = Some(m.clone());
            }
            None => self.logged_message = None,
            Some(_) => {}
        }

        let folder_path = explorer::relative_folder_path(&self.doc.project().root, &self.panels.explorer.folder);
        let title = main_title(
            self.path.as_deref(),
            self.doc.dirty,
            folder_path.as_deref(),
            self.active
                .filter(|id| self.workspace.mode(*id) == Some(crate::workspace::Mode::Maximised))
                .and_then(|id| self.doc.project().window(id))
                .map(|w| w.title()),
        );
        if title != self.shown_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.shown_title = title;
        }
        self.screenshot_step(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.live.stop();
        #[cfg(target_os = "linux")]
        crate::linuxclip::release();
        self.end_autosave();
        // Last, as it can wait for the renames of an update. On macOS, Quit may end the program right after this.
        if self.startup.updates {
            crate::updater::before_exit();
        }
    }
}

/// The main window title includes the project path, the active subfolder and any maximised child.
/// The star marks unsaved changes.
fn main_title(path: Option<&Path>, dirty: bool, folder: Option<&str>, maximised: Option<String>) -> String {
    let star = if dirty { " *" } else { "" };
    let path = path.map_or_else(|| "UNTITLED".into(), Path::to_string_lossy);
    let mut title = format!("{APP_NAME} - {path}{star}");
    if let Some(folder) = folder {
        title.push_str(" - ");
        title.push_str(folder);
    }
    if let Some(window) = maximised {
        title.push_str(" - [");
        title.push_str(&window);
        title.push_str(star);
        title.push(']');
    }
    title
}

/// What the side panels read, borrowed from the parts of the application that they need (so that
/// the panels themselves can be borrowed mutably at the same time).
fn panel_data<'a>(
    doc: &'a Document,
    logs: &'a Logs,
    active: Option<WindowId>,
    path: &Option<PathBuf>,
    props: &Option<GraphPropsDialog>,
) -> PanelData<'a> {
    let project_name = project_name_of(path.as_deref());
    let props_plot = props.as_ref().filter(|d| Some(d.graph) == active).map(GraphPropsDialog::selected_plot);
    PanelData { project: doc.project(), active, project_name, props_plot, logs }
}

/// The project's name as the explorer's root shows it: the file's, or UNTITLED.
fn project_name_of(path: Option<&Path>) -> String {
    path.and_then(|p| p.file_stem()).map_or_else(|| "UNTITLED".to_string(), |s| s.to_string_lossy().into_owned())
}

/// Theme Organizer's Apply Now on a graph (T102): an axis theme goes to every axis of every layer, a
/// graph theme to the whole graph, a legend theme (T167) to every shown legend.
pub(crate) fn apply_graph_theme(g: &mut argos_core::graph::Graph, format: &argos_core::format_clip::FormatClip) {
    use argos_core::format_clip::{AxisPart, FormatClip, paste_axis, paste_graph};
    match format {
        FormatClip::Axis(_) => {
            for layer in 0..g.layers.len() {
                for y in [false, true] {
                    paste_axis(g, layer, y, format, AxisPart::All);
                }
            }
        }
        FormatClip::Graph(f) => {
            let groups = f.groups().to_vec();
            paste_graph(g, format, &groups);
        }
        FormatClip::LegendStyles(_) => {
            for layer in 0..g.layers.len() {
                argos_core::format_clip::paste_legend_styles(g, layer, format);
            }
        }
        FormatClip::Plot(_) => {
            use argos_core::format_clip::{PlotPart, paste_line_symbol_plots};
            paste_line_symbol_plots(g, format, PlotPart::All);
        }
    }
}

/// Set Sampling Interval's "From X Column" (T228): the X column the column is plotted against, checked
/// for even spacing (Origin's `vinc`); `None` when it has no X column.
fn sampling_from_x(project: &argos_core::Project, column: ColumnId) -> Option<crate::dialogs::sampling::FromX> {
    use argos_core::sampling::{INCREMENT_TOLERANCE, check_increment};
    let (_, sheet, _) = project.locate(column)?;
    let x = sheet.x_for(sheet.column_index(column)?)?;
    let values = x.numeric().unwrap_or(&[]);
    let finite_end = values.iter().rposition(|v| v.is_finite()).map_or(0, |i| i + 1);
    Some(match check_increment(&values[..finite_end], INCREMENT_TOLERANCE) {
        Some(c) if c.uniform => Ok((c.x0, c.inc, x.units.clone(), x.long_name.clone())),
        Some(c) => Err(format!(
            "X column {} is not evenly spaced: a step differs from the mean step {} by {}",
            x.short_name, c.inc, c.max_deviation
        )),
        None => Err(format!("X column {} needs at least two numbers and no gaps", x.short_name)),
    })
}

/// The importer a book's source file is read again with (Re-Import, T98); `None` for a book not
/// imported from a data file (made in Argos, or opened from a project).
/// A PDF file, by its extension (T463).
pub(crate) fn is_pdf(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// The File > Import menu's file, beside Filter Manager's.
fn import_menu_path(startup: &Startup) -> Option<PathBuf> {
    startup.import_filters_path.as_ref().map(|path| path.with_file_name("import-menu.json"))
}

/// The status line after a re-import (T98): the file, the size, and the columns not added or emptied.
fn reimport_status(path: &Path, r: &argos_core::reimport::ReimportReport) -> String {
    let mut s = format!("Re-imported {}: {} column(s), {} row(s)", path.display(), r.columns, r.rows);
    if r.ignored > 0 {
        s.push_str(&format!("; {} more column(s) in the file were not added", r.ignored));
    }
    if r.emptied > 0 {
        s.push_str(&format!("; {} column(s) the file no longer has are empty", r.emptied));
    }
    if r.added > 0 {
        s.push_str(&format!("; {} column(s) added", r.added));
    }
    if !r.missing_sheets.is_empty() {
        s.push_str(&format!("; sheet(s) {} not read and now empty", r.missing_sheets.join(", ")));
    }
    if !r.kept_sheets.is_empty() {
        s.push_str(&format!("; sheet(s) {} not ticked and left as they are", r.kept_sheets.join(", ")));
    }
    if !r.ignored_sheets.is_empty() {
        s.push_str(&format!("; sheet(s) {} of the file have no sheet to go into", r.ignored_sheets.join(", ")));
    }
    if r.ended > 0 {
        s.push_str(&format!("; {} cell link(s) or formula(s) ended where the file has values", r.ended));
    }
    s
}

pub(crate) fn reimport_kind(book: &argos_core::Workbook) -> Option<argos_io::ImportKind> {
    match book.source.as_ref()?.importer.as_str() {
        "ascii" => Some(argos_io::ImportKind::Ascii),
        "chi" => Some(argos_io::ImportKind::Chi),
        // A book taken from an Origin project is not one file's data.
        "opj" | "opju" | "" => None,
        // Every other importer (Excel, PDF, JCAMP-DX, VAMAS, WAV ... SIE) reads one file that the automatic dispatch
        // recognises again by its content or extension.
        _ => Some(argos_io::ImportKind::Auto),
    }
}

/// Reads `path` again with `kind` and the saved options, and replaces the data of `book` in one undo
/// step; the book's source becomes `path`.
pub(crate) fn reimport_book(
    doc: &mut argos_core::Document,
    book: WindowId,
    path: &Path,
    kind: argos_io::ImportKind,
) -> Result<argos_core::reimport::ReimportReport, String> {
    let source = doc.project().workbook(book).and_then(|b| b.source.as_ref()).ok_or("No original import source")?;
    doc.project().check_reimport(book).map_err(|e| e.to_string())?;
    let fresh = argos_io::import_file_again(path, kind, source).map_err(|e| e.to_string())?;
    doc.edit("Re-import", |p| p.replace_book_data(book, &fresh.workbook)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod ui_tests;

/// True when both paths name the same file (or, if one is missing, the same path text).
fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// The rows Flash Fill would write in `column`: rows with a value by the rule whose cell is empty.
fn fill_rows(project: &argos_core::Project, column: ColumnId, fill: &argos_core::flash_fill::FlashFill) -> usize {
    let Some(c) = project.column(column) else { return 0 };
    (0..fill.values.len())
        .filter(|&r| !fill.examples.contains(&r) && !fill.values[r].is_empty())
        .filter(|&r| argos_core::indexed::level_text(c, r).is_none_or(|t| t.is_empty()))
        .count()
}

/// Flash Fill as you type (T602): the fill to offer for `column` after a cell edit, when its typed cells are two or
/// more examples that are not all numbers, a text rule (not arithmetic) builds them all from the columns to the left,
/// and it would fill at least one empty row.
fn suggest_flash_fill(project: &argos_core::Project, column: ColumnId) -> Option<argos_core::flash_fill::FlashFill> {
    let c = project.column(column)?;
    let typed: Vec<String> =
        (0..c.len()).filter_map(|r| argos_core::indexed::level_text(c, r)).filter(|t| !t.is_empty()).collect();
    if typed.len() < 2 || typed.iter().all(|t| t.trim().parse::<f64>().is_ok()) {
        return None;
    }
    let fill = project.flash_fill(column).ok()?;
    (fill.rule.arith.is_none() && fill.examples.len() >= 2 && fill_rows(project, column, &fill) > 0).then_some(fill)
}
