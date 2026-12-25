//! Origin's 3D graphs that are not OpenGL (opj-format.md 10.10): the camera in the annotation `3D` of the
//! layer, the data of matrices, XYZ columns and XYY columns, and the look of a surface in its plot record.

use super::graph::{self, CURVE_TYPE_AT, f64_at, u8_at, u16_at};
use super::window::{WinColumn, WinLayer};
use argos_core::color::Color;
use argos_core::graph::*;
use argos_core::ids::WindowId;
use argos_core::matrix::MatrixBook;
use std::collections::{HashMap, HashSet};

/// The annotation that holds the 3D settings of a layer, and the one of an OpenGL layer.
const SETTINGS: &str = "3D";
const OPENGL: &str = "__O3DGL";
/// Offsets in the second block of the `3D` annotation.
/// Stored camera distances stay below this in 3D graphs; 2D layers hold 112960 and more.
const CAMERA_LIMIT: f64 = 100_000.0;
const Z_FROM_AT: usize = 0;
const Z_TO_AT: usize = 8;
const Z_STEP_AT: usize = 16;
/// The Z axis' scale type, with the codes of the 2D axes.
const Z_SCALE_AT: usize = 0x29;
/// The distance of the eye, a float in units of which half a side of the box has 1150.
const DISTANCE_AT: usize = 78;
const HALF_SIDE: f64 = 1150.0;
/// Farther than this the picture has no visible perspective (Origin writes about 1e8 when it is off).
const NO_PERSPECTIVE: f64 = 1000.0;
/// The X, Y and Z rotation, three floats.
const ROTATION_AT: usize = 90;
/// The view of Origin's 3D templates, for a layer without the settings.
const USUAL_ROTATION: [f64; 3] = [12.1, -10.2, -38.9];
const USUAL_DISTANCE: f64 = 6.5;

// Plot types in the curve record.
const XYZ_SCATTER: u8 = 240;
const MATRIX: u8 = 242;
const LINE_SYMBOL: u8 = 202;
const COLUMN: u8 = 203;
const AREA: u8 = 204;
/// The third data set of an XYZ plot, its X column (its Y column stands where a 2D plot has its X).
const THIRD_SET_AT: usize = 0x4D;
/// An OpenGL colormap surface.
const GL_SURFACE: u8 = 103;
/// Bits of a curve's group byte beside the group bits. Members with one of them set have records with
/// colours that Origin does not draw with.
const UNDRAWN_COLOR_BITS: u8 = 0x09;

/// Positions in Origin's colour list of the curves of a group, one after the other.
const INCREMENT: [usize; 8] = [0, 1, 3, 12, 5, 7, 14, 9];

// The look of a matrix plot.
const FLAGS_AT: usize = 0x142;
/// The back of the surface has a colour of its own.
const OWN_BACK_BIT: u8 = 0x08;
const COLOR_MAP_AT: usize = 0x17E;
const COLOR_MAP_BIT: u8 = 0x01;
const TOP_COLOR_AT: usize = 0xB6;
const BACK_COLOR_AT: usize = 0x15A;
/// The colours of the side walls: the one along X, then the one along Y.
const SIDE_COLORS_AT: [usize; 2] = [0x15E, 0x162];
const MESH_WIDTH_AT: usize = 0x14C;
const MESH_COLOR_AT: usize = 0x14E;
/// The widths of 3D bars along X and Y in hundredths of a percent of the spacing.
const BAR_WIDTHS_AT: [usize; 2] = [0x11A, 0x11C];

/// True for a layer that holds a 3D graph. Origin keeps the annotation `3D` on 2D layers as well, with a camera
/// far away, so beside the OpenGL annotation a 3D layer is told by a plot type that only 3D has or by the
/// distance of its camera.
pub(super) fn is_3d(layer: &WinLayer) -> bool {
    let named = |name: &'static str| layer.annotations.iter().find(move |a| graph::annotation_name(a) == name);
    named(OPENGL).is_some()
        || named(SETTINGS).is_some_and(|a| {
            layer.columns.iter().any(|c| matches!(u8_at(&c.record, CURVE_TYPE_AT), XYZ_SCATTER | MATRIX))
                || (1.0..CAMERA_LIMIT).contains(&float_at(&a.block2, DISTANCE_AT))
        })
}

/// The matrix sheet (book by position, sheet) that each data set of a matrix holds, by the set's position.
pub(crate) fn matrix_sets<'a>(
    set_names: impl Iterator<Item = &'a str>,
    books: &[MatrixBook],
) -> HashMap<usize, (usize, usize)> {
    set_names
        .enumerate()
        .filter_map(|(set, name)| {
            let (book, sheet) = match name.split_once('@') {
                Some((book, k)) => (book, k.parse::<usize>().ok()?.checked_sub(1)?),
                None => (name, 0),
            };
            let at = books.iter().position(|b| b.name.eq_ignore_ascii_case(book))?;
            (sheet < books[at].sheets.len()).then_some((set, (at, sheet)))
        })
        .collect()
}

