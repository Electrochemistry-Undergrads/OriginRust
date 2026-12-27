//! The looks of imported graphs (T744): synthetic records with one setting each.

use super::super::field::{Extras, MatrixData, RangeObject, range_objects};
use super::super::window::ANN_NAME_AT;
use super::tests::{axis_blocks, curve, ids, put_f64, put_u16, text_annotation, window};
use super::*;
use argos_core::column::{Column, ColumnData};
use argos_core::worksheet::{Workbook, Worksheet};

/// A matrix sheet of book `book` and sheet `sheet`, as the data set 7 holds it.
fn matrix_at(book: usize, sheet: usize) -> MatrixData {
    MatrixData { book, sheet, range: (0.0, 1.0), title: String::new() }
}

const AUTO: [u8; 4] = COLOR_AUTO;
const RED: [u8; 4] = [255, 0, 0, 1];
const BLUE: [u8; 4] = [0, 0, 255, 1];

fn put(b: &mut [u8], at: usize, bytes: &[u8]) {
    b[at..at + bytes.len()].copy_from_slice(bytes);
}

fn layer_of(w: &Window) -> Layer {
    build(w, &ids(), &mut Vec::new()).layers.remove(0)
}

/// The layer of the usual test window with these curves only.
fn with_curves(columns: Vec<WinColumn>) -> Window {
    let mut w = window();
    w.layers[0].columns = columns;
    w
}

fn setting(name: &str, text: &str) -> WinAnnotation {
    let mut a = text_annotation(name, "", 0, [0, 0, 1, 1]);
    a.header[ANN_CLASS_AT] = ANN_CLASS_SETTING;
    a.block1 = [text.as_bytes(), &[0]].concat();
    a
}

#[test]
fn axis_settings_kept_in_annotations_reach_the_axis() {
    let mut w = window();
    let more = [setting("OB", "0.01"), setting("FL", "x*2"), setting("_XBUserTicks", "1 2.5 7"), setting("OT", "5")];
    w.layers[0].annotations.extend(more);
    let l = layer_of(&w);
    assert_eq!((l.x_axis.tick_label_divisor, l.y_axis.tick_label_formula.as_str()), (0.01, "x*2"));
    assert!(l.x_axis.special_ticks_only);
    assert_eq!(l.x_axis.special_ticks.iter().map(|t| t.value).collect::<Vec<_>>(), [1.0, 2.5, 7.0]);
    // a list that names a data set is left alone
    w.layers[0].annotations = vec![setting("_XBUserTicks", "[Book1]Sheet1!A"), setting("OB", "0")];
    let l = layer_of(&w);
    assert!(!l.x_axis.special_ticks_only && l.x_axis.tick_label_divisor == 1.0);
}

#[test]
fn an_axis_can_run_backwards_turn_its_labels_and_name_categories() {
    let mut w = window();
    w.layers[0].header[X_FLAGS_AT] |= AXIS_REVERSED_BIT;
    let blocks = &mut w.layers[0].axes[0];
    put_u16(&mut blocks[AXIS_LABELS], AXIS_LABEL_ANGLE_AT, 450);
    blocks[AXIS_LABELS][AXIS_FLAGS_AT] = AXIS_SHOWN_BIT;
    blocks[AXIS_LABELS][AXIS_FORMAT_AT] = AXIS_CATEGORY_LABELS;
    let l = layer_of(&w);
    assert_eq!((l.x_axis.min, l.x_axis.max), (Some(10.0), Some(0.0)));
    assert_eq!(l.x_axis.tick_label_angle_deg, 45.0);
    assert_eq!(l.x_axis.tick_label_source, TickLabelSource::Categories);
}

#[test]
fn scientific_labels_without_a_fixed_number_of_digits_are_automatic() {
    let mut b = vec![0u8; 515];
    b[AXIS_FORMAT_AT] = 0x10;
    assert_eq!(tick_format(&b), TickFormat::ScientificAuto);
    b[AXIS_FORMAT_AT] = 0x90;
    b[AXIS_FORMAT_AT + 1] = 2;
    assert!(matches!(tick_format(&b), TickFormat::Scientific { .. }));
}

#[test]
fn bars_side_by_side_only_within_a_group() {
    let bar = |y| curve(y, 1, 203, AUTO);
    assert!(layer_of(&with_curves(vec![bar(2), bar(3)])).bars.by_group);
    assert!(!layer_of(&with_curves(vec![bar(2)])).bars.by_group);
    let mut members = vec![bar(2), bar(3)];
    members[0].record[CURVE_GROUP_AT] = CURVE_GROUP_FIRST_BIT;
    members[1].record[CURVE_GROUP_AT] = CURVE_GROUP_MEMBER_BIT;
    let l = layer_of(&with_curves(members));
    assert!(!l.bars.by_group && l.plots.iter().all(|p| p.group.is_some()));
}

#[test]
fn a_stacked_layer_piles_its_columns() {
    let mut w = with_curves(vec![curve(2, 1, 203, AUTO), curve(3, 1, 203, AUTO)]);
    w.layers[0].header[LAYER_STACK_AT] = LAYER_STACK_BIT;
    assert!(layer_of(&w).plots.iter().all(|p| p.kind == PlotKind::StackedColumn));
}

