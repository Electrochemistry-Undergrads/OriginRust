//! Graph windows of an `.opj` file turned into [`argos_core::graph::Graph`] (spec section 10).
//!
//! What is read: the page size, for each layer the frame, the X and Y axis ranges, scale type,
//! tick settings and tick label size, the axis titles and free text labels, whether a legend
//! exists, and for each plotted curve the worksheet columns, the plot type, colours, line width
//! and style and the symbol shape and size. Anything that cannot be read gets a default and a
//! warning. Nothing here panics on short or odd records.

use super::details::{self, Tint, tint};
use super::field;
use super::objects::{self, Place};
use super::space3d;
use super::strings::field_text;
use super::window::{WinAnnotation, WinColumn, WinLayer, Window};
use argos_core::color::Color;
use argos_core::column::Designation;
use argos_core::distribution_look::{BoxLook, DistributionCurve, HistogramCurve};
use argos_core::graph::*;
use argos_core::ids::{ColumnId, WindowId};
use argos_core::point_style::PointColors;
use argos_core::shape::{Shape, ShapeKind};
use argos_core::template::{FieldTemplate, Template};
use std::collections::HashMap;

/// Page sizes in the window header are in 1/600 inch.
pub(super) const PAGE_UNITS_PER_INCH: f64 = 600.0;
/// Line widths and symbol sizes in curve records are in 1/500 point.
const CURVE_UNITS_PER_POINT: f64 = 500.0;

// Window header.
const PAGE_WIDTH_AT: usize = 0x23;
const PAGE_HEIGHT_AT: usize = 0x25;
/// The name of the template the graph was made from.
const TEMPLATE_NAME_AT: usize = 0x45;
const TEMPLATE_NAME_WIDTH: usize = 20;
pub(super) const PAGE_GRID_AT: usize = 0x34;
pub(super) const OBJECT_GRID_BIT: u8 = 0x02;
pub(super) const LAYER_GRID_BIT: u8 = 0x04;
pub(super) const MASTER_ITEMS_ON_SCREEN_BIT: u8 = 0x80;
pub(super) const AXIS_LAYER_ICONS_AT: usize = 0x69;
pub(super) const AXIS_LAYER_ICONS_BIT: u8 = 0x80;
pub(super) const USE_MASTER_ITEMS_AT: usize = 0x72;
pub(super) const USE_MASTER_ITEMS_BIT: u8 = 0x80;
// Layer header.
const LAYER_KIND_AT: usize = 0x02;
const LAYER_GRAPH_BIT: u8 = 0x01;
const X_MIN_AT: usize = 0x0F;
const X_MAX_AT: usize = 0x17;
const X_STEP_AT: usize = 0x1F;
const X_MINOR_AT: usize = 0x37;
const X_SCALE_AT: usize = 0x38;
const Y_MIN_AT: usize = 0x3A;
const Y_MAX_AT: usize = 0x42;
const Y_STEP_AT: usize = 0x4A;
const Y_MINOR_AT: usize = 0x62;
const Y_SCALE_AT: usize = 0x63;
const RECT_AT: usize = 0x71;
/// The Show Frame bit in the layer header (opj-format.md 10.2).
pub(super) const SHOW_FRAME_AT: usize = 0x8A;
pub(super) const SHOW_FRAME_BIT: u8 = 0x08;
// Axis blocks (groups x, y, z of six blocks each).
const AXIS_MINOR_GRID: usize = 0;
const AXIS_MAJOR_GRID: usize = 1;
/// The dash number of a grid line in its axis block.
const AXIS_GRID_DASH_AT: usize = 0x12;
const AXIS_LABELS: usize = 2;
const AXIS_LINE: usize = 3;
const AXIS_OPPOSITE_LABELS: usize = 4;
const AXIS_OPPOSITE: usize = 5;
/// Colour of the axis line in block 3: `F7 FF` means "automatic" (follows the plot).
const AXIS_COLOR_AT: usize = 0x0F;
const AXIS_AUTO_COLOR: u16 = 0xFFF7;
/// Bit of byte [`AXIS_FLAGS_AT`] in blocks 2 to 5 that shows the part (graphing spec 12.7).
const AXIS_SHOWN_BIT: u8 = 0x40;
const AXIS_FONT_AT: usize = 0x15;
/// Flags of the scales in the layer header, with the bit of a reversed axis (T744). The Y one was seen; X has the same
/// fields.
const X_FLAGS_AT: usize = 0x2D;
const Y_FLAGS_AT: usize = 0x58;
const AXIS_REVERSED_BIT: u8 = 0x08;
/// The rotation of the tick labels in tenths of a degree (T744).
const AXIS_LABEL_ANGLE_AT: usize = 0x13;
const AXIS_FLAGS_AT: usize = 0x26;
/// The background colour of a legend's style block (T478, measured with `legend.fillcolor`).
const LEGEND_FILL_AT: usize = 0x1A;
/// The layer background (T477, measured with `layer.color`): 2 at `0xA7` for a filled layer, the colour code
/// at `0x105`.
const LAYER_FILL_AT: usize = 0xA7;
const LAYER_FILL_CODE_AT: usize = 0x105;
/// The gradient of that background (T744): how many colours it has, and in the next byte its direction.
const LAYER_GRADIENT_AT: usize = 0xA8;
const LAYER_GRADIENT_BITS: u8 = 7;
const LAYER_TWO_COLORS: u8 = 5;
const LAYER_GRADIENT_ACROSS: u8 = 2;
/// How opaque the background is, 255 for a solid one.
const LAYER_OPACITY_AT: usize = 0x169;
/// The bit that piles up the column plots of a layer.
const LAYER_STACK_AT: usize = 0x68;
const LAYER_STACK_BIT: u8 = 0x20;
/// The rows a curve plots: the first and one past the last (u32 each, T476, measured in Origin 2016
/// with `set %C -b 3` and `-e 8`, which stored 2 and 8).
const CURVE_FIRST_ROW_AT: usize = 0x07;
const CURVE_END_ROW_AT: usize = 0x0B;
/// 3 in a curve that plots all rows of its data, 0 in one with a row range (T476).
const CURVE_ALL_ROWS_AT: usize = 0x1E6;
/// Style bits of the tick labels (T744): 2 italic, 4 underlined, 8 bold.
const AXIS_FONT_STYLE_AT: usize = 0x1A;
/// The two halves of the font code of the tick labels (see [`font_family`]).
const AXIS_FONT_CODE_AT: (usize, usize) = (0x17, 0x11);
/// The colour of the tick labels in blocks 2 and 4 and of the line in blocks 3 and 5, as four bytes.
const AXIS_COLOR_CODE_AT: usize = 0x16A;
const AXIS_FORMAT_AT: usize = 0x25;
/// Label type "date" in the low nibble of the format byte.
const AXIS_DATE_LABELS: u8 = 3;
const AXIS_CATEGORY_LABELS: u8 = 10;
/// The labels are the texts of the data set in the field that follows.
const AXIS_CELL_LABELS: u8 = 1;
const AXIS_LABEL_SET_AT: usize = 0x23;
const AXIS_FIXED_DECIMALS_BIT: u8 = 0x80;
const AXIS_LINE_WIDTH_AT: usize = 0x15;
const AXIS_TICKS_AT: usize = 0x25;
/// u16 in the axis line block: the major tick length in tenths of a point (opj-format.md 10.3).
const AXIS_MAJOR_LEN_AT: usize = 0x4A;
// Curve record.
pub(super) const CURVE_Y_AT: usize = 0x04;
/// Plot group bits of curve byte `0x06`: set on the first plot of a group and on the others.
pub(super) const CURVE_GROUP_AT: usize = 0x06;
const CURVE_GROUP_FIRST_BIT: u8 = 0x20;
const CURVE_GROUP_MEMBER_BIT: u8 = 0x10;
const CURVE_CONNECT_AT: usize = 0x11;
const CURVE_DASH_AT: usize = 0x12;
const CURVE_WIDTH_AT: usize = 0x15;
const CURVE_SHAPE_AT: usize = 0x17;
/// The connecting line runs up to the symbols; clear: it leaves a gap in front of them (T744).
const CURVE_JOINED_AT: usize = 0x13;
const CURVE_JOINED_BIT: u8 = 0x80;
const CURVE_SIZE_AT: usize = 0x19;
/// In a column plot the size field holds the bar width in percent of the X spacing, times 50.
const CURVE_BAR_WIDTH_PER_PERCENT: f64 = 50.0;
/// Origin's symbol interior number: 0 solid, 1 open, 2 to 11 the others (graphing 5.4, T323).
const CURVE_SYMBOL_FILL_AT: usize = 0x18;
pub(super) const CURVE_X_AT: usize = 0x23;
pub(super) const CURVE_TYPE_AT: usize = 0x4C;
pub(super) const CURVE_FILL_AT: usize = 0xC2;
/// The colour of the symbols (and the outline of column bars): a list position, a free colour or
/// "automatic" (spec 10.5).
const CURVE_LINE_COLOR_AT: usize = 0x132;
/// The colour of the line.
const CURVE_PLOT_LINE_COLOR_AT: usize = 0x16A;
/// Set when the fill colour was chosen.
const CURVE_FILL_FLAG_AT: usize = 0x1E;
const CURVE_FILL_FLAG_BIT: u8 = 0x10;
/// Bit `0x40` of this byte is set in a plot that is shown (T744).
const CURVE_SHOWN_AT: usize = 0x26;
const CURVE_SHOWN_BIT: u8 = 0x40;
/// Bit 2 of this byte turns "fill area under curve" on in a line plot (T744); the colour is the fill colour.
const CURVE_FILL_UNDER_AT: usize = 0x1C;
const CURVE_FILL_UNDER_BIT: u8 = 0x02;
/// 0 when the area under a curve reaches to the next plot, else it is closed from its last point to its first.
const CURVE_FILL_MODE_AT: usize = 0x84;
/// Gradient of a fill: `0x40` two colours, the second one at [`CURVE_GRADIENT_COLOR_AT`]; `0x20` one colour that ends
/// in the lightness written there in percent (T744).
const CURVE_GRADIENT_AT: usize = 0xC8;
const CURVE_GRADIENT_COLOR_AT: usize = 0xDA;
const GRADIENT_FROM_MIDDLE: u8 = 0x48;
/// The font of the data labels: its code, a turn in 1/10 degree, the size and the rest of the code, then the shift up
/// in percent of the size, the style bits and the colour (T744).
const LABEL_FONT_CODE_AT: (usize, usize) = (0x7C, 0x76);
const LABEL_ANGLE_AT: usize = 0x78;
const LABEL_SIZE_AT: usize = 0x7A;
const LABEL_SHIFT_AT: usize = 0x80;
const LABEL_STYLE_AT: usize = 0x83;
const LABEL_COLOR_AT: usize = 0x86;
/// Where the labels stand and, with this bit, that they are shown.
const LABEL_PLACE_AT: usize = 0x174;
const LABEL_SHOWN_BIT: u8 = 0x10;
/// Transparency of the line, the fill and the symbols, 255 for a part that is not visible at all (T744).
const CURVE_LINE_CLEAR_AT: usize = 0x9C;
const CURVE_FILL_CLEAR_AT: usize = 0x11E;
/// The width of the bars of a plot with this bit in the byte of the line connection (T744), in the unit of the size field.
const CURVE_BAR_WIDTH_AT: usize = 0x11A;
const CURVE_OWN_BAR_WIDTH: u8 = 1;
/// The thickness of the edge of a symbol in percent of its radius, 255 for the usual one (T744).
const CURVE_EDGE_AT: usize = 0x136;
const CURVE_SYMBOL_CLEAR_AT: usize = 0x139;
/// Offsets of a curve in a stacked layer, in axis units (graphing spec 13.10).
const CURVE_X_OFFSET_AT: usize = 0x1AA;
const CURVE_Y_OFFSET_AT: usize = 0x1CA;
/// The factor of the Y values of such a curve; that of the X values has not been seen.
const CURVE_Y_FACTOR_AT: usize = 0x1C2;
/// The outline of bars and boxes: its width, then its colour (T746).
const CURVE_BORDER_WIDTH_AT: usize = 0xD0;
const CURVE_BORDER_COLOR_AT: usize = 0xD2;
/// The hatch of a fill (T744): the colour, the number of the pattern and the width of its lines, with which their
/// distance grows; 250 is the usual width.
const CURVE_PATTERN_COLOR_AT: usize = 0xCA;
const CURVE_PATTERN_AT: usize = 0xCE;
const CURVE_PATTERN_WIDTH_AT: usize = 0xC6;
const PATTERN_WIDTH_USUAL: f64 = 250.0;
/// Symbol sizes in this range are no sizes but say that a column holds the sizes (T744).
const CURVE_SIZE_FACTOR_AT: usize = 0x56;
const SIZE_FROM_COLUMN: std::ops::RangeInclusive<u16> = 101..=163;
/// Origin's "no value" double.
const NO_VALUE: f64 = -1.23456789e-300;
// Annotation: header holds the rectangle and the name, block 1 the text style, block 2 the text.
const ANN_RECT_AT: usize = 0x03;
/// Plot types of the error plots (the byte at `CURVE_TYPE_AT`).
const Y_ERROR_TYPE: u8 = 231;
const X_ERROR_TYPE: u8 = 233;
/// The data set that an error plot names as the X data of the plot it belongs to (T743).
const CURVE_ERROR_OWNER_X_AT: usize = 0x4D;
/// Flag byte in the header of an annotation: an object that is not drawn (T743).
const ANN_FLAGS_AT: usize = 0x28;
/// The low bits of that byte: what the object is attached to and scaled with.
const ANN_ATTACH_KIND: u8 = 0x03;
const ATTACHED_TO_PAGE: u8 = 1;
/// A title whose place follows the tick labels; it is clear after the title was moved by hand.
const ANN_AUTO_PLACE: u8 = 0x10;
const ANN_HIDDEN_BIT: u8 = 0x10;
/// Class of an annotation (the third byte of its header): 6 is a setting whose text is in block 1.
const ANN_CLASS_AT: usize = 0x02;
const ANN_CLASS_SETTING: u8 = 6;
/// The place of a text object, two doubles in the units of its attachment (T744).
const ANN_ANCHOR_AT: usize = 0x13;
const ANN_FONT_CODE_AT: (usize, usize) = (0x06, 0x00);
/// The factor that all fonts, symbols and line widths of the layer are drawn with, 1 for the first layer and smaller in
/// an inset (T744).
pub(super) const LAYER_SCALE_AT: usize = 0x8B;
const ANN_NAME_WIDTH: usize = 24;
/// Sizes of the style block of a text object: 102 bytes up to Origin 2017, 103 and 111 in newer versions,
/// which add to its end (T743).
const TEXT_STYLE_LEN: std::ops::RangeInclusive<usize> = 102..=112;
pub(super) const ANN_COLOR_AT: usize = 0x6b;
pub(super) const COLOR_AUTO: [u8; 4] = [0xf7, 0xff, 0xff, 0xff];
/// The layer header byte that holds the 1-based number of the layer this one is linked to.
const LAYER_LINK_AT: usize = 0xAB;
const ANN_FONT_AT: usize = 0x04;
const ANN_ANGLE_AT: usize = 0x02;

/// Font families by their code in the file, a number made from the name (T744). The rule is not known; these were found
/// from Origin's pictures of the graphs. 0 is the default font.
const FONT_CODES: [(u32, &str); 4] =
    [(0x6E69_45B3, "Times New Roman"), (0x6CE9_2220, "Arial"), (0x61AF_3002, "Cambria"), (0x6C76_3312, SYMBOL_FONT)];
/// The Greek letters by their Latin keys; the text of such a font is written with `\g()`.
const SYMBOL_FONT: &str = "Symbol";

/// The family of the font code whose low and high halves stand at `at`.
pub(super) fn font_family(b: &[u8], at: (usize, usize)) -> Option<&'static str> {
    let code = u32::from(u16_at(b, at.1)) << 16 | u32::from(u16_at(b, at.0));
    FONT_CODES.iter().find(|(c, _)| *c == code).map(|(_, name)| *name)
}

/// Origin's colour list: the number stored in a curve record is the position in this list.
pub(crate) const PALETTE: [(u8, u8, u8); 24] = [
    (0, 0, 0),
    (255, 0, 0),
    (0, 255, 0),
    (0, 0, 255),
    (0, 255, 255),
    (255, 0, 255),
    (255, 255, 0),
    (128, 128, 0),
    (0, 0, 128),
    (128, 0, 128),
    (128, 0, 0),
    (0, 128, 0),
    (0, 128, 128),
    (0, 0, 160),
    (255, 128, 0),
    (128, 0, 255),
    (255, 0, 128),
    (255, 255, 255),
    (192, 192, 192),
    (128, 128, 128),
    (255, 255, 128),
    (128, 255, 255),
    (255, 128, 255),
    (64, 64, 64),
];

fn palette_color(i: usize) -> Color {
    let (r, g, b) = PALETTE[i % PALETTE.len()];
    Color::rgb(r, g, b)
}

pub(super) fn u8_at(b: &[u8], at: usize) -> u8 {
    b.get(at).copied().unwrap_or(0)
}

pub(super) fn u16_at(b: &[u8], at: usize) -> u16 {
    match b.get(at..at + 2) {
        Some(s) => u16::from_le_bytes([s[0], s[1]]),
        None => 0,
    }
}

pub(super) fn u32_at(b: &[u8], at: usize) -> u32 {
    match b.get(at..at + 4) {
        Some(s) => u32::from_le_bytes([s[0], s[1], s[2], s[3]]),
        None => 0,
    }
}

pub(super) fn f64_at(b: &[u8], at: usize) -> f64 {
    match b.get(at..at + 8) {
        Some(s) => f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]),
        None => f64::NAN,
    }
}

/// The field plot of a matrix with Argos's usual settings.
pub(super) fn field_plot(source: FieldSource) -> Option<FieldPlot> {
    FieldTemplate::ContourFill.new_graph(WindowId(0), "", source).layers.remove(0).field
}

/// True for a window that holds a graph (spec section 10.0): its first layer header has the
/// graph-layer bit set and the layer carries axis blocks (an OpenGL 3D layer has none). Origin 8.x and older projects write
/// axis blocks for workbook and matrix layers too, so the blocks alone do not decide; the bit
/// is clear in every workbook and matrix layer seen.
pub(crate) fn is_graph(w: &Window) -> bool {
    w.layers.first().is_some_and(|l| {
        l.header.get(LAYER_KIND_AT).is_some_and(|b| b & LAYER_GRAPH_BIT != 0)
            && (l.axes.first().is_some_and(|g| g.len() >= 6) || space3d::is_3d(l))
    })
}