fn float_at(b: &[u8], at: usize) -> f64 {
    b.get(at..at + 4).map_or(f64::NAN, |s| f64::from(f32::from_le_bytes([s[0], s[1], s[2], s[3]])))
}

/// One axis of the box: its range, lower limit first, whether it runs the other way, and its scale type.
struct BoxAxis {
    scale: Space3dScale,
    reversed: bool,
    kind: ScaleKind,
}

/// The axis with these numbers. A step that is not a round one (Origin keeps a number of ticks or a code
/// such as 20000 there), or that would give more than 40 intervals (seen on XYY graphs whose own ticks are
/// ten times as far apart), is left automatic.
fn scale(from: f64, to: f64, step: f64, code: u8, notes: &mut Vec<String>) -> BoxAxis {
    let kind = ScaleKind::from_file_code(code).unwrap_or_else(|| {
        notes.push(format!("scale type {code} is not supported and is drawn as linear"));
        ScaleKind::Linear
    });
    if !(from.is_finite() && to.is_finite() && from != to) {
        return BoxAxis { scale: Space3dScale::default(), reversed: false, kind };
    }
    let (min, max) = (from.min(to), from.max(to));
    let round = |s: f64| {
        let m = s / 10f64.powf(s.log10().floor());
        [1.0, 2.0, 2.5, 5.0, 10.0].iter().any(|r| (m - r).abs() < 1e-6)
    };
    let step =
        Some(step.abs()).filter(|&s| s.is_finite() && s > (max - min) / 40.0 && s <= (max - min) / 2.0 && round(s));
    BoxAxis { scale: Space3dScale { from: Some(min), to: Some(max), step }, reversed: from > to, kind }
}

fn set_axis(c: &mut Space3dCoords, dim: usize, axis: &BoxAxis) {
    (c.scales[dim], c.reversed[dim], c.kinds[dim]) = (axis.scale, axis.reversed, axis.kind);
}

/// Where the colour map of a 3D plot keeps its levels in the block behind the plot record: the lowest and
/// highest value, then records of a colour and the level from which it holds.
const MAP_RANGE_AT: usize = 256;
const MAP_RECORDS_AT: usize = 528;
const MAP_RECORD_LEN: usize = 56;

fn colormap(note: &[u8]) -> Option<LevelTable> {
    let (min, max) = (f64_at(note, MAP_RANGE_AT), f64_at(note, MAP_RANGE_AT + 8));
    let slack = (max - min) * 1e-6;
    let mut values: Vec<f64> = Vec::new();
    let mut colors = Vec::new();
    for k in 0..256 {
        let at = MAP_RECORDS_AT + k * MAP_RECORD_LEN;
        let value = f64_at(note, at + 8);
        let inside = value >= min - slack && value <= max + slack;
        if !inside || values.last().is_some_and(|&last| value <= last) {
            break;
        }
        values.push(value);
        colors.push(graph::color_code(note, at).unwrap_or(Color::WHITE));
    }
    // the colour of the last record is that of the values above it
    let above = colors.pop();
    let table = LevelTable {
        values,
        colors,
        below: Some(Color::BLACK),
        above,
        lines: Vec::new(),
        labels: Vec::new(),
        missing: None,
    };
    table.is_valid().then_some(table)
}