#[test]
fn a_column_plot_has_its_own_width_border_and_hatch() {
    let mut c = curve(2, 1, 203, AUTO);
    let r = &mut c.record;
    r[CURVE_CONNECT_AT] = CURVE_OWN_BAR_WIDTH;
    put_u16(r, CURVE_BAR_WIDTH_AT, 3000);
    put_u16(r, CURVE_BORDER_WIDTH_AT, 750);
    put(r, CURVE_BORDER_COLOR_AT, &BLUE);
    put_u16(r, CURVE_PATTERN_WIDTH_AT, 500);
    r[CURVE_PATTERN_AT] = 6;
    put(r, CURVE_PATTERN_COLOR_AT, &RED);
    r[CURVE_FILL_CLEAR_AT] = 127;
    let l = layer_of(&with_curves(vec![c]));
    let p = &l.plots[0];
    assert_eq!((l.bars.gap_pct, p.line.width_pt, p.line.color), (40.0, 1.5, Color::rgb(0, 0, 255)));
    let fill = &p.decor.fill;
    assert_eq!((fill.pattern, fill.pattern_color), (FillPattern::BackwardDiagonal, Color::rgb(255, 0, 0)));
    assert_eq!((fill.pattern_spacing_pt, fill.pattern_width_pt, fill.transparency_pct), (12.0, 1.0, 50));
}

#[test]
fn bars_without_an_outline_colour_have_no_outline() {
    let mut c = curve(2, 1, 203, AUTO);
    put_u16(&mut c.record, CURVE_BORDER_WIDTH_AT, 500);
    put(&mut c.record, CURVE_BORDER_COLOR_AT, &COLOR_NONE);
    assert_eq!(layer_of(&with_curves(vec![c])).plots[0].line.width_pt, 0.0);
}

#[test]
fn a_box_has_the_colour_of_its_lines() {
    let mut c = curve(2, 0, 206, BLUE);
    put(&mut c.record, CURVE_FILL_AT, &RED);
    let p = &layer_of(&with_curves(vec![c.clone()])).plots[0];
    assert_eq!((p.symbol.color, p.decor.boxes.fill), (Color::rgb(0, 0, 255), Some(Color::rgb(255, 0, 0))));
    // T746: without a line colour the outline gives it, not the fill
    put(&mut c.record, CURVE_LINE_COLOR_AT, &AUTO);
    put(&mut c.record, CURVE_BORDER_COLOR_AT, &[3, 0, 0, 0]);
    put(&mut c.record, CURVE_FILL_AT, &COLOR_NONE);
    put_u16(&mut c.record, CURVE_BORDER_WIDTH_AT, 750);
    let p = &layer_of(&with_curves(vec![c])).plots[0];
    assert_eq!((p.symbol.color, p.decor.boxes.fill, p.line.width_pt), (palette_color(3), None, 1.5));
}

/// The box and histogram settings that every layer has, as in a new graph.
fn box_settings() -> WinAnnotation {
    let mut a = text_annotation("__BCO2", "", 0, [0, 0, 1, 1]);
    let mut b = vec![0u8; 546];
    put(&mut b, 0, &[7, 7, 1, 9, 9, 3, 3, 3, 3, 3, 1, 18, 2, 2, 2]);
    put_u16(&mut b, 0x6C, 2500);
    put_u16(&mut b, 0xC8, 2500);
    put(&mut b, 0x110, &AUTO);
    a.block2 = b;
    a
}

fn with_settings(kind: u16, change: &[(usize, u8)]) -> (Plot, Vec<String>) {
    let mut w = with_curves(vec![curve(2, 0, kind, BLUE)]);
    let mut a = box_settings();
    for &(at, v) in change {
        a.block2[at] = v;
    }
    w.layers[0].annotations.push(a);
    let mut notes = Vec::new();
    let mut l = build(&w, &ids(), &mut notes).layers.remove(0);
    (l.plots.remove(0), notes)
}

#[test]
fn a_box_chart_can_show_its_data_or_only_its_means() {
    let boxes = |change: &[(usize, u8)]| with_settings(206, change).0.decor.boxes;
    let usual = boxes(&[]);
    assert_eq!((usual.show_box, usual.show_points, usual.mean_filled), (true, false, false));
    assert_eq!((usual.mean_shape, usual.mean_size_pt, usual.mean_color), (SymbolShape::Square, 5.0, None));
    let data = boxes(&[(0x0D, 6)]);
    assert!(data.show_box && data.show_points);
    // a filled green circle of 14 points in place of the box
    let mean = [(0x0D, 0), (0x02, 2), (0x07, 0), (0x6C, 0x58), (0x6D, 0x1B), (0x110, 0), (0x111, 241)];
    let look = boxes(&[&mean[..], &[(0x112, 90), (0x113, 1)]].concat());
    assert!(!look.show_box && !look.show_points && look.mean_filled);
    assert_eq!((look.mean_shape, look.mean_size_pt), (SymbolShape::Circle, 14.0));
    assert_eq!(look.mean_color, Some(Color::rgb(0, 241, 90)));
    // a style never seen
    let (p, notes) = with_settings(206, &[(0x0D, 4)]);
    assert!(p.decor.boxes.show_box && notes.iter().any(|n| n.contains("box chart")), "{notes:?}");
}

