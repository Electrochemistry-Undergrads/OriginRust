//! View > Actively Update Plots off (T816): the picture in a graph window that is not active may wait, and says
//! so on itself. Data, results, exports, prints, copies and saved files are always current: only
//! [`crate::graph_view::show`] asks this module, and only for graph windows (the app marks them; the
//! graph sheets and cell graphs of a workbook are never marked).
//!
//! A picture waits only when the graph itself is as it was drawn and the data it was drawn from is not. Any
//! other reason the document moved on redraws it, so a dependency nobody listed here costs time, never a
//! stale picture without the note.

use std::collections::{BTreeSet, HashMap};

use argos_core::data_range::DataRange;
use argos_core::graph::FieldSource;
use argos_core::history::Document;
use argos_core::matrix::MatrixSheet;
use argos_core::{ColumnData, ColumnId, Graph, Project, WindowId};
use eframe::egui::{self, Color32, Rect};

use crate::graph_view::GraphUi;

/// The note a waiting picture carries.
pub const NOTE: &str = "The data has changed since this was drawn. Click to update.";

/// The message of turning the tick off.
pub const TURNED_OFF: &str = "Graph windows wait until they are activated or F5 is pressed. \
                              Exports and prints always use the current data.";

/// One thing the data of a picture was read from. Column numbers are shared with the project, so keeping
/// them costs no copy.
#[derive(PartialEq)]
enum Input {
    Column {
        data: ColumnData,
        mask: BTreeSet<usize>,
        mask_disabled: bool,
        data_range: Option<DataRange>,
    },
    /// Which rows the filter of a sheet takes out of plots.
    Sheet {
        filter: Option<(bool, Vec<bool>)>,
        ignore_hidden_rows: bool,
    },
    Matrix(Box<MatrixSheet>),
    /// The text of a label with its worksheet cell links filled in (T756).
    Label(String),
    /// A column or matrix sheet that is no longer there.
    Gone,
}

/// What a picture was made from.
struct Drawn {
    graph: Graph,
    master: Option<Graph>,
    inputs: Vec<Input>,
}

/// The inputs of `graph`, each column and each sheet once.
fn inputs(project: &Project, graph: &Graph) -> Vec<Input> {
    let mut out = Vec::new();
    let mut columns: BTreeSet<ColumnId> = BTreeSet::new();
    let mut sheets = BTreeSet::new();
    for id in graph.referenced_columns() {
        if !columns.insert(id) {
            continue;
        }
        let Some((book, sheet, column)) = project.locate(id) else {
            out.push(Input::Gone);
            continue;
        };
        out.push(Input::Column {
            data: column.data.clone(),
            mask: column.mask.clone(),
            mask_disabled: column.mask_disabled,
            data_range: column.data_range,
        });
        if sheets.insert((book.id, std::ptr::from_ref(sheet))) {
            out.push(Input::Sheet {
                filter: sheet.filter.as_ref().map(|f| (f.enabled, f.keep.clone())),
                ignore_hidden_rows: sheet.view.ignore_hidden_rows,
            });
        }
    }
    for layer in &graph.layers {
        if let Some(FieldSource::Matrix { window, sheet }) = layer.field.as_ref().map(|f| &f.source) {
            out.push(project.matrix_sheet(*window, *sheet).map_or(Input::Gone, |s| Input::Matrix(Box::new(s.clone()))));
        }
        for label in layer.labels.iter().filter(|l| l.text.contains("%(")) {
            out.push(Input::Label(project.resolve_label_links(&label.text, label.table).into_owned()));
        }
    }
    out
}

/// Whether the picture made from `drawn` may stay, with the note, instead of being drawn again.
fn waits(project: &Project, graph: WindowId, drawn: &Drawn) -> bool {
    let Some(graph) = project.graph(graph) else { return false };
    if *graph != drawn.graph || project.master_graph_for(graph) != drawn.master.as_ref() {
        return false;
    }
    let now = inputs(project, graph);
    !now.contains(&Input::Gone) && now != drawn.inputs
}

/// The state of one graph window's picture.
#[derive(Default)]
pub struct State {
    /// The window is not active and the tick is off: the picture may wait.
    pub hold: bool,
    /// Draw it again whatever changed (Window > Refresh).
    pub redraw: bool,
    /// What the shown picture was made from; `None` while the tick is on.
    drawn: Option<Box<Drawn>>,
    /// The revision last compared, and whether the picture waits at it.
    compared: Option<(u64, bool)>,
}

