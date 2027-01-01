//! The toolbars (ADR 0007, point 3): docked rows of small flat icon buttons.
//!
//! Origin has a Standard bar on top, an Edit and Format bar under it, a Graph bar, a 2D Graphs
//! bar at the bottom, a Tools bar down the left edge and an Object Edit bar down the right edge
//! (study: `docs/spec/ui-command-map.md`, section C, and `docs/spec/gui-look.md`). This module
//! holds the table of buttons of each bar and draws them.
//!
//! A button is an icon, a tooltip with Origin's name for the button and a [`Cmd`], the same
//! command the menu entry of that name sends: a click is resolved with [`menus::resolve`], so it
//! does exactly what the menu does, and is greyed for the same reasons (wrong window type, nothing
//! selected). A button without a command is a feature Argos lacks; it is drawn greyed and does
//! nothing. The Pointer of the Tools bar is always the tool in use. The Format bar uses
//! its own selected-target dispatch for supported whole-object controls: `text_format` for fonts and
//! `object_format` for Fill Color and Line Color (each
//! greyed with a reason when the selection has no such target).
//!
//! The icons are our own: simple shapes drawn with egui's painter in a 16 by 16 pixel box and two
//! colours. They are recognisable by meaning (a grid for a workbook, a polyline for Line, dots
//! for Scatter) and are not copies of Origin's pictures.

mod format;

use crate::actions::{Action, DataTool, GraphTool, ViewOp};
use crate::buttons;
use crate::dialogs::analysis::AnalysisKind;
use crate::menus::{self, Cmd, MenuContext, NOT_YET};
use crate::obj_align::Arrange;
use crate::panels::PanelId;
use argos_core::layers::NewLayerKind;
use argos_core::shape::ShapeKind;
use argos_core::sheetops::MoveTo;
use argos_core::template::Template;
use argos_core::{Designation, WindowId};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, vec2};
use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// One of the toolbars.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Bar {
    Standard,
    Edit,
    Format,
    Graph,
    Graphs2D,
    Tools,
    ObjectEdit,
    Column,
    Mask,
}

impl Bar {
    pub const ALL: [Bar; 9] = [
        Bar::Standard,
        Bar::Edit,
        Bar::Format,
        Bar::Graph,
        Bar::Graphs2D,
        Bar::Tools,
        Bar::ObjectEdit,
        Bar::Column,
        Bar::Mask,
    ];

    /// Origin's name of the bar (the list of View > Toolbars).
    pub fn name(self) -> &'static str {
        match self {
            Bar::Standard => "Standard",
            Bar::Edit => "Edit",
            Bar::Format => "Format",
            Bar::Graph => "Graph",
            Bar::Graphs2D => "2D Graphs",
            Bar::Tools => "Tools",
            Bar::ObjectEdit => "Object Edit",
            Bar::Column => "Column",
            Bar::Mask => "Mask",
        }
    }
}

/// Which bars are shown, and whether the window that lists them is open. The hidden bars are kept in
/// a small settings file (`toolbars.json`, T843), so that they stay hidden at the next start; the file is
/// `None` when nothing is to be kept (tests).
#[derive(Default)]
pub struct Toolbars {
    hidden: HashSet<Bar>,
    pub dialog: bool,
    file: Option<PathBuf>,
}

/// The settings file of the toolbars: a folder beside the other settings of the program.
pub fn default_path() -> Option<PathBuf> {
    argos_io::recovery::default_settings_path().map(|p| p.with_file_name("toolbars.json"))
}

/// The settings file is read whole only up to this size; a larger one is ignored.
const MAX_BYTES: u64 = 64 * 1024;

impl Toolbars {
    /// The toolbars as the file of `file` says them to be. A missing, damaged, too large or newer file
    /// hides nothing; a name that is not a bar is skipped. A bar that is not in the file is shown, so
    /// a bar added later is shown.
    pub fn load(file: Option<PathBuf>) -> Toolbars {
        let hidden = file.as_deref().map(read_hidden).unwrap_or_default();
        Toolbars { hidden, dialog: false, file }
    }

    /// Writes the hidden bars to the file, if there is one.
    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.file else { return Ok(()) };
        let hidden: Vec<&str> = Bar::ALL.iter().filter(|b| self.hidden.contains(b)).map(|b| b.name()).collect();
        let bytes =
            serde_json::to_vec(&serde_json::json!({"version": 1, "hidden": hidden})).map_err(|e| e.to_string())?;
        crate::custom_colors::write_bytes(path, &bytes).map_err(|e| e.to_string())
    }

    pub fn shown(&self, bar: Bar) -> bool {
        !self.hidden.contains(&bar)
    }

    pub fn set(&mut self, bar: Bar, shown: bool) {
        if shown {
            self.hidden.remove(&bar);
        } else {
            self.hidden.insert(bar);
        }
    }

    /// True when at least one of the bars is shown.
    pub fn any(&self, bars: &[Bar]) -> bool {
        bars.iter().any(|b| self.shown(*b))
    }

    /// The window of View > Toolbars: a tick box for each bar. A change is saved at once; the answer is a
    /// warning when the file could not be written (the bars are shown or hidden for this run all the same).
    pub fn show_dialog(&mut self, ctx: &egui::Context) -> Option<String> {
        let mut open = self.dialog;
        let mut changed = false;
        egui::Window::new("Toolbars").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            for bar in Bar::ALL {
                let mut shown = self.shown(bar);
                if ui.checkbox(&mut shown, bar.name()).changed() {
                    self.set(bar, shown);
                    changed = true;
                }
            }
        });
        self.dialog = open;
        if !changed {
            return None;
        }
        self.save().err().map(|e| format!("Could not save the toolbars: {e}"))
    }
}

/// The hidden bars of the file, or none when the file is missing, damaged, too large or of another version.
fn read_hidden(path: &Path) -> HashSet<Bar> {
    let parse = || -> Option<HashSet<Bar>> {
        let mut bytes = Vec::new();
        File::open(path).ok()?.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > MAX_BYTES {
            return None;
        }
        let v: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        if v.get("version")?.as_u64() != Some(1) {
            return None;
        }
        let names = v.get("hidden")?.as_array()?;
        Some(Bar::ALL.iter().copied().filter(|b| names.iter().any(|n| n.as_str() == Some(b.name()))).collect())
    };
    parse().unwrap_or_default()
}

// ----- the table ---------------------------------------------------------------------------

/// What a button draws. The names say what the picture shows.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Icon {
    Project,
    Workbook,
    Graph,
    Matrix,
    Layout,
    Notes,
    OpenFolder,
    Disk,
    Recalc,
    Import,
    ImportMany,
    Print,
    Duplicate,
    PanelLeft,
    PanelRight,
    LogLines,
    AddColumns,
    Sigma,
    SortUp,
    SortDown,
    Fx,
    Filter,
    Letter(char),
    ErrorBar,
    Tag,
    Disregard,
    Cut,
    Copy,
    Paste,
    Undo,
    Redo,
    Cascade,
    TileH,
    TileV,
    // Format
    Bold,
    Italic,
    Underline,
    Superscript,
    Subscript,
    Greek,
    Bigger,
    Smaller,
    FontColor,
    FillColor,
    LineColor,
    // Graph and Tools
    Pointer,
    ZoomIn,
    ZoomOut,
    WholePage,
    Rescale,
    Exchange,
    Layer,
    LayerTop,
    LayerRight,
    LayerBoth,
    Inset,
    InsetData,
    DataReader,
    Text,
    Arrow,
    Line,
    Rectangle,
    Circle,
    Region,
    Slope,
    Hand,
    // 2D graphs
    PlotLine,
    PlotScatter,
    PlotLineSymbol,
    PlotColumn,
    PlotBar,
    PlotPie,
    PlotArea,
    PlotStackedArea,
    PlotHlc,
    PlotBox,
    PlotViolinBox,
    PlotHistogram,
    PlotBubble,
    PlotPolar,
    PlotTernary,
    PlotRadar,
    // Object Edit
    AlignLeft,
    AlignRight,
    AlignTop,
    AlignBottom,
    AlignCenterH,
    AlignCenterV,
    SameWidth,
    SameHeight,
    DistributeH,
    DistributeV,
    Front,
    Back,
    Group,
    Ungroup,
    // Column and Mask
    MoveFirst,
    MoveLeft,
    MoveRight,
    MoveLast,
    SwapColumns,
    Sparkline,
    MaskRange,
    UnmaskRange,
    MaskColour,
    Eye,
    MaskSwap,
    MaskOff,
}

pub struct Button {
    pub icon: Icon,
    /// Origin's name of the button, shown as the tooltip.
    pub tip: &'static str,
    /// The command of the menu entry the button stands for; `None` when Argos lacks it.
    pub cmd: Option<Cmd>,
    /// The name of that menu entry (without Alt letter and dots), for the test that compares the two.
    #[allow(dead_code)] // read by the test that compares buttons with menu entries
    pub menu: &'static str,
    /// A tool that is always switched on (the Pointer): drawn pressed, not greyed, does nothing.
    pub on: bool,
}

pub enum Item {
    Button(Button),
    /// A thin gap between groups.
    Gap,
    /// The font name box of the Format bar.
    FontBox,
    /// The font size box.
    SizeBox,
    /// The current graph page zoom and its presets.
    ZoomBox,
}

fn b(icon: Icon, tip: &'static str, cmd: Cmd, menu: &'static str) -> Item {
    Item::Button(Button { icon, tip, cmd: Some(cmd), menu, on: false })
}