#[test]
fn a_histogram_can_have_a_lognormal_curve() {
    let curve = |change: &[(usize, u8)]| with_settings(219, change).0.decor.distribution_curve;
    assert_eq!(curve(&[]), None);
    let c = curve(&[(0x42, 3), (0x0E, 1)]).unwrap();
    assert!(c.curve == DistributionCurve::Lognormal && c.automatic_bin_size && c.width_pt.is_some());
    assert!(!curve(&[(0x42, 3)]).unwrap().automatic_bin_size);
    let (p, notes) = with_settings(219, &[(0x42, 5)]);
    assert!(p.decor.distribution_curve.is_none());
    assert!(notes.iter().any(|n| n.contains("distribution curve")), "{notes:?}");
}

#[test]
fn a_line_is_filled_to_the_next_plot_or_to_itself() {
    let mode = |code: u8| {
        let mut c = curve(2, 1, 200, BLUE);
        c.record[CURVE_FILL_UNDER_AT] = CURVE_FILL_UNDER_BIT;
        c.record[CURVE_FILL_MODE_AT] = code;
        put(&mut c.record, CURVE_FILL_AT, &RED);
        layer_of(&with_curves(vec![c])).plots.remove(0).decor
    };
    assert_eq!((mode(0).fill_under, mode(0).fill_under_mode), (Some(Color::RED), FillUnderMode::ToNextPlot));
    assert_eq!(mode(1).fill_under_mode, FillUnderMode::InclusiveBrokenByMissingValues);
}

#[test]
fn lines_and_symbols_can_be_seen_through_and_joined() {
    let mut c = curve(2, 1, 202, RED);
    c.record[CURVE_LINE_CLEAR_AT] = 55;
    c.record[CURVE_SYMBOL_CLEAR_AT] = 155;
    put_u16(&mut c.record, CURVE_EDGE_AT, 20);
    let joined = {
        let mut c = c.clone();
        c.record[CURVE_JOINED_AT] = CURVE_JOINED_BIT;
        c
    };
    let l = layer_of(&with_curves(vec![c, joined]));
    let p = &l.plots[0];
    assert_eq!((p.line.color, p.symbol.color), (Color::rgba(255, 0, 0, 200), Color::rgba(255, 0, 0, 100)));
    assert!(p.symbol.edge_width_pt != 0.75, "the edge has a width of its own");
    assert!(p.decor.symbol_line.gap_to_symbol && !l.plots[1].decor.symbol_line.gap_to_symbol);
}

/// A colour list as the note of a curve holds it.
fn color_list(colors: &[[u8; 4]]) -> Vec<u8> {
    let mut out = vec![0x63, 0x11, 0x11, 0x11, 1, 0, 1, 0];
    out.extend((colors.len() as u32).to_le_bytes());
    out.extend(colors.concat());
    out
}

#[test]
fn points_take_their_colours_from_a_list() {
    let mut c = curve(2, 1, 201, [0, 0, 0, 0x20]);
    c.note = color_list(&[RED, BLUE, [3, 0, 0, 0]]);
    let l = layer_of(&with_curves(vec![c.clone()]));
    let list = l.plots[0].decor.colors.clone().expect("a list");
    assert_eq!((list.colors, list.by), (vec![Color::rgb(255, 0, 0), Color::rgb(0, 0, 255), palette_color(3)], None));
    // a list that claims more than it has gives none
    c.note.truncate(c.note.len() - 1);
    assert_eq!(layer_of(&with_curves(vec![c])).plots[0].decor.colors, None);
}

#[test]
fn a_column_can_give_the_colours_and_the_sizes() {
    let named: HashMap<String, ColumnId> = [("Book1_C".to_string(), ColumnId(7))].into();
    let mut c = curve(2, 1, 201, [0, 0, 8, 0]);
    c.note = color_list(&[RED, BLUE]);
    c.storage = b"\x0a18|Book1_C\0\x0a12|Book1_C\0".to_vec();
    put_u16(&mut c.record, CURVE_SIZE_AT, 102);
    put(&mut c.record, CURVE_SIZE_FACTOR_AT, &2.5f32.to_le_bytes());
    let (ids, extras) = (ids(), Extras::default());
    let columns = Columns { of_set: &ids, named: &named, extras: &extras };
    let p = build_from(&with_curves(vec![c]), &columns, &mut Vec::new()).layers.remove(0).plots.remove(0);
    assert_eq!(p.decor.colors.expect("a list").by, Some(ColumnId(7)));
    assert_eq!((p.size_from, p.decor.size_per_value), (Some(ColumnId(7)), Some(2.5)));
}