/// The columns that were imported from the data sets of the file.
pub(crate) struct Columns<'a> {
    /// By the 0-based position of the data set.
    pub of_set: &'a HashMap<usize, ColumnId>,
    /// By the name of the data set, `Book1_B`.
    pub named: &'a HashMap<String, ColumnId>,
    /// The blocks of cells that heat maps show, and what else is not a column.
    pub extras: &'a field::Extras,
}

/// [`build_from`] without the names of the data sets.
#[cfg(test)]
pub(crate) fn build(w: &Window, column_of_set: &HashMap<usize, ColumnId>, warnings: &mut Vec<String>) -> Graph {
    build_from(
        w,
        &Columns { of_set: column_of_set, named: &HashMap::new(), extras: &field::Extras::default() },
        warnings,
    )
}

/// Reads one graph window. `column_of_set` maps the 0-based position of a data set to the column
/// that was imported from it.
pub(crate) fn build_from(w: &Window, columns: &Columns, warnings: &mut Vec<String>) -> Graph {
    let mut notes: Vec<String> = Vec::new();
    let mut graph = Template::Line.new_graph(WindowId(0), &w.name);
    graph.long_name = w.label.clone();
    let (pw, ph) = (f64::from(u16_at(&w.header, PAGE_WIDTH_AT)), f64::from(u16_at(&w.header, PAGE_HEIGHT_AT)));
    if pw >= 100.0 && ph >= 100.0 {
        graph.page = Page {
            width_pt: pw / PAGE_UNITS_PER_INCH * 72.0,
            height_pt: ph / PAGE_UNITS_PER_INCH * 72.0,
            background: Color::WHITE,
            style: Default::default(),
        };
    } else {
        notes.push("the page size could not be read; a default size was used".into());
    }
    graph.page.style.axis_layer_icons =
        w.header.get(AXIS_LAYER_ICONS_AT).is_some_and(|flags| flags & AXIS_LAYER_ICONS_BIT != 0);
    graph.page.style.grid = match u8_at(&w.header, PAGE_GRID_AT) & (OBJECT_GRID_BIT | LAYER_GRID_BIT) {
        LAYER_GRID_BIT => PageGrid::Layer,
        OBJECT_GRID_BIT => PageGrid::Object,
        _ => PageGrid::Off,
    };
    graph.page.style.keep_frames = true;
    graph.page.style.master_items_on_screen = u8_at(&w.header, PAGE_GRID_AT) & MASTER_ITEMS_ON_SCREEN_BIT != 0;
    graph.page.style.use_master_items =
        w.header.get(USE_MASTER_ITEMS_AT).is_none_or(|flags| flags & USE_MASTER_ITEMS_BIT != 0);
    let template = graph.layers.remove(0);
    // a file that marks no plot of the graph as shown is taken to not have the mark
    let marks = w.layers.iter().flat_map(|l| &l.columns).any(is_marked_shown);
    let mut numbers = Vec::new();
    let template_name = field_text(&w.header, TEMPLATE_NAME_AT, TEMPLATE_NAME_WIDTH);
    for (k, layer) in w.layers.iter().enumerate() {
        let (mut built, places) =
            build_layer(layer, k == 0, marks, &template, &template_name, &graph.page, columns, &mut notes);
        numbers.push(places);
        let scale = f64_at(&layer.header, LAYER_SCALE_AT);
        if (scale - 1.0).abs() > 1e-6 && LayerElementScale::FIXED_RANGE.contains(&scale) {
            built.element_scale = LayerElementScale::Fixed(scale);
        }
        graph.layers.push(built);
    }
    renumber_legends(&mut graph, &numbers);
    link_right_y_layers(&mut graph, w);
    link_panels(&mut graph, w);
    if graph.layers.is_empty() {
        graph.layers.push(template);
        notes.push("it has no layers".into());
    }
    notes.sort();
    notes.dedup();
    for n in notes {
        warnings.push(format!("Graph '{}': {n}.", w.name));
    }
    graph
}

fn build_layer(
    layer: &WinLayer,
    first: bool,
    marks_shown: bool,
    template: &Layer,
    template_name: &str,
    page: &Page,
    columns: &Columns,
    notes: &mut Vec<String>,
) -> (Layer, Vec<Option<usize>>) {
    let mut out = template.clone();
    out.palette =
        Palette { colors: (0..PALETTE.len()).map(palette_color).collect(), mode: PaletteMode::Cycle, list: None };
    let h = &layer.header;
    out.display.show_frame = u8_at(h, SHOW_FRAME_AT) & SHOW_FRAME_BIT != 0;
    // T477: a filled layer (2 at 0xA7) has its background colour code at 0x105
    out.background = (u8_at(h, LAYER_FILL_AT) == 2).then(|| color_code(h, LAYER_FILL_CODE_AT)).flatten();
    if out.background.is_some() {
        layer_gradient(&mut out, layer);
    }

    // Frame.
    let (l, t, r, b) = (
        f64::from(u16_at(h, RECT_AT)),
        f64::from(u16_at(h, RECT_AT + 2)),
        f64::from(u16_at(h, RECT_AT + 4)),
        f64::from(u16_at(h, RECT_AT + 6)),
    );
    let page_units = (page.width_pt / 72.0 * PAGE_UNITS_PER_INCH, page.height_pt / 72.0 * PAGE_UNITS_PER_INCH);
    if r > l && b > t && r <= page_units.0 * 1.5 && b <= page_units.1 * 1.5 {
        out.frame = Frame {
            left: l / page_units.0,
            top: t / page_units.1,
            width: (r - l) / page_units.0,
            height: (b - t) / page_units.1,
        };
    } else {
        notes.push("a layer position could not be read; the default position was used".into());
    }

    // Axes.
    let spec = [
        (X_MIN_AT, X_MAX_AT, X_STEP_AT, X_MINOR_AT, X_SCALE_AT, 0usize),
        (Y_MIN_AT, Y_MAX_AT, Y_STEP_AT, Y_MINOR_AT, Y_SCALE_AT, 1usize),
    ];
    let breaks = details::axis_breaks(&layer.storage);
    let mut ticks = details::special_ticks(&layer.storage);
    // A reversed axis takes the other axis with it: what the file has at the bottom is then drawn at the top.
    let reversed = [X_FLAGS_AT, Y_FLAGS_AT].map(|at| u8_at(h, at) & AXIS_REVERSED_BIT != 0);
    for (min_at, max_at, step_at, minor_at, scale_at, group) in spec {
        let axis = if group == 0 { &mut out.x_axis } else { &mut out.y_axis };
        let (lo, hi, step) = (f64_at(h, min_at), f64_at(h, max_at), f64_at(h, step_at).abs());
        // an axis from a larger to a smaller value runs the other way round
        if lo.is_finite() && hi.is_finite() && hi != lo {
            axis.min = Some(lo);
            axis.max = Some(hi);
        }
        let code = u8_at(h, scale_at);
        match ScaleKind::from_file_code(code) {
            Some(ScaleKind::Linear) => {
                if step.is_finite() && step > 0.0 {
                    axis.major_step = Some(step);
                }
                axis.minor_ticks = u32::from(u8_at(h, minor_at)).min(10);
            }
            Some(ScaleKind::Log10) => {
                axis.scale = ScaleKind::Log10;
                axis.minor_ticks = 8;
                // the step is in decades
                axis.major_step = Some(step).filter(|s| s.is_finite() && *s >= 2.0);
            }
            Some(kind) => {
                axis.scale = kind;
                axis.minor_ticks = u32::from(u8_at(h, minor_at)).min(10);
                if step.is_finite() && step > 0.0 {
                    axis.major_step = Some(step);
                }
            }
            None => notes.push(format!("scale type {code} is not supported and is drawn as linear")),
        }
        if axis.scale != ScaleKind::Linear
            && !(axis.min.is_some_and(|m| axis.scale.accepts(m)) && axis.max.is_some_and(|m| axis.scale.accepts(m)))
        {
            axis.min = None;
            axis.max = None;
        }
        axis.special_ticks = std::mem::take(&mut ticks[group]);
        axis.special_ticks_only = !axis.special_ticks.is_empty();
        if let Some(blocks) = layer.axes.get(group).filter(|b| b.len() >= 6) {
            let side = axis_side(blocks, first);
            apply_axis_blocks(axis, blocks, side);
            apply_cell_labels(axis, blocks, side, &columns.extras.texts);
            axis.side = side;
            let both = match side {
                AxisSide::Opposite => [AXIS_LABELS, AXIS_LINE],
                _ => [AXIS_OPPOSITE_LABELS, AXIS_OPPOSITE],
            };
            if side != AxisSide::Hidden && both.iter().all(|k| shown(blocks, *k)) {
                axis.opposite_style.show_tick_labels = Some(true);
            }
        } else if let Some(blocks) = layer.axes.get(group) {
            apply_axis_blocks(axis, blocks, AxisSide::Normal);
            apply_cell_labels(axis, blocks, AxisSide::Normal, &columns.extras.texts);
        }
        axis.show_title = false;
        if let (Some(min), Some(max)) = (axis.min, axis.max)
            && min < max
        {
            axis.axis_breaks = breaks[group].iter().map(|b| b.on_axis(min, max, axis.scale)).collect();
        }
        apply_axis_settings(axis, if group == 0 { ('B', 'T') } else { ('L', 'R') }, &layer.annotations);
        if reversed[1 - group] {
            axis.side = match axis.side {
                AxisSide::Normal => AxisSide::Opposite,
                AxisSide::Opposite => AxisSide::Normal,
                other => other,
            };
        }
        if reversed[group] {
            std::mem::swap(&mut axis.min, &mut axis.max);
        }
    }

    // Annotations: titles, legend, free text.
    out.legend.visible = false;
    out.labels.clear();
    let mut far_titles = Vec::new();
    let mut text_frames = Vec::new();
    let frame_pt = (out.frame.left * page.width_pt, out.frame.top * page.height_pt);
    let frame_size = (out.frame.width * page.width_pt, out.frame.height * page.height_pt);
    let anchored = titles_by_their_corner(&layer.annotations, frame_pt, frame_size);
    for a in &layer.annotations {
        let name = title_side(annotation_name(a), reversed);
        let text = a.text();
        let size = u16_at(&a.block1, ANN_FONT_AT);
        let mut size_pt = if (1..=600).contains(&size) { f64::from(size) } else { 12.0 };
        if u8_at(&a.header, ANN_FLAGS_AT) & ANN_ATTACH_KIND == ATTACHED_TO_PAGE {
            size_pt /= layer_scale(h); // the layer draws its texts by its scale factor, which this one does not follow
        }
        match name.as_str() {
            // a 3D layer titles its axes itself
            "ZF" | "ZB" | "XT" | "YR" if space3d::is_3d(layer) => {}
            "XB" | "YL" | "XT" | "YR" => {
                if text.trim().is_empty() || hidden(a) {
                    continue;
                }
                // The bottom and left titles, and the right title of a layer whose Y axis is drawn
                // on the right (the second layer of a double-Y graph).
                let axis = match name.as_str() {
                    "XB" if out.x_axis.side != AxisSide::Opposite => &mut out.x_axis,
                    "XT" if out.x_axis.side == AxisSide::Opposite => &mut out.x_axis,
                    "YL" if out.y_axis.side != AxisSide::Opposite => &mut out.y_axis,
                    "YR" if out.y_axis.side == AxisSide::Opposite => &mut out.y_axis,
                    // a title on the other side stands beside the one of the axis: it is kept as a text
                    _ => {
                        far_titles.push((a, text, size_pt));
                        continue;
                    }
                };
                // "%(?X)" and "%(?Y)" ask for the title built from the plotted column: a title that is
                // only that token is the automatic title; text around it is kept, and the renderer
                // replaces the token (T246).
                axis.title = if is_only_axis_token(&text) { None } else { Some(text) };
                axis.show_title = true;
                axis.title_font.size_pt = size_pt;
                axis.title_font.color = color_code(&a.header, ANN_COLOR_AT).unwrap_or(Color::BLACK);
                if let Some(family) = font_family(&a.block1, ANN_FONT_CODE_AT) {
                    axis.title_font.family = family.into();
                }
                // T291: a title turned away from its default (0 for X, 90 for Y) keeps its angle.
                let angle = f64::from(u16_at(&a.block1, ANN_ANGLE_AT)) / 10.0;
                let default = if name.starts_with('X') { 0.0 } else { 90.0 };
                if (angle - default).abs() > 0.05 && angle < 360.0 {
                    axis.title_rotation_deg = Some(angle);
                }
                let page_pt = (page.width_pt, page.height_pt);
                if let Some((along, away)) = moved_title(a, &name, anchored, frame_pt, frame_size, page_pt) {
                    axis.title_offset_pt = if name.starts_with('X') { (along, 0.0) } else { (0.0, along) };
                    axis.title_distance_pt = Some(away);
                }
            }
            // Origin draws nothing outside the page: a legend or text moved off it is hidden there
            // (the owner's XRD project keeps its legends right of the page).
            n if n.eq_ignore_ascii_case("legend") && (off_page(a, page) || hidden(a)) => {}
            n if n.eq_ignore_ascii_case("legend") => {
                out.legend.visible = true;
                out.legend.row_step = Some(legend_row_step(a, &text));
                out.legend.font.size_pt = size_pt;
                if let Some(family) = font_family(&a.block1, ANN_FONT_CODE_AT) {
                    out.legend.font.family = family.into();
                }
                out.legend.text_color_follows_plot = a.header.get(ANN_COLOR_AT..ANN_COLOR_AT + 4) == Some(&COLOR_AUTO);
                // compared with the plots when all layers are read
                out.legend.text = Some(text.replace("\r\n", "\n").replace('\r', "\n"));
                (out.legend.frame, out.legend.frame_line) = legend_frame(a);
                // T478: the background colour at 0x1A of the style block (none: no background)
                out.legend.background = color_code(&a.block1, LEGEND_FILL_AT);
                let (cx, cy) = annotation_center(a, page_units);
                if frame_size.0 > 0.0 && frame_size.1 > 0.0 {
                    let x = (cx / PAGE_UNITS_PER_INCH * 72.0 - frame_pt.0) / frame_size.0;
                    let y = (cy / PAGE_UNITS_PER_INCH * 72.0 - frame_pt.1) / frame_size.1;
                    if x.is_finite() && y.is_finite() {
                        out.legend.position = LegendPosition::Manual { x, y };
                    }
                }
            }
            n if n.starts_with('_') || n.is_empty() || !TEXT_STYLE_LEN.contains(&a.block1.len()) => {}
            _ => {
                if text.trim().is_empty()
                    || hidden(a)
                    || frame_size.0 <= 0.0
                    || frame_size.1 <= 0.0
                    || off_page(a, page)
                {
                    continue;
                }
                push_text_label(
                    &mut out,
                    &template.legend.font,
                    a,
                    &text,
                    size_pt,
                    (page.width_pt, page.height_pt),
                    frame_pt,
                    frame_size,
                );
                text_frames.extend(text_frame(a, frame_pt, frame_size));
            }
        }
    }
    let on_page = |a: &WinAnnotation| frame_size.0 > 0.0 && frame_size.1 > 0.0 && !off_page(a, page);
    for (a, text, size_pt) in far_titles.into_iter().filter(|(a, _, _)| on_page(a)) {
        let page_pt = (page.width_pt, page.height_pt);
        // the automatic title is the name of the data, which a text cannot follow
        if is_only_axis_token(&text) {
            notes.push("an automatic title on the top or right axis was not imported".into());
        } else {
            push_text_label(&mut out, &template.legend.font, a, &text, size_pt, page_pt, frame_pt, frame_size);
            text_frames.extend(text_frame(a, frame_pt, frame_size));
        }
    }
    let place = Place {
        frame: (frame_pt.0, frame_pt.1, frame_size.0, frame_size.1),
        page: (page.width_pt, page.height_pt),
        x: &out.x_axis,
        y: &out.y_axis,
        scale: layer_scale(h),
    };
    if frame_size.0 > 0.0 && frame_size.1 > 0.0 {
        let shown = |a: &&WinAnnotation| !hidden(a) && !annotation_name(a).starts_with('_');
        if layer.annotations.iter().filter(shown).any(objects::is_picture) {
            notes.push("a picture on the graph was not imported".into());
        }
        let drawn = layer.annotations.iter().filter(shown);
        let drawn = drawn.zip(1..).flat_map(|(a, k)| objects::shapes(a, &place, k));
        let lines = objects::reference_lines(&details::reference_lines(&layer.storage), &place);
        // the legend covers the reference lines
        out.legend.on_top |= !lines.is_empty() && text_frames.is_empty();
        out.shapes = lines.into_iter().chain(text_frames).chain(drawn).collect();
    }

    if space3d::is_3d(layer) {
        let first = space3d::build(&mut out, layer, template_name, page, columns, marks_shown, notes);
        // the numbers of a legend count the plots that are drawn, as for the 2D curves below
        let drawn = |p: usize| out.plots[..p].iter().filter(|q| q.visible).count();
        let numbers = first.iter().map(|p| p.filter(|&p| out.plots[p].visible).map(drawn)).collect();
        return (out, numbers);
    }

    // Curves.
    let mut curves: Vec<Curve> = Vec::new();
    let mut run = GroupRun::default();
    for (i, rec) in layer.columns.iter().enumerate().filter(|(_, rec)| !is_error_plot(rec)) {
        let before = out.plots.len();
        let plot_type = u8_at(&rec.record, CURVE_TYPE_AT);
        let of_matrix = usize::from(u16_at(&rec.record, CURVE_Y_AT))
            .checked_sub(1)
            .is_some_and(|set| columns.extras.matrices.contains_key(&set));
        let is_field = matches!(plot_type, field::HEAT_MAP | field::XYZ_CONTOUR)
            || (of_matrix && matches!(plot_type, field::MATRIX_MAP | field::MATRIX_IMAGE));
        if out.field.is_none() && is_field {
            out.field = read_field(rec, layer, frame_size, columns, notes);
            if out.field.is_some() {
                // a heat map or a contour closes the box of the layer
                (out.x_axis.show_opposite, out.y_axis.show_opposite) = (true, true);
                if of_matrix {
                    // a matrix without names of its own for X and Y: Origin writes these
                    for (axis, title) in [(&mut out.x_axis, "X Axis Title"), (&mut out.y_axis, "Y Axis Title")] {
                        if axis.show_title && axis.title.is_none() {
                            axis.title = Some(title.into());
                        }
                    }
                }
                let block = usize::from(u16_at(&rec.record, CURVE_Y_AT)).checked_sub(1);
                if let Some(cells) = block.and_then(|set| columns.extras.blocks.get(&set)) {
                    let [x, y, _] = &cells.titles;
                    for (axis, title) in [(&mut out.x_axis, x), (&mut out.y_axis, y)] {
                        if axis.show_title && axis.title.is_none() {
                            axis.title = Some(title.clone());
                        }
                    }
                }
                curves.push(Curve { record: i, data: CurveData::of(rec), plot: None });
                continue;
            }
        }
        read_curve(&mut out, &mut run, i, rec, columns, notes);
        for p in &mut out.plots[before..] {
            p.visible = !marks_shown || is_marked_shown(rec);
        }
        curves.push(Curve { record: i, data: CurveData::of(rec), plot: (out.plots.len() > before).then_some(before) });
    }
    // The error plots after all the curves: one can stand in front of the plot it belongs to.
    let error_plots = layer.columns.iter().enumerate().filter(|(_, rec)| is_error_plot(rec));
    for (i, rec) in error_plots.filter(|(_, rec)| !marks_shown || is_marked_shown(rec)) {
        let before = layer.columns[..i].iter().filter(|r| !is_error_plot(r)).count();
        attach_error(&mut out, &curves, before, rec, columns, notes);
    }
    let stacked = u8_at(h, LAYER_STACK_AT) & LAYER_STACK_BIT != 0;
    for p in &mut out.plots {
        match p.kind {
            PlotKind::Column if stacked => p.kind = PlotKind::StackedColumn,
            PlotKind::Histogram => {
                let bins = layer.annotations.iter().find_map(details::histogram_bins).unwrap_or_default();
                p.hist = HistogramStyle { gap_pct: p.hist.gap_pct, ..bins };
                let curve = layer.annotations.iter().find_map(|a| details::histogram_curve(a, notes));
                p.decor.distribution_curve = curve.map(|c| match p.decor.distribution_curve.take() {
                    Some(line) => HistogramCurve { color: line.color, width_pt: line.width_pt, ..c },
                    None => c,
                });
            }
            PlotKind::Box => {
                if let Some(look) = layer.annotations.iter().find_map(|a| details::box_look(a, notes)) {
                    p.decor.boxes = BoxLook { fill: p.decor.boxes.fill, ..look };
                }
            }
            _ => {}
        }
    }
    let columns_apart = out.plots.iter().filter(|p| p.kind == PlotKind::Column && p.group.is_none()).count();
    out.bars.by_group = columns_apart > 1;
    // Single points with a style of their own.
    let plot_of = |record: usize| curves.iter().find(|c| c.record == record).and_then(|c| c.plot);
    let kinds: Vec<PlotKind> = out.plots.iter().map(|p| p.kind).collect();
    for a in &layer.annotations {
        let filled = |record: usize| plot_of(record).is_some_and(|p| has_fill(kinds[p]));
        if let Some((record, style)) = details::point_style(a, filled)
            && let Some(plot) = plot_of(record)
        {
            out.plots[plot].decor.points.push(style);
        }
    }
    let records: Vec<(usize, &WinColumn)> =
        curves.iter().filter_map(|c| c.plot.map(|p| (p, &layer.columns[c.record]))).collect();
    increment_groups(&mut out.plots, &records);
    // A group of one plot is no group.
    let sizes: Vec<u32> = out.plots.iter().filter_map(|p| p.group).collect();
    for p in &mut out.plots {
        if p.group.is_some_and(|g| sizes.iter().filter(|&&s| s == g).count() < 2) {
            p.group = None;
        }
    }
    // Curves moved apart by offsets (stacked lines): Origin stores each curve's offset as it drew
    // it, so the layer is drawn with those offsets as they are (graphing spec 13.10).
    if out.plot_offsets.iter().any(|o| o.x != 0.0 || o.y != 0.0 || o.y_multiplier != 1.0) {
        out.stack = Stack::Individual;
    } else {
        out.plot_offsets.clear();
    }
    // A layer without data has nothing to name an automatic title after: Origin writes these words
    // (the right axis of a double-Y graph whose second layer is empty). A layer whose curves could
    // not be imported (3D) has data all the same.
    if layer.columns.is_empty() {
        for (axis, words) in [(&mut out.x_axis, "X Axis Title"), (&mut out.y_axis, "Y Axis Title")] {
            if axis.show_title && axis.title.is_none() {
                axis.title = Some(words.to_string());
            }
        }
    }
    // the numbers of a legend count the plots that are drawn
    let drawn = |p: usize| out.plots[..p].iter().filter(|q| q.visible).count();
    let numbers = (0..layer.columns.len()).map(|i| plot_of(i).filter(|&p| out.plots[p].visible).map(drawn)).collect();
    (out, numbers)
}