/// Turns a layer whose frame, fonts and titles are read into a 3D layer and reads its plots. `template` is
/// the name of the graph's template, which alone tells some kinds apart.
#[allow(clippy::too_many_arguments)]
pub(super) fn build(
    out: &mut Layer,
    layer: &WinLayer,
    template: &str,
    page: &Page,
    columns: &graph::Columns,
    marks_shown: bool,
    notes: &mut Vec<String>,
) {
    let h = &layer.header;
    let settings = layer.annotations.iter().find(|a| graph::annotation_name(a) == SETTINGS).map(|a| &a.block2);
    let template = template.to_ascii_uppercase();
    let lengths = [1.0, 1.0, if template == "XCONST" || template == "YCONST" { 0.5 } else { 1.0 }];
    let mut camera = Camera3d { rotation_deg: USUAL_ROTATION, distance: Some(USUAL_DISTANCE), lengths };
    let mut z = (f64::NAN, f64::NAN, f64::NAN, 0);
    match settings.filter(|b| b.len() >= ROTATION_AT + 12) {
        Some(b) => {
            let rotation = [0, 4, 8].map(|k| float_at(b, ROTATION_AT + k));
            if rotation.iter().all(|v| v.is_finite() && v.abs() <= 360.0) {
                camera.rotation_deg = rotation;
            }
            let distance = float_at(b, DISTANCE_AT) / HALF_SIDE;
            camera.distance = Some(distance).filter(|d| *d > 1.8 && *d < NO_PERSPECTIVE);
            z = (f64_at(b, Z_FROM_AT), f64_at(b, Z_TO_AT), f64_at(b, Z_STEP_AT), u8_at(b, Z_SCALE_AT));
        }
        None => notes.push("the view of an OpenGL 3D graph is not read; Origin's usual 3D view is used".into()),
    }
    // X and Y ranges, steps and scale types are where a 2D layer has them (opj-format.md 10.2).
    let x = scale(f64_at(h, 0x0F), f64_at(h, 0x17), f64_at(h, 0x1F), u8_at(h, 0x38), notes);
    let y = scale(f64_at(h, 0x3A), f64_at(h, 0x42), f64_at(h, 0x4A), u8_at(h, 0x63), notes);
    let z = scale(z.0, z.1, z.2, z.3, notes);
    let mut c = Space3dCoords { camera: Some(camera), ..Default::default() };
    for (dim, axis) in [&x, &y, &z].into_iter().enumerate() {
        set_axis(&mut c, dim, axis);
    }

    out.plots.clear();
    // the plots of an XYY group that take their colour from the increment list
    let mut listed = HashSet::new();
    let mut run = graph::GroupRun::default();
    for (i, rec) in layer.columns.iter().enumerate().filter(|(_, rec)| !graph::is_error_plot(rec)) {
        if marks_shown && !graph::is_marked_shown(rec) {
            continue;
        }
        let kind = u8_at(&rec.record, graph::CURVE_TYPE_AT);
        match kind {
            XYZ_SCATTER => scatter(out, &mut run, i, rec, columns, notes),
            MATRIX | GL_SURFACE => matrix(out, &mut c, layer, rec, &template, page, columns, notes),
            LINE_SYMBOL | COLUMN | AREA if template != "CMAP" => {
                c.xyy = true;
                // an area plot is a wall in the Ribbon template too
                c.ribbons = template == "RIBBON" && kind != AREA;
                // Origin's XYY graphs have the values on their Y axis; the depth takes a place for each plot.
                set_axis(
                    &mut c,
                    1,
                    &BoxAxis { scale: Space3dScale::default(), reversed: false, kind: ScaleKind::Linear },
                );
                set_axis(&mut c, 2, &y);
                let mut read = rec.clone();
                if kind != COLUMN && read.record.len() > graph::CURVE_TYPE_AT {
                    read.record[graph::CURVE_TYPE_AT] = AREA;
                }
                let before = out.plots.len();
                graph::read_curve(out, &mut run, i, &read, columns, notes);
                // A curve has the colour of its record, but for a group member whose record is marked as not
                // drawn with. A curve outside a group has a black edge, a member a grey one.
                for (k, p) in out.plots.iter_mut().enumerate().skip(before) {
                    p.line.color = if p.group.is_some() { Color::rgb(128, 128, 128) } else { Color::BLACK };
                    if p.group.is_some() && u8_at(&rec.record, graph::CURVE_GROUP_AT) & UNDRAWN_COLOR_BITS != 0 {
                        listed.insert(k);
                    } else if let Some(color) = graph::color_code(&rec.record, graph::CURVE_FILL_AT) {
                        p.symbol.color = color;
                    }
                }
            }
            _ => notes.push(format!("a 3D plot of type {kind} is not supported and is left out")),
        }
    }
    if c.xyy {
        // Origin's legend lists every curve of an XYY graph, also those its stored text leaves out.
        out.legend.text = None;
        // The increment list goes by the place of a curve in its group.
        let mut members = HashMap::new();
        for (k, p) in out.plots.iter_mut().enumerate() {
            let Some(group) = p.group else { continue };
            let place = members.entry(group).or_insert(0);
            if listed.contains(&k) {
                let (r, g, b) = graph::PALETTE[INCREMENT[*place % INCREMENT.len()]];
                p.symbol.color = Color::rgb(r, g, b);
            }
            *place += 1;
        }
    }
    out.coords = Coords::Space3d(c);
    out.bars.by_group = false;
    for p in &mut out.plots {
        p.group = None;
    }

    // The layer's own axes are the unseen frame of the view: up the page from -1 to 1, across it as much
    // as the frame is wider.
    let aspect = out.frame.width * page.width_pt / (out.frame.height * page.height_pt).max(1.0);
    for (axis, half) in [(&mut out.x_axis, aspect), (&mut out.y_axis, 1.0)] {
        (axis.min, axis.max) = (Some(-half), Some(half));
        (axis.major_step, axis.scale) = (None, ScaleKind::Linear);
        axis.side = AxisSide::Hidden;
        (axis.show_opposite, axis.show_title) = (false, false);
        (axis.major_grid, axis.minor_grid) = (None, None);
        axis.special_ticks.clear();
        axis.special_ticks_only = false;
        axis.axis_breaks.clear();
    }
    out.display.show_frame = false;
}