impl State {
    /// Whether the shown picture stays although the document has moved on. Compared once per revision.
    pub fn keeps(&mut self, doc: &Document, graph: WindowId) -> bool {
        if !self.hold {
            return false;
        }
        let Some(drawn) = &self.drawn else { return false };
        match self.compared {
            Some((revision, keeps)) if revision == doc.revision() => keeps,
            _ => {
                let keeps = waits(doc.project(), graph, drawn);
                self.compared = Some((doc.revision(), keeps));
                keeps
            }
        }
    }

    /// Whether a copy of what the picture was made from is kept.
    #[cfg(test)]
    pub fn keeps_a_copy(&self) -> bool {
        self.drawn.is_some()
    }

    /// A picture of `graph` was drawn from `project`. Nothing is kept while the tick is on.
    pub fn drawn(&mut self, project: &Project, graph: WindowId) {
        self.compared = None;
        self.drawn = project.graph(graph).filter(|_| project.plots_wait).map(|g| {
            Box::new(Drawn {
                graph: g.clone(),
                master: project.master_graph_for(g).cloned(),
                inputs: inputs(project, g),
            })
        });
    }
}

/// Which graph windows may keep their picture: with the tick off, every one that is not active.
pub fn mark(project: &Project, active: Option<WindowId>, graphs: &mut HashMap<WindowId, GraphUi>) {
    for (id, state) in graphs {
        state.wait.hold = project.plots_wait && active != Some(*id);
    }
}

/// The pale yellow over the whole of a waiting picture: another window may lie over the strip, and the part
/// of the old picture that still shows has to say that it waits.
pub const WASH: Color32 = Color32::from_rgba_premultiplied(48, 40, 0, 48);

/// Marks a waiting picture: the wash, and the yellow strip with the note over its top. Both are painted over
/// the window, so that the picture keeps its size (a change of size draws it again).
pub fn mark_waiting(ui: &mut egui::Ui, rect: Rect) {
    let font = egui::FontId::proportional(12.5);
    let text = ui.painter().layout(NOTE.to_string(), font, Color32::BLACK, (rect.width() - 16.0).max(40.0));
    let bar = Rect::from_min_size(rect.min, egui::vec2(rect.width(), text.size().y + 8.0));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, WASH);
    painter.rect_filled(bar, 0.0, Color32::from_rgb(255, 236, 130));
    painter.galley(bar.min + egui::vec2(8.0, 4.0), text, Color32::BLACK);
    let response = ui.interact(bar, ui.id().with("plot-hold"), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, NOTE));
}

#[cfg(test)]
mod tests {
    use argos_core::column::{Designation, RecalcMode};
    use argos_core::graph::{Font, TextLabel};
    use argos_core::rowfilter::RowFilter;
    use argos_core::template::{FieldTemplate, Template};

    use super::*;