/// Which of a plot group's lists step on from member to member, bits of the byte at 0x1B of the
/// first curve's record: line colour, symbol shape (the fill colour of columns and bars) and symbol
/// colour. Read off the graphs of one batch against Origin's pictures (opj-format.md 10.9).
const CURVE_INCREMENT_AT: usize = 0x1B;
const INCREMENT_LINE: u8 = 0x01;
const INCREMENT_SHAPE: u8 = 0x04;
const INCREMENT_SYMBOL: u8 = 0x40;

/// Whether the members of a group hold colours of their own, which Origin draws (a file saved after
/// the colours were set in Origin's window, or from a colour list of the group's own): a member after
/// the first holds an RGB colour, or two or more members hold something else than the values a plot
/// command leaves (`defaults`, list positions, or "automatic"). One member alone with a list colour
/// is a `set` on that plot, which the group's list overrides (opj-format.md 10.9).
fn own_colors(codes: &[Option<[u8; 4]>], defaults: &[u8]) -> bool {
    let rgb = |c: &Option<[u8; 4]>| c.is_some_and(|c| c[3] == 1);
    let own = |c: &Option<[u8; 4]>| rgb(c) || c.is_some_and(|c| c[3] == 0 && !defaults.contains(&c[0]));
    codes.iter().skip(1).any(rgb) || codes.iter().filter(|c| own(c)).count() >= 2
}

/// What Origin draws for the members of a plot group where the records hold only what the group
/// started from: a file saved by a script keeps the same values, or one changed value, in every
/// record and Origin steps through its lists as it draws (opj-format.md 10.9). A list does not
/// always start at the first member's value. Members with colours of their own keep them.
fn increment_groups(plots: &mut [Plot], records: &[(usize, &WinColumn)]) {
    let mut ids: Vec<u32> = plots.iter().filter_map(|p| p.group).collect();
    ids.sort_unstable();
    ids.dedup();
    for id in ids {
        let members: Vec<(usize, &WinColumn)> =
            records.iter().copied().filter(|&(p, _)| plots[p].group == Some(id)).collect();
        if members.len() < 2 {
            continue;
        }
        let first = &members[0].1.record;
        let flags = u8_at(first, CURVE_INCREMENT_AT);
        // a high-low-close chart is one mark of three columns, not three plots that are coloured apart
        if u8_at(first, CURVE_TYPE_AT) == 205 {
            continue;
        }
        let shapes_step = flags & INCREMENT_SHAPE != 0;
        let kind = plots[members[0].0].kind;
        let barred = matches!(kind, PlotKind::Column | PlotKind::StackedColumn | PlotKind::Bar | PlotKind::StackedBar);
        // columns and bars step their fill and keep their outline; areas are left as read
        let slots: &[(usize, u8)] = if barred {
            &[(CURVE_FILL_AT, INCREMENT_SHAPE)]
        } else if has_fill(kind) {
            &[]
        } else {
            &[(CURVE_LINE_COLOR_AT, INCREMENT_SYMBOL), (CURVE_PLOT_LINE_COLOR_AT, INCREMENT_LINE)]
        };
        let codes_at = |at: usize| -> Vec<Option<[u8; 4]>> {
            members.iter().map(|(_, r)| r.record.get(at..at + 4).and_then(|c| c.try_into().ok())).collect()
        };
        // a column starts with red (list position 1) or black, a line or a symbol with black
        let defaults: &[u8] = if barred { &[0, 1] } else { &[0] };
        let own = slots.iter().any(|&(at, _)| own_colors(&codes_at(at), defaults));
        // The multiple-Y templates (both colour lists, no shapes) keep list colours that differ from
        // member to member and are not drawn: Origin steps from the first one.
        let both = INCREMENT_LINE | INCREMENT_SYMBOL;
        let template = kind == PlotKind::LineSymbol
            && !shapes_step
            && flags & both == both
            && !slots.iter().any(|&(at, _)| codes_at(at).iter().skip(1).any(|c| c.is_some_and(|c| c[3] == 1)));
        let keep = own && !template;
        for &(at, bit) in slots {
            let codes = codes_at(at);
            let listed = |c: &Option<[u8; 4]>| c.filter(|c| c[3] == 0).map(|c| c[0]);
            if flags & bit == 0 || keep {
                continue;
            }
            // Where the list starts, or the one colour that every member takes. An RGB colour has no
            // place in the list, so a list that would start at it starts at black.
            let from_first = usize::from(listed(&codes[0]).unwrap_or(0));
            let (start, same) = match at {
                CURVE_FILL_AT => (from_first, None),
                // with the symbol colours and no shapes, both lists start at the first member's colour
                _ if !shapes_step && flags & INCREMENT_SYMBOL != 0 => (from_first, None),
                // with the shapes stepping, a colour chosen for the first symbol is that of all of
                // them where lines join the symbols; a scatter plot does not take it
                CURVE_LINE_COLOR_AT if shapes_step && kind != PlotKind::Scatter => (0, color_code(first, at)),
                _ => (0, None),
            };
            for (k, &(p, _)) in members.iter().enumerate() {
                let color = same.unwrap_or_else(|| palette_color(start + k));
                let plot = &mut plots[p];
                if at != CURVE_PLOT_LINE_COLOR_AT {
                    plot.symbol.color = Color { a: plot.symbol.color.a, ..color };
                } else if plot.kind != PlotKind::Scatter {
                    plot.line.color = Color { a: plot.line.color.a, ..color };
                }
            }
        }
        // The shapes step through the increment list from its start, whatever the first record holds,
        // unless more than one member was given a shape (a plot command leaves squares, shape 1).
        let own_shapes = members.iter().filter(|(_, r)| u8_at(&r.record, CURVE_SHAPE_AT) > 1).count() >= 2;
        if !barred && shapes_step && !own_shapes && u8_at(first, CURVE_SHAPE_AT) > 0 {
            for (k, &(p, _)) in members.iter().enumerate() {
                plots[p].symbol.shape = SymbolShape::INCREMENT[k % SymbolShape::INCREMENT.len()];
            }
        }
    }
}

/// A heat map or a contour: its cells or columns, its levels and colours, and the colour scale (T744).
fn read_field(
    rec: &WinColumn,
    layer: &WinLayer,
    frame: (f64, f64),
    columns: &Columns,
    notes: &mut Vec<String>,
) -> Option<FieldPlot> {
    let r = &rec.record;
    let set = |at: usize| usize::from(u16_at(r, at)).checked_sub(1);
    let of_set = |at: usize| set(at).and_then(|i| columns.of_set.get(&i)).copied();
    let plot_type = u8_at(r, CURVE_TYPE_AT);
    if let Some(matrix) = set(CURVE_Y_AT).and_then(|s| columns.extras.matrices.get(&s)) {
        return read_matrix_field(rec, layer, frame, matrix, notes);
    }
    let cells = plot_type == field::HEAT_MAP;
    let source = if cells {
        let block = columns.extras.blocks.get(&set(CURVE_Y_AT)?)?.clone();
        FieldSource::Cells {
            columns: block.columns,
            first_row: block.first_row,
            end_row: block.end_row,
            rows_along_x: block.rows_along_x,
        }
    } else {
        let (z, y) = (of_set(CURVE_Y_AT)?, of_set(CURVE_X_AT)?);
        FieldSource::Xyz { x: *columns.extras.x_of.get(&y)?, y, z }
    };
    let template = if cells { FieldTemplate::HeatMap } else { FieldTemplate::ContourFill };
    let mut out = template.new_graph(WindowId(0), "", source).layers.remove(0).field?;
    let set = set(CURVE_Y_AT);
    let title = set.and_then(|s| columns.extras.blocks.get(&s)).map(|b| b.titles[2].clone());
    read_levels(&mut out, rec, layer, frame, title, notes);
    Some(out)
}

/// A colour map or an image of a matrix sheet.
fn read_matrix_field(
    rec: &WinColumn,
    layer: &WinLayer,
    frame: (f64, f64),
    matrix: &field::MatrixData,
    notes: &mut Vec<String>,
) -> Option<FieldPlot> {
    // The window id is the place of the book until the project numbers its windows.
    let source = FieldSource::Matrix { window: WindowId(matrix.book as u64), sheet: matrix.sheet };
    let image = u8_at(&rec.record, CURVE_TYPE_AT) == field::MATRIX_IMAGE;
    let flags = u8_at(&rec.record, field::MAP_FLAGS_AT);
    let cells = image || flags & field::MAP_CELLS != 0;
    let template = if cells { FieldTemplate::HeatMap } else { FieldTemplate::ContourFill };
    let mut out = template.new_graph(WindowId(0), "", source).layers.remove(0).field?;
    if image {
        out.scale.visible = false;
        out.table = field::gray_levels(matrix.range);
        return Some(out);
    }
    out.fill = flags & field::MAP_NO_FILL == 0;
    let title = if matrix.title.is_empty() { "Color Scale Title".into() } else { matrix.title.clone() };
    read_levels(&mut out, rec, layer, frame, Some(title), notes);
    Some(out)
}

/// The levels, colours and colour scale of the plot; `title` is the one of the Z values.
fn read_levels(
    out: &mut FieldPlot,
    rec: &WinColumn,
    layer: &WinLayer,
    frame: (f64, f64),
    title: Option<String>,
    notes: &mut Vec<String>,
) {
    let Some(levels) = field::levels(rec) else {
        notes.push("the colours of a heat map or contour could not be read; usual ones are used".into());
        return;
    };
    out.lines = !levels.table.lines.is_empty();
    out.labels = false;
    if let Some(size) = levels.label_size_pt {
        out.label_font.size_pt = size;
    }
    let scale = layer.annotations.iter().find(|a| annotation_name(a) == field::SCALE_NAME && !hidden(a));
    out.scale = match scale {
        Some(a) => {
            let mut scale = field::color_scale(a, frame, levels.per_major, &out.scale);
            // the automatic title is the one of the Z values
            if levels.opj {
                // an `.opj` does not keep these two where an `.opju` does
                scale.title = title;
                if let Some(place) = &mut scale.place
                    && place.labels == ScaleLabels::Round
                {
                    place.labels = ScaleLabels::Every { step: levels.per_major };
                }
            } else if scale.title.as_ref().is_some_and(|t| t.starts_with("%(?")) {
                scale.title = title;
            }
            scale
        }
        None => ColorScale { visible: false, ..out.scale.clone() },
    };
    out.table = Some(levels.table);
}

/// The cells beside a heat map name its columns and rows: the texts stand at 1, 2, 3, ... of the axis.
fn apply_cell_labels(axis: &mut Axis, blocks: &[Vec<u8>], side: AxisSide, texts: &HashMap<usize, Vec<String>>) {
    let at = if side == AxisSide::Opposite { AXIS_OPPOSITE_LABELS } else { AXIS_LABELS };
    let Some(b) = blocks.get(at).filter(|b| u8_at(b, AXIS_FORMAT_AT) & 0x0F == AXIS_CELL_LABELS) else { return };
    let Some(texts) = usize::from(u16_at(b, AXIS_LABEL_SET_AT)).checked_sub(1).and_then(|set| texts.get(&set)) else {
        return;
    };
    // an empty cell leaves its place blank; a tick with an empty label would show the number
    let label = |t: &String| if t.is_empty() { " ".to_string() } else { t.clone() };
    axis.special_ticks =
        texts.iter().zip(1..).map(|(t, i)| SpecialTick { value: f64::from(i), label: label(t) }).collect();
    axis.special_ticks_only = true;
}

/// True for a plot whose record says that it is shown.
pub(super) fn is_marked_shown(rec: &WinColumn) -> bool {
    u8_at(&rec.record, CURVE_SHOWN_AT) & CURVE_SHOWN_BIT != 0
}

/// The settings of an axis that Origin keeps in annotations of the layer (T744): the factor of the tick labels (`OB`,
/// `OL` and on the far side `OT`, `OR`), their formula (`FB`, `FL`, ...) and the list of ticks (`_XBUserTicks`,
/// `_YLUserTicks`).
fn apply_axis_settings(axis: &mut Axis, (near, far): (char, char), annotations: &[WinAnnotation]) {
    let side = if axis.side == AxisSide::Opposite { far } else { near };
    let xy = if near == 'B' { 'X' } else { 'Y' };
    for a in annotations.iter().filter(|a| u8_at(&a.header, ANN_CLASS_AT) == ANN_CLASS_SETTING) {
        let text: String = a.block1.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect();
        let (name, text) = (annotation_name(a), text.trim());
        if name == format!("O{side}") {
            if let Some(f) = factor(text).filter(|f| f.is_finite() && *f != 0.0) {
                axis.tick_label_divisor = f;
            }
        } else if name == format!("F{side}") && !text.is_empty() {
            axis.tick_label_formula = text.to_string();
        } else if name == format!("_{xy}{side}UserTicks") {
            // anything else than numbers names a data set
            let values: Option<Vec<f64>> = text.split_whitespace().map(|v| v.parse().ok()).collect();
            if let Some(values) = values.filter(|v| !v.is_empty() && v.iter().all(|v| v.is_finite())) {
                axis.special_ticks =
                    values.into_iter().map(|value| SpecialTick { value, label: String::new() }).collect();
                axis.special_ticks_only = true;
            }
        }
    }
}

/// A factor as Origin takes it: a number or a power such as `10^-9`.
fn factor(text: &str) -> Option<f64> {
    match text.split_once('^') {
        Some((base, power)) => Some(base.trim().parse::<f64>().ok()?.powf(power.trim().parse().ok()?)),
        None => text.parse().ok(),
    }
}