/// An annotation with the style of one point: of curve `curve`, 0-based row 4.
fn point(curve: u16, pattern: u8) -> WinAnnotation {
    let mut a = text_annotation("Style1", "", 0, [0; 4]);
    a.header[ANN_CLASS_AT] = 0x47;
    let mut b = vec![0u8; 0x16C];
    put_u16(&mut b, 0, curve);
    put(&mut b, 4, &4u32.to_le_bytes());
    b[0x0E] = 1;
    put_u16(&mut b, 0x10, 6000);
    for at in [0x8A, 0x96, 0x9E, 0x106] {
        put(&mut b, at, &AUTO);
    }
    put(&mut b, 0x96, &RED);
    put(&mut b, 0x106, &BLUE);
    b[0x16A] = pattern;
    a.block1 = b;
    a
}

#[test]
fn single_points_keep_a_style_of_their_own() {
    let mut w = with_curves(vec![curve(2, 1, 201, AUTO), curve(3, 1, 203, AUTO)]);
    w.layers[0].annotations.extend([point(0, 0), point(1, 4)]);
    let l = layer_of(&w);
    let symbol = &l.plots[0].decor.points[0];
    assert_eq!((symbol.row, symbol.color, symbol.size_pt), (4, Some(Color::rgb(0, 0, 255)), Some(12.0)));
    let bar = &l.plots[1].decor.points[0];
    assert_eq!((bar.color, bar.pattern), (Some(Color::rgb(255, 0, 0)), Some(FillPattern::BackwardDiagonal)));
    // newer files: only the colour is the point's own
    w.layers[0].annotations = vec![point(0, 0x40)];
    let own = layer_of(&w).plots[0].decor.points[0].clone();
    assert_eq!((own.color, own.size_pt, own.shape), (Some(Color::rgb(0, 0, 255)), None, None));
}

/// A drawn object: its class, style block and colour.
fn object(class: u8, style: Vec<u8>, color: [u8; 4], rect: [u16; 4]) -> WinAnnotation {
    let mut a = text_annotation("Obj", "", 0, rect);
    a.header[ANN_CLASS_AT] = class;
    put(&mut a.header, ANN_COLOR_AT, &color);
    a.block1 = style;
    a
}

#[test]
fn drawn_lines_arrows_and_boxes_are_read() {
    let mut line = vec![0u8; 0x78];
    line[0] = 2;
    put_u16(&mut line, 0x13, 1000);
    for (at, v) in [(0x20, 0.1), (0x28, 0.6), (0x40, 0.2), (0x48, 0.7)] {
        put_f64(&mut line, at, v);
    }
    for (at, v) in [(0x6C, 1u32), (0x70, 2000), (0x74, 4000)] {
        put(&mut line, at, &v.to_le_bytes());
    }
    let mut boxed = vec![0u8; 0x46];
    boxed[8] = 1;
    put_u16(&mut boxed, 5, 500);
    put(&mut boxed, 0x42, &RED);
    let mut w = window();
    let mut seen_through = object(0x31, boxed, BLUE, [600, 300, 3000, 1350]);
    seen_through.header[ANN_COLOR_AT + 4] = 50;
    w.layers[0].annotations = vec![object(0x22, line, RED, [0; 4]), seen_through];
    let l = layer_of(&w);
    let (arrow, rect) = (&l.shapes[0], &l.shapes[1]);
    assert_eq!((arrow.kind, arrow.color, arrow.width_pt), (ShapeKind::Arrow, Color::rgb(255, 0, 0), 2.0));
    assert_eq!((arrow.x1, arrow.y1, arrow.x2, arrow.y2), (0.1, 0.2, 0.6, 0.7));
    // a head of 8 pt grows by 0.75 of the line width
    assert_eq!((arrow.head_pt, arrow.head_width_pt, arrow.behind_data), (12.0, Some(6.0), false));
    assert_eq!((rect.kind, rect.fill), (ShapeKind::Rectangle, Some(Color::rgba(255, 0, 0, 128))));
    assert!(rect.behind_data && rect.dash != Dash::Solid);
    assert!((rect.x1.abs() + rect.y1.abs() + (rect.x2 - 0.5).abs() + (rect.y2 - 0.5).abs()) < 1e-9, "{rect:?}");
}

#[test]
fn a_picture_on_the_graph_is_reported() {
    let warned = |class: u8, name: &str| {
        let mut w = window();
        let mut a = object(class, vec![0; 8], RED, [0; 4]);
        a.header[ANN_NAME_AT..ANN_NAME_AT + name.len()].copy_from_slice(name.as_bytes());
        w.layers[0].annotations = vec![a];
        let mut warnings = Vec::new();
        build(&w, &ids(), &mut warnings);
        warnings.iter().any(|t| t.contains("picture"))
    };
    assert_eq!(
        [warned(0x23, "EMF1"), warned(0x33, "EMF"), warned(0x23, "3D"), warned(0x22, "EMF")],
        [true, true, false, false]
    );
}

// ----- heat maps and contours -----------------------------------------------------------------