    /// Book "Data" with X and Y columns and a line graph of them, the tick off.
    fn sample() -> (Project, WindowId, WindowId, ColumnId) {
        let mut p = Project::new();
        p.plots_wait = true;
        let book = p.add_workbook("");
        p.rename_window(book, "Data").unwrap();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![4.0, f64::NAN, 6.0])).unwrap();
        let graph = p.plot_columns(Template::Line, &[y]).unwrap();
        (p, book, graph, y)
    }

    /// Whether a picture of `graph` drawn from `p` waits after `change`.
    fn after(p: Project, graph: WindowId, change: impl FnOnce(&mut Project)) -> bool {
        let mut doc = Document::default();
        doc.replace(p);
        let mut state = State { hold: true, ..State::default() };
        state.drawn(doc.project(), graph);
        doc.apply("Change", change);
        state.keeps(&doc, graph)
    }

    fn put(p: &mut Project, column: ColumnId, value: f64) {
        p.column_mut(column).unwrap().data = ColumnData::numeric(vec![value, 8.0, 9.0]);
    }

    #[test]
    fn data_of_the_graph_makes_the_picture_wait_and_other_changes_do_not() {
        let (p, book, g, y) = sample();
        assert!(after(p.clone(), g, |p| put(p, y, 7.0)), "a value");
        assert!(
            after(p.clone(), g, |p| {
                p.column_mut(y).unwrap().mask.insert(0);
            }),
            "a mask"
        );
        assert!(after(p.clone(), g, |p| p.set_masking_disabled(true)), "masking switched off");
        assert!(
            after(p.clone(), g, |p| {
                p.column_mut(y).unwrap().data_range = Some(DataRange { begin: 2, end: None });
            }),
            "a data range"
        );
        assert!(
            after(p.clone(), g, |p| {
                let sheet = p.workbook_mut(book).unwrap().sheet_mut();
                sheet.filter =
                    Some(RowFilter { condition: "col(A) > 1".into(), enabled: true, keep: vec![false, true] });
            }),
            "a filter"
        );
        // The same numbers, another long name or mask colour: drawn again.
        assert!(!after(p.clone(), g, |p| p.column_mut(y).unwrap().long_name = "Current".into()));
        assert!(!after(p.clone(), g, |p| p.cycle_mask_color()));
        assert!(
            !after(p.clone(), g, |p| {
                p.add_workbook("Other");
            }),
            "nothing of the graph"
        );
        // The graph itself changed, or its column is gone.
        assert!(!after(p.clone(), g, |p| {
            put(p, y, 7.0);
            p.graph_mut(g).unwrap().layers[0].x_axis.title = Some("t".into());
        }));
        assert!(!after(p.clone(), g, |p| {
            p.workbook_mut(book).unwrap().sheet_mut().columns.retain(|c| c.id != y);
        }));
        // A master page that appears with the graph using it.
        let mut with_master = p.clone();
        with_master.graph_mut(g).unwrap().page.style.use_master_items = true;
        assert!(!after(with_master, g, |p| {
            put(p, y, 7.0);
            let master = p.add_graph(Template::Line);
            p.rename_window(master, "Master").unwrap();
        }));
    }

    #[test]
    fn auxiliary_plot_columns_make_the_picture_wait() {
        // The roles of `auxiliary_plot_columns_make_dependency_links` in argos-core.
        for role in ["y_error", "x_error", "base", "size", "colour", "parallel", "treemap", "order", "sunburst"] {
            let (mut p, _, g, _) = sample();
            let other = p.add_workbook("Auxiliary");
            let column = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0])).unwrap();
            let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[0];
            match role {
                "y_error" => plot.y_error = Some(column),
                "x_error" => plot.x_error = Some(column),
                "base" => plot.y_base = Some(column),
                "size" => plot.size_from = Some(column),
                "colour" => plot.color_from = Some(column),
                "parallel" => plot.parallel.color = Some(column),
                "treemap" => plot.treemap.categories.push(column),
                "order" => plot.treemap.order_column = Some(column),
                "sunburst" => plot.sunburst.categories.push(column),
                _ => unreachable!(),
            }
            assert!(after(p, g, |p| put(p, column, 30.0)), "{role}");
        }
    }

    #[test]
    fn a_recalculated_column_makes_the_picture_wait() {
        let (mut p, book, g, y) = sample();
        let source = p.add_column(book, 0, Designation::Disregard, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let name = p.column(source).unwrap().short_name.clone();
        p.set_column_values_with(y, &format!("col({name}) * 2"), None, RecalcMode::Auto).unwrap();
        assert!(after(p, g, |p| put(p, source, 5.0)));
    }

    /// A linked cell takes its source's value inside the edit (T211, T821), so the picture of its column waits.
    #[test]
    fn a_change_that_arrives_through_a_link_makes_the_picture_wait() {
        let (mut p, book, g, y) = sample();
        let source = p.add_column(book, 0, Designation::Disregard, ColumnData::numeric(vec![4.0])).unwrap();
        p.workbook_mut(book).unwrap().sheet_mut().set_cell_link(y, 0, Some((source, 0)));
        assert!(after(p, g, |p| put(p, source, 7.0)));
    }

    #[test]
    fn a_matrix_source_makes_the_picture_wait() {
        let mut p = Project::new();
        p.plots_wait = true;
        let m = p.add_matrix_book("");
        p.matrix_sheet_mut(m, 0).unwrap().set_values("i + j").unwrap();
        let g = p.plot_matrix(FieldTemplate::HeatMap, m, 0).unwrap();
        assert!(after(p.clone(), g, |p| p.matrix_sheet_mut(m, 0).unwrap().set_values("i * j").unwrap()));
        assert!(!after(p, g, |p| p.cycle_mask_color()));
    }

    #[test]
    fn a_linked_cell_in_a_label_makes_the_picture_wait() {
        let (mut p, book, g, _) = sample();
        let cell = p.add_column(book, 0, Designation::Disregard, ColumnData::numeric(vec![10.5])).unwrap();
        let name = p.column(cell).unwrap().short_name.clone();
        let link = format!("E = %([Data]Sheet1,{name},1)");
        p.graph_mut(g).unwrap().layers[0].labels = vec![TextLabel::new(link, 0.1, 0.1, Font::new("Arial", 12.0))];
        assert!(after(p, g, |p| p.column_mut(cell).unwrap().data = ColumnData::numeric(vec![11.5])));
    }

    #[test]
    fn nothing_is_kept_while_the_tick_is_on() {
        let (mut p, _, g, _) = sample();
        p.plots_wait = false;
        let mut state = State::default();
        state.drawn(&p, g);
        assert!(state.drawn.is_none());
    }
}