/// True when bit [`AXIS_SHOWN_BIT`] is set in block `k` of an axis group.
fn shown(blocks: &[Vec<u8>], k: usize) -> bool {
    blocks.get(k).is_some_and(|b| u8_at(b, AXIS_FLAGS_AT) & AXIS_SHOWN_BIT != 0)
}

/// True for an object that Origin keeps but does not draw. Every layer has all four axis titles; those that are
/// not shown carry this flag (the pictures Origin stores with the windows of a `.opju` file show it).
pub(super) fn hidden(a: &WinAnnotation) -> bool {
    u8_at(&a.header, ANN_FLAGS_AT) & ANN_HIDDEN_BIT != 0
}

/// The edge an axis is drawn on, from the visibility bits of its blocks (graphing spec 12.7): nothing
/// shown is a hidden axis; tick labels or a line on the opposite side and no labels on the primary
/// side is an axis on the opposite side, unless the primary line is also drawn and the opposite side
/// has no labels (that is a box whose primary labels are off). A layer after the first whose
/// opposite side has tick labels is a right Y layer or like it: its axis is on the opposite side.
fn axis_side(blocks: &[Vec<u8>], first: bool) -> AxisSide {
    let (line, far_line) = (shown(blocks, AXIS_LINE), shown(blocks, AXIS_OPPOSITE));
    // tick labels need the line of their side
    let (labels, far_labels) = (line && shown(blocks, AXIS_LABELS), far_line && shown(blocks, AXIS_OPPOSITE_LABELS));
    if !(labels || line || far_labels || far_line) {
        AxisSide::Hidden
    } else if ((far_labels || far_line) && !labels && (far_labels || !line)) || (!first && far_labels) {
        AxisSide::Opposite
    } else {
        AxisSide::Normal
    }
}

/// Reads the link of every other layer that names an earlier layer in its header (a panel of a stack,
/// or a layer of one of Origin's panel templates): the layer is linked to it, its frame becomes
/// fractions of the parent's frame, and an object named `X1` or `Y1` in the layer says that the X or
/// Y scale follows the parent's (spec section 13.13). A parent that is itself linked is not followed:
/// the model links to the first layer of a group only.
fn link_panels(graph: &mut Graph, w: &Window) {
    for k in 1..graph.layers.len().min(w.layers.len()) {
        if graph.layers[k].link.is_some() {
            continue;
        }
        let number = usize::from(u8_at(&w.layers[k].header, LAYER_LINK_AT));
        if number == 0 || number > k {
            continue;
        }
        let parent = number - 1;
        let pf = graph.layers[parent].frame;
        if graph.layers[parent].link.is_some() || pf.width <= 0.0 || pf.height <= 0.0 {
            continue;
        }
        let names: Vec<String> = w.layers[k].annotations.iter().map(annotation_name).collect();
        let follows = |n: &str| if names.iter().any(|a| a == n) { ScaleLink::Straight } else { ScaleLink::None };
        let layer = &mut graph.layers[k];
        layer.link = Some(LayerLink { parent, x: follows("X1"), y: follows("Y1") });
        layer.frame = Frame {
            left: (layer.frame.left - pf.left) / pf.width,
            top: (layer.frame.top - pf.top) / pf.height,
            width: layer.frame.width / pf.width,
            height: layer.frame.height / pf.height,
        };
    }
}

/// Turns the second layer of a double-Y graph (and any layer like it) into a layer linked to the
/// layer it lies on (graphing spec 12.7): a layer after the first whose rectangle is the same as an
/// earlier unlinked layer's and whose Y axis is drawn on the right only. It shares the parent's X
/// scale and has its own Y scale; its X axis is not drawn (a top line it shows closes the parent's
/// box instead), and the parent's legend lists the plots of both layers.
fn link_right_y_layers(graph: &mut Graph, w: &Window) {
    let rect = |k: usize| w.layers.get(k).and_then(|l| l.header.get(RECT_AT..RECT_AT + 8)).map(<[u8]>::to_vec);
    for k in 1..graph.layers.len().min(w.layers.len()) {
        if graph.layers[k].y_axis.side != AxisSide::Opposite || rect(k).is_none() {
            continue;
        }
        let Some(parent) = (0..k).find(|&p| {
            graph.layers[p].link.is_none() && graph.layers[p].y_axis.side != AxisSide::Opposite && rect(p) == rect(k)
        }) else {
            continue;
        };
        let x_blocks = w.layers[k].axes.first().map(Vec::as_slice).unwrap_or(&[]);
        let top_line = shown(x_blocks, AXIS_OPPOSITE);
        let layer = &mut graph.layers[k];
        layer.link = Some(LayerLink { parent, x: ScaleLink::Straight, y: ScaleLink::None });
        layer.frame = Frame { left: 0.0, top: 0.0, width: 1.0, height: 1.0 };
        layer.x_axis.side = AxisSide::Hidden;
        layer.x_axis.show_title = false;
        let p = &mut graph.layers[parent];
        if top_line {
            p.x_axis.show_opposite = true;
        }
        p.y_axis.show_opposite = false;
        p.y_axis.opposite_ticks = false;
        // Only a text that names plots of both layers makes one legend for both; each layer keeps the one it has.
        if p.legend.text.as_ref().is_some_and(|t| t.contains(&format!("({}.", parent + 1))) {
            p.legend.scope = LegendScope::Graph;
        }
    }
}

/// Reads the blocks of an axis group: the tick labels and the line of the edge the axis is drawn on
/// (blocks 2 and 3, or 4 and 5 on the opposite side) and whether the other edge has a line too.
fn apply_axis_blocks(axis: &mut Axis, blocks: &[Vec<u8>], side: AxisSide) {
    let (labels, line, far_line) = match side {
        AxisSide::Opposite => (AXIS_OPPOSITE_LABELS, AXIS_OPPOSITE, AXIS_LINE),
        _ => (AXIS_LABELS, AXIS_LINE, AXIS_OPPOSITE),
    };
    if let Some(b) = blocks.get(labels) {
        let size = u8_at(b, AXIS_FONT_AT);
        if size > 0 {
            axis.tick_font.size_pt = f64::from(size);
            axis.title_font.size_pt = f64::from(size);
        }
        let style = u8_at(b, AXIS_FONT_STYLE_AT);
        (axis.tick_font.italic, axis.tick_font.underline, axis.tick_font.bold) =
            (style & 2 != 0, style & 4 != 0, style & 8 != 0);
        match font_family(b, AXIS_FONT_CODE_AT) {
            Some(SYMBOL_FONT) => {
                for t in axis.special_ticks.iter_mut().filter(|t| !t.label.is_empty()) {
                    t.label = format!("\\g({})", t.label);
                }
            }
            Some(family) => axis.tick_font.family = family.into(),
            None => {}
        }
        let angle = f64::from(u16_at(b, AXIS_LABEL_ANGLE_AT) as i16) / 10.0;
        axis.tick_label_angle_deg = if angle.abs() < 360.0 { angle } else { 0.0 };
        axis.show_tick_labels = u8_at(b, AXIS_FLAGS_AT) & AXIS_SHOWN_BIT != 0;
        axis.tick_format = tick_format(b);
        if u8_at(b, AXIS_FORMAT_AT) & 0x0F == AXIS_CATEGORY_LABELS {
            axis.tick_label_source = TickLabelSource::Categories;
        }
    }
    if let Some(b) = blocks.get(line) {
        axis.color_follows_plot = u16_at(b, AXIS_COLOR_AT) == AXIS_AUTO_COLOR;
        if let Some(c) = color_code(b, AXIS_COLOR_CODE_AT) {
            axis.color = c;
        }
        // tick labels without a colour of their own have the colour of the line
        let own = blocks.get(labels).filter(|b| u16_at(b, AXIS_COLOR_AT) != AXIS_AUTO_COLOR);
        axis.tick_font.color = own.and_then(|b| color_code(b, AXIS_COLOR_CODE_AT)).unwrap_or(axis.color);
        let width = f64::from(u16_at(b, AXIS_LINE_WIDTH_AT)) / CURVE_UNITS_PER_POINT;
        if width > 0.0 && width < 20.0 {
            axis.line_width_pt = width;
        }
        let code = u8_at(b, AXIS_TICKS_AT);
        axis.major_tick = tick_direction((code >> 4) & 3);
        axis.minor_tick = tick_direction((code >> 6) & 3);
        // The major tick length; the minor one is Origin's Auto, half the major (where Origin keeps
        // a chosen minor length was not found).
        let len = f64::from(u16_at(b, AXIS_MAJOR_LEN_AT)) / 10.0;
        if len > 0.0 && len <= 100.0 {
            axis.major_tick_len_pt = len;
            axis.minor_tick_len_pt = len / 2.0;
        }
    }
    for (k, grid) in [(AXIS_MINOR_GRID, &mut axis.minor_grid), (AXIS_MAJOR_GRID, &mut axis.major_grid)] {
        *grid = blocks.get(k).filter(|_| shown(blocks, k)).map(|b| grid_line(b));
    }
    // A line on the other edge too closes the box; on an axis drawn on the opposite side that edge
    // is not drawn (the model has one line per axis there).
    axis.show_opposite = side != AxisSide::Opposite && shown(blocks, far_line);
    axis.opposite_ticks = false;
}

/// The grid line of an axis block, one of the first two.
fn grid_line(b: &[u8]) -> LineStyle {
    let width = f64::from(u16_at(b, AXIS_LINE_WIDTH_AT)) / CURVE_UNITS_PER_POINT;
    LineStyle {
        color: color_code(b, AXIS_COLOR_CODE_AT).unwrap_or(Color::rgb(192, 192, 192)),
        width_pt: if width > 0.0 && width < 20.0 { width } else { 0.5 },
        dash: Dash::ALL.get(usize::from(u8_at(b, AXIS_GRID_DASH_AT))).copied().unwrap_or(Dash::Solid),
        connect: Connect::Straight,
        sort_x: false,
    }
}

/// The number format of the tick labels: bits 4 and 5 of byte 0x25 (0 decimal, 1 scientific; the
/// other kinds are read as decimal), bit 7 "fixed number of decimals" and that number in the low
/// nibble of byte 0x26.
fn tick_format(b: &[u8]) -> TickFormat {
    let kind = u8_at(b, AXIS_FORMAT_AT);
    let fixed = kind & AXIS_FIXED_DECIMALS_BIT != 0;
    let decimals = u8_at(b, AXIS_FLAGS_AT) & 0x0F;
    if kind & 0x0F == AXIS_DATE_LABELS {
        // dates in one of Origin's formats, numbered as the Date display list (T475)
        return TickFormat::DateTime(super::tick_date_pattern(decimals));
    }
    match (kind >> 4) & 3 {
        1 if fixed => TickFormat::Scientific(decimals),
        1 => TickFormat::ScientificAuto,
        _ if fixed => TickFormat::Decimal(decimals),
        _ => TickFormat::Auto,
    }
}

fn tick_direction(code: u8) -> TickDirection {
    match code {
        1 => TickDirection::In,
        2 => TickDirection::Out,
        3 => TickDirection::Both,
        _ => TickDirection::None,
    }
}

pub(crate) fn annotation_name(a: &WinAnnotation) -> String {
    a.name(ANN_NAME_WIDTH)
}

/// Offset in a legend's style block of the colour of its frame: `FC FF FF FF` is "none", anything
/// else (Origin's own legends have the list position 0, black) is a drawn frame (opj-format 10.4).
const LEGEND_FRAME_COLOR_AT: usize = 0x2A;
/// The distance of the rows of a legend in font sizes, from the height of its box: `1.233 n - 0.1` font sizes for
/// `n` rows of Arial (seen in nearly all legends), more for other fonts and for rows with scripts.
fn legend_row_step(a: &WinAnnotation, text: &str) -> f64 {
    const ARIAL: f64 = 1.233;
    let size = f64::from(u8_at(&a.block1, ANN_FONT_AT)) / 72.0 * PAGE_UNITS_PER_INCH;
    let edge = |k: usize| f64::from(u16_at(&a.header, ANN_RECT_AT + k) as i16);
    let rows = text.trim_end().lines().count() as f64;
    let step = ((edge(6) - edge(2)) / size + 0.1) / rows;
    if (1.0..=2.0).contains(&step) { step } else { ARIAL }
}

const COLOR_NONE: [u8; 4] = [0xFC, 0xFF, 0xFF, 0xFF];

/// The width of that line in 1/500 point (T744).
const LEGEND_FRAME_WIDTH_AT: usize = 0x28;

/// Whether the legend annotation has a frame, and its line. A style block too short to say counts as framed,
/// which is what Origin's own legends are.
fn legend_frame(a: &WinAnnotation) -> (bool, Option<(Color, f64)>) {
    let b = &a.block1;
    if b.len() < LEGEND_FRAME_COLOR_AT + 4 {
        return (true, None);
    }
    let width = f64::from(u16_at(b, LEGEND_FRAME_WIDTH_AT)) / CURVE_UNITS_PER_POINT;
    let color = color_code(b, LEGEND_FRAME_COLOR_AT).unwrap_or(Color::BLACK);
    let framed = b[LEGEND_FRAME_COLOR_AT..LEGEND_FRAME_COLOR_AT + 4] != COLOR_NONE && width > 0.0;
    (framed, framed.then_some((color, width)))
}

/// The box around a text object that has one.
fn text_frame(a: &WinAnnotation, frame_pt: (f64, f64), frame_size: (f64, f64)) -> Option<Shape> {
    let (color, width_pt) = legend_frame(a).1?;
    let (l, t, r, b) = annotation_rect_pt(a);
    let at = |x: f64, y: f64| ((x - frame_pt.0) / frame_size.0, (y - frame_pt.1) / frame_size.1);
    Some(Shape { color, width_pt, fill: None, ..Shape::new(ShapeKind::Rectangle, at(l, t), at(r, b)) })
}

/// The legend text for the model: `None` for the automatic text, a line `\\l(n) %(n)` for each of the `plots` drawn plots
/// in order, otherwise the text with LF line ends.
fn custom_legend_text(text: &str, plots: usize) -> Option<String> {
    let text = text.trim_end_matches('\n');
    let lines: Vec<&str> = text.split('\n').collect();
    let automatic = |(i, line): (usize, &&str)| line.trim() == format!("\\l({0}) %({0})", i + 1);
    let all = lines.len() == plots && lines.iter().enumerate().all(automatic);
    if text.is_empty() || all { None } else { Some(text.to_string()) }
}

/// Makes the numbers in the legend texts those of the model. A file counts every plot of a layer, also error plots and
/// plots that could not be read, and Origin leaves out the lines of plots that it does not draw. `numbers` holds, for
/// each layer and each of its plot records, the plot that came from it when it is drawn.
fn renumber_legends(graph: &mut Graph, numbers: &[Vec<Option<usize>>]) {
    for k in 0..graph.layers.len().min(numbers.len()) {
        if !graph.layers[k].legend.visible {
            continue;
        }
        let Some(text) = graph.layers[k].legend.text.take() else { continue };
        let lines = text.split('\n').filter_map(|line| renumber_line(line, k, numbers));
        let text = lines.collect::<Vec<_>>().join("\n");
        let plots = graph.layers[k].plots.iter().filter(|p| p.visible).count();
        graph.layers[k].legend.visible = !text.trim().is_empty();
        graph.layers[k].legend.text = custom_legend_text(&text, plots);
    }
}

/// A line of a legend text with the plot numbers of the model, `None` when it only shows plots that are not drawn.
fn renumber_line(line: &str, layer: usize, numbers: &[Vec<Option<usize>>]) -> Option<String> {
    let mut out = String::new();
    let mut rest = line;
    let (mut drawn, mut missing) = (0, 0);
    while let Some((at, mark)) =
        ["\\l(", "\\L(", "%("].iter().filter_map(|t| rest.find(t).map(|i| (i + t.len(), t.len()))).min()
    {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
        let (id, tail) = rest.split_at(end);
        let (k, n) = match id.split_once('.') {
            Some((l, n)) => (l.parse::<usize>().ok().and_then(|l| l.checked_sub(1)), n),
            None => (Some(layer), id),
        };
        let place = n.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
        if let (Some(k), Some(place)) = (k, place) {
            let Some(plot) = numbers.get(k).and_then(|n| n.get(place).copied().flatten()).map(|p| p + 1) else {
                // the mark goes with its plot
                missing += 1;
                match tail.find(')') {
                    Some(close) => {
                        out.truncate(out.len() - mark);
                        rest = &tail[close + 1..];
                    }
                    None => rest = tail,
                }
                continue;
            };
            drawn += 1;
            out.push_str(&if id.contains('.') { format!("{}.{plot}", k + 1) } else { plot.to_string() });
        } else {
            out.push_str(id);
        }
        rest = tail;
    }
    out.push_str(rest);
    (drawn > 0 || missing == 0).then_some(out)
}

/// Centre of the annotation rectangle in page units.
fn annotation_center(a: &WinAnnotation, page_units: (f64, f64)) -> (f64, f64) {
    let _ = page_units;
    let (l, t, r, b) = annotation_rect_pt(a);
    ((l + r) / 2.0 / 72.0 * PAGE_UNITS_PER_INCH, (t + b) / 2.0 / 72.0 * PAGE_UNITS_PER_INCH)
}

/// True when the annotation's rectangle lies wholly outside the page (an empty rectangle is not).
fn off_page(a: &WinAnnotation, page: &Page) -> bool {
    let (l, t, r, b) = annotation_rect_pt(a);
    (r > l || b > t) && (l >= page.width_pt || t >= page.height_pt || r <= 0.0 || b <= 0.0)
}

/// The rectangle of an annotation in points: left, top, right, bottom.
pub(super) fn annotation_rect_pt(a: &WinAnnotation) -> (f64, f64, f64, f64) {
    // signed: an object can begin left of the page or above it
    let pt = |k: usize| f64::from(u16_at(&a.header, ANN_RECT_AT + k) as i16) / PAGE_UNITS_PER_INCH * 72.0;
    (pt(0), pt(2), pt(4), pt(6))
}