fn scatter(
    out: &mut Layer,
    run: &mut graph::GroupRun,
    index: usize,
    rec: &WinColumn,
    columns: &graph::Columns,
    notes: &mut Vec<String>,
) {
    let r = &rec.record;
    let column =
        |at: usize| usize::from(u16_at(r, at)).checked_sub(1).and_then(|set| columns.of_set.get(&set)).copied();
    let Some(z) = column(graph::CURVE_Y_AT) else {
        notes.push("a plot uses data that is not a worksheet column and was skipped".into());
        return;
    };
    let mut read = rec.clone();
    if read.record.len() <= THIRD_SET_AT + 2 {
        return;
    }
    // as a 2D scatter plot of Y against X, to which the Z column is added
    read.record[graph::CURVE_TYPE_AT] = 201;
    let (y, x) = (u16_at(r, graph::CURVE_X_AT), u16_at(r, THIRD_SET_AT));
    read.record[graph::CURVE_Y_AT..graph::CURVE_Y_AT + 2].copy_from_slice(&y.to_le_bytes());
    read.record[graph::CURVE_X_AT..graph::CURVE_X_AT + 2].copy_from_slice(&x.to_le_bytes());
    let before = out.plots.len();
    graph::read_curve(out, run, index, &read, columns, notes);
    for p in &mut out.plots[before..] {
        p.size_from = Some(z);
        p.visible = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn matrix(
    out: &mut Layer,
    c: &mut Space3dCoords,
    layer: &WinLayer,
    rec: &WinColumn,
    template: &str,
    page: &Page,
    columns: &graph::Columns,
    notes: &mut Vec<String>,
) {
    let r = &rec.record;
    let set = usize::from(u16_at(r, graph::CURVE_Y_AT)).checked_sub(1);
    let Some(&(book, sheet)) = set.and_then(|s| columns.matrices.get(&s)) else {
        notes.push("the matrix of a 3D surface was not imported".into());
        return;
    };
    let palette = |at: usize| graph::color_code(r, at).unwrap_or(Color::WHITE);
    let bars = (template == "3DBARS").then(|| BAR_WIDTHS_AT.map(|at| f64::from(u16_at(r, at)) / 10_000.0));
    // The book's position stands for its window until the project has given it one.
    let source = FieldSource::Matrix { window: WindowId(book as u64), sheet };
    let Some(mut field) = graph::field_plot(source) else { return };
    let levels = colormap(&rec.note);
    let gl = u8_at(r, graph::CURVE_TYPE_AT) == GL_SURFACE;
    let mapped = u8_at(r, COLOR_MAP_AT) & COLOR_MAP_BIT != 0 || bars.is_some() || gl;
    let fill = if mapped && levels.is_some() {
        GridFill::Levels
    } else if template == "WIREFRM" {
        GridFill::None
    } else {
        let top = palette(TOP_COLOR_AT);
        let bottom = if u8_at(r, FLAGS_AT) & OWN_BACK_BIT != 0 { palette(BACK_COLOR_AT) } else { top };
        GridFill::Color { top, bottom }
    };
    field.scale.visible = false;
    if let Some(table) = levels {
        let frame = (out.frame.width * page.width_pt, out.frame.height * page.height_pt);
        let spectrum = layer.annotations.iter().find(|a| graph::annotation_name(a) == super::field::SCALE_NAME);
        if let Some(a) = spectrum.filter(|a| !graph::hidden(a) && mapped) {
            field.scale = super::field::color_scale(a, frame, 1, &field.scale);
            if field.scale.title.as_ref().is_some_and(|t| t.starts_with("%(?")) {
                field.scale.title = Some(String::new());
            }
        }
        field.table = Some(table);
    }
    (field.lines, field.labels) = (false, false);
    out.field = Some(field);
    let width = f64::from(u16_at(r, MESH_WIDTH_AT)) / 500.0;
    c.grid = Some(Grid3d {
        fill,
        line_color: if bars.is_some() { Color::rgb(128, 128, 128) } else { palette(MESH_COLOR_AT) },
        line_width_pt: if bars.is_some() { 0.5 } else { width.clamp(0.5, 10.0) },
        x_lines: template != "YCONST",
        y_lines: template != "XCONST",
        sides: (template == "XCONST" || template == "YCONST").then(|| SIDE_COLORS_AT.map(palette)),
        bars,
    });
}