/// An object of the range table.
fn range_object(id: u32, sheet: u32, blocks: &[(&str, [i32; 4])]) -> Vec<u8> {
    let mut first = vec![0x27, 0x11, 0x11, 0x11, 0, 0, 1, 0];
    first.extend(id.to_le_bytes());
    first.extend(8u32.to_le_bytes());
    first.extend([sheet.to_le_bytes(), sheet.to_le_bytes()].concat());
    let mut body = vec![0x33, 0x11, 0x11, 0x11, 5, 0, 1, 0, 1, 0, 0, 0, 0];
    for (name, corners) in blocks {
        body.extend([0x34, 0x11, 0x11, 0x11, 5, 0, 1, 0]);
        body.extend(corners.iter().flat_map(|c| c.to_le_bytes()));
        body.extend((name.len() as u32 + 1).to_le_bytes());
        body.extend([name.as_bytes(), &[0]].concat());
    }
    let mut out = vec![0x33, 0x11, 0x11, 0x11, 0x26, 0x11, 0x11, 0x11, 0, 0, 1, 0];
    out.extend((first.len() as u32).to_le_bytes());
    out.extend(first);
    out.extend([0; 4]);
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out.extend([0; 8]);
    out
}

fn range_table(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0x28, 0x11, 0x11, 0x11, 0, 0, 1, 0];
    out.extend((objects.len() as u32).to_le_bytes());
    out.extend([0; 4]);
    out.extend(objects.concat());
    out
}

#[test]
fn the_table_of_cell_blocks_is_read_as_far_as_it_is_whole() {
    let blocks = [("X", [0, 1, 0, 2]), ("Y", [1, 0, 3, 0]), ("Z", [1, 1, 3, 2])];
    let mut t = range_table(&[range_object(5, 9, &blocks), range_object(6, 9, &[("X", [0, 1, 0, -1])])]);
    let read = range_objects(&t);
    assert_eq!(read.len(), 2);
    let named = blocks.map(|(n, c)| (n.to_string(), c)).to_vec();
    assert_eq!(read[0], RangeObject { id: 5, sheets: vec![9, 9], blocks: named });
    assert_eq!(read[1].blocks[0].1, [0, 1, 0, -1]);
    t.truncate(t.len() - 20);
    assert_eq!(range_objects(&t).len(), 1);
    for n in 0..t.len() {
        range_objects(&t[..n]); // never panics
    }
}

/// The level record of a plot: bands from 0 to 1 and 1 to 4, red and blue, a line at 1.
fn level_note(labels: &[[f64; 3]]) -> Vec<u8> {
    let mut out = Vec::new();
    if !labels.is_empty() {
        out.extend([0x1C, 0xDE, 0x5F, 0x67, 0, 0, 1, 0, 0, 0, 0, 0]);
        out.extend((labels.len() as u32).to_le_bytes());
        for l in labels {
            let mut record = vec![0u8; 136];
            for (k, v) in l.iter().enumerate() {
                put_f64(&mut record, 24 + 8 * k, *v);
            }
            put_u16(&mut record, 100, 9);
            out.extend(record);
        }
    }
    let mut head = vec![0u8; 0x6C - 10];
    put(&mut head, 0, &2u32.to_le_bytes());
    out.extend(vec![0u8; 16]);
    out.extend(head);
    let mut scale = vec![0u8; 40];
    put_f64(&mut scale, 8, 4.0);
    put(&mut scale, 32, &2u32.to_le_bytes());
    out.extend(scale);
    out.extend(NO_VALUE.to_le_bytes());
    out.extend(7u32.to_le_bytes());
    out.extend(64u32.to_le_bytes());
    let levels = [([0; 4], 0.0), ([0; 4], 0.0), ([9, 9, 9, 1], 0.0), (COLOR_NONE, 0.0), (RED, 0.0), (BLUE, 1.0)];
    for (k, (color, value)) in levels.into_iter().chain([([0; 4], 4.0)]).enumerate() {
        let mut record = vec![0u8; 64];
        put(&mut record, 0, &color);
        put_f64(&mut record, 8, value);
        record[42] = if k == 5 { 1 } else { 2 };
        out.extend(record);
    }
    out
}

/// The colour scale: at (1.1, 0.05), as high as the frame.
fn scale(options: u8, step: u16) -> WinAnnotation {
    let mut a = text_annotation("SPECTRUM1", "", 0, [5000, 300, 5600, 2400]);
    put_f64(&mut a.header, 0x13, 1.1);
    put_f64(&mut a.header, 0x1B, 0.05);
    let mut b = vec![0u8; 0x60];
    b[0x18] = options;
    b[0x19] = 0x20;
    put_u16(&mut b, 0x26, step);
    put_u16(&mut b, 0x50, 14);
    // the title: 18 pt is 360, in two groups of 7 bits
    let item = [&[0x0D, 0x80, 0x80, 0x20, 0x00, 0xE8, 0x02, 0x01, 6][..], b"Signal", &[1]].concat();
    b.extend([0x69, 0x11, 0x11, 0x11, 6, 0, 1, 0]);
    b.extend([0; 16]);
    b.extend((item.len() as u32).to_le_bytes());
    b.push(item.len() as u8);
    b.extend(item);
    a.block2 = b;
    a
}