/// A free text object becomes one label per line of text (the model draws single lines).
///
/// Origin turns a text object about the top-left corner of its unturned box, and the rectangle
/// stored in the file has that corner as its own top-left corner, with width and height swapped
/// for a quarter or three-quarter turn (opj-format.md 10.4). Measured on a 90-degree label: the
/// stored rectangle runs from y 946 to 1187 (1/600 inch) while Origin draws the text from 667 up to
/// 932, ending at the rectangle's top. So each line starts at that corner, moved down the turned
/// text by half a line height per line, which is where the model anchors a label (the vertical
/// middle of the first character).
fn push_text_label(
    out: &mut Layer,
    base_font: &Font,
    a: &WinAnnotation,
    text: &str,
    size_pt: f64,
    page_pt: (f64, f64),
    frame_pt: (f64, f64),
    frame_size: (f64, f64),
) {
    let (l, t, r, b) = annotation_rect_pt(a);
    let angle = f64::from(u16_at(&a.block1, ANN_ANGLE_AT)) / 10.0;
    let lines: Vec<String> = text.split(['\r', '\n']).filter(|l| !l.trim().is_empty()).map(String::from).collect();
    if lines.is_empty() {
        return;
    }
    // The height of the unturned box: the rectangle's height, or its width when a quarter turn
    // made the rectangle tall.
    let quarter = ((angle / 90.0).round() as i64).rem_euclid(4);
    let square = (angle / 90.0 - (angle / 90.0).round()).abs() < 1e-6;
    let box_height = match (square, quarter) {
        (true, 1 | 3) => r - l,
        (true, _) => b - t,
        _ => 0.0,
    };
    let line_height = if box_height > 0.0 { box_height / lines.len() as f64 } else { 1.2 * size_pt };
    // Newer versions store the rectangle of the turned text and the place it is anchored at; a quarter turn then starts at
    // the bottom left corner (T744). In a file where the anchor is the top left corner the text starts there.
    let place = Place {
        frame: (frame_pt.0, frame_pt.1, frame_size.0, frame_size.1),
        page: page_pt,
        x: &out.x_axis,
        y: &out.y_axis,
        scale: 1.0,
    };
    let anchor = place.point(
        u8_at(&a.header, ANN_FLAGS_AT),
        f64_at(&a.header, ANN_ANCHOR_AT),
        f64_at(&a.header, ANN_ANCHOR_AT + 8),
    );
    let anchor_y = anchor.map(|p| frame_pt.1 + p.1 * frame_size.1);
    let t = if square && quarter == 1 && anchor_y.is_some_and(|y| y > t + (b - t) / 4.0) { b } else { t };
    // Down the turned text: the screen direction of "down" in the unturned box (y grows downwards).
    let (sin, cos) = angle.to_radians().sin_cos();
    for (k, line) in lines.iter().enumerate() {
        let along = line_height * (k as f64 + 0.5);
        let (x, y) = (l + along * sin, t + along * cos);
        let mut font = base_font.clone();
        font.size_pt = size_pt;
        font.color = color_code(&a.header, ANN_COLOR_AT).unwrap_or(Color::BLACK);
        if let Some(family) = font_family(&a.block1, ANN_FONT_CODE_AT) {
            font.family = family.into();
        }
        out.labels.push(TextLabel {
            text: line.clone(),
            x: (x - frame_pt.0) / frame_size.0,
            y: (y - frame_pt.1) / frame_size.1,
            font,
            rotation_deg: angle,
            table: false,
            group: None,
        });
    }
}

/// The name of an axis title by the side it is drawn on, which changes when the other axis is reversed.
fn title_side(name: String, [x_reversed, y_reversed]: [bool; 2]) -> String {
    match name.as_str() {
        "XB" if y_reversed => "XT".into(),
        "XT" if y_reversed => "XB".into(),
        "YL" if x_reversed => "YR".into(),
        "YR" if x_reversed => "YL".into(),
        _ => name,
    }
}

/// The factor a layer draws its texts, lines and symbols with.
fn layer_scale(header: &[u8]) -> f64 {
    Some(f64_at(header, LAYER_SCALE_AT)).filter(|f| LayerElementScale::FIXED_RANGE.contains(f)).unwrap_or(1.0)
}

/// Whether the layer's titles are stored by the place Origin draws their middle: a graph that was
/// saved before Origin had measured its titles keeps, as the top left corner of each rectangle, the
/// point the title is centred on, and a size that is not the text's. Seen by an X title whose left
/// edge, or a Y title whose top, is exactly the middle of its axis, which no measured box has.
fn titles_by_their_corner(annotations: &[WinAnnotation], frame_pt: (f64, f64), frame_size: (f64, f64)) -> bool {
    // two page units of 1/600 inch
    const SAME_PT: f64 = 0.25;
    annotations.iter().any(|a| {
        let (l, t, _, _) = annotation_rect_pt(a);
        match annotation_name(a).as_str() {
            "XB" | "XT" => (l - frame_pt.0 - frame_size.0 / 2.0).abs() <= SAME_PT,
            "YL" | "YR" => (t - frame_pt.1 - frame_size.1 / 2.0).abs() <= SAME_PT,
            _ => false,
        }
    })
}

/// How far the title `name` of an axis is moved along the axis from its middle, and the distance of its own middle from
/// the frame, in points. `None` for a title that keeps its automatic place; one that stands clearly beside the middle of
/// its axis was moved, whatever its mark says.
fn moved_title(
    a: &WinAnnotation,
    name: &str,
    by_corner: bool,
    frame_pt: (f64, f64),
    frame_size: (f64, f64),
    page_pt: (f64, f64),
) -> Option<(f64, f64)> {
    const BESIDE_PT: f64 = 20.0;
    let (l, t, r, b) = annotation_rect_pt(a);
    if r <= l || b <= t {
        return None;
    }
    let automatic = u8_at(&a.header, ANN_FLAGS_AT) & ANN_AUTO_PLACE != 0;
    let (cx, cy) = if by_corner { (l, t) } else { ((l + r) / 2.0, (t + b) / 2.0) };
    // Origin draws the titles of a graph whose rectangles lie off the page at their usual places;
    // a turned Y title that is wider than tall was not measured either.
    if cx <= 0.0
        || cy <= 0.0
        || cx >= page_pt.0
        || cy >= page_pt.1
        || (by_corner && name.starts_with('Y') && r - l > b - t)
    {
        return None;
    }
    let (x, y) = (cx - frame_pt.0, cy - frame_pt.1);
    let (along, away) = match name {
        "XB" => (x - frame_size.0 / 2.0, y - frame_size.1),
        "XT" => (x - frame_size.0 / 2.0, -y),
        "YL" => (y - frame_size.1 / 2.0, -x),
        _ => (y - frame_size.1 / 2.0, x - frame_size.0),
    };
    let moved = by_corner || !automatic || along.abs() > BESIDE_PT;
    (moved && along.is_finite() && away.is_finite()).then_some((along, away))
}

/// True when `text` is a single `%(?X...)` or `%(?Y...)` token and nothing else (T246).
fn is_only_axis_token(text: &str) -> bool {
    let t = text.trim();
    t.starts_with("%(?") && t.ends_with(')') && t.matches(')').count() == 1
}