/// A tool of the Tools toolbar: it has no menu entry in Origin; it is drawn pressed while it is
/// the graph's tool.
fn tool(icon: Icon, tip: &'static str, cmd: Cmd) -> Item {
    Item::Button(Button { icon, tip, cmd: Some(cmd), menu: "", on: false })
}

/// True for the commands of tools (no menu entry; pressed while on).
#[cfg(test)]
fn is_tool(cmd: &Cmd) -> bool {
    matches!(
        cmd,
        Cmd::Pointer
            | Cmd::DataReader
            | Cmd::TextTool
            | Cmd::SlopeTool
            | Cmd::PanTool
            | Cmd::ScaleIn
            | Cmd::ScaleOut
            | Cmd::ShapeTool(_)
    )
}

/// True for the commands of the Mask bar that have no menu entry (their `menu` is empty).
#[cfg(test)]
fn is_bar_only(cmd: &Cmd) -> bool {
    matches!(cmd, Cmd::MaskRange { .. } | Cmd::SwapMask)
}

#[cfg(test)]
fn is_order(cmd: &Cmd) -> bool {
    matches!(cmd, Cmd::OrderSelectedShape { .. } | Cmd::ArrangeSelected(_) | Cmd::GroupSelected { .. })
}

/// A Graph toolbar button that adds a layer of `kind` (the same command as Graph > New Layer(Axes)).
fn layer_button(icon: Icon, kind: NewLayerKind) -> Item {
    let tip = match kind {
        NewLayerKind::Normal => "Add Bottom-X Left-Y Layer",
        NewLayerKind::TopX => "Add Top-X Layer",
        NewLayerKind::RightY => "Add Right-Y Layer",
        NewLayerKind::TopXRightY => "Add Top-X Right-Y Layer",
        NewLayerKind::Inset => "Add Inset Graph",
        _ => "Add Inset Graph With Data",
    };
    b(icon, tip, Cmd::AddLayer(kind), kind.menu_label())
}

/// An Object Edit button that reorders the selected drawn shape (no menu entry; state-disabled).
fn b_order(icon: Icon, tip: &'static str, front: bool) -> Item {
    Item::Button(Button { icon, tip, cmd: Some(Cmd::OrderSelectedShape { front }), menu: "", on: false })
}

/// An Object Edit button that aligns or sizes the selected objects to the last-selected one (T159;
/// no menu entry; state-disabled below two selected objects).
fn b_arrange(icon: Icon, tip: &'static str, op: Arrange) -> Item {
    Item::Button(Button { icon, tip, cmd: Some(Cmd::ArrangeSelected(op)), menu: "", on: false })
}

/// The Object Edit Group / Ungroup buttons (T162; no menu entry; state-disabled).
fn b_group(icon: Icon, tip: &'static str, ungroup: bool) -> Item {
    Item::Button(Button { icon, tip, cmd: Some(Cmd::GroupSelected { ungroup }), menu: "", on: false })
}

/// A button for a feature Argos lacks.
fn g(icon: Icon, tip: &'static str) -> Item {
    Item::Button(Button { icon, tip, cmd: None, menu: "", on: false })
}

pub fn items(bar: Bar) -> &'static [Item] {
    static TABLE: OnceLock<Vec<Vec<Item>>> = OnceLock::new();
    let table = TABLE.get_or_init(|| Bar::ALL.iter().map(|b| build(*b)).collect());
    &table[Bar::ALL.iter().position(|x| *x == bar).expect("a bar of the list")]
}

fn build(bar: Bar) -> Vec<Item> {
    use Icon::*;
    let gap = || Item::Gap;
    match bar {
        Bar::Standard => vec![
            b(Project, "New Project", Cmd::NewProject, "Project"),
            b(Workbook, "New Workbook", Cmd::NewWorkbook, "Worksheet"),
            b(Graph, "New Graph", Cmd::NewGraph, "Graph"),
            b(Matrix, "New Matrix", Cmd::NewMatrix, "Matrix"),
            b(Layout, "New Layout", Cmd::NewLayout, "Layout"),
            b(Notes, "New Notes", Cmd::NewNotes, "Notes"),
            gap(),
            b(OpenFolder, "Open", Cmd::OpenProject, "Open"),
            b(Disk, "Save Project", Cmd::SaveProject, "Save Project"),
            gap(),
            b(Recalc, "Recalculate", Cmd::Recalculate, "Recalculate"),
            gap(),
            b(Import, "Import Single ASCII", Cmd::Import, "Single ASCII"),
            b(ImportMany, "Import Multiple ASCII", Cmd::ImportMultiple, "Multiple ASCII"),
            gap(),
            b(Print, "Print the active window", Cmd::Print, "Print"),
            b(Duplicate, "Duplicate", Cmd::DuplicateWindow, "Duplicate"),
            Item::ZoomBox,
            gap(),
            b(PanelLeft, "Project Explorer", Cmd::Panel(PanelId::Explorer), "Project Explorer"),
            b(PanelRight, "Object Manager", Cmd::Panel(PanelId::Objects), "Object Manager"),
            b(LogLines, "Results Log", Cmd::Panel(PanelId::Results), "Results Log"),
            gap(),
            b(AddColumns, "Add New Columns", Cmd::AddOneColumn, "Add New Columns"),
            gap(),
            b(Sigma, "Statistics on Columns", Cmd::Analyze(AnalysisKind::Statistics), "Statistics on Columns"),
            b(SortUp, "Sort Worksheet Ascending", Cmd::SortAscending, "Ascending"),
            b(SortDown, "Sort Worksheet Descending", Cmd::SortDescending, "Descending"),
            b(Fx, "Set Column Values", Cmd::SetColumnValues, "Set Column Values"),
            b(Filter, "Worksheet Query", Cmd::FilterRows, "Worksheet Query"),
            gap(),
            b(Cascade, "Cascade", Cmd::Cascade, "Cascade"),
            b(TileH, "Tile Horizontally", Cmd::TileHorizontally, "Tile Horizontally"),
            b(TileV, "Tile Vertically", Cmd::TileVertically, "Tile Vertically"),
        ],
        Bar::Edit => vec![
            b(Cut, "Cut", Cmd::Cut, "Cut"),
            b(Icon::Copy, "Copy", Cmd::Copy(crate::actions::CopyKind::Plain), "Copy"),
            b(Paste, "Paste", Cmd::Paste, "Paste"),
            b(Undo, "Undo", Cmd::Undo, "Undo"),
            b(Redo, "Redo", Cmd::Redo, "Redo"),
        ],
        Bar::Format => vec![
            Item::FontBox,
            Item::SizeBox,
            gap(),
            g(Bold, "Bold"),
            g(Italic, "Italic"),
            g(Underline, "Underline"),
            g(Superscript, "Superscript"),
            g(Subscript, "Subscript"),
            g(Greek, "Greek"),
            g(Bigger, "Increase Font Size"),
            g(Smaller, "Decrease Font Size"),
            gap(),
            g(FontColor, "Font Color"),
            g(FillColor, "Fill Color"),
            g(LineColor, "Line Color"),
        ],
        Bar::Graph => vec![
            b(ZoomIn, "Zoom In", Cmd::ZoomIn, "Zoom In"),
            b(ZoomOut, "Zoom Out", Cmd::ZoomOut, "Zoom Out"),
            b(WholePage, "Whole Page", Cmd::WholePage, "Whole Page"),
            b(Rescale, "Rescale to Show All", Cmd::Rescale, "Rescale to Show All"),
            b(Exchange, "Exchange X-Y Axes", Cmd::ExchangeAxes, "Exchange X-Y Axes"),
            gap(),
            layer_button(Layer, NewLayerKind::Normal),
            layer_button(LayerTop, NewLayerKind::TopX),
            layer_button(LayerRight, NewLayerKind::RightY),
            layer_button(LayerBoth, NewLayerKind::TopXRightY),
            gap(),
            layer_button(Inset, NewLayerKind::Inset),
            layer_button(InsetData, NewLayerKind::InsetWithData),
        ],
        Bar::Graphs2D => vec![
            b(PlotLine, "Line", Cmd::Plot(Template::Line), "Line"),
            b(PlotScatter, "Scatter", Cmd::Plot(Template::Scatter), "Scatter"),
            b(PlotLineSymbol, "Line + Symbol", Cmd::Plot(Template::LineSymbol), "Line + Symbol"),
            b(PlotColumn, "Column", Cmd::Plot(Template::Column), "Column"),
            b(PlotBar, "Bar", Cmd::Plot(Template::Bar), "Bar"),
            b(PlotPie, "Pie (3D Color)", Cmd::Plot(Template::Pie3D), "3D Color Pie"),
            b(PlotArea, "Area", Cmd::Plot(Template::Area), "Area"),
            b(PlotStackedArea, "Stacked Area", Cmd::Plot(Template::StackedArea), "Stacked Area"),
            b(PlotHlc, "High-Low-Close", Cmd::Plot(Template::HighLowClose), "High-Low-Close"),
            b(PlotBox, "Box Chart", Cmd::Plot(Template::BoxChart), "Box Chart"),
            b(PlotViolinBox, "Violin with Box", Cmd::Plot(Template::ViolinBox), "Violin with Box"),
            b(PlotHistogram, "Histogram", Cmd::Plot(Template::Histogram), "Histogram"),
            b(PlotBubble, "Bubble", Cmd::Plot(Template::Bubble), "Bubble"),
            b(PlotPolar, "Polar theta(X) r(Y)", Cmd::Plot(Template::Polar), "Polar theta(X) r(Y)"),
            b(PlotTernary, "Ternary", Cmd::Plot(Template::Ternary), "Ternary"),
            b(PlotRadar, "Radar", Cmd::Plot(Template::Radar), "Radar"),
        ],
        Bar::Tools => vec![
            tool(Pointer, "Pointer", Cmd::Pointer),
            // Origin's Tools-bar magnifiers are "Scale In" and "Scale Out" (axis magnification, measured
            // 2026-11-15), not the page zoom of the View menu (T69).
            tool(ZoomIn, "Scale In", Cmd::ScaleIn),
            tool(ZoomOut, "Scale Out", Cmd::ScaleOut),
            b(Rescale, "Rescale", Cmd::Rescale, "Rescale to Show All"),
            tool(DataReader, "Data Reader", Cmd::DataReader),
            gap(),
            tool(Text, "Text", Cmd::TextTool),
            tool(Arrow, "Arrow", Cmd::ShapeTool(ShapeKind::Arrow)),
            tool(Icon::Line, "Line", Cmd::ShapeTool(ShapeKind::Line)),
            tool(Rectangle, "Rectangle", Cmd::ShapeTool(ShapeKind::Rectangle)),
            tool(Circle, "Circle", Cmd::ShapeTool(ShapeKind::Ellipse)),
            // T479: Origin's Region tool, a freeform outline drawn by dragging
            tool(Icon::Region, "Region", Cmd::ShapeTool(ShapeKind::Region)),
            tool(Slope, "Slope", Cmd::SlopeTool),
            tool(Hand, "Pan", Cmd::PanTool),
        ],
        Bar::Column => vec![
            b(Letter('X'), "Set as X", Cmd::SetAs(Designation::X), "X"),
            b(Letter('Y'), "Set as Y", Cmd::SetAs(Designation::Y), "Y"),
            b(Letter('Z'), "Set as Z", Cmd::SetAs(Designation::Z), "Z"),
            b(ErrorBar, "Set as Y Error Bars", Cmd::SetAs(Designation::YError), "Y Error"),
            b(Tag, "Set as Labels", Cmd::SetAs(Designation::Label), "Label"),
            b(Disregard, "Set as Disregard", Cmd::SetAs(Designation::Disregard), "Disregard"),
            gap(),
            b(Letter('G'), "Set as Grouping", Cmd::SetAs(Designation::Group), "Group"),
            b(Letter('S'), "Set as Subject", Cmd::SetAs(Designation::Subject), "Subject"),
            gap(),
            b(MoveFirst, "Move to First", Cmd::MoveColumns(MoveTo::First), "To First"),
            b(MoveLeft, "Move Left", Cmd::MoveColumns(MoveTo::Left), "Left"),
            b(MoveRight, "Move Right", Cmd::MoveColumns(MoveTo::Right), "Right"),
            b(MoveLast, "Move to Last", Cmd::MoveColumns(MoveTo::Last), "To Last"),
            gap(),
            b(SwapColumns, "Swap Columns", Cmd::SwapColumns, "Swap Columns"),
            b(Sparkline, "Add Sparkline", Cmd::AddSparklines, "Add or Update Sparklines"),
        ],
        Bar::Mask => vec![
            b(MaskRange, "Mask Range", Cmd::MaskRange { unmask: false }, ""),
            b(UnmaskRange, "Unmask Range", Cmd::MaskRange { unmask: true }, ""),
            gap(),
            b(MaskColour, "Change Mask Color", Cmd::MaskColor, "Change Color"),
            b(Eye, "Hide Masked Points", Cmd::ToggleHideMasked, "Hide Masked Points"),
            b(MaskSwap, "Swap Mask", Cmd::SwapMask, ""),
            b(MaskOff, "Disable Masking", Cmd::ToggleMasking, "Disable Masking"),
        ],
        Bar::ObjectEdit => vec![
            b_arrange(AlignLeft, "Align Left", Arrange::Left),
            b_arrange(AlignRight, "Align Right", Arrange::Right),
            b_arrange(AlignTop, "Align Top", Arrange::Top),
            b_arrange(AlignBottom, "Align Bottom", Arrange::Bottom),
            b_arrange(AlignCenterH, "Align Horizontal Center", Arrange::CenterH),
            b_arrange(AlignCenterV, "Align Vertical Center", Arrange::CenterV),
            gap(),
            b_arrange(SameWidth, "Make Same Width", Arrange::SameWidth),
            b_arrange(SameHeight, "Make Same Height", Arrange::SameHeight),
            b_arrange(DistributeH, "Distribute Horizontally", Arrange::DistributeH),
            b_arrange(DistributeV, "Distribute Vertically", Arrange::DistributeV),
            gap(),
            b_order(Front, "Bring to Front", true),
            b_order(Back, "Send to Back", false),
            b_group(Group, "Group", false),
            b_group(Ungroup, "Ungroup", true),
        ],
    }
}

