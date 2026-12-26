//! The worksheet cells last copied, which Paste Link refers to: in a worksheet (T211) and in a
//! graph's text (T756, graphing 17.11b). They are named by column and row, so a link shows what the
//! cells hold now, not what was copied. Only Copy sets them; a Cut leaves nothing to link to.

use argos_core::graph::{Graph, TextLabel};
use argos_core::{ColumnId, Project};
use std::cell::RefCell;
use std::ops::Range;

/// A linked table is drawn with the graph: a whole long column would only fill the page with lines.
pub const MAX_CELLS: usize = 1000;

/// Said when a copied column no longer exists.
pub const GONE: &str = "The copied cells are gone; copy cells again";

/// Copied columns in order, and their rows.
pub type Cells = (Vec<ColumnId>, Range<usize>);

thread_local! {
    static CELLS: RefCell<Option<Cells>> = const { RefCell::new(None) };
}

pub fn set(cells: Option<Cells>) {
    // A graph page copied before is no longer the copy (T823).
    crate::layout_clip::set_page(None);
    CELLS.with(|c| *c.borrow_mut() = cells.filter(|(columns, rows)| !columns.is_empty() && !rows.is_empty()));
}

pub fn get() -> Option<Cells> {
    CELLS.with(|c| c.borrow().clone())
}

/// True when cells were copied and their columns are still there, so that Paste Link has something to link to.
/// Undoing the deletion of a column makes its cells available again.
pub fn available(project: &Project) -> bool {
    CELLS.with(|c| c.borrow().as_ref().is_some_and(|(columns, _)| columns.iter().all(|c| project.column(*c).is_some())))
}

/// The notation of the copied cell for a text that is being edited; `None` unless exactly one cell was
/// copied and it is still there.
pub fn single(project: &Project) -> Option<String> {
    let (columns, rows) = get()?;
    match columns.as_slice() {
        [column] if rows.len() == 1 => project.label_link(*column, rows.start),
        _ => None,
    }
}

/// The copied cells as links, a row of cells per row, with rows and columns swapped for `transpose`.
pub fn links(project: &Project, transpose: bool) -> Result<Vec<Vec<String>>, String> {
    let (columns, rows) = get().ok_or("Copy worksheet cells first")?;
    let count = columns.len() * rows.len();
    if count > MAX_CELLS {
        return Err(format!("{count} cells are too many for a table on a page; copy at most {MAX_CELLS}"));
    }
    let mut cells: Vec<Vec<String>> = Vec::with_capacity(rows.len());
    for row in rows {
        let line: Option<Vec<String>> = columns.iter().map(|c| project.label_link(*c, row)).collect();
        cells.push(line.ok_or(GONE)?);
    }
    Ok(if transpose { argos_core::clipboard::transpose_table(cells) } else { cells })
}

/// Whether a text linked to one cell would show nothing: it could be neither seen nor clicked.
pub fn shows_nothing(project: &Project, link: &str) -> bool {
    project.resolve_label_links(link, false).trim().is_empty()
}

/// What Paste Link puts at page point `page` of `layer`: a text label linked to the one copied cell, or
/// a table linked to the copied block, with rows and columns swapped for `transpose`.
pub fn label(
    project: &Project,
    graph: &Graph,
    layer: usize,
    page: (f64, f64),
    transpose: bool,
) -> Result<TextLabel, String> {
    let cells = links(project, transpose)?;
    let font = graph.layers.get(layer).ok_or("The layer is gone")?.new_label_font();
    let label = match cells.as_slice() {
        [row] if row.len() == 1 && shows_nothing(project, &row[0]) => {
            return Err("The copied cell is empty: a text linked to it could not be seen on the graph".into());
        }
        [row] if row.len() == 1 => TextLabel::new(row[0].clone(), 0.0, 0.0, font),
        _ => TextLabel::table(&cells, 0.0, 0.0, font),
    };
    crate::shape_clip::label_at(graph, layer, page, label).ok_or_else(|| "The layer has no size".to_string())
}