/// A sheet with a row of names and a column of names around 3 rows of 2 numbers.
fn sheet_with_names() -> Workbook {
    let mut book = Workbook::new(WindowId(1), "Book1".to_string());
    let mut sheet = Worksheet::new("Sheet1".to_string());
    let names = ["", "a", "b", "c"].map(String::from).to_vec();
    sheet.columns.push(Column::new(ColumnId(1), "A", Designation::X, ColumnData::text(names)));
    for (id, name) in [(2, "B"), (3, "C")] {
        let texts = [(0, format!("day {id}"))].into();
        let data = ColumnData::mixed(vec![f64::NAN, 1.0, 2.0, 3.0], texts);
        sheet.columns.push(Column::new(ColumnId(id), name, Designation::Y, data));
    }
    book.sheets = vec![sheet];
    book
}

/// A window with one heat map of data set 10, whose axes take the texts of the data sets 11 and 12.
fn heat_map(scale: WinAnnotation) -> Window {
    let mut c = curve(10, 0, u16::from(field::HEAT_MAP), AUTO);
    c.note = level_note(&[]);
    let mut w = with_curves(vec![c]);
    w.layers[0].annotations = vec![scale, text_annotation("XB", "%(?X)", 20, [2000, 2500, 2500, 2600])];
    let mut axes = vec![axis_blocks(20, true, 0x50, false), axis_blocks(20, true, 0x50, false)];
    for (blocks, set) in axes.iter_mut().zip([11, 12]) {
        blocks[AXIS_LABELS][AXIS_FORMAT_AT] = AXIS_CELL_LABELS;
        put_u16(&mut blocks[AXIS_LABELS], AXIS_LABEL_SET_AT, set);
    }
    w.layers[0].axes = axes;
    w
}

fn heat_extras(x: [i32; 4], y: [i32; 4]) -> Extras {
    let z = [1, 1, 3, 2];
    let objects = range_objects(&range_table(&[
        range_object(5, 9, &[("X", x), ("Y", y), ("Z", z)]),
        range_object(6, 9, &[("X", x)]),
        range_object(7, 9, &[("X", y)]),
    ]));
    let titles = ["Day", "Gene", "Change"].map(String::from);
    let ids = [(9, (5, titles)), (10, (6, Default::default())), (11, (7, Default::default()))];
    Extras::new(&ids, &objects, &[(9, (0, 0))].into(), &[sheet_with_names()])
}

fn heat_layer(w: &Window, extras: &Extras) -> Layer {
    let (ids, named) = (ids(), HashMap::new());
    build_from(w, &Columns { of_set: &ids, named: &named, extras }, &mut Vec::new()).layers.remove(0)
}

#[test]
fn a_heat_map_shows_its_cells_levels_names_and_scale() {
    let l = heat_layer(&heat_map(scale(0x71, 2)), &heat_extras([0, 1, 0, 2], [1, 0, 3, 0]));
    let f = l.field.expect("a heat map");
    let columns = vec![ColumnId(2), ColumnId(3)];
    assert_eq!(f.source, FieldSource::Cells { columns, first_row: 1, end_row: 4, rows_along_x: false });
    let table = f.table.expect("levels");
    assert_eq!(table.values, [0.0, 1.0, 4.0]);
    assert_eq!(table.colors, [Color::rgb(255, 0, 0), Color::rgb(0, 0, 255)]);
    assert_eq!((table.below, table.above), (None, Some(Color::rgb(9, 9, 9))));
    let names = |a: &Axis| a.special_ticks.iter().map(|t| (t.value, t.label.clone())).collect::<Vec<_>>();
    assert_eq!(names(&l.x_axis), [(1.0, "day 2".to_string()), (2.0, "day 3".to_string())]);
    assert_eq!(names(&l.y_axis).len(), 3);
    assert_eq!(l.x_axis.title.as_deref(), Some("Day"));
    assert!(l.x_axis.show_opposite && l.y_axis.show_opposite && l.plots.is_empty());
    let place = f.scale.place.expect("a place");
    assert_eq!((place.x, place.y, place.ends, place.ticks), (1.1, 0.05, false, true));
    assert!((place.height - 1.0).abs() < 1e-9);
    assert_eq!(place.labels, ScaleLabels::Every { step: 2 });
    assert_eq!(
        (f.scale.title.as_deref(), f.scale.title_font.size_pt, f.scale.font.size_pt),
        (Some("Signal"), 18.0, 14.0)
    );
}

#[test]
fn a_heat_map_with_its_x_values_in_a_column_is_turned() {
    let l = heat_layer(&heat_map(scale(0x33, 1)), &heat_extras([1, 0, 3, 0], [0, 1, 0, 2]));
    let f = l.field.expect("a heat map");
    assert!(matches!(f.source, FieldSource::Cells { rows_along_x: true, .. }));
    let place = f.scale.place.expect("a place");
    // labels at the major levels: without minor ones that is every level
    assert_eq!((place.labels, place.ends), (ScaleLabels::Every { step: 1 }, true));
    assert_eq!(l.x_axis.special_ticks.len(), 3);
}