// ----- drawing the bars --------------------------------------------------------------------

const CELL: f32 = 22.0;

/// A row of bars side by side, each with a grip at its left end.
pub fn show_row(ui: &mut Ui, bars: &[Bar], tb: &Toolbars, c: &MenuContext, actions: &mut Vec<Action>) {
    show_row_with_format(ui, bars, tb, c, None, None, actions);
}

pub fn show_row_with_format(
    ui: &mut Ui,
    bars: &[Bar],
    tb: &Toolbars,
    c: &MenuContext,
    format: Option<&crate::text_format::Snapshot>,
    object: Option<&crate::object_format::Snapshot>,
    actions: &mut Vec<Action>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let mut first = true;
        for bar in bars.iter().filter(|b| tb.shown(**b)) {
            if !first {
                ui.add_space(8.0);
            }
            first = false;
            if *bar == Bar::Format {
                format::show(ui, c, format, object, actions);
            } else {
                show_bar(ui, *bar, c, actions);
            }
        }
    });
}

/// One bar in the layout the caller has set up: a row, or a column for the Tools and Object Edit
/// bars.
pub fn show_bar(ui: &mut Ui, bar: Bar, c: &MenuContext, actions: &mut Vec<Action>) {
    show_items(ui, bar, c, None, actions);
}

pub fn show_standard(ui: &mut Ui, c: &MenuContext, zoom: Option<f32>, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        show_items(ui, Bar::Standard, c, c.graph.zip(zoom), actions);
    });
}

fn show_items(ui: &mut Ui, bar: Bar, c: &MenuContext, zoom: Option<(WindowId, f32)>, actions: &mut Vec<Action>) {
    grip(ui);
    for item in items(bar) {
        match item {
            Item::Gap => gap(ui),
            Item::FontBox => text_box(ui, "Default: Arial", 118.0, "Font"),
            Item::SizeBox => text_box(ui, "", 44.0, "Font Size"),
            Item::ZoomBox => zoom_box(ui, zoom, actions),
            Item::Button(button) => draw_button(ui, bar, button, c, actions),
        }
    }
}

fn zoom_box(ui: &mut Ui, target: Option<(WindowId, f32)>, actions: &mut Vec<Action>) {
    let Some((graph, zoom)) = target else {
        disabled_text_box(ui, "", 72.0, "Standard toolbar: Zoom", "Activate a graph to zoom");
        return;
    };
    let current = (zoom * 100.0).round() as u32;
    let source = format!("{current}%");
    let id = ui.id().with(("graph_zoom_percentage", graph));
    let had_focus = ui.memory(|m| m.has_focus(id));
    let mut text =
        if had_focus { ui.data(|d| d.get_temp::<String>(id)) } else { None }.unwrap_or_else(|| source.clone());
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let response = ui.add_sized(
        [50.0, 20.0],
        egui::TextEdit::singleline(&mut text).id(id).font(FontId::proportional(11.0)).char_limit(12),
    );
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::text_edit(true, &source, &text, "");
        info.label = Some("Standard toolbar: Zoom percentage".to_string());
        info
    });
    if (had_focus || response.has_focus()) && (enter || escape) {
        let text = text.trim();
        let number = text.strip_suffix('%').unwrap_or(text).trim_end();
        if enter && let Ok(percent) = number.parse() {
            actions.push(Action::GraphView { graph, op: ViewOp::SetZoom(percent) });
        }
        response.surrender_focus();
    }
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    response.on_hover_text("Graph zoom percentage");
    let presets = buttons::as_push(ui, |ui| {
        egui::ComboBox::from_id_salt(("graph_zoom_presets", graph)).width(22.0).show_ui(ui, |ui| {
            for percent in [25, 50, 75, 100, 200] {
                if ui.selectable_label(current == percent, format!("{percent}%")).clicked() {
                    actions.push(Action::GraphView { graph, op: ViewOp::SetZoom(percent) });
                    ui.close();
                }
            }
        })
    });
    presets
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Standard toolbar: Zoom presets"));
}

fn horizontal(ui: &Ui) -> bool {
    ui.layout().main_dir().is_horizontal()
}

/// The dotted handle at the start of a bar.
fn grip(ui: &mut Ui) {
    let size = if horizontal(ui) { vec2(7.0, CELL) } else { vec2(CELL, 7.0) };
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let dot = Color32::from_rgb(150, 152, 158);
    let painter = ui.painter();
    for i in 0..6 {
        let t = 3.0 + 3.0 * i as f32;
        let p = if size.x < size.y {
            Pos2::new(rect.center().x, rect.top() + t)
        } else {
            Pos2::new(rect.left() + t, rect.center().y)
        };
        painter.rect_filled(Rect::from_center_size(p, vec2(1.0, 1.0)), 0.0, dot);
    }
}

