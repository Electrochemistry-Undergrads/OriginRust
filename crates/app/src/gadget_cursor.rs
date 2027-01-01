//! Vertical Cursor: Output Report and Go to Report Worksheet (T144, graphing "Vertical Cursor gadget"). A reading is
//! kept in the workbook "Cursor", one sheet per graph, as ordinary cells: a user can read, format and save it like any
//! other worksheet. Each click adds one row.

use crate::gadget::CursorRow;
use argos_core::{Column, ColumnData, ColumnId, Designation, Project, WindowId, Worksheet};

/// The workbook that collects the cursor readings (Origin's name for it).
pub const CURSOR_BOOK: &str = "Cursor";
/// The X column: the cursor's X in the gadget's own layer.
const LOCATION: &str = "Cursor Location";

/// The index of the sheet named `name` (ignoring case) in the workbook. Notes and graph sheets are not report sheets.
fn sheet_named(p: &Project, book: WindowId, name: &str) -> Option<usize> {
    let plain = |s: &Worksheet| s.graph_sheet.is_none() && s.notes_text.is_none();
    p.workbook(book)?.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(name) && plain(s))
}

/// The workbook "Cursor" and the sheet of the graph in it, where its readings go, if they exist.
pub fn report_place(project: &Project, graph: WindowId) -> Option<(WindowId, usize)> {
    let name = project.graph(graph)?.name.clone();
    let book = project.workbooks().find(|b| b.long_name == CURSOR_BOOK)?.id;
    Some((book, sheet_named(project, book, &name)?))
}

/// The worksheet column as a comment names it: `[Book]Sheet!B`, by its short name, which does not change when another
/// column is deleted or moved.
fn column_ref(p: &Project, id: ColumnId) -> Option<String> {
    let (b, s, c) = p.locate(id)?;
    Some(format!("[{}]{}!{}", b.name, s.name, c.short_name))
}

/// The column of numbers of the sheet with this long name and comment, or a new one at the end, empty above. A column
/// the user turned into text cannot take a reading, so it is not found.
fn find_or_add(p: &mut Project, book: WindowId, sheet: usize, long: &str, comment: &str, y: bool) -> Option<ColumnId> {
    let designation = if y { Designation::Y } else { Designation::X };
    let found =
        p.workbook(book)?.sheets.get(sheet)?.columns.iter().find(|c| {
            c.long_name == long && c.comments == comment && c.designation == designation && c.data.is_numeric()
        });
    if let Some(c) = found {
        return Some(c.id);
    }
    let id = p.add_column(book, sheet, designation, ColumnData::numeric(Vec::new())).ok()?;
    let c = p.column_mut(id)?;
    c.long_name = long.to_string();
    c.comments = comment.to_string();
    Some(id)
}

/// Output Report (measured layout, Argos's rules): one row in the sheet named as the graph, in the workbook "Cursor"
/// (made the first time). Column Cursor Location holds `x`, the cursor's X in the gadget's layer, with the date format
/// of its plot if it has one. Each plot with a value at the cursor has a Y column named as the row's name, with the
/// graph in its "Graph" label, and the comment `[Book]Sheet!B, Layer 1, X [Book]Sheet!A` (Argos's choice) that says
/// which worksheet columns it reads, Y and X, by short name; a later reading finds that column by name and comment,
/// never by its position, and two plots of one Y against different X get two columns,
/// and so do two row ranges of one Y (the comment then ends in `, rows 51-100`). A plot without a value leaves
/// its cell empty. Every numeric column of the sheet grows by the row, empty where it has no value; the text cells of
/// a Text & Numeric column are kept. Returns the workbook.
pub fn write_cursor_report(
    p: &mut Project,
    graph: WindowId,
    layer: usize,
    plot: usize,
    x: f64,
    rows: &[CursorRow],
) -> WindowId {
    let graph_name = p.graph(graph).map(|g| g.name.clone()).unwrap_or_default();
    let date = crate::gadget_rise::date_format(p, graph, layer, plot);
    let existing = p.workbooks().find(|b| b.long_name == CURSOR_BOOK).map(|b| b.id);
    let book = existing.unwrap_or_else(|| {
        let book = p.add_workbook(CURSOR_BOOK);
        if let Some(b) = p.workbook_mut(book) {
            b.sheets.clear();
        }
        book
    });
    let sheet = sheet_named(p, book, &graph_name).unwrap_or_else(|| {
        p.workbook_mut(book).map_or(0, |b| {
            b.sheets.push(Worksheet::new(graph_name.clone()));
            b.sheets.len() - 1
        })
    });
    let existing = p.workbook(book).and_then(|b| b.sheets.get(sheet)).and_then(|s| {
        let location = |c: &&Column| c.long_name == LOCATION && c.designation == Designation::X && c.data.is_numeric();
        s.columns.iter().find(location).map(|c| c.id)
    });
    let location = existing.or_else(|| {
        let id = find_or_add(p, book, sheet, LOCATION, "", false)?;
        if let (Some(format), Some(c)) = (date, p.column_mut(id)) {
            // Wide enough for a date with a time to the thousandth of a second.
            (c.format, c.width) = (format, Some(24));
        }
        Some(id)
    });
    let Some(location) = location else { return book };
    let row = p.workbook(book).and_then(|b| b.sheets.get(sheet)).map_or(0, |s| s.row_count());
    let mut values: Vec<(ColumnId, f64)> = vec![(location, x)];
    for r in rows {
        let Some((y_column, x_column, range)) = p
            .graph(graph)
            .and_then(|g| g.layers.get(r.layer))
            .and_then(|l| l.plots.get(r.plot))
            .map(|pl| (pl.y, pl.x, pl.rows))
        else {
            continue;
        };
        // The worksheet columns the plot reads, Y and then X, as the comment names them.
        let Some(mut comment) = column_ref(p, y_column) else { continue };
        comment.push_str(&format!(", Layer {}", r.layer + 1));
        if let Some(x) = x_column {
            let Some(x_ref) = column_ref(p, x) else { continue };
            comment.push_str(&format!(", X {x_ref}"));
        }
        // Two branches of one curve, plotted as two row ranges, are two readings.
        if let Some((start, end)) = range {
            comment.push_str(&format!(", rows {}-{end}", start + 1));
        }
        let Some(id) = find_or_add(p, book, sheet, &r.name, &comment, true) else { continue };
        if values.iter().any(|(c, _)| *c == id) {
            continue;
        }
        if let Some(c) = p.column_mut(id) {
            c.params.insert("Graph".to_string(), graph_name.clone());
        }
        values.push((id, r.y));
    }
    let ids: Vec<ColumnId> = p
        .workbook(book)
        .and_then(|b| b.sheets.get(sheet))
        .map_or(Vec::new(), |s| s.columns.iter().map(|c| c.id).collect());
    for id in ids {
        let Some(c) = p.column_mut(id) else { continue };
        // In place: a Text & Numeric column keeps its text cells (the rows above `row` are not touched).
        if let Some(numbers) = c.numeric_mut() {
            numbers.resize(row + 1, f64::NAN);
            if let Some((_, value)) = values.iter().find(|(c, _)| *c == id) {
                numbers[row] = *value;
            }
        }
    }
    book
}