/// Text without any escape, for measuring.
pub(crate) fn strip_escapes(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    // true for a bracket that opened an escape (its closing bracket is not text).
    let mut stack: Vec<bool> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' {
            let mut j = i + 1;
            while chars.get(j).is_some_and(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '-') {
                j += 1;
            }
            if j > i + 1 && chars.get(j) == Some(&'(') {
                stack.push(true);
                i = j + 1;
                continue;
            }
        }
        if chars[i] == '(' {
            stack.push(false);
        } else if chars[i] == ')' && stack.pop() == Some(true) {
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// A colour written as four bytes (a list position and three zero bytes, or red, green, blue and
/// 1); `None` for "automatic" and anything else.
pub(super) fn color_code(b: &[u8], at: usize) -> Option<Color> {
    let g = |k: usize| u8_at(b, at + k);
    match g(3) {
        0 => Some(palette_color(usize::from(g(0)))),
        1 => Some(Color::rgb(g(0), g(1), g(2))),
        _ => None,
    }
}

/// The line connection: 1 straight, 5 to 10 smooth curves (8 is read as a B-spline), 15 Bezier, 11 and 12 steps,
/// 13 and 14 the horizontal and vertical steps at the middle (spec 10.5, graphing 2.x; T268).
fn connect_kind(code: u8, notes: &mut Vec<String>) -> Connect {
    match code {
        8 => Connect::BSpline,
        15 => Connect::Bezier,
        5..=10 => Connect::Spline,
        11 => Connect::StepHorizontal,
        12 => Connect::StepVertical,
        13 => Connect::StepHorizontalCenter,
        14 => Connect::StepVerticalCenter,
        // LabTalk's line connection codes 2 and 3 (measured); the file field uses the same codes
        2 => Connect::Segment2,
        3 => Connect::Segment3,
        0 | 1 => Connect::Straight,
        _ => {
            notes.push("some line connections (segments, other steps) are not supported and are drawn straight".into());
            Connect::Straight
        }
    }
}

fn symbol_shape(code: u8, notes: &mut Vec<String>) -> SymbolShape {
    SymbolShape::from_origin_code(code).unwrap_or_else(|| {
        notes.push("some symbol shapes are not known and are drawn as squares".into());
        SymbolShape::Square
    })
}

/// Where the curves of a layer are in a plot group while they are read: the group's number and
/// how many members came before.
#[derive(Default)]
pub(super) struct GroupRun {
    last: u32,
    current: Option<u32>,
    members: usize,
}

impl GroupRun {
    /// The group number and position in the group of the curve with this flag byte, `None` for a
    /// curve outside a group. A curve with the first bit starts a group, one with the member bit
    /// that follows a member joins it.
    fn place(&mut self, flags: u8) -> Option<(u32, usize)> {
        if flags & CURVE_GROUP_FIRST_BIT != 0 {
            self.last += 1;
            self.current = Some(self.last);
            self.members = 0;
        } else if flags & CURVE_GROUP_MEMBER_BIT != 0 && self.current.is_some() {
            self.members += 1;
        } else {
            self.current = None;
        }
        self.current.map(|g| (g, self.members))
    }
}

/// The data sets that a curve plots (positions in the list of data sets), with the role of each.
pub(crate) fn curve_sets(rec: &WinColumn) -> Vec<(usize, Designation)> {
    let set = |at: usize| usize::from(u16_at(&rec.record, at)).checked_sub(1);
    // an error plot names the plot it belongs to in the X slot
    if is_error_plot(rec) {
        let role =
            if u8_at(&rec.record, CURVE_TYPE_AT) == X_ERROR_TYPE { Designation::XError } else { Designation::YError };
        return set(CURVE_Y_AT).map(|y| (y, role)).into_iter().collect();
    }
    let (x, y) = (set(CURVE_X_AT), set(CURVE_Y_AT));
    x.map(|x| (x, Designation::X)).into_iter().chain(y.map(|y| (y, Designation::Y))).collect()
}

/// Kinds that are drawn as filled bars, boxes or areas: their fill is the symbol colour of the model.
fn has_fill(kind: PlotKind) -> bool {
    use PlotKind::*;
    matches!(kind, Column | Area | StackedColumn | StackedArea | Bar | StackedBar | Histogram | Box)
}

/// The fill colour of a bar: the four bytes are what Origin draws, also in a record whose flag says that no colour was
/// chosen. All zero is black there only for the first plot, so it counts as "not written".
fn bar_fill(r: &[u8]) -> Option<Color> {
    let written = u8_at(r, CURVE_FILL_FLAG_AT) & CURVE_FILL_FLAG_BIT != 0
        || r.get(CURVE_FILL_AT..CURVE_FILL_AT + 4).is_some_and(|c| c != [0; 4]);
    color_code(r, CURVE_FILL_AT).filter(|_| written)
}

fn fills_under(r: &[u8]) -> bool {
    u8_at(r, CURVE_FILL_UNDER_AT) & CURVE_FILL_UNDER_BIT != 0
}

/// `c` with the transparency of a byte of the record.
fn clear(c: Color, transparency: u8) -> Color {
    Color::rgba(c.r, c.g, c.b, 255 - transparency)
}

/// The gradient of a fill: from the fill colour at the top to a second colour, or to a lighter or darker tone.
fn gradient(r: &[u8], fill: Color) -> Option<Gradient> {
    let color = match u8_at(r, CURVE_GRADIENT_AT) {
        0x40 | GRADIENT_FROM_MIDDLE => color_code(r, CURVE_GRADIENT_COLOR_AT)?,
        0x20 => with_lightness(fill, f64::from(u8_at(r, CURVE_GRADIENT_COLOR_AT)) / 100.0),
        _ => return None,
    };
    // across the bar, the fill colour in the middle and the other one at both sides
    let sides = u8_at(r, CURVE_GRADIENT_AT) == GRADIENT_FROM_MIDDLE;
    let direction = if sides { GradientDirection::LeftToRight } else { GradientDirection::TopToBottom };
    Some(Gradient { color, direction, middle: sides.then_some(fill) })
}

/// The gradient and the transparency of a layer background: the colours are in a list of the layer, without one the
/// second colour is white.
fn layer_gradient(out: &mut Layer, layer: &WinLayer) {
    let h = &layer.header;
    let opacity = if h.len() > LAYER_OPACITY_AT { u8_at(h, LAYER_OPACITY_AT) } else { 255 };
    let seen = |c: Color| Color::rgba(c.r, c.g, c.b, opacity);
    if u8_at(h, LAYER_GRADIENT_AT) & LAYER_GRADIENT_BITS == LAYER_TWO_COLORS {
        let list = details::color_list(&layer.note);
        let direction = if u8_at(h, LAYER_GRADIENT_AT + 1) & LAYER_GRADIENT_ACROSS != 0 {
            GradientDirection::LeftToRight
        } else {
            GradientDirection::TopToBottom
        };
        let last = list.last().copied().unwrap_or(Color::WHITE);
        let middle = (list.len() > 2).then(|| seen(list[list.len() / 2]));
        out.background_style.gradient = Some(Gradient { color: seen(last), direction, middle });
        out.background = list.first().copied().or(out.background);
    }
    out.background = out.background.map(seen);
}

/// The colour with the same hue and saturation at another lightness (0 black to 1 white).
fn with_lightness(c: Color, lightness: f64) -> Color {
    let rgb = [c.r, c.g, c.b].map(|v| f64::from(v) / 255.0);
    let (lo, hi) = (rgb.iter().copied().fold(1.0, f64::min), rgb.iter().copied().fold(0.0, f64::max));
    let l = (lo + hi) / 2.0;
    // the largest distance from the lightness that a channel can have
    let room = |l: f64| l.min(1.0 - l);
    let to = lightness.clamp(0.0, 1.0);
    let part = if room(l) > 0.0 { room(to) / room(l) } else { 0.0 };
    let [r, g, b] = rgb.map(|v| ((to + (v - l) * part) * 255.0).round().clamp(0.0, 255.0) as u8);
    Color::rgb(r, g, b)
}

/// The data labels of a plot: numbers as the worksheet shows them.
fn data_labels(plot: &mut Plot, r: &[u8], barred: bool) {
    let l = &mut plot.decor.labels;
    l.enable = true;
    let size = f64::from(u16_at(r, LABEL_SIZE_AT));
    if (1.0..=200.0).contains(&size) {
        l.font.size_pt = size;
    }
    if let Some(family) = font_family(r, LABEL_FONT_CODE_AT) {
        l.font.family = family.into();
    }
    let style = u8_at(r, LABEL_STYLE_AT);
    (l.font.italic, l.font.underline, l.font.bold) = (style & 2 != 0, style & 4 != 0, style & 8 != 0);
    l.rotate_deg = f64::from(u16_at(r, LABEL_ANGLE_AT)) / 10.0;
    let place = u8_at(r, LABEL_PLACE_AT) & 0x0F;
    l.dy_pt = -f64::from(u16_at(r, LABEL_SHIFT_AT) as i16) / 100.0 * l.font.size_pt;
    l.position = match place {
        0 => LabelPosition::Center,
        // inside the end of a bar
        1 if barred => {
            l.dy_pt += 0.1 * l.font.size_pt;
            LabelPosition::Below
        }
        1 => LabelPosition::Left,
        2 => LabelPosition::Right,
        4 => LabelPosition::Below,
        _ => LabelPosition::Above,
    };
    // an automatic colour is white on a dark bar
    let c = plot.symbol.color;
    let dark = 0.299 * f64::from(c.r) + 0.587 * f64::from(c.g) + 0.114 * f64::from(c.b) < 128.0;
    let automatic = if barred && place < 2 && dark { Color::WHITE } else { Color::BLACK };
    l.font.color = color_code(r, LABEL_COLOR_AT).unwrap_or(automatic);
}

pub(super) fn is_error_plot(rec: &WinColumn) -> bool {
    matches!(u8_at(&rec.record, CURVE_TYPE_AT), Y_ERROR_TYPE | X_ERROR_TYPE)
}

/// The data that a plot record draws: its X and Y data sets and the rows, first and one past the last.
#[derive(Clone, Copy, PartialEq)]
struct CurveData {
    x: usize,
    y: usize,
    rows: (u32, u32),
}

impl CurveData {
    fn of(rec: &WinColumn) -> CurveData {
        let r = &rec.record;
        CurveData {
            x: usize::from(u16_at(r, CURVE_X_AT)),
            y: usize::from(u16_at(r, CURVE_Y_AT)),
            rows: (u32_at(r, CURVE_FIRST_ROW_AT), u32_at(r, CURVE_END_ROW_AT)),
        }
    }
}

/// A plot record that is no error plot: its place in the layer and the plot made from it, if any.
struct Curve {
    record: usize,
    data: CurveData,
    plot: Option<usize>,
}

/// Gives the error column of an error plot to the plot it belongs to: the plot whose Y data set stands in the
/// X slot of the record, whose X data set stands behind the type and which draws the same rows; the nearest one in front
/// of it if several are alike. `before` is the number of `curves` in front of the error plot.
fn attach_error(
    layer: &mut Layer,
    curves: &[Curve],
    before: usize,
    rec: &WinColumn,
    columns: &Columns,
    notes: &mut Vec<String>,
) {
    let r = &rec.record;
    let owner = CurveData {
        x: usize::from(u16_at(r, CURVE_ERROR_OWNER_X_AT)),
        y: usize::from(u16_at(r, CURVE_X_AT)),
        rows: (u32_at(r, CURVE_FIRST_ROW_AT), u32_at(r, CURVE_END_ROW_AT)),
    };
    let nearest = |fits: &dyn Fn(&CurveData) -> bool| {
        let front = curves[..before.min(curves.len())].iter().rev().find(|c| fits(&c.data));
        front.or_else(|| curves.iter().find(|c| fits(&c.data)))
    };
    let owner = nearest(&|c| *c == owner)
        .or_else(|| nearest(&|c| (c.x, c.y) == (owner.x, owner.y)))
        .or_else(|| nearest(&|c| c.y == owner.y));
    let error = usize::from(u16_at(r, CURVE_Y_AT)).checked_sub(1).and_then(|i| columns.of_set.get(&i)).copied();
    // a curve that was skipped leaves no plot behind
    let plot = owner.and_then(|c| c.plot).and_then(|p| layer.plots.get_mut(p));
    let (Some(plot), Some(error)) = (plot, error) else {
        notes.push("an error bar column could not be attached to a plot".into());
        return;
    };
    let direction = match u8_at(r, CURVE_SHAPE_AT) & 3 {
        1 => ErrorDirection::Plus,
        2 => ErrorDirection::Minus,
        _ => ErrorDirection::Both,
    };
    let along_x = u8_at(r, CURVE_TYPE_AT) == X_ERROR_TYPE;
    let slot = if along_x { &mut plot.x_error } else { &mut plot.y_error };
    match *slot {
        // the same column up and down in two error plots is an error bar on both sides
        Some(first) if first == error => plot.error.direction = ErrorDirection::Both,
        None => {
            *slot = Some(error);
            // X and Y errors have one direction in the model; the Y errors keep theirs
            if !along_x || plot.y_error.is_none() {
                plot.error.direction = direction;
            }
        }
        Some(first) if !along_x && plot.error.minus_column.is_none() => {
            // one column up and another one down
            let (up, down) = if direction == ErrorDirection::Plus { (error, first) } else { (first, error) };
            *slot = Some(up);
            plot.error.minus_column = Some(down);
            plot.error.direction = ErrorDirection::Both;
        }
        Some(_) => {
            notes.push("a plot has more error bar columns than can be shown; the first ones were imported".into());
            return;
        }
    }
    let cap = f64::from(u16_at(r, CURVE_SIZE_AT)) / CURVE_UNITS_PER_POINT;
    if cap < 60.0 {
        plot.error.cap_width_pt = cap;
    }
    let width = f64::from(u16_at(r, CURVE_WIDTH_AT)) / CURVE_UNITS_PER_POINT;
    let own = color_code(r, CURVE_LINE_COLOR_AT);
    if along_x && plot.y_error.is_some() {
        // the look of the Y errors, which come first, counts for both
        return;
    }
    plot.error.width_pt = Some(width).filter(|w| *w < 20.0);
    plot.error.color = own;
    // an area only joins error bars that are connected; the fill of single ones is not drawn
    if fills_under(r) && u8_at(r, CURVE_CONNECT_AT) != 0 && !along_x {
        let base = if plot.kind == PlotKind::Scatter { plot.symbol.color } else { plot.line.color };
        let fill = color_code(r, CURVE_FILL_AT).or(own).unwrap_or(base);
        plot.error.band = Some(clear(Color::rgb(fill.r, fill.g, fill.b), u8_at(r, CURVE_FILL_CLEAR_AT)));
    }
}

pub(super) fn read_curve(
    layer: &mut Layer,
    run: &mut GroupRun,
    index: usize,
    rec: &WinColumn,
    columns: &Columns,
    notes: &mut Vec<String>,
) {
    let r = &rec.record;
    let (x_set, y_set) = (usize::from(u16_at(r, CURVE_X_AT)), usize::from(u16_at(r, CURVE_Y_AT)));
    if r.len() < CURVE_PLOT_LINE_COLOR_AT + 4 {
        notes.push("a plot record is too short and was skipped".into());
        return;
    }
    let ptype = u8_at(r, CURVE_TYPE_AT);
    let column = |set: usize| set.checked_sub(1).and_then(|i| columns.of_set.get(&i)).copied();

    let Some(y) = column(y_set) else {
        notes.push("a plot uses data that is not a worksheet column and was skipped".into());
        return;
    };
    let connect = u8_at(r, CURVE_CONNECT_AT);
    let shape_code = u8_at(r, CURVE_SHAPE_AT);
    let kind = match ptype {
        200 => PlotKind::Line,
        201 => PlotKind::Scatter,
        // a line and symbol plot with the shape "none" is a line
        202 if shape_code == 0 || u16_at(r, CURVE_SIZE_AT) == 0 => PlotKind::Line,
        202 => PlotKind::LineSymbol,
        203 => PlotKind::Column,
        204 => PlotKind::Area,
        // LabTalk's documented plot-type IDs (T223) of plots that read one Y column; the record layout
        // of these kinds was not compared byte for byte with Origin's.
        206 => PlotKind::Box,
        213 => PlotKind::StackedColumn,
        214 => PlotKind::StackedArea,
        215 => PlotKind::Bar,
        216 => PlotKind::StackedBar,
        219 => PlotKind::Histogram,
        225 => PlotKind::Pie,
        _ => {
            notes.push(format!("plot type {ptype} is not supported and is drawn as a line with symbols"));
            PlotKind::LineSymbol
        }
    };
    let symbol_code = color_code(r, CURVE_LINE_COLOR_AT);
    let line_code = color_code(r, CURVE_PLOT_LINE_COLOR_AT);
    let automatic = palette_color(index);
    // A scatter plot has no line: its colour is the symbol colour. Elsewhere the line has its own.
    let line_color = match kind {
        PlotKind::Scatter => symbol_code.or(line_code),
        _ => line_code.or(symbol_code),
    }
    .unwrap_or(automatic);
    let width = f64::from(u16_at(r, CURVE_WIDTH_AT)) / CURVE_UNITS_PER_POINT;
    let width = if width > 0.0 && width < 20.0 { width } else { 1.0 };
    let dash_code = usize::from(u8_at(r, CURVE_DASH_AT));
    let dash = Dash::ALL.get(dash_code).copied().unwrap_or(Dash::Solid);
    let size = match u16_at(r, CURVE_SIZE_AT) {
        code if SIZE_FROM_COLUMN.contains(&code) => 9.0,
        size => f64::from(size) / CURVE_UNITS_PER_POINT,
    };
    let size = if size > 0.0 && size < 60.0 { size } else { 5.0 };
    let shape = if shape_code == 0 { SymbolShape::Square } else { symbol_shape(shape_code, notes) };
    let barred = has_fill(kind);
    let fill =
        if barred { bar_fill(r).unwrap_or_else(|| palette_color(index)) } else { symbol_code.unwrap_or(line_color) };
    let no_fill = barred && r.get(CURVE_FILL_AT..CURVE_FILL_AT + 4) == Some(&COLOR_NONE);
    let auto = u8_at(r, CURVE_LINE_COLOR_AT + 3) != 0 && u8_at(r, CURVE_LINE_COLOR_AT + 3) != 1;
    let mut plot = Plot {
        x: column(x_set),
        y,
        y_error: None,
        // T476: the rows plotted, first and one past the last (0x07, 0x0B); `read_opj_from` drops the
        // range when it is all the rows of the Y data set
        rows: (u8_at(r, CURVE_ALL_ROWS_AT) != 3)
            .then(|| (u32_at(r, CURVE_FIRST_ROW_AT) as usize, u32_at(r, CURVE_END_ROW_AT) as usize)),
        kind,
        line: LineStyle {
            color: clear(line_color, u8_at(r, CURVE_LINE_CLEAR_AT)),
            width_pt: width,
            dash,
            connect: if kind == PlotKind::Column { Connect::Straight } else { connect_kind(connect, notes) },
            sort_x: false,
        },
        symbol: SymbolStyle {
            shape,
            size_pt: size,
            color: if barred { fill } else { clear(fill, u8_at(r, CURVE_SYMBOL_CLEAR_AT)) },
            filled: if barred { !no_fill } else { u8_at(r, CURVE_SYMBOL_FILL_AT) == 0 },
            // The byte holds Origin's interior number (checked on a file Origin 2016 saved, T323):
            // solid stays on `filled`, the others (Open is white inside) become an interior.
            interior: match u8_at(r, CURVE_SYMBOL_FILL_AT) {
                0 => None,
                code => SymbolInterior::from_origin_code(code),
            }
            .filter(|_| !barred),
            fill_color: None,
            edge_width_pt: 0.75,
            every: 1,
        },
        label: None,
        visible: true,
        auto_color: false,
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
        decor: Default::default(),
    };
    plot.decor.symbol_line.gap_to_symbol =
        kind == PlotKind::LineSymbol && u8_at(r, CURVE_JOINED_AT) & CURVE_JOINED_BIT == 0;
    // A plot group colours its members from a colour list by their place in the group. The list
    // is not always Origin's base palette (the owner's XRD figure draws black, red, blue, dark
    // cyan, magenta, dark yellow), and where the list is stored was not found; but Origin writes the
    // colour it drew into each record when it saves, so a colour written there wins, and only an
    // automatic one takes the base list (opj-format.md 10.9). A lone column plot or area keeps its
    // outline.
    if let Some((group, pos)) = run.place(u8_at(r, CURVE_GROUP_AT)) {
        let recorded = match kind {
            k if has_fill(k) => bar_fill(r),
            PlotKind::Scatter => symbol_code.or(line_code),
            _ => line_code.or(symbol_code),
        };
        plot.group = Some(group);
        if recorded.is_none() {
            let c = palette_color(pos);
            plot.symbol.color = c;
            if !barred {
                plot.line.color = c;
            }
        }
        plot.auto_color = false;
    }
    if kind == PlotKind::Area && auto {
        // an area is outlined in black unless the line colour was chosen
        plot.line.color = Color::BLACK;
    }
    if barred || fills_under(r) {
        if barred && kind != PlotKind::Area {
            // the outline has a colour of its own; none is no outline
            plot.line.color =
                color_code(r, CURVE_BORDER_COLOR_AT).or(line_code).or(symbol_code).unwrap_or(Color::BLACK);
            let outline = f64::from(u16_at(r, CURVE_BORDER_WIDTH_AT)) / CURVE_UNITS_PER_POINT;
            plot.line.width_pt = match r.get(CURVE_BORDER_COLOR_AT..CURVE_BORDER_COLOR_AT + 4) {
                Some(c) if c == COLOR_NONE => 0.0,
                _ if outline > 0.0 && outline < 20.0 => outline,
                _ => width.min(2.0),
            };
        }
        let (pattern, spacing) = details::fill_pattern(u8_at(r, CURVE_PATTERN_AT));
        plot.decor.fill.pattern = pattern;
        if pattern != FillPattern::None {
            plot.decor.fill.pattern_color = color_code(r, CURVE_PATTERN_COLOR_AT).unwrap_or(plot.line.color);
            let width = f64::from(u16_at(r, CURVE_PATTERN_WIDTH_AT));
            let width = if width > 0.0 && width < 1e4 { width } else { PATTERN_WIDTH_USUAL };
            plot.decor.fill.pattern_spacing_pt = spacing * width / PATTERN_WIDTH_USUAL;
            plot.decor.fill.pattern_width_pt = width / CURVE_UNITS_PER_POINT;
        }
        plot.decor.fill.transparency_pct = (f64::from(u8_at(r, CURVE_FILL_CLEAR_AT)) / 2.55).round() as u8;
        plot.decor.fill.gradient = gradient(r, color_code(r, CURVE_FILL_AT).unwrap_or(line_color));
        if let Some(side) = plot.decor.fill.gradient.filter(|g| g.middle.is_some()) {
            plot.symbol.color = side.color;
        }
    }
    if r.len() > LABEL_PLACE_AT && u8_at(r, LABEL_PLACE_AT) & LABEL_SHOWN_BIT != 0 {
        data_labels(&mut plot, r, barred);
    }
    if fills_under(r) && matches!(kind, PlotKind::Line | PlotKind::LineSymbol | PlotKind::Scatter) {
        plot.decor.fill_under = Some(color_code(r, CURVE_FILL_AT).unwrap_or(line_color));
        plot.decor.fill_under_mode = match u8_at(r, CURVE_FILL_MODE_AT) {
            0 => FillUnderMode::ToNextPlot,
            _ => FillUnderMode::InclusiveBrokenByMissingValues,
        };
    }
    if kind == PlotKind::Histogram && u8_at(r, CURVE_CONNECT_AT) & CURVE_OWN_BAR_WIDTH != 0 {
        let gap = 100.0 - f64::from(u16_at(r, CURVE_SIZE_AT)) / CURVE_BAR_WIDTH_PER_PERCENT;
        plot.hist.gap_pct = Some(gap).filter(|g| *g > 0.0 && *g < 100.0);
    }
    let edge = u16_at(r, CURVE_EDGE_AT);
    if kind.has_symbols() && (1..=100).contains(&edge) {
        plot.symbol.edge_width_pt = plot.symbol.size_pt / 2.0 * f64::from(edge) / 100.0;
    }
    if kind == PlotKind::Box {
        // a box has the colour of its lines, not the one of its fill
        plot.symbol.color = symbol_code.or(color_code(r, CURVE_BORDER_COLOR_AT)).unwrap_or(plot.symbol.color);
        plot.decor.boxes.fill = color_code(r, CURVE_FILL_AT);
    }
    if kind == PlotKind::Histogram {
        // the line of the curve record is the one of the distribution curve; the bars have an outline of their own
        let line = HistogramCurve {
            color: Some(line_code.unwrap_or(Color::BLACK)),
            width_pt: Some(width),
            ..DistributionCurve::Normal.into()
        };
        plot.decor.distribution_curve = Some(line);
    }
    if kind == PlotKind::Column {
        // A column plot keeps the width of its bars in the size field: (100 - gap) * 50, so 4000 is
        // Origin's default gap of 20 percent (graphing spec 14.7). The layer's first column plot
        // sets the gap of the layer's bars.
        // a plot with its own width has it in another field (T744)
        let own = u8_at(r, CURVE_CONNECT_AT) & CURVE_OWN_BAR_WIDTH != 0 && u16_at(r, CURVE_BAR_WIDTH_AT) > 0;
        let bar_width =
            f64::from(u16_at(r, if own { CURVE_BAR_WIDTH_AT } else { CURVE_SIZE_AT })) / CURVE_BAR_WIDTH_PER_PERCENT;
        if !layer.plots.iter().any(|p| p.kind == PlotKind::Column) && (0.0..=100.0).contains(&bar_width) {
            layer.bars.gap_pct = 100.0 - bar_width;
        }
    }
    if x_set != 0 && column(x_set).is_none() {
        notes.push("a plot's X data is not a worksheet column; it was plotted against the row number".into());
    }
    let offset = |at: usize| {
        let v = f64_at(r, at);
        if v.is_finite() && v != NO_VALUE && v.abs() < 1e300 { v } else { 0.0 }
    };
    let (dx, dy) = (offset(CURVE_X_OFFSET_AT), offset(CURVE_Y_OFFSET_AT));
    if layer.plot_offset(y).is_none() {
        // Every curve gets an entry (an offset of 0 included); entries are dropped again when no
        // curve of the layer is moved.
        let o = layer.plot_offset_mut(y);
        o.x = dx;
        o.y = dy;
        let factor = f64_at(r, CURVE_Y_FACTOR_AT);
        if factor.is_finite() && factor != NO_VALUE && factor != 0.0 && factor.abs() < 1e300 {
            o.y_multiplier = factor;
        }
    }
    // Colours point by point: from a list, or by the value of a column.
    let by_column = || details::data_set(rec, details::COLOR_ROLE).and_then(|name| columns.named.get(&name)).copied();
    let colors = |by: Option<ColumnId>| {
        let colors = details::color_list(&rec.note);
        (!colors.is_empty()).then_some(PointColors { colors, by, levels: None })
    };
    match tint(r, if barred { CURVE_FILL_AT } else { CURVE_LINE_COLOR_AT }) {
        Tint::ByPoint => plot.decor.colors = colors(None),
        Tint::ByColumn if by_column().is_some() => plot.decor.colors = colors(by_column()),
        Tint::Mapped if by_column().is_some() => {
            // the levels of a plot coloured by itself count its points per area, which the file does not hold
            let by_itself = by_column() == Some(y);
            let levels = field::levels(rec).map(|l| l.table).filter(|_| !by_itself);
            if levels.is_some() {
                plot.decor.colors = Some(PointColors { colors: Vec::new(), by: by_column(), levels });
            } else {
                plot.color_from = by_column();
                notes.push("a plot is coloured by a colour map; Argos's own levels are used".into());
            }
        }
        Tint::ByColumn | Tint::Mapped => {
            notes.push("a plot takes its colours from data that is not a worksheet column".into());
        }
        Tint::Auto | Tint::One(_) => {}
    }
    if !barred && SIZE_FROM_COLUMN.contains(&u16_at(r, CURVE_SIZE_AT)) {
        let set = details::data_set(rec, details::SIZE_ROLE);
        plot.size_from = set.and_then(|name| columns.named.get(&name)).copied();
        let factor = f64::from(f32::from_bits(u32_at(r, CURVE_SIZE_FACTOR_AT)));
        plot.decor.size_per_value = Some(factor).filter(|f| plot.size_from.is_some() && *f > 0.0 && *f < 1e6);
    }
    layer.plots.push(plot);
}

#[cfg(test)]
#[path = "graph_look_tests.rs"]
mod look_tests;

#[cfg(test)]
mod tests {
    use super::super::window::ANN_NAME_AT;
    use super::*;

    pub(super) fn put_u16(b: &mut [u8], at: usize, v: u16) {
        b[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }

    pub(super) fn put_f64(b: &mut [u8], at: usize, v: f64) {
        b[at..at + 8].copy_from_slice(&v.to_le_bytes());
    }

    pub(super) fn window_header() -> Vec<u8> {
        let mut h = vec![0u8; 195];
        put_u16(&mut h, PAGE_WIDTH_AT, 6000);
        put_u16(&mut h, PAGE_HEIGHT_AT, 3000);
        h
    }

    pub(super) fn layer_header() -> Vec<u8> {
        let mut h = vec![0u8; 361];
        put_f64(&mut h, X_MIN_AT, 0.0);
        put_f64(&mut h, X_MAX_AT, 10.0);
        put_f64(&mut h, X_STEP_AT, 2.0);
        put_f64(&mut h, Y_MIN_AT, 1.0);
        put_f64(&mut h, Y_MAX_AT, 1000.0);
        put_f64(&mut h, Y_STEP_AT, 1.0);
        h[Y_SCALE_AT] = 1;
        h[Y_MINOR_AT] = 8;
        h[X_MINOR_AT] = 1;
        put_u16(&mut h, RECT_AT, 600);
        put_u16(&mut h, RECT_AT + 2, 300);
        put_u16(&mut h, RECT_AT + 4, 5400);
        put_u16(&mut h, RECT_AT + 6, 2400);
        h
    }

    pub(super) fn curve(y: u16, x: u16, ptype: u16, color: [u8; 4]) -> WinColumn {
        let mut r = vec![0u8; 515];
        put_u16(&mut r, CURVE_Y_AT, y);
        put_u16(&mut r, CURVE_X_AT, x);
        put_u16(&mut r, CURVE_TYPE_AT, ptype);
        put_u16(&mut r, CURVE_WIDTH_AT, 1500);
        put_u16(&mut r, CURVE_SIZE_AT, 4500);
        r[CURVE_SHAPE_AT] = 2;
        r[CURVE_CONNECT_AT] = 1;
        r[CURVE_DASH_AT] = 2;
        r[CURVE_LINE_COLOR_AT..CURVE_LINE_COLOR_AT + 4].copy_from_slice(&color);
        r[CURVE_PLOT_LINE_COLOR_AT..CURVE_PLOT_LINE_COLOR_AT + 4].copy_from_slice(&color);
        WinColumn {
            storage: Vec::new(),
            dataset: y.into(),
            designation: 0,
            short_name: String::new(),
            value_type: 0,
            note: Vec::new(),
            record: r,
            code: Default::default(),
        }
    }

    pub(super) fn text_annotation(name: &str, text: &str, size: u16, rect: [u16; 4]) -> WinAnnotation {
        let mut header = vec![0u8; 131];
        for (k, v) in rect.iter().enumerate() {
            put_u16(&mut header, ANN_RECT_AT + 2 * k, *v);
        }
        header[ANN_NAME_AT..ANN_NAME_AT + name.len()].copy_from_slice(name.as_bytes());
        let mut block1 = vec![0u8; 102];
        put_u16(&mut block1, ANN_FONT_AT, size);
        WinAnnotation { header, block1, block2: text.as_bytes().to_vec(), ..Default::default() }
    }

    pub(super) fn axis_blocks(font: u8, labels: bool, ticks: u8, opposite: bool) -> Vec<Vec<u8>> {
        let mut blocks = vec![vec![0u8; 515]; 6];
        blocks[AXIS_LABELS][AXIS_FONT_AT] = font;
        blocks[AXIS_LABELS][AXIS_FLAGS_AT] = if labels { 0x40 } else { 0 };
        put_u16(&mut blocks[AXIS_LINE], AXIS_LINE_WIDTH_AT, 1500);
        blocks[AXIS_LINE][AXIS_TICKS_AT] = ticks;
        blocks[AXIS_LINE][AXIS_FLAGS_AT] = 0x40;
        blocks[AXIS_OPPOSITE][AXIS_FLAGS_AT] = if opposite { 0x40 } else { 0 };
        blocks
    }

    pub(super) fn window() -> Window {
        let layer = WinLayer {
            storage: Vec::new(),
            note: Vec::new(),
            name: String::new(),
            header: layer_header(),
            annotations: vec![
                text_annotation("YL", "\\b(\\p89(Current (mA)))", 28, [10, 500, 80, 2000]),
                text_annotation("Text3", "Peak\r\nA", 20, [2000, 100, 2400, 200]),
                text_annotation("Legend", "\\l(1) %(1)", 18, [3000, 400, 4000, 700]),
                text_annotation("_hidden", "x", 10, [0, 0, 1, 1]),
            ],
            columns: vec![
                curve(2, 1, 202, [3, 0, 0, 0]),
                curve(3, 1, 200, [0xF7, 0xFF, 0xFF, 0xFF]),
                curve(4, 3, 0x1E7, [0xF7, 0xFF, 0xFF, 0xFF]),
            ],
            axes: vec![axis_blocks(24, false, 0xE0, true), axis_blocks(21, true, 0x50, false), Vec::new()],
        };
        Window {
            name: "Graph7".into(),
            label: "My figure".into(),
            comments: String::new(),
            layers: vec![layer],
            header: window_header(),
        }
    }

    pub(super) fn ids() -> HashMap<usize, ColumnId> {
        (0..6).map(|i| (i, ColumnId(100 + i as u64))).collect()
    }

    #[test]
    fn page_frame_axes_and_scale_are_read() {
        let mut warnings = Vec::new();
        let g = build(&window(), &ids(), &mut warnings);
        assert_eq!((g.name.as_str(), g.long_name.as_str()), ("Graph7", "My figure"));
        assert!((g.page.width_pt - 720.0).abs() < 1e-9 && (g.page.height_pt - 360.0).abs() < 1e-9);
        let l = &g.layers[0];
        assert!((l.frame.left - 0.1).abs() < 1e-9 && (l.frame.top - 0.1).abs() < 1e-9);
        assert!((l.frame.width - 0.8).abs() < 1e-9 && (l.frame.height - 0.7).abs() < 1e-9);
        assert_eq!((l.x_axis.min, l.x_axis.max, l.x_axis.major_step), (Some(0.0), Some(10.0), Some(2.0)));
        assert_eq!(l.x_axis.scale, ScaleKind::Linear);
        assert_eq!((l.y_axis.min, l.y_axis.max, l.y_axis.major_step), (Some(1.0), Some(1000.0), None));
        assert_eq!(l.y_axis.scale, ScaleKind::Log10);
        assert_eq!(l.y_axis.minor_ticks, 8);
    }

    #[test]
    fn axis_blocks_give_ticks_labels_fonts_and_box() {
        let mut warnings = Vec::new();
        let g = build(&window(), &ids(), &mut warnings);
        let l = &g.layers[0];
        assert!(!l.x_axis.show_tick_labels && l.y_axis.show_tick_labels);
        assert_eq!((l.x_axis.major_tick, l.x_axis.minor_tick), (TickDirection::Out, TickDirection::Both));
        assert_eq!((l.y_axis.major_tick, l.y_axis.minor_tick), (TickDirection::In, TickDirection::In));
        assert_eq!((l.x_axis.tick_font.size_pt, l.y_axis.tick_font.size_pt), (24.0, 21.0));
        assert!(l.x_axis.show_opposite && !l.y_axis.show_opposite);
        assert!((l.x_axis.line_width_pt - 3.0).abs() < 1e-9);
    }

    #[test]
    fn titles_labels_and_legend_come_from_annotations() {
        let mut warnings = Vec::new();
        let g = build(&window(), &ids(), &mut warnings);
        let l = &g.layers[0];
        assert_eq!(l.y_axis.title.as_deref(), Some("\\b(\\p89(Current (mA)))"));
        assert!(l.y_axis.show_title && !l.x_axis.show_title);
        assert!(l.legend.visible);
        assert!(matches!(l.legend.position, LegendPosition::Manual { .. }));
        // Two lines of text become two labels; the hidden object is ignored.
        assert_eq!(l.labels.len(), 2);
        assert_eq!(l.labels[0].text, "Peak");
        assert!(l.labels[1].y > l.labels[0].y);
    }

    #[test]
    fn legend_text_is_kept_only_when_it_is_not_the_automatic_text() {
        let legend_text = |text: &str| {
            let mut w = window();
            w.layers[0].annotations[2] = text_annotation("Legend", text, 18, [3000, 400, 4000, 700]);
            build(&w, &ids(), &mut Vec::new()).layers[0].legend.text.clone()
        };
        assert_eq!(legend_text("\\l(1) %(1)\r\n\\l(2) %(2)\r\n"), None);
        // a legend that leaves out a plot
        assert_eq!(legend_text("\\l(1) %(1)").as_deref(), Some("\\l(1) %(1)"));
        assert_eq!(legend_text("\\l(1.1) %(1.1)\r\n\\l(2.1) %(2.1)").as_deref(), Some("\\l(1.1) %(1.1)"));
        assert_eq!(legend_text("\\l(1) Fe\r\n\\l(2) %(2)").as_deref(), Some("\\l(1) Fe\n\\l(2) %(2)"));
        assert_eq!(legend_text("\\l(1) %(2)").as_deref(), Some("\\l(1) %(2)"));
        assert_eq!(legend_text("T = 5 K").as_deref(), Some("T = 5 K"));
    }

    #[test]
    fn curves_have_columns_type_colors_widths_and_error_bars() {
        let mut warnings = Vec::new();
        let g = build(&window(), &ids(), &mut warnings);
        let p = &g.layers[0].plots;
        assert_eq!(p.len(), 2, "the error plot is attached, not listed");
        assert_eq!((p[0].y, p[0].x), (ColumnId(101), Some(ColumnId(100))));
        assert_eq!(p[0].kind, PlotKind::LineSymbol);
        assert_eq!(p[0].line.color, Color::rgb(0, 0, 255));
        assert!((p[0].line.width_pt - 3.0).abs() < 1e-9 && (p[0].symbol.size_pt - 9.0).abs() < 1e-9);
        assert_eq!((p[0].line.dash, p[0].symbol.shape), (Dash::Dot, SymbolShape::Circle));
        assert_eq!(p[1].kind, PlotKind::Line);
        assert_eq!(p[1].line.color, palette_color(1), "automatic colour follows the plot position");
        assert_eq!(p[1].y_error, Some(ColumnId(103)));
    }

    #[test]
    fn the_first_column_plot_gives_the_gap_between_bars() {
        let mut w = window();
        // Bar widths as Origin saved them for gaps of 40 and 55 percent.
        let mut bars = curve(2, 1, 203, [0, 0, 0, 0]);
        put_u16(&mut bars.record, CURVE_SIZE_AT, 3000);
        let mut second = curve(3, 1, 203, [0, 0, 0, 0]);
        put_u16(&mut second.record, CURVE_SIZE_AT, 2250);
        w.layers[0].columns = vec![bars, second];
        let mut warnings = Vec::new();
        let g = build(&w, &ids(), &mut warnings);
        let l = &g.layers[0];
        assert_eq!(l.plots.len(), 2);
        assert_eq!(l.bars.gap_pct, 40.0);
        assert_eq!(l.bars.overlap_pct, 0.0);
        // A layer without column plots keeps the default gap.
        let g = build(&window(), &ids(), &mut warnings);
        assert_eq!(g.layers[0].bars, argos_core::graph::BarSpacing::default());
        // A width outside 0..100 percent is not a gap.
        let mut w = window();
        let mut odd = curve(2, 1, 203, [0, 0, 0, 0]);
        put_u16(&mut odd.record, CURVE_SIZE_AT, 6000);
        w.layers[0].columns = vec![odd];
        assert_eq!(build(&w, &ids(), &mut warnings).layers[0].bars.gap_pct, 20.0);
    }

    #[test]
    fn unknown_data_and_short_records_give_warnings_not_panics() {
        let mut w = window();
        w.layers[0].columns.push(curve(9, 1, 200, [0, 0, 0, 0]));
        w.layers[0].columns.push(WinColumn {
            storage: Vec::new(),
            dataset: 0,
            designation: 0,
            short_name: String::new(),
            value_type: 0,
            note: Vec::new(),
            record: vec![1, 2, 3],
            code: Default::default(),
        });
        w.layers[0].header.truncate(20);
        w.header.truncate(10);
        let mut warnings = Vec::new();
        let g = build(&w, &ids(), &mut warnings);
        assert_eq!(g.layers[0].plots.len(), 2);
        assert!(warnings.iter().any(|m| m.contains("page size")));
        assert!(warnings.iter().any(|m| m.contains("not a worksheet column")));
    }

    #[test]
    fn escapes_are_left_out_of_the_text_that_is_measured() {
        assert_eq!(strip_escapes("\\b(Lady Bird)"), "Lady Bird");
    }

    #[test]
    fn palette_has_the_default_colour_order() {
        assert_eq!(palette_color(0), Color::BLACK);
        assert_eq!(palette_color(1), Color::RED);
        assert_eq!(palette_color(3), Color::BLUE);
        assert_eq!(palette_color(22), Color::rgb(255, 128, 255));
        assert_eq!(palette_color(24), Color::BLACK);
    }

    /// Axis blocks with the visibility bits of graphing spec 12.7: primary-side tick labels,
    /// primary line, opposite-side tick labels, opposite line.
    fn axis_sides(labels: bool, line: bool, opposite_labels: bool, opposite_line: bool) -> Vec<Vec<u8>> {
        let mut blocks = axis_blocks(20, labels, 0x50, opposite_line);
        blocks[AXIS_LINE][AXIS_FLAGS_AT] = if line { 0x40 } else { 0 };
        blocks[AXIS_OPPOSITE_LABELS][AXIS_FLAGS_AT] = if opposite_labels { 0x40 } else { 0 };
        blocks
    }

    fn with_offset(mut c: WinColumn, y: f64) -> WinColumn {
        put_f64(&mut c.record, CURVE_Y_OFFSET_AT, y);
        c
    }

    #[test]
    fn curve_offsets_give_an_individual_stack() {
        let mut w = window();
        w.layers[0].columns =
            vec![with_offset(curve(2, 1, 200, [0, 0, 0, 0]), 0.0), with_offset(curve(3, 1, 200, [1, 0, 0, 0]), 378.3)];
        let g = build(&w, &ids(), &mut Vec::new());
        let l = &g.layers[0];
        assert_eq!(l.stack, Stack::Individual);
        assert_eq!(l.plot_offset(ColumnId(101)).map(|o| o.y), Some(0.0));
        assert_eq!(l.plot_offset(ColumnId(102)).map(|o| (o.x, o.y)), Some((0.0, 378.3)));
        // Origin's "no value" and numbers that are not finite count as no offset.
        for odd in [NO_VALUE, f64::NAN, f64::INFINITY, 0.0] {
            let mut w = window();
            w.layers[0].columns =
                vec![curve(2, 1, 200, [0, 0, 0, 0]), with_offset(curve(3, 1, 200, [1, 0, 0, 0]), odd)];
            let l = &build(&w, &ids(), &mut Vec::new()).layers[0];
            assert_eq!(l.stack, Stack::None, "{odd}");
            assert!(l.plot_offsets.is_empty(), "{odd}");
        }
    }

    /// The window of [`window`] with a second layer on the same frame that shows only a right Y
    /// axis (automatic colour) and the top line, as Origin's double-Y graph does.
    fn double_y_window() -> Window {
        let mut w = window();
        let mut second = w.layers[0].clone();
        second.annotations = vec![text_annotation("YR", "Sine (mA)", 22, [5500, 500, 5600, 2000])];
        second.columns = vec![curve(5, 1, 200, [0xF7, 0xFF, 0xFF, 0xFF])];
        let mut y = axis_sides(false, false, true, true);
        put_u16(&mut y[AXIS_LINE], AXIS_COLOR_AT, AXIS_AUTO_COLOR);
        put_u16(&mut y[AXIS_OPPOSITE], AXIS_COLOR_AT, AXIS_AUTO_COLOR);
        second.axes = vec![axis_sides(false, false, false, true), y, Vec::new()];
        w.layers[0].annotations[2] = text_annotation("legend", "\\l(1.1) %(1.1)", 18, [3000, 400, 4000, 700]);
        w.layers[0].axes[0] = axis_sides(true, true, false, false);
        w.layers.push(second);
        w
    }

    #[test]
    fn a_second_layer_with_a_right_axis_on_the_same_frame_becomes_a_linked_layer() {
        let mut warnings = Vec::new();
        let g = build(&double_y_window(), &ids(), &mut warnings);
        assert_eq!(g.layers.len(), 2);
        let (root, right) = (&g.layers[0], &g.layers[1]);
        assert_eq!(right.link, Some(LayerLink { parent: 0, x: ScaleLink::Straight, y: ScaleLink::None }));
        assert_eq!(right.frame, Frame { left: 0.0, top: 0.0, width: 1.0, height: 1.0 });
        assert_eq!((right.y_axis.side, right.x_axis.side), (AxisSide::Opposite, AxisSide::Hidden));
        assert!(right.y_axis.show_tick_labels && right.y_axis.color_follows_plot);
        assert_eq!(right.y_axis.title.as_deref(), Some("Sine (mA)"));
        assert!(right.y_axis.show_title && !right.legend.visible);
        assert!(root.legend.visible && root.legend.scope == LegendScope::Graph, "the lower-case legend is found");
        assert!(root.x_axis.show_opposite, "the right layer's top line closes the box");
        assert!(!root.y_axis.show_opposite && !root.y_axis.color_follows_plot);
        assert_eq!(right.plots.len(), 1);
        assert!(!warnings.iter().any(|m| m.contains("top or right")), "{warnings:?}");
    }

    #[test]
    fn a_right_axis_layer_elsewhere_or_a_plain_second_layer_stays_unlinked() {
        // Another frame: an inset with its axis on the right is drawn there, but not linked.
        let mut w = double_y_window();
        put_u16(&mut w.layers[1].header, RECT_AT, 3000);
        let g = build(&w, &ids(), &mut Vec::new());
        assert!(g.layers[1].link.is_none());
        assert_eq!(g.layers[1].y_axis.side, AxisSide::Opposite);
        // The same frame with the axis on the left and a box: two plain overlapping layers.
        let mut w = double_y_window();
        w.layers[1].axes[1] = axis_sides(true, true, false, true);
        let g = build(&w, &ids(), &mut Vec::new());
        assert!(g.layers[1].link.is_none());
        assert_eq!(g.layers[1].y_axis.side, AxisSide::Normal);
        // Tick labels on both sides: linked, drawn on the right and repeated on the left.
        let mut w = double_y_window();
        w.layers[1].axes[1] = axis_sides(true, true, true, true);
        let mut warnings = Vec::new();
        let g = build(&w, &ids(), &mut warnings);
        assert!(g.layers[1].link.is_some());
        assert_eq!(g.layers[1].y_axis.opposite_style.show_tick_labels, Some(true));
    }

    #[test]
    fn the_legend_frame_is_read_from_the_frame_colour() {
        let frame = |colour: Option<[u8; 4]>| {
            let mut w = window();
            put_u16(&mut w.layers[0].annotations[2].block1, LEGEND_FRAME_WIDTH_AT, 250);
            if let Some(c) = colour {
                w.layers[0].annotations[2].block1[LEGEND_FRAME_COLOR_AT..LEGEND_FRAME_COLOR_AT + 4].copy_from_slice(&c);
            }
            build(&w, &ids(), &mut Vec::new()).layers[0].legend.frame
        };
        assert!(frame(None), "a black frame colour (0) is a frame");
        assert!(frame(Some([3, 0, 0, 0])));
        assert!(!frame(Some([0xFC, 0xFF, 0xFF, 0xFF])), "the colour 'none' is no frame");
        let mut w = window();
        put_u16(&mut w.layers[0].annotations[2].block1, LEGEND_FRAME_WIDTH_AT, 0);
        assert!(!build(&w, &ids(), &mut Vec::new()).layers[0].legend.frame, "a line without a width is no frame");
    }

    #[test]
    fn plot_groups_are_read_with_the_colours_of_the_list() {
        let mut w = window();
        let rec = |flags: u8, y: u16| {
            let mut c = curve(y, 1, 200, [0xF7, 0xFF, 0xFF, 0xFF]);
            c.record[CURVE_GROUP_AT] = flags;
            c
        };
        // three plots in a group, one outside, a lone first-bit plot (no group), two more in a group
        w.layers[0].columns = vec![
            rec(0x29, 2),
            rec(0x19, 3),
            rec(0x19, 4),
            rec(0x09, 5),
            rec(0x29, 6),
            rec(0x09, 2),
            rec(0x29, 3),
            rec(0x19, 4),
        ];
        let g = build(&w, &ids(), &mut Vec::new());
        let plots = &g.layers[0].plots;
        let groups: Vec<Option<u32>> = plots.iter().map(|p| p.group).collect();
        assert_eq!(groups, vec![Some(1), Some(1), Some(1), None, None, None, Some(3), Some(3)]);
        let (r, gr) = (Color::rgb(255, 0, 0), Color::rgb(0, 255, 0));
        assert_eq!((plots[0].line.color, plots[1].line.color, plots[2].line.color), (Color::BLACK, r, gr));
        assert_eq!(
            (plots[6].line.color, plots[7].line.color),
            (Color::BLACK, r),
            "a second group starts at black again"
        );
        assert_eq!(plots[1].symbol.color, r);
    }

    /// A group saved by a script holds what it started from, not what Origin draws: the lists named by the
    /// first curve's increment byte step on as Origin's pictures of these records show.
    #[test]
    fn a_group_steps_on_as_origin_draws_it() {
        let list = |from: usize| [0, 1, 2].map(|k| palette_color(from + k));
        let blue = [palette_color(3); 3];
        let auto = [0xF7, 0xFF, 0xFF, 0xFF];
        // (increment byte, plot type, symbol colour of the first record) -> line and symbol colours
        for (flags, plot_type, first, lines, symbols) in [
            (0x45, 202, auto, list(0), list(0)),
            // a chosen symbol colour goes to all symbols, the lines still start at black
            (0x45, 202, [3, 0, 0, 0], list(0), blue),
            (0x45, 202, [200, 120, 40, 1], list(0), [Color::rgb(200, 120, 40); 3]),
            // a scatter plot does not take it
            (0x45, 201, [3, 0, 0, 0], list(0), list(0)),
            // no shapes: both lists start at the first colour, at black for an RGB colour
            (0x41, 202, [3, 0, 0, 0], list(3), list(3)),
            (0x41, 202, [200, 120, 40, 1], list(0), list(0)),
        ] {
            let mut w = window();
            let rec = |group: u8, y: u16| {
                let mut c = curve(y, 1, plot_type, [3, 0, 0, 0]);
                let chosen = if group == 0x29 { first } else { auto };
                c.record[CURVE_GROUP_AT] = group;
                c.record[CURVE_INCREMENT_AT] = flags;
                // a shape chosen for the first member; the others hold the square of the plot command
                c.record[CURVE_SHAPE_AT] = if group == 0x29 { 3 } else { 1 };
                c.record[CURVE_LINE_COLOR_AT..CURVE_LINE_COLOR_AT + 4].copy_from_slice(&chosen);
                // the line of a plot nobody coloured holds black, the first list position
                let line = if chosen == auto { [0; 4] } else { chosen };
                c.record[CURVE_PLOT_LINE_COLOR_AT..CURVE_PLOT_LINE_COLOR_AT + 4].copy_from_slice(&line);
                c
            };
            w.layers[0].columns = vec![rec(0x29, 2), rec(0x19, 3), rec(0x19, 4)];
            let g = build(&w, &ids(), &mut Vec::new());
            let plots = &g.layers[0].plots;
            if plot_type == 202 {
                assert_eq!([0, 1, 2].map(|k| plots[k].line.color), lines, "{flags:02x} {first:?}");
            }
            assert_eq!([0, 1, 2].map(|k| plots[k].symbol.color), symbols, "{flags:02x} {first:?}");
            let shapes = [0, 1, 2].map(|k| plots[k].symbol.shape);
            if flags & INCREMENT_SHAPE != 0 {
                assert_eq!(shapes, SymbolShape::INCREMENT[..3]);
            } else {
                assert_eq!(shapes, [SymbolShape::TriangleUp, SymbolShape::Square, SymbolShape::Square]);
            }
        }
    }

    /// A project saved after colours were set in Origin's window: the records hold what is drawn, and
    /// the increment byte still names the lists (two columns of a CV figure: steel blue and grey).
    #[test]
    fn a_group_with_colours_of_its_own_keeps_them() {
        let (blue, grey) = ([93, 130, 179, 1], [148, 149, 130, 1]);
        let (red, green, navy) = ([1, 0, 0, 0], [2, 0, 0, 0], [9, 0, 0, 0]);
        // (plot type, field, what the two or three records hold)
        for (plot_type, at, codes) in [
            (203, CURVE_FILL_AT, vec![blue, grey]),
            (203, CURVE_FILL_AT, vec![blue, blue]),
            (203, CURVE_FILL_AT, vec![red, green, navy]),
            (201, CURVE_LINE_COLOR_AT, vec![red, navy, green]),
            (202, CURVE_LINE_COLOR_AT, vec![blue, grey]),
            (200, CURVE_PLOT_LINE_COLOR_AT, vec![navy, green, red]),
        ] {
            let mut w = window();
            w.layers[0].columns = (0..codes.len())
                .map(|k| {
                    let mut c = curve(2, 1, plot_type, [0xF7, 0xFF, 0xFF, 0xFF]);
                    c.record[CURVE_GROUP_AT] = if k == 0 { 0x29 } else { 0x19 };
                    c.record[CURVE_INCREMENT_AT] = if plot_type == 201 { 0x40 } else { 0x45 };
                    c.record[at..at + 4].copy_from_slice(&codes[k]);
                    c
                })
                .collect();
            let g = build(&w, &ids(), &mut Vec::new());
            for (plot, code) in g.layers[0].plots.iter().zip(&codes) {
                let drawn = match at {
                    CURVE_PLOT_LINE_COLOR_AT => plot.line.color,
                    _ => plot.symbol.color,
                };
                assert_eq!(Some(drawn), color_code(code, 0), "type {plot_type}");
            }
        }
    }

    /// Shapes given to the members one by one stay; the list would draw square, circle, triangle.
    #[test]
    fn a_group_with_shapes_of_its_own_keeps_them() {
        let mut w = window();
        let rec = |flags: u8, shape: u8| {
            let mut c = curve(2, 1, 202, [0, 0, 0, 0]);
            c.record[CURVE_GROUP_AT] = flags;
            c.record[CURVE_INCREMENT_AT] = 0x06;
            c.record[CURVE_SHAPE_AT] = shape;
            c
        };
        w.layers[0].columns = vec![rec(0x29, 6), rec(0x19, 1), rec(0x19, 10)];
        let g = build(&w, &ids(), &mut Vec::new());
        let codes: Vec<u8> = g.layers[0].plots.iter().map(|p| p.symbol.shape.origin_code()).collect();
        assert_eq!(codes, [6, 1, 10]);
    }

    /// The 17th member of a group is a square again: Origin's increment list has 16 shapes.
    #[test]
    fn the_shapes_of_a_long_group_follow_the_increment_list() {
        let mut w = window();
        let rec = |k: u16| {
            let mut c = curve(2 + k % 3, 1, 202, [0, 0, 0, 0]);
            c.record[CURVE_GROUP_AT] = if k == 0 { 0x29 } else { 0x19 };
            c.record[CURVE_INCREMENT_AT] = 0x45;
            c.record[CURVE_SHAPE_AT] = 1;
            c
        };
        w.layers[0].columns = (0..17).map(rec).collect();
        let g = build(&w, &ids(), &mut Vec::new());
        let codes: Vec<u8> = g.layers[0].plots.iter().map(|p| p.symbol.shape.origin_code()).collect();
        assert_eq!(codes, [1, 2, 3, 4, 5, 15, 16, 17, 18, 19, 20, 6, 7, 8, 9, 10, 1]);
    }

    #[test]
    fn a_grouped_column_plot_is_filled_from_the_list_and_keeps_its_outline() {
        let mut w = window();
        let rec = |flags: u8, y: u16| {
            let mut c = curve(y, 1, 203, [0xF7, 0xFF, 0xFF, 0xFF]);
            c.record[CURVE_GROUP_AT] = flags;
            c
        };
        w.layers[0].columns = vec![rec(0x29, 2), rec(0x19, 3)];
        let g = build(&w, &ids(), &mut Vec::new());
        let plots = &g.layers[0].plots;
        assert_eq!((plots[0].symbol.color, plots[1].symbol.color), (Color::BLACK, Color::rgb(255, 0, 0)));
        assert_eq!(plots[1].line.color, Color::BLACK);
        assert_eq!((plots[0].group, plots[1].group), (Some(1), Some(1)));
    }

    /// The owner's XRD figure: a group whose records hold black, red, blue and dark cyan (list
    /// positions 0, 1, 3, 12) is drawn with those colours by Origin, not with the base list.
    #[test]
    fn a_group_keeps_the_colours_written_in_its_records() {
        let mut w = window();
        let rec = |flags: u8, color: [u8; 4]| {
            let mut c = curve(2, 1, 200, color);
            c.record[CURVE_GROUP_AT] = flags;
            c
        };
        w.layers[0].columns = vec![
            rec(0x29, [0, 0, 0, 0]),
            rec(0x19, [1, 0, 0, 0]),
            rec(0x19, [3, 0, 0, 0]),
            rec(0x19, [12, 0, 0, 0]),
            rec(0x19, [0xF7, 0xFF, 0xFF, 0xFF]),
        ];
        let g = build(&w, &ids(), &mut Vec::new());
        let colors: Vec<Color> = g.layers[0].plots.iter().map(|p| p.line.color).collect();
        assert_eq!(
            colors,
            vec![Color::BLACK, Color::RED, Color::BLUE, Color::rgb(0, 128, 128), palette_color(4)],
            "written colours win; an automatic one takes the list colour of its place"
        );
    }

    /// A label turned 90 degrees starts at the top-left corner of its stored rectangle and runs up
    /// from it (measured in Origin on the owner's XRD figure: rectangle y 946..1187, text drawn from
    /// 667 to 932); the anchor is the middle of the first character, half the box width to the right.
    #[test]
    fn a_turned_label_starts_at_the_top_left_corner_of_its_rectangle() {
        let mut w = window();
        let mut a = text_annotation("Text8", "\\b(111)", 17, [1729, 946, 1897, 1187]);
        put_u16(&mut a.block1, ANN_ANGLE_AT, 900);
        let mut flat =
            text_annotation("Text9", "\\b(2\\g(q) \\f:Default: Arial((degree)))", 30, [2735, 2000, 4112, 2320]);
        put_u16(&mut flat.block1, ANN_ANGLE_AT, 0);
        w.layers[0].annotations = vec![a, flat];
        let g = build(&w, &ids(), &mut Vec::new());
        let l = &g.layers[0];
        let to_pt = |u: f64| u / PAGE_UNITS_PER_INCH * 72.0;
        let at = |k: usize| {
            let lb = &l.labels[k];
            (
                (l.frame.left + lb.x * l.frame.width) * g.page.width_pt,
                (l.frame.top + lb.y * l.frame.height) * g.page.height_pt,
            )
        };
        let (x, y) = at(0);
        assert!((x - to_pt(1729.0 + 84.0)).abs() < 1e-6, "{x}");
        assert!((y - to_pt(946.0)).abs() < 1e-6, "{y}");
        assert_eq!(l.labels[0].rotation_deg, 90.0);
        // An upright label starts at the rectangle's left edge, whatever escapes its text holds.
        let (x, y) = at(1);
        assert!((x - to_pt(2735.0)).abs() < 1e-6, "{x}");
        assert!((y - to_pt(2160.0)).abs() < 1e-6, "{y}");
    }

    /// A legend or text moved wholly off the page is not drawn by Origin, so it is not shown.
    #[test]
    fn a_legend_off_the_page_is_hidden() {
        let mut w = window();
        w.layers[0].annotations = vec![
            text_annotation("Legend", "\\l(1) %(1)", 18, [60000, 400, 61000, 700]),
            text_annotation("Text3", "away", 18, [60000, 400, 61000, 700]),
        ];
        let g = build(&w, &ids(), &mut Vec::new());
        assert!(!g.layers[0].legend.visible);
        assert!(g.layers[0].labels.is_empty());
    }

    #[test]
    fn documented_single_column_plot_types_are_read_as_their_kind() {
        // T223: LabTalk's plot-type IDs; a multi-column type (205 High-Low-Close) keeps the fallback.
        for (ptype, kind) in [
            (206, PlotKind::Box),
            (213, PlotKind::StackedColumn),
            (214, PlotKind::StackedArea),
            (215, PlotKind::Bar),
            (216, PlotKind::StackedBar),
            (219, PlotKind::Histogram),
            (225, PlotKind::Pie),
            (205, PlotKind::LineSymbol),
        ] {
            let mut w = window();
            w.layers[0].columns = vec![curve(2, 1, ptype, [3, 0, 0, 0])];
            let mut warnings = Vec::new();
            let g = build(&w, &ids(), &mut warnings);
            assert_eq!(g.layers[0].plots[0].kind, kind, "type {ptype}");
            let warned = warnings.iter().any(|w| w.contains(&format!("plot type {ptype}")));
            assert_eq!(warned, ptype == 205, "type {ptype}: {warnings:?}");
        }
    }

    #[test]
    fn only_a_lone_axis_token_is_the_automatic_title() {
        // T246: text around %(?X) is kept for the renderer to fill in.
        assert!(is_only_axis_token("%(?X)"));
        assert!(is_only_axis_token(" %(?Y,@LG) "));
        assert!(!is_only_axis_token("%(?X) shifted"));
        assert!(!is_only_axis_token("Time %(?X)"));
        assert!(!is_only_axis_token("Potential (V)"));
    }
    fn error_plot(y: u16, owner_y: u16, owner_x: u16, kind: u8, sides: u8, cap: u16) -> WinColumn {
        let mut c = curve(y, owner_y, u16::from(kind), [0xF7, 0xFF, 0xFF, 0xFF]);
        put_u16(&mut c.record, CURVE_ERROR_OWNER_X_AT, owner_x);
        put_u16(&mut c.record, CURVE_SIZE_AT, cap);
        c.record[CURVE_SHAPE_AT] = sides;
        c
    }

    #[test]
    fn error_plots_find_their_curve_wherever_they_stand() {
        // T743: curves and error plots in turn, one error plot in front of its curve, and the same Y data
        // against two X columns
        let mut w = window();
        w.layers[0].columns = vec![
            error_plot(3, 2, 1, Y_ERROR_TYPE, 1, 4500),
            curve(2, 1, 201, [3, 0, 0, 0]),
            curve(5, 4, 200, [0, 0, 0, 0]),
            error_plot(6, 5, 4, Y_ERROR_TYPE, 3, 4000),
            curve(2, 4, 200, [0, 0, 0, 0]),
            error_plot(3, 2, 4, X_ERROR_TYPE, 0x13, 2500),
        ];
        let mut notes = Vec::new();
        let g = build(&w, &ids(), &mut notes);
        let found: Vec<_> = g.layers[0]
            .plots
            .iter()
            .map(|p| (p.y_error.map(|c| c.0), p.x_error.map(|c| c.0), p.error.direction, p.error.cap_width_pt))
            .collect();
        assert_eq!(
            found,
            [
                (Some(102), None, ErrorDirection::Plus, 9.0),
                (Some(105), None, ErrorDirection::Both, 8.0),
                (None, Some(102), ErrorDirection::Both, 5.0),
            ]
        );
        assert!(notes.iter().all(|n| !n.contains("error bar")), "{notes:?}");
    }

    #[test]
    fn separate_error_columns_up_and_down_are_the_halves_of_one_error_bar() {
        let mut w = window();
        w.layers[0].columns = vec![
            curve(2, 1, 201, [3, 0, 0, 0]),
            error_plot(3, 2, 1, Y_ERROR_TYPE, 1, 4000),
            error_plot(4, 2, 1, Y_ERROR_TYPE, 2, 4000),
            error_plot(5, 6, 1, Y_ERROR_TYPE, 3, 4000),
        ];
        let mut notes = Vec::new();
        let g = build(&w, &ids(), &mut notes);
        assert_eq!(g.layers[0].plots[0].y_error, Some(ColumnId(102)));
        assert_eq!(g.layers[0].plots[0].error.minus_column, Some(ColumnId(103)));
        assert_eq!(g.layers[0].plots[0].error.direction, ErrorDirection::Both);
        assert!(notes.iter().any(|n| n.contains("could not be attached")), "{notes:?}");
    }

    #[test]
    fn hidden_titles_texts_and_legends_are_not_drawn() {
        // T743: every layer of a newer file has the titles of all four sides, those not shown with a flag
        let mut w = window();
        w.layers[0].annotations.push(text_annotation("XT", "%(?X)", 20, [1000, 10, 2000, 80]));
        for a in &mut w.layers[0].annotations {
            a.header[ANN_FLAGS_AT] |= ANN_HIDDEN_BIT;
        }
        let mut notes = Vec::new();
        let g = build(&w, &ids(), &mut notes);
        let l = &g.layers[0];
        assert!(!l.x_axis.show_title && !l.y_axis.show_title && !l.legend.visible && l.labels.is_empty());
        assert!(notes.iter().all(|n| !n.contains("title")), "{notes:?}");
    }

    #[test]
    fn the_byte_of_the_plot_type_is_read_without_the_data_set_behind_it() {
        let mut w = window();
        w.layers[0].columns = vec![curve(2, 1, 0x1C9, [3, 0, 0, 0])];
        let g = build(&w, &ids(), &mut Vec::new());
        assert_eq!(g.layers[0].plots[0].kind, PlotKind::Scatter);
    }
}