fn gap(ui: &mut Ui) {
    let size = if horizontal(ui) { vec2(7.0, CELL) } else { vec2(CELL, 7.0) };
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let stroke = Stroke::new(1.0_f32, Color32::from_rgb(205, 205, 210));
    if size.x < size.y {
        ui.painter().vline(rect.center().x.floor() + 0.5, rect.y_range().shrink(3.0), stroke);
    } else {
        ui.painter().hline(rect.x_range().shrink(3.0), rect.center().y.floor() + 0.5, stroke);
    }
}

/// A disabled font/size placeholder for a bar without a formatting target.
fn text_box(ui: &mut Ui, text: &str, width: f32, name: &str) {
    disabled_text_box(ui, text, width, name, NOT_YET);
}

fn disabled_text_box(ui: &mut Ui, text: &str, width: f32, name: &str, reason: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
    let rect = rect.shrink2(vec2(1.0, 0.0));
    let grey = Color32::from_rgb(170, 172, 178);
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Color32::from_rgb(244, 244, 246));
    painter.add(Shape::closed_line(
        vec![rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()],
        Stroke::new(1.0_f32, Color32::from_rgb(210, 210, 214)),
    ));
    painter.text(rect.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(11.0), grey);
    let a = Pos2::new(rect.right() - 8.0, rect.center().y);
    painter.add(Shape::convex_polygon(
        vec![a + vec2(-3.0, -1.5), a + vec2(3.0, -1.5), a + vec2(0.0, 1.5)],
        grey,
        Stroke::NONE,
    ));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, false, name));
    response.on_hover_ui(|ui| {
        ui.label(name);
        ui.weak(reason);
    });
}

fn draw_button(ui: &mut Ui, bar: Bar, button: &Button, c: &MenuContext, actions: &mut Vec<Action>) {
    // The standard graph icon follows an explicit worksheet selection. File > New > Graph
    // remains the blank-graph command, as does this icon when no columns are selected.
    let plot_selection =
        bar == Bar::Standard && button.cmd == Some(Cmd::NewGraph) && c.book.is_some() && !c.selected.is_empty();
    let command = if plot_selection { Some(Cmd::Plot(Template::Line)) } else { button.cmd.clone() };
    let resolved = command.as_ref().map(|cmd| menus::resolve(cmd, c));
    let tip = if plot_selection { "Plot Selected Columns" } else { button.tip };
    let on = match button.cmd {
        Some(Cmd::Pointer) => c.tool == GraphTool::Pointer,
        Some(Cmd::DataReader) => c.tool == GraphTool::Reader,
        Some(Cmd::TextTool) => c.tool == GraphTool::Text,
        Some(Cmd::SlopeTool) => c.tool == GraphTool::Slope,
        Some(Cmd::PanTool) => c.tool == GraphTool::Pan,
        Some(Cmd::ZoomIn) => c.tool == GraphTool::ZoomIn,
        Some(Cmd::ScaleIn) => c.tool == GraphTool::ScaleIn,
        Some(Cmd::ScaleOut) => c.tool == GraphTool::ScaleOut,
        Some(Cmd::ShapeTool(kind)) => c.tool == GraphTool::Draw(kind),
        // The mask tool is pressed while it is on with this choice; the two switches while they are set.
        Some(Cmd::MaskRange { unmask }) => c.tool == GraphTool::Data(DataTool::Mask) && c.mask_unmasking == unmask,
        Some(Cmd::ToggleHideMasked) => menus::masked_hidden(ui.ctx()),
        Some(Cmd::ToggleMasking) => menus::masking_disabled(ui.ctx()),
        _ => button.on,
    };
    // A pressed switch says what its click does now.
    let tip = match button.cmd {
        Some(Cmd::ToggleHideMasked) if on => "Show Masked Points",
        Some(Cmd::ToggleMasking) if on => "Enable Masking",
        _ => tip,
    };
    let enabled = on || matches!(resolved, Some(Ok(_)));
    // A pressed mask tool or switch can still be clicked (a click ends the tool or turns the switch off).
    let switch = matches!(button.cmd, Some(Cmd::MaskRange { .. } | Cmd::ToggleHideMasked | Cmd::ToggleMasking));
    let sense = if enabled && (!on || switch) { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(CELL, CELL), sense);
    let label = format!("{} toolbar: {}", bar.name(), tip);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, &label));

    let painter = ui.painter();
    buttons::tool_face(painter, rect, buttons::Tool::of(&response, enabled, on));
    paint_icon(painter, Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), bar, button.icon, enabled);

    let reason = match &resolved {
        Some(Err(why)) => Some(*why),
        None if !on => Some(NOT_YET),
        _ => None,
    };
    let name = if matches!(button.cmd, Some(Cmd::Undo | Cmd::Redo)) && enabled {
        let what = if button.cmd == Some(Cmd::Undo) { c.undo } else { c.redo };
        format!("{} {}", button.tip, what.unwrap_or_default())
    } else {
        tip.to_string()
    };
    let clicked = enabled && response.clicked();
    if response.hovered() {
        crate::panels::set_hint(ui.ctx(), &name);
    }
    response.on_hover_ui(|ui| {
        ui.label(name);
        if let Some(why) = reason {
            ui.weak(why);
        } else if plot_selection {
            ui.weak("Create a line graph from the selected numeric Y columns and their X columns.");
        } else if bar == Bar::Standard && button.cmd == Some(Cmd::NewGraph) {
            ui.weak("Create an empty graph. Select worksheet columns first to plot them with this button.");
        }
    });
    if clicked && let Some(Ok(action)) = resolved {
        actions.push(action);
    }
}

// ----- the icons ---------------------------------------------------------------------------

/// The second colour of an icon: the buttons of the bar take turns, so that neighbours differ.
fn accent(bar: Bar, icon: Icon) -> Color32 {
    let mut icons = items(bar).iter().filter_map(|i| if let Item::Button(b) = i { Some(b.icon) } else { None });
    buttons::ACCENTS[icons.position(|i| i == icon).unwrap_or(0) % buttons::ACCENTS.len()]
}

/// Draws in a 16 by 16 box with the two colours (grey when `enabled` is false).
fn paint_icon(painter: &Painter, rect: Rect, bar: Bar, icon: Icon, enabled: bool) {
    let pen = Pen {
        p: painter,
        o: rect.min,
        main: if enabled { buttons::ICON } else { buttons::ICON_OFF },
        accent: if enabled { accent(bar, icon) } else { buttons::ACCENT_OFF },
        mirror: false,
    };
    pen.icon(icon);
}

#[derive(Clone, Copy)]
struct Pen<'a> {
    p: &'a Painter,
    o: Pos2,
    main: Color32,
    accent: Color32,
    /// Draw left to right reversed (Redo is Undo turned around).
    mirror: bool,
}

type P = (f32, f32);