#[test]
fn a_contour_of_columns_has_lines_and_labels() {
    let mut c = curve(3, 2, u16::from(field::XYZ_CONTOUR), AUTO);
    c.note = level_note(&[[0.5, 2.0, 1.0]]);
    let mut extras = Extras::default();
    extras.x_of.insert(ColumnId(101), ColumnId(100));
    let l = heat_layer(&with_curves(vec![c.clone()]), &extras);
    let f = l.field.expect("a contour");
    assert_eq!(f.source, FieldSource::Xyz { x: ColumnId(100), y: ColumnId(101), z: ColumnId(102) });
    let table = f.table.expect("levels");
    assert_eq!((table.lines, table.labels), (vec![1], vec![[0.5, 2.0, 1.0]]));
    assert!(f.lines && !f.scale.visible);
    assert_eq!(f.label_font.size_pt, 9.0);
    // a damaged record leaves the usual colours, and nothing panics
    for n in (0..c.note.len()).step_by(7) {
        let mut short = c.clone();
        short.note.truncate(n);
        assert!(heat_layer(&with_curves(vec![short]), &extras).field.expect("still a contour").table.is_none());
    }
}

#[test]
fn symbols_coloured_by_a_colour_map_keep_its_levels() {
    let named: HashMap<String, ColumnId> = [("Book1_C".to_string(), ColumnId(7))].into();
    let mut c = curve(2, 1, 201, [0, 0, 0, 8]);
    c.note = level_note(&[]);
    c.storage = b"\x0a18|Book1_C\0".to_vec();
    let (ids, extras) = (ids(), Extras::default());
    let columns = Columns { of_set: &ids, named: &named, extras: &extras };
    let p = build_from(&with_curves(vec![c]), &columns, &mut Vec::new()).layers.remove(0).plots.remove(0);
    let colors = p.decor.colors.expect("colours");
    assert_eq!((colors.by, colors.levels.expect("levels").values), (Some(ColumnId(7)), vec![0.0, 1.0, 4.0]));
}

/// The annotation `3D` of a layer with its Z range and the camera.
fn settings_3d() -> WinAnnotation {
    let mut a = text_annotation("3D", "", 0, [0, 0, 1, 1]);
    let mut b = vec![0u8; 801];
    for (at, v) in [(0, -2.0f64), (8, 10.0), (16, 20000.0)] {
        put_f64(&mut b, at, v);
    }
    for (at, v) in [(78, 7475.0f32), (90, 12.0), (94, -10.0), (98, -40.0)] {
        put(&mut b, at, &v.to_le_bytes());
    }
    a.block2 = b;
    a
}

#[test]
fn a_3d_layer_reads_its_camera_and_the_columns_of_a_scatter_plot() {
    // the Z data at the Y place, the Y data at the X place, the X data third
    let mut c = curve(3, 2, 240, AUTO);
    put_u16(&mut c.record, 0x4D, 1);
    let mut w = with_curves(vec![c]);
    w.layers[0].annotations.push(settings_3d());
    let l = layer_of(&w);
    let space = *l.coords.space3d().expect("a 3D layer");
    let camera = space.camera.expect("Origin's view");
    assert_eq!((camera.rotation_deg, camera.distance), ([12.0, -10.0, -40.0], Some(6.5)));
    // the increment 20000 is no step
    assert_eq!((space.scales[2].from, space.scales[2].to, space.scales[2].step), (Some(-2.0), Some(10.0), None));
    assert_eq!(space.scales[0].to, Some(10.0));
    let p = &l.plots[0];
    let of = |set: usize| ids().get(&set).copied();
    assert_eq!((p.kind, p.x, Some(p.y), p.size_from), (PlotKind::Scatter, of(0), of(1), of(2)));
    assert_eq!((l.y_axis.min, l.y_axis.max), (Some(-1.0), Some(1.0)));
    assert_eq!((l.x_axis.side, l.x_axis.show_title), (AxisSide::Hidden, false));
}

#[test]
fn a_3d_layer_of_columns_reads_walls_and_a_matrix_plot_names_its_book() {
    let mut w = with_curves(vec![curve(2, 1, 204, AUTO), curve(3, 1, 204, AUTO)]);
    w.layers[0].annotations.push(settings_3d());
    let l = layer_of(&w);
    let space = l.coords.space3d().unwrap();
    assert!(space.xyy && !space.ribbons);
    // Origin's Y range is the values', which Argos keeps on its Z
    assert_eq!((space.scales[2].from, space.scales[1].from), (Some(1.0), None));
    assert!(l.plots.iter().all(|p| p.kind == PlotKind::Area));

    let mut c = curve(8, 0, 242, AUTO);
    c.record[0xB6] = 21;
    c.record[0x14E] = 18;
    put_u16(&mut c.record, 0x14C, 1000);
    let mut w = with_curves(vec![c]);
    w.layers[0].annotations.push(settings_3d());
    let extras = Extras { matrices: HashMap::from([(7, matrix_at(1, 2))]), ..Default::default() };
    let columns = Columns { of_set: &ids(), named: &HashMap::new(), extras: &extras };
    let l = build_from(&w, &columns, &mut Vec::new()).layers.remove(0);
    let grid = l.coords.space3d().unwrap().grid.expect("a surface");
    let cyan = Color::rgb(128, 255, 255);
    assert_eq!(grid.fill, GridFill::Color { top: cyan, bottom: cyan });
    assert_eq!((grid.line_width_pt, grid.line_color, grid.bars), (2.0, Color::rgb(192, 192, 192), None));
    assert!(matches!(l.field.unwrap().source, FieldSource::Matrix { window: WindowId(1), sheet: 2 }));
}