impl Pen<'_> {
    fn pt(&self, (x, y): P) -> Pos2 {
        Pos2::new(self.o.x + if self.mirror { 16.0 - x } else { x }, self.o.y + y)
    }

    fn colour(&self, accent: bool) -> Color32 {
        if accent { self.accent } else { self.main }
    }

    fn pts(&self, pts: &[P]) -> Vec<Pos2> {
        pts.iter().map(|p| self.pt(*p)).collect()
    }

    fn line(&self, pts: &[P], accent: bool) {
        self.p.add(Shape::line(self.pts(pts), Stroke::new(1.2_f32, self.colour(accent))));
    }

    fn closed(&self, pts: &[P], accent: bool) {
        self.p.add(Shape::closed_line(self.pts(pts), Stroke::new(1.2_f32, self.colour(accent))));
    }

    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, accent: bool) {
        self.closed(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], accent);
    }

    fn fill_rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, accent: bool) {
        self.fill(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], accent);
    }

    /// A filled convex polygon.
    fn fill(&self, pts: &[P], accent: bool) {
        self.p.add(Shape::convex_polygon(self.pts(pts), self.colour(accent), Stroke::NONE));
    }

    fn circle(&self, c: P, r: f32, accent: bool) {
        self.p.circle_stroke(self.pt(c), r, Stroke::new(1.2_f32, self.colour(accent)));
    }

    fn dot(&self, c: P, r: f32, accent: bool) {
        self.p.circle_filled(self.pt(c), r, self.colour(accent));
    }

    fn text(&self, c: P, s: &str, size: f32, accent: bool) {
        self.p.text(self.pt(c), Align2::CENTER_CENTER, s, FontId::proportional(size), self.colour(accent));
    }

    /// The two axes of a chart.
    fn axes(&self) {
        self.line(&[(2.0, 1.5), (2.0, 14.0), (15.0, 14.0)], false);
    }

    /// An arrow from one point to another with a head at the end.
    fn arrow(&self, from: P, to: P, accent: bool) {
        self.line(&[from, to], accent);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        let (ux, uy) = (dx / len, dy / len);
        let back = (to.0 - ux * 4.0, to.1 - uy * 4.0);
        let (nx, ny) = (-uy * 2.5, ux * 2.5);
        self.fill(&[to, (back.0 + nx, back.1 + ny), (back.0 - nx, back.1 - ny)], accent);
    }

    /// A circular arc as a line, angles in degrees, with the arrow head at its start.
    fn arc(&self, c: P, r: f32, from: f32, to: f32, accent: bool) -> Vec<P> {
        let n = 12;
        let pts: Vec<P> = (0..=n)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / n as f32).to_radians();
                (c.0 + r * a.cos(), c.1 + r * a.sin())
            })
            .collect();
        self.line(&pts, accent);
        pts
    }

    fn icon(&self, icon: Icon) {
        use Icon::*;
        match icon {
            Project => {
                self.closed(&[(3.0, 1.5), (10.0, 1.5), (13.0, 4.5), (13.0, 14.5), (3.0, 14.5)], false);
                self.line(&[(10.0, 1.5), (10.0, 4.5), (13.0, 4.5)], false);
                self.line(&[(5.5, 8.5), (10.5, 8.5)], true);
                self.line(&[(5.5, 11.5), (10.5, 11.5)], true);
            }
            Workbook => {
                self.fill_rect(2.0, 2.0, 14.0, 5.5, true);
                self.rect(2.0, 2.0, 14.0, 14.0, false);
                self.line(&[(2.0, 8.5), (14.0, 8.5)], false);
                self.line(&[(2.0, 11.5), (14.0, 11.5)], false);
                self.line(&[(6.0, 2.0), (6.0, 14.0)], false);
                self.line(&[(10.0, 2.0), (10.0, 14.0)], false);
            }
            Graph => {
                self.axes();
                self.line(&[(4.0, 11.0), (7.0, 6.5), (10.0, 9.0), (14.0, 3.0)], true);
            }
            Matrix => {
                self.rect(2.0, 2.0, 14.0, 14.0, false);
                for x in [5.5, 8.0, 10.5] {
                    for y in [5.5, 8.0, 10.5] {
                        self.dot((x, y), 1.0, true);
                    }
                }
            }
            Layout => {
                self.rect(2.0, 1.5, 14.0, 14.5, false);
                self.rect(4.0, 3.5, 12.0, 8.0, true);
                self.rect(4.0, 10.0, 7.5, 12.5, false);
                self.rect(8.5, 10.0, 12.0, 12.5, false);
            }
            Notes => {
                self.closed(&[(3.0, 1.5), (13.0, 1.5), (13.0, 14.5), (3.0, 14.5)], false);
                for y in [5.0, 8.0, 11.0] {
                    self.line(&[(5.5, y), (10.5, y)], true);
                }
            }
            OpenFolder => {
                self.line(&[(1.5, 13.5), (1.5, 3.5), (6.0, 3.5), (7.5, 5.5), (13.0, 5.5), (13.0, 8.0)], false);
                self.closed(&[(1.5, 13.5), (4.0, 8.0), (15.0, 8.0), (12.5, 13.5)], true);
            }
            Disk => {
                self.closed(&[(2.0, 2.0), (12.0, 2.0), (14.0, 4.0), (14.0, 14.0), (2.0, 14.0)], false);
                self.fill_rect(5.0, 2.0, 11.0, 6.0, true);
                self.rect(4.5, 9.0, 11.5, 14.0, false);
            }
            Recalc => {
                let pts = self.arc((8.0, 8.5), 5.0, 40.0, 330.0, false);
                let end = pts[0];
                self.fill(&[(end.0 + 3.5, end.1 - 2.0), (end.0 - 0.5, end.1 - 3.5), (end.0 + 0.5, end.1 + 2.5)], true);
                self.text((8.0, 8.5), "=", 8.0, true);
            }
            Import => {
                self.rect(2.0, 8.0, 14.0, 14.0, false);
                self.line(&[(2.0, 11.0), (14.0, 11.0)], false);
                self.line(&[(8.0, 8.0), (8.0, 14.0)], false);
                self.arrow((8.0, 0.5), (8.0, 7.0), true);
            }
            ImportMany => {
                self.rect(1.5, 9.0, 8.5, 14.5, false);
                self.rect(7.5, 9.0, 14.5, 14.5, false);
                self.arrow((4.0, 1.0), (4.0, 7.5), true);
                self.arrow((11.0, 1.0), (11.0, 7.5), true);
            }
            Print => {
                self.rect(3.5, 1.5, 12.5, 5.5, false);
                self.rect(1.5, 5.5, 14.5, 11.5, false);
                self.fill_rect(4.0, 9.0, 12.0, 14.5, true);
            }
            Duplicate => {
                self.rect(2.0, 2.0, 9.5, 10.5, false);
                self.rect(6.0, 5.5, 13.5, 14.0, true);
            }
            PanelLeft => {
                self.rect(2.0, 2.5, 14.0, 13.5, false);
                self.fill_rect(2.0, 2.5, 6.0, 13.5, true);
            }
            PanelRight => {
                self.rect(2.0, 2.5, 14.0, 13.5, false);
                self.fill_rect(10.0, 2.5, 14.0, 13.5, true);
            }
            LogLines => {
                self.rect(2.0, 2.5, 14.0, 13.5, false);
                for y in [5.5, 8.0, 10.5] {
                    self.line(&[(4.5, y), (11.5, y)], true);
                }
            }
            AddColumns => {
                self.rect(1.5, 3.0, 11.0, 13.0, false);
                self.fill_rect(1.5, 3.0, 11.0, 6.0, true);
                self.line(&[(5.0, 3.0), (5.0, 13.0)], false);
                self.line(&[(8.0, 3.0), (8.0, 13.0)], false);
                self.line(&[(12.5, 8.0), (15.5, 8.0)], true);
                self.line(&[(14.0, 6.5), (14.0, 9.5)], true);
            }
            Sigma => {
                self.line(&[(12.5, 3.0), (4.0, 3.0), (8.5, 8.0), (4.0, 13.0), (12.5, 13.0)], false);
            }
            SortUp | SortDown => {
                let up = icon == SortUp;
                let (a, b) = if up { (3.0, 12.0) } else { (12.0, 3.0) };
                self.arrow((4.0, a), (4.0, b), true);
                for (i, len) in [3.0, 6.0, 9.0].iter().enumerate() {
                    let y = if up { 12.0 - 4.0 * i as f32 } else { 4.0 + 4.0 * i as f32 };
                    self.line(&[(7.0, y), (7.0 + len, y)], false);
                }
            }
            Fx => {
                self.text((8.0, 8.0), "f(x)", 9.5, false);
                self.line(&[(2.0, 14.0), (14.0, 14.0)], true);
            }
            Filter => {
                self.fill(&[(2.0, 2.5), (14.0, 2.5), (9.0, 8.5), (9.0, 14.0), (7.0, 12.5), (7.0, 8.5)], true);
            }
            Letter(ch) => {
                self.text((8.0, 8.0), &ch.to_string(), 12.5, false);
                self.line(&[(3.0, 14.5), (13.0, 14.5)], true);
            }
            ErrorBar => {
                self.line(&[(8.0, 2.0), (8.0, 14.0)], false);
                self.line(&[(5.0, 2.0), (11.0, 2.0)], false);
                self.line(&[(5.0, 14.0), (11.0, 14.0)], false);
                self.dot((8.0, 8.0), 2.2, true);
            }
            Tag => {
                self.closed(&[(2.0, 8.0), (8.0, 2.0), (14.0, 2.0), (14.0, 8.0), (8.0, 14.0)], false);
                self.dot((11.0, 5.0), 1.4, true);
            }
            Disregard => {
                self.circle((8.0, 8.0), 5.5, false);
                self.line(&[(4.0, 12.0), (12.0, 4.0)], true);
            }
            Cut => {
                self.line(&[(4.0, 12.0), (11.0, 1.5)], false);
                self.line(&[(12.0, 12.0), (5.0, 1.5)], false);
                self.circle((4.0, 12.5), 2.0, true);
                self.circle((12.0, 12.5), 2.0, true);
            }
            Copy => {
                self.rect(2.0, 1.5, 9.5, 10.5, false);
                self.rect(6.0, 5.0, 13.5, 14.5, true);
            }
            Paste => {
                self.rect(2.5, 3.0, 13.5, 14.5, false);
                self.fill_rect(5.5, 1.0, 10.5, 4.5, true);
                self.line(&[(5.0, 8.0), (11.0, 8.0)], false);
                self.line(&[(5.0, 11.0), (11.0, 11.0)], false);
            }
            Undo | Redo => {
                let pen = Pen { mirror: icon == Redo, ..*self };
                let pts = pen.arc((8.0, 9.5), 4.5, -170.0, 20.0, false);
                let s = pts[0];
                pen.fill(&[(s.0 - 3.5, s.1 + 1.0), (s.0 + 3.0, s.1 + 1.0), (s.0 - 0.5, s.1 - 3.5)], true);
            }
            Cascade => {
                self.rect(1.5, 1.5, 10.0, 9.0, false);
                self.fill_rect(1.5, 1.5, 10.0, 3.5, false);
                self.rect(5.5, 6.0, 14.5, 14.0, true);
                self.fill_rect(5.5, 6.0, 14.5, 8.0, true);
            }
            TileH => {
                self.rect(2.0, 2.0, 14.0, 7.0, false);
                self.rect(2.0, 9.0, 14.0, 14.0, true);
            }
            TileV => {
                self.rect(2.0, 2.0, 7.0, 14.0, false);
                self.rect(9.0, 2.0, 14.0, 14.0, true);
            }
            Bold => {
                // egui has no bold face: the letter is drawn twice, a little apart.
                self.text((7.7, 8.0), "B", 13.0, false);
                self.text((8.4, 8.0), "B", 13.0, false);
            }
            Italic => {
                self.line(&[(10.0, 2.5), (6.0, 13.5)], false);
                self.line(&[(8.0, 2.5), (12.0, 2.5)], true);
                self.line(&[(4.0, 13.5), (8.0, 13.5)], true);
            }
            Underline => {
                self.line(&[(4.5, 2.5), (4.5, 8.0), (8.0, 11.0), (11.5, 8.0), (11.5, 2.5)], false);
                self.line(&[(3.0, 14.0), (13.0, 14.0)], true);
            }
            Superscript => {
                self.text((6.0, 10.0), "x", 11.0, false);
                self.text((12.5, 4.0), "2", 8.0, true);
            }
            Subscript => {
                self.text((6.0, 6.5), "x", 11.0, false);
                self.text((12.5, 12.5), "2", 8.0, true);
            }
            Greek => self.text((8.0, 8.0), "\u{3b1}\u{3b2}", 11.0, false),
            Bigger => {
                self.text((6.5, 9.0), "A", 12.0, false);
                self.arrow((13.0, 7.0), (13.0, 2.0), true);
            }
            Smaller => {
                self.text((6.5, 9.0), "A", 9.5, false);
                self.arrow((13.0, 9.0), (13.0, 14.0), true);
            }
            FontColor => {
                self.text((8.0, 7.5), "A", 12.0, false);
                self.fill_rect(3.0, 12.5, 13.0, 15.0, true);
            }
            FillColor => {
                self.closed(&[(3.0, 8.0), (8.0, 2.5), (12.5, 7.0), (7.5, 12.5)], false);
                self.fill_rect(2.5, 13.0, 13.5, 15.5, true);
            }
            LineColor => {
                self.line(&[(3.0, 11.5), (11.0, 2.5)], false);
                self.fill_rect(2.5, 13.0, 13.5, 15.5, true);
            }
            Pointer => {
                self.fill(
                    &[(4.0, 1.5), (4.0, 12.5), (7.0, 9.5), (9.5, 14.5), (11.0, 13.5), (8.5, 8.5), (12.0, 8.5)],
                    false,
                );
            }
            ZoomIn | ZoomOut => {
                self.circle((6.5, 6.5), 4.5, false);
                self.line(&[(10.0, 10.0), (14.5, 14.5)], false);
                self.line(&[(4.0, 6.5), (9.0, 6.5)], true);
                if icon == ZoomIn {
                    self.line(&[(6.5, 4.0), (6.5, 9.0)], true);
                }
            }
            WholePage => {
                self.rect(3.0, 1.5, 13.0, 14.5, false);
                self.rect(5.0, 4.0, 11.0, 12.0, true);
            }
            Rescale => {
                self.rect(5.0, 5.0, 11.0, 11.0, false);
                self.arrow((4.5, 4.5), (1.5, 1.5), true);
                self.arrow((11.5, 4.5), (14.5, 1.5), true);
                self.arrow((4.5, 11.5), (1.5, 14.5), true);
                self.arrow((11.5, 11.5), (14.5, 14.5), true);
            }
            Exchange => {
                self.arrow((2.0, 5.0), (13.0, 5.0), false);
                self.arrow((14.0, 11.0), (3.0, 11.0), true);
            }
            Layer | LayerTop | LayerRight | LayerBoth => {
                let top = matches!(icon, LayerTop | LayerBoth);
                let right = matches!(icon, LayerRight | LayerBoth);
                self.line(&[(2.0, 2.0), (2.0, 14.0), (14.0, 14.0)], false);
                if top {
                    self.line(&[(2.0, 2.0), (14.0, 2.0)], true);
                }
                if right {
                    self.line(&[(14.0, 2.0), (14.0, 14.0)], true);
                }
                if !top && !right {
                    self.line(&[(5.0, 11.0), (8.0, 7.0), (12.0, 9.0)], true);
                }
            }
            Inset | InsetData => {
                self.rect(1.5, 1.5, 14.5, 14.5, false);
                self.rect(7.5, 2.5, 13.5, 8.5, true);
                if icon == InsetData {
                    self.line(&[(9.0, 7.0), (10.5, 4.5), (12.0, 6.0)], true);
                }
            }
            DataReader => {
                self.circle((8.0, 8.0), 4.0, false);
                self.line(&[(8.0, 1.0), (8.0, 15.0)], true);
                self.line(&[(1.0, 8.0), (15.0, 8.0)], true);
            }
            Text => {
                self.line(&[(3.0, 3.5), (13.0, 3.5)], false);
                self.line(&[(8.0, 3.5), (8.0, 13.5)], false);
                self.line(&[(6.0, 13.5), (10.0, 13.5)], true);
            }
            Arrow => self.arrow((3.0, 13.0), (13.0, 3.0), false),
            Line => {
                self.line(&[(2.5, 13.5), (13.5, 2.5)], false);
                self.dot((2.5, 13.5), 1.5, true);
                self.dot((13.5, 2.5), 1.5, true);
            }
            Rectangle => {
                self.rect(3.0, 4.0, 13.0, 12.0, false);
                for p in [(3.0, 4.0), (13.0, 4.0), (3.0, 12.0), (13.0, 12.0)] {
                    self.dot(p, 1.3, true);
                }
            }
            Circle => {
                let pts: Vec<P> = (0..24)
                    .map(|k| {
                        let t = std::f32::consts::TAU * k as f32 / 24.0;
                        (8.0 + 5.5 * t.cos(), 8.0 + 5.5 * t.sin())
                    })
                    .collect();
                self.closed(&pts, false);
                for p in [(2.5, 8.0), (13.5, 8.0), (8.0, 2.5), (8.0, 13.5)] {
                    self.dot(p, 1.3, true);
                }
            }
            Region => {
                // a lasso: a closed freeform outline
                self.closed(
                    &[
                        (3.0, 6.0),
                        (6.0, 2.5),
                        (10.5, 3.5),
                        (13.5, 7.0),
                        (11.0, 10.0),
                        (12.5, 13.5),
                        (7.0, 12.5),
                        (3.5, 11.0),
                    ],
                    false,
                );
            }
            Slope => {
                self.line(&[(2.5, 13.5), (13.5, 4.5)], false);
                self.line(&[(2.5, 13.5), (13.5, 13.5), (13.5, 4.5)], true);
                self.dot((2.5, 13.5), 1.5, true);
                self.dot((13.5, 4.5), 1.5, true);
            }
            Hand => {
                self.closed(
                    &[
                        (4.0, 8.0),
                        (4.0, 4.0),
                        (6.0, 4.0),
                        (6.0, 2.5),
                        (8.0, 2.5),
                        (8.0, 4.0),
                        (10.0, 4.0),
                        (12.0, 7.0),
                        (12.0, 11.0),
                        (9.0, 14.5),
                        (6.0, 14.5),
                    ],
                    false,
                );
                self.line(&[(6.0, 8.0), (6.0, 11.0)], true);
            }
            PlotLine => {
                self.axes();
                self.line(&[(4.0, 11.0), (7.0, 6.0), (10.0, 9.0), (14.0, 3.0)], true);
            }
            PlotScatter => {
                self.axes();
                for p in [(5.0, 10.5), (7.0, 7.0), (9.0, 9.5), (11.5, 5.0), (13.0, 7.0)] {
                    self.dot(p, 1.5, true);
                }
            }
            PlotLineSymbol => {
                self.axes();
                let pts = [(5.0, 10.5), (8.0, 6.0), (10.5, 9.0), (13.5, 3.5)];
                self.line(&pts, true);
                for p in pts {
                    self.dot(p, 1.6, false);
                }
            }
            PlotColumn => {
                self.axes();
                self.fill_rect(4.0, 8.0, 6.5, 14.0, true);
                self.fill_rect(7.5, 4.0, 10.0, 14.0, true);
                self.fill_rect(11.0, 6.5, 13.5, 14.0, true);
            }
            PlotBar => {
                self.axes();
                self.fill_rect(2.0, 3.0, 9.0, 5.5, true);
                self.fill_rect(2.0, 6.5, 13.5, 9.0, true);
                self.fill_rect(2.0, 10.0, 6.5, 12.5, true);
            }
            PlotPie => {
                self.circle((8.0, 8.0), 6.0, false);
                self.fill(&[(8.0, 8.0), (8.0, 2.0), (12.2, 3.8), (14.0, 8.0)], true);
            }
            PlotArea => {
                self.axes();
                let top = [(3.0, 11.0), (6.5, 6.0), (10.0, 9.0), (14.0, 4.0)];
                for w in top.windows(2) {
                    self.fill(&[w[0], w[1], (w[1].0, 14.0), (w[0].0, 14.0)], true);
                }
            }
            PlotStackedArea => {
                self.axes();
                let top = [(3.0, 8.0), (6.5, 5.0), (10.0, 7.0), (14.0, 3.0)];
                let mid = [(3.0, 11.0), (6.5, 9.0), (10.0, 10.5), (14.0, 8.0)];
                for (w, v) in top.windows(2).zip(mid.windows(2)) {
                    self.fill(&[w[0], w[1], v[1], v[0]], false);
                    self.fill(&[v[0], v[1], (v[1].0, 14.0), (v[0].0, 14.0)], true);
                }
            }
            PlotHlc => {
                for (x, hi, lo, cl) in [(4.0, 3.0, 9.0, 7.0), (8.0, 5.0, 12.0, 8.0), (12.0, 2.0, 8.0, 4.0)] {
                    self.line(&[(x, hi), (x, lo)], false);
                    self.line(&[(x, cl), (x + 2.5, cl)], true);
                }
            }
            PlotBox => {
                self.rect(4.0, 5.0, 12.0, 11.0, false);
                self.line(&[(4.0, 8.0), (12.0, 8.0)], true);
                self.line(&[(8.0, 1.5), (8.0, 5.0)], false);
                self.line(&[(8.0, 11.0), (8.0, 14.5)], false);
            }
            PlotViolinBox => {
                // Our own drawing: a violin outline, mirrored at x = 8, with a box inside.
                self.closed(
                    &[
                        (8.0, 1.5),
                        (9.5, 4.0),
                        (12.5, 7.5),
                        (10.5, 10.5),
                        (9.0, 12.5),
                        (8.0, 14.5),
                        (7.0, 12.5),
                        (5.5, 10.5),
                        (3.5, 7.5),
                        (6.5, 4.0),
                    ],
                    false,
                );
                self.fill_rect(7.0, 6.0, 9.0, 10.0, true);
            }
            PlotHistogram => {
                self.axes();
                self.fill_rect(3.0, 10.0, 6.0, 14.0, true);
                self.fill_rect(6.0, 4.0, 9.0, 14.0, true);
                self.fill_rect(9.0, 7.0, 12.0, 14.0, true);
                self.fill_rect(12.0, 11.0, 14.5, 14.0, true);
            }
            PlotBubble => {
                self.axes();
                self.circle((6.0, 10.0), 2.5, true);
                self.circle((11.0, 6.0), 3.8, true);
                self.dot((12.5, 12.0), 1.3, false);
            }
            PlotPolar => {
                self.circle((8.0, 8.0), 6.5, false);
                self.circle((8.0, 8.0), 3.2, false);
                self.line(&[(1.5, 8.0), (14.5, 8.0)], false);
                self.line(&[(8.0, 1.5), (8.0, 14.5)], false);
                self.line(&[(8.0, 8.0), (10.0, 6.0), (12.0, 7.0), (13.0, 3.5)], true);
            }
            PlotTernary => {
                self.closed(&[(8.0, 1.5), (14.5, 13.5), (1.5, 13.5)], false);
                self.dot((8.0, 9.0), 1.8, true);
            }
            PlotRadar => {
                self.closed(&[(8.0, 1.5), (14.0, 6.0), (11.5, 13.5), (4.5, 13.5), (2.0, 6.0)], false);
                self.closed(&[(8.0, 5.0), (11.0, 7.0), (10.0, 11.0), (6.0, 10.0), (5.0, 7.0)], true);
            }
            AlignLeft => {
                self.line(&[(2.5, 1.5), (2.5, 14.5)], false);
                self.fill_rect(4.0, 3.5, 14.0, 6.5, true);
                self.fill_rect(4.0, 9.5, 10.0, 12.5, true);
            }
            AlignRight => {
                self.line(&[(13.5, 1.5), (13.5, 14.5)], false);
                self.fill_rect(2.0, 3.5, 12.0, 6.5, true);
                self.fill_rect(6.0, 9.5, 12.0, 12.5, true);
            }
            AlignTop => {
                self.line(&[(1.5, 2.5), (14.5, 2.5)], false);
                self.fill_rect(3.5, 4.0, 6.5, 14.0, true);
                self.fill_rect(9.5, 4.0, 12.5, 10.0, true);
            }
            AlignBottom => {
                self.line(&[(1.5, 13.5), (14.5, 13.5)], false);
                self.fill_rect(3.5, 2.0, 6.5, 12.0, true);
                self.fill_rect(9.5, 6.0, 12.5, 12.0, true);
            }
            AlignCenterH => {
                self.line(&[(8.0, 1.5), (8.0, 14.5)], false);
                self.fill_rect(3.0, 3.5, 13.0, 6.5, true);
                self.fill_rect(5.0, 9.5, 11.0, 12.5, true);
            }
            AlignCenterV => {
                self.line(&[(1.5, 8.0), (14.5, 8.0)], false);
                self.fill_rect(3.5, 3.0, 6.5, 13.0, true);
                self.fill_rect(9.5, 5.0, 12.5, 11.0, true);
            }
            SameWidth => {
                self.rect(2.0, 3.0, 14.0, 6.0, true);
                self.rect(2.0, 10.0, 14.0, 13.0, true);
                self.arrow((8.0, 8.0), (14.0, 8.0), false);
                self.arrow((8.0, 8.0), (2.0, 8.0), false);
            }
            SameHeight => {
                self.rect(3.0, 2.0, 6.0, 14.0, true);
                self.rect(10.0, 2.0, 13.0, 14.0, true);
                self.arrow((8.0, 8.0), (8.0, 2.0), false);
                self.arrow((8.0, 8.0), (8.0, 14.0), false);
            }
            DistributeH => {
                // Two lines at the sides, three bars with equal gaps between them.
                self.line(&[(1.5, 1.5), (1.5, 14.5)], false);
                self.line(&[(14.5, 1.5), (14.5, 14.5)], false);
                self.fill_rect(3.0, 4.0, 5.0, 12.0, true);
                self.fill_rect(7.0, 4.0, 9.0, 12.0, true);
                self.fill_rect(11.0, 4.0, 13.0, 12.0, true);
            }
            DistributeV => {
                // The same turned: two lines at the top and bottom, three bars in a column.
                self.line(&[(1.5, 1.5), (14.5, 1.5)], false);
                self.line(&[(1.5, 14.5), (14.5, 14.5)], false);
                self.fill_rect(4.0, 3.0, 12.0, 5.0, true);
                self.fill_rect(4.0, 7.0, 12.0, 9.0, true);
                self.fill_rect(4.0, 11.0, 12.0, 13.0, true);
            }
            Front => {
                self.rect(2.0, 2.0, 10.0, 10.0, false);
                self.fill_rect(6.0, 6.0, 14.0, 14.0, true);
            }
            Back => {
                self.fill_rect(2.0, 2.0, 10.0, 10.0, true);
                self.rect(6.0, 6.0, 14.0, 14.0, false);
            }
            MoveFirst | MoveLeft | MoveRight | MoveLast => {
                // A column (accent) with an arrow away from it; First and Last put a bar at the arrow's end.
                let to_left = matches!(icon, MoveFirst | MoveLeft);
                let x0 = if to_left { 10.0 } else { 2.5 };
                self.fill_rect(x0, 3.0, x0 + 3.5, 13.0, true);
                let (from, to) = if to_left { ((x0 - 1.0, 8.0), (2.5, 8.0)) } else { ((x0 + 4.5, 8.0), (14.0, 8.0)) };
                self.arrow(from, to, false);
                if matches!(icon, MoveFirst | MoveLast) {
                    let bar_x = if to_left { 1.5 } else { 14.5 };
                    self.line(&[(bar_x, 3.0), (bar_x, 13.0)], false);
                }
            }
            SwapColumns => {
                // Two columns, an arrow each way: right above, left below.
                self.rect(1.5, 3.0, 5.5, 13.0, false);
                self.fill_rect(10.5, 3.0, 14.5, 13.0, true);
                self.arrow((6.5, 6.0), (9.5, 6.0), false);
                self.arrow((9.5, 10.0), (6.5, 10.0), true);
            }
            Sparkline => {
                // A cell frame with a small zigzag line.
                self.rect(1.5, 2.5, 14.5, 13.5, false);
                self.line(&[(3.5, 10.5), (6.0, 6.5), (8.5, 9.5), (11.0, 5.0), (12.5, 7.0)], true);
            }
            MaskRange | UnmaskRange => {
                // A grid with a block in its middle: filled for Mask Range, an outline for Unmask Range.
                self.line(&[(1.5, 5.5), (14.5, 5.5)], false);
                self.line(&[(1.5, 10.5), (14.5, 10.5)], false);
                self.line(&[(5.5, 1.5), (5.5, 14.5)], false);
                self.line(&[(10.5, 1.5), (10.5, 14.5)], false);
                if icon == MaskRange {
                    self.fill_rect(5.5, 5.5, 10.5, 10.5, true);
                } else {
                    self.rect(5.5, 5.5, 10.5, 10.5, true);
                }
            }
            MaskColour => {
                // A block with three dots beside it: the colour of the mask.
                self.fill_rect(2.5, 4.5, 9.0, 11.5, true);
                for y in [4.0, 8.0, 12.0] {
                    self.dot((12.5, y), 1.2, false);
                }
            }
            Eye => {
                // An eye: two arcs and a pupil.
                self.line(&[(1.5, 8.0), (4.0, 4.5), (8.0, 3.5), (12.0, 4.5), (14.5, 8.0)], false);
                self.line(&[(1.5, 8.0), (4.0, 11.5), (8.0, 12.5), (12.0, 11.5), (14.5, 8.0)], false);
                self.dot((8.0, 8.0), 2.2, true);
            }
            MaskSwap => {
                // A filled block and an outline with an arrow from one to the other.
                self.fill_rect(1.5, 5.5, 5.5, 10.5, true);
                self.rect(10.5, 5.5, 14.5, 10.5, false);
                self.arrow((6.5, 8.0), (9.5, 8.0), true);
            }
            MaskOff => {
                // The block with a line through it: masking is off.
                self.fill_rect(3.0, 4.0, 13.0, 12.0, true);
                self.line(&[(1.5, 13.5), (14.5, 2.5)], false);
            }
            Group => {
                self.rect(1.5, 1.5, 14.5, 14.5, true);
                self.fill_rect(4.0, 4.0, 8.0, 8.0, false);
                self.fill_rect(8.0, 8.0, 12.0, 12.0, false);
            }
            Ungroup => {
                self.rect(2.0, 2.0, 7.0, 7.0, false);
                self.rect(9.0, 9.0, 14.0, 14.0, false);
                self.line(&[(9.0, 2.0), (14.0, 2.0), (14.0, 7.0)], true);
                self.line(&[(7.0, 14.0), (2.0, 14.0), (2.0, 9.0)], true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menus::{Entry, WindowKind};

    fn buttons() -> Vec<(Bar, &'static Button)> {
        Bar::ALL
            .iter()
            .flat_map(|bar| {
                items(*bar).iter().filter_map(move |i| match i {
                    Item::Button(b) => Some((*bar, b)),
                    _ => None,
                })
            })
            .collect()
    }

    fn walk(entries: &[Entry], f: &mut dyn FnMut(&menus::Item)) {
        for e in entries {
            match e {
                Entry::Item(i) => f(i),
                Entry::Submenu(s) => walk(&s.entries, f),
                _ => {}
            }
        }
    }

    #[test]
    fn every_button_with_a_command_sends_the_command_of_the_menu_entry_it_is_named_after() {
        for (bar, button) in buttons() {
            let Some(cmd) = &button.cmd else { continue };
            if is_tool(cmd) || is_order(cmd) || is_bar_only(cmd) {
                assert!(button.menu.is_empty(), "{}: tools have no menu entry", button.tip);
                continue;
            }
            // Origin's Add New Columns button adds one column where the menu entry asks how many (T305).
            let wanted = if *cmd == Cmd::AddOneColumn { &Cmd::AddColumns } else { cmd };
            let mut found = false;
            // The column bar's buttons are named after the menu bar's Set As and Mask entries and the
            // column's right-click menu (Move Columns, Swap Columns, Add or Update Sparklines).
            let mut check = |item: &menus::Item| {
                let name = menus::plain(&item.label);
                if name.trim_end_matches("...") == button.menu && item.cmd.as_ref() == Some(wanted) {
                    found = true;
                }
            };
            for kind in [WindowKind::None, WindowKind::Workbook, WindowKind::Graph] {
                for m in menus::bar(kind) {
                    walk(&m.entries, &mut check);
                }
            }
            walk(&menus::column_header_menu(), &mut check);
            assert!(found, "{} > {}: no menu entry {:?} with the command {cmd:?}", bar.name(), button.tip, button.menu);
        }
    }

    #[test]
    fn buttons_without_a_command_are_greyed_and_tools_are_only_on_the_tools_bar() {
        for (bar, button) in buttons() {
            assert!(!button.on, "{}: {}", bar.name(), button.tip);
            match &button.cmd {
                Some(cmd) if is_tool(cmd) => assert_eq!(bar, Bar::Tools, "{}", button.tip),
                Some(cmd) if is_order(cmd) => assert_eq!(bar, Bar::ObjectEdit, "{}", button.tip),
                Some(cmd) if is_bar_only(cmd) => assert!(button.menu.is_empty(), "{}", button.tip),
                Some(_) => assert!(!button.menu.is_empty(), "{}: {} has no menu name", bar.name(), button.tip),
                None => {}
            }
        }
    }

    #[test]
    fn neighbouring_buttons_of_a_bar_have_different_accents() {
        for bar in Bar::ALL {
            let colours: Vec<Color32> =
                buttons().into_iter().filter(|(b, _)| *b == bar).map(|(b, button)| accent(b, button.icon)).collect();
            assert!(colours.windows(2).all(|w| w[0] != w[1]), "{}: {colours:?}", bar.name());
        }
    }

    #[test]
    fn the_bars_hold_origins_buttons_in_origins_order() {
        let tips = |bar| {
            items(bar)
                .iter()
                .filter_map(|i| match i {
                    Item::Button(b) => Some(b.tip),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(&tips(Bar::Graphs2D)[..5], ["Line", "Scatter", "Line + Symbol", "Column", "Bar"]);
        let graphs = tips(Bar::Graphs2D);
        let box_chart = graphs.iter().position(|t| *t == "Box Chart").expect("Box Chart");
        assert_eq!(graphs[box_chart + 1], "Violin with Box", "beside Box Chart (T37)");
        assert_eq!(&tips(Bar::Tools)[..4], ["Pointer", "Scale In", "Scale Out", "Rescale"]);
        assert_eq!(
            &tips(Bar::Tools)[4..],
            ["Data Reader", "Text", "Arrow", "Line", "Rectangle", "Circle", "Region", "Slope", "Pan"]
        );
        assert_eq!(&tips(Bar::Edit)[..3], ["Cut", "Copy", "Paste"]);
        assert_eq!(&tips(Bar::Standard)[..2], ["New Project", "New Workbook"]);
        assert!(!tips(Bar::Standard).contains(&"Set as X"), "the Set as buttons moved to the Column bar");
        assert_eq!(
            tips(Bar::Column),
            [
                "Set as X",
                "Set as Y",
                "Set as Z",
                "Set as Y Error Bars",
                "Set as Labels",
                "Set as Disregard",
                "Set as Grouping",
                "Set as Subject",
                "Move to First",
                "Move Left",
                "Move Right",
                "Move to Last",
                "Swap Columns",
                "Add Sparkline",
            ]
        );
        assert_eq!(
            tips(Bar::Mask),
            ["Mask Range", "Unmask Range", "Change Mask Color", "Hide Masked Points", "Swap Mask", "Disable Masking"]
        );
        assert_eq!(Bar::ALL.len(), 9, "the Column and Mask bars join the seven");
    }

    #[test]
    fn tooltips_are_distinct_within_a_bar() {
        for bar in Bar::ALL {
            let mut seen = HashSet::new();
            for (b, button) in buttons() {
                if b == bar {
                    assert!(seen.insert(button.tip), "{}: {} twice", bar.name(), button.tip);
                }
            }
        }
    }

    #[test]
    fn hiding_and_showing_a_bar_is_remembered() {
        let mut t = Toolbars::default();
        assert!(Bar::ALL.iter().all(|b| t.shown(*b)));
        t.set(Bar::Tools, false);
        assert!(!t.shown(Bar::Tools) && t.shown(Bar::Standard));
        assert!(t.any(&[Bar::Tools, Bar::Standard]) && !t.any(&[Bar::Tools]));
        t.set(Bar::Tools, true);
        assert!(t.shown(Bar::Tools));
    }

    /// A file of its own in the temporary folder, for one test (never the settings folder of the user).
    fn file(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("argos-app-toolbars-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("toolbars.json")
    }

    #[test]
    fn the_hidden_bars_are_written_and_read_back_at_the_next_start() {
        let path = file("round");
        let _ = std::fs::remove_file(&path);
        let mut t = Toolbars::load(Some(path.clone()));
        assert!(t.shown(Bar::Mask), "nothing is hidden without a file");
        t.set(Bar::Mask, false);
        t.set(Bar::Standard, false);
        t.save().unwrap();
        let back = Toolbars::load(Some(path.clone()));
        assert!(!back.shown(Bar::Mask) && !back.shown(Bar::Standard));
        assert!(back.shown(Bar::Column) && back.shown(Bar::Edit));
        // Shown again is saved as shown: the file holds only the hidden bars.
        let mut back = back;
        back.set(Bar::Mask, true);
        back.save().unwrap();
        assert!(Toolbars::load(Some(path)).shown(Bar::Mask));
    }

    #[test]
    fn a_broken_newer_or_unknown_file_hides_nothing_and_unknown_names_are_skipped() {
        let path = file("broken");
        for text in ["not json at all", r#"{"version":2,"hidden":["Mask"]}"#, r#"{"hidden":["Mask"]}"#, "[]"] {
            std::fs::write(&path, text).unwrap();
            let t = Toolbars::load(Some(path.clone()));
            assert!(Bar::ALL.iter().all(|b| t.shown(*b)), "nothing hidden from {text}");
        }
        // Valid JSON that would hide Mask, but too long to be read.
        let padded = format!(r#"{{"version":1,"hidden":["Mask"],"pad":"{}"}}"#, " ".repeat(MAX_BYTES as usize));
        std::fs::write(&path, padded).unwrap();
        assert!(Toolbars::load(Some(path.clone())).shown(Bar::Mask), "a file over the size limit is ignored");
        std::fs::write(&path, r#"{"version":1,"hidden":["No such bar","Mask",3,null]}"#).unwrap();
        let t = Toolbars::load(Some(path));
        assert!(!t.shown(Bar::Mask));
        assert!(Bar::ALL.iter().filter(|b| **b != Bar::Mask).all(|b| t.shown(*b)));
    }

    #[test]
    fn a_toolbars_file_that_cannot_be_written_is_a_warning_not_a_failure() {
        // The parent of the settings file is a plain file, so no file can be made in it.
        let blocker = file("blocked");
        std::fs::write(&blocker, "not a folder").unwrap();
        let t = Toolbars::load(Some(blocker.join("toolbars.json")));
        assert!(t.save().is_err());
        // Without a file nothing is written and nothing fails.
        assert!(Toolbars::load(None).save().is_ok());
    }
}