#[test]
fn a_2d_layer_with_the_settings_of_a_far_camera_stays_2d() {
    let mut w = with_curves(vec![curve(2, 1, 203, AUTO)]);
    let mut far = settings_3d();
    put(&mut far.block2, 78, &112_960.0f32.to_le_bytes());
    w.layers[0].annotations.push(far);
    assert!(layer_of(&w).coords.space3d().is_none());
}

#[test]
fn a_3d_axis_keeps_its_direction_and_scale_type() {
    let mut w = with_curves(vec![curve(2, 1, 204, AUTO)]);
    let mut settings = settings_3d();
    settings.block2[0x29] = 1;
    w.layers[0].annotations.push(settings);
    // X from 2 down to -2, Y (an XYY graph's values) a log axis
    let h = &mut w.layers[0].header;
    for (at, v) in [(0x0F, 2.0), (0x17, -2.0), (0x1F, 1.0), (0x3A, 1.0), (0x42, 100.0)] {
        put_f64(h, at, v);
    }
    h[0x38] = 0;
    h[0x63] = 1;
    let space = *layer_of(&w).coords.space3d().unwrap();
    assert_eq!((space.scales[0].from, space.scales[0].to, space.scales[0].step), (Some(-2.0), Some(2.0), Some(1.0)));
    assert_eq!(space.reversed, [true, false, false]);
    assert_eq!(space.kinds, [ScaleKind::Linear, ScaleKind::Linear, ScaleKind::Log10]);
}

#[test]
fn a_step_of_more_than_forty_intervals_is_left_automatic() {
    let mut w = with_curves(vec![curve(2, 1, 204, AUTO)]);
    w.layers[0].annotations.push(settings_3d());
    for (to, step) in [(80.0, None), (30.0, Some(1.0))] {
        for (at, v) in [(0x0F, 10.0), (0x17, to), (0x1F, 1.0)] {
            put_f64(&mut w.layers[0].header, at, v);
        }
        assert_eq!(layer_of(&w).coords.space3d().unwrap().scales[0].step, step);
    }
}

#[test]
fn xyy_curves_of_a_group_take_the_increment_list_and_others_their_own_colour() {
    let fill = |mut c: WinColumn, flags: u8, color: u8| {
        c.record[0x06] = flags;
        c.record[0xC2] = color;
        c
    };
    // palette places 2 (green), 4 (cyan) and 14 (orange) in all three records
    let records = |flags: [u8; 3]| {
        let curves = [2, 4, 14].iter().zip(flags).map(|(&c, f)| fill(curve(2, 1, 204, AUTO), f, c)).collect();
        let mut w = with_curves(curves);
        w.layers[0].annotations.push(settings_3d());
        layer_of(&w).plots.iter().map(|p| (p.symbol.color, p.line.color)).collect::<Vec<_>>()
    };
    let grey = Color::rgb(128, 128, 128);
    let listed = [Color::BLACK, Color::rgb(255, 0, 0), Color::rgb(0, 0, 255)].map(|c| (c, grey));
    assert_eq!(records([0x29, 0x19, 0x19]), listed);
    let own = [Color::rgb(0, 255, 0), Color::rgb(0, 255, 255), Color::rgb(255, 128, 0)];
    assert_eq!(records([0x20, 0x10, 0x10]), own.map(|c| (c, grey)));
    assert_eq!(records([0x09, 0x09, 0x09]), own.map(|c| (c, Color::BLACK)));
}

#[test]
fn an_opengl_surface_of_a_matrix_is_drawn_from_the_matrix() {
    let mut w = with_curves(vec![curve(8, 0, 103, AUTO)]);
    w.layers[0].annotations.push(setting("__O3DGL", ""));
    let extras = Extras { matrices: HashMap::from([(7, matrix_at(0, 0))]), ..Default::default() };
    let columns = Columns { of_set: &ids(), named: &HashMap::new(), extras: &extras };
    let mut notes = Vec::new();
    let l = build_from(&w, &columns, &mut notes).layers.remove(0);
    assert!(l.coords.space3d().unwrap().grid.is_some() && l.field.is_some());
    assert!(!notes.iter().any(|n| n.contains("left out")), "{notes:?}");
}

#[test]
fn the_legend_numbers_of_a_3d_graph_count_the_plots_drawn() {
    // The first record is not shown, so it draws no plot: the second record is the first plot of the layer.
    let mut hidden = curve(1, 2, 240, AUTO);
    hidden.record[CURVE_SHOWN_AT] = 0;
    let mut shown = curve(2, 1, 240, AUTO);
    shown.record[CURVE_SHOWN_AT] = CURVE_SHOWN_BIT;
    let mut w = with_curves(vec![hidden, shown]);
    w.layers[0].annotations.push(settings_3d());
    w.layers[0].annotations.push(text_annotation("Legend", "\\l(1) first\n\\l(2) second", 0, [0, 0, 1, 1]));
    let text = layer_of(&w).legend.text.unwrap_or_default();
    assert!(text.contains("second") && !text.contains("first"), "{text:?}");
    assert!(text.contains("(1) second"), "{text:?}");
}
