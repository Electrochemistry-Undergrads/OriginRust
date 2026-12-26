//! Which windows depend on a window and which a window reads (Window Properties' Dependents, T220).
//!
//! A workbook's dependents are the graphs that plot any of its columns or name its cells in a label
//! (T756), the layout pages that show its sheets or name its cells (T823), the other workbooks whose column formulas name it (`[Book1]...`), and the other workbooks
//! that hold the results of an analysis run reading it (T03 links) or cells linked to it (T211). A
//! graph depends on the workbooks it plots.

use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, Window};
use std::collections::HashSet;

impl Project {
    /// The windows that depend on window `id`, in project order, without `id` itself.
    pub fn dependents(&self, id: WindowId) -> Vec<WindowId> {
        let Some(book) = self.workbook(id) else { return Vec::new() };
        let own: HashSet<ColumnId> = book.sheets.iter().flat_map(|s| s.columns.iter().map(|c| c.id)).collect();
        let tag = format!("[{}]", book.name.to_lowercase());
        let mut out: HashSet<WindowId> = HashSet::new();
        for w in &self.windows {
            match w {
                Window::Graph(g) => {
                    if g.referenced_columns().iter().any(|c| own.contains(c))
                        || self.label_linked_books(g.id).contains(&id)
                    {
                        out.insert(g.id);
                    }
                }
                // A layout page shows its sheets, or names its cells in a text or a table (T823).
                Window::Layout(l) => {
                    if l.items.iter().any(|i| i.content.window() == Some(id))
                        || self.label_linked_books(l.id).contains(&id)
                    {
                        out.insert(l.id);
                    }
                }
                Window::Workbook(b) if b.id != id => {
                    let names_it = b
                        .sheets
                        .iter()
                        .flat_map(|s| &s.columns)
                        .any(|c| c.formula.as_deref().is_some_and(|f| f.to_lowercase().contains(&tag)));
                    let links_it = b.sheets.iter().flat_map(|s| &s.cell_links).any(|l| own.contains(&l.source));
                    if names_it || links_it {
                        out.insert(b.id);
                    }
                }
                _ => {}
            }
        }
        for link in &self.analysis_links {
            if link.sources().iter().any(|c| own.contains(c)) {
                for o in &link.outputs {
                    if let Some((b, _, _)) = self.locate(*o)
                        && b.id != id
                    {
                        out.insert(b.id);
                    }
                }
            }
        }
        self.windows.iter().map(|w| w.id()).filter(|w| out.contains(w)).collect()
    }

    /// The workbooks a graph plots data of, in project order; nothing for other windows.
    pub fn plotted_books(&self, id: WindowId) -> Vec<WindowId> {
        let Some(g) = self.graph(id) else { return Vec::new() };
        let columns: HashSet<ColumnId> = g.referenced_columns().into_iter().collect();
        self.workbooks()
            .filter(|b| b.sheets.iter().flat_map(|s| &s.columns).any(|c| columns.contains(&c.id)))
            .map(|b| b.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};
    use crate::template::Template;

    #[test]
    fn graphs_formulas_and_links_make_dependents() {
        let mut p = Project::new();
        let b1 = p.add_workbook("Data");
        let x = p.add_column(b1, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let y = p.add_column(b1, 0, Designation::Y, ColumnData::numeric(vec![3.0, 4.0])).unwrap();
        let _ = x;
        let g = p.plot_columns(Template::Line, &[y]).unwrap();
        let b2 = p.add_workbook("Other");
        let f = p.add_column(b2, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        let b3 = p.add_workbook("Linked");
        let l = p.add_column(b3, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        let b4 = p.add_workbook("Alone");
        let name = p.workbook(b1).unwrap().name.clone();
        p.column_mut(f).unwrap().formula = Some(format!("[{name}]Sheet1!col(B)*2"));
        p.workbook_mut(b3).unwrap().sheets[0].set_cell_link(l, 0, Some((y, 0)));

        assert_eq!(p.dependents(b1), vec![g, b2, b3]);
        assert!(p.dependents(b4).is_empty());
        assert!(p.dependents(g).is_empty(), "a graph has no dependents here");
        assert_eq!(p.plotted_books(g), vec![b1]);
        assert!(p.plotted_books(b1).is_empty());
    }

    fn auxiliary_fixture() -> (Project, WindowId, WindowId, WindowId, ColumnId) {
        let mut p = Project::new();
        let main = p.add_workbook("Main");
        p.add_column(main, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let y = p.add_column(main, 0, Designation::Y, ColumnData::numeric(vec![2.0, 4.0])).unwrap();
        let graph = p.plot_columns(Template::Line, &[y]).unwrap();
        let auxiliary = p.add_workbook("Auxiliary");
        let column = p.add_column(auxiliary, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0])).unwrap();
        (p, main, graph, auxiliary, column)
    }

    #[test]
    fn auxiliary_plot_columns_make_dependency_links() {
        for role in ["y_error", "x_error", "base", "size", "colour", "parallel", "treemap", "order", "sunburst"] {
            let (mut p, main, graph, auxiliary, column) = auxiliary_fixture();
            let unrelated = p.add_workbook("Unrelated");
            p.add_column(unrelated, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0])).unwrap();
            let plot = &mut p.graph_mut(graph).unwrap().layers[0].plots[0];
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
            assert_eq!(p.dependents(auxiliary), vec![graph], "{role}: the referenced workbook supplies graph data");
            assert_eq!(p.plotted_books(graph), vec![main, auxiliary], "{role}: project order is retained");
            assert!(p.dependents(unrelated).is_empty(), "{role}: equal values do not create a dependency");
        }
    }

    #[test]
    fn auxiliary_slicer_columns_are_referenced_without_becoming_plot_ordinates() {
        let (mut p, main, graph, auxiliary, _) = auxiliary_fixture();
        let first = p.add_column(main, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let second = p.add_column(main, 0, Designation::Y, ColumnData::numeric(vec![3.0, 4.0])).unwrap();
        let plotted = p.graph(graph).unwrap().layers[0].plots[0].y;
        p.set_graph_slicer_columns(graph, vec![(first, vec!["1".into()]), (second, vec!["3".into()])]).unwrap();
        let g = p.graph(graph).unwrap();
        assert!(g.slicer_filter_for(&p, plotted).is_some());
        let columns = g.referenced_columns();
        assert!(columns.contains(&first), "the first slicer is a data reference");
        assert!(columns.contains(&second), "every further slicer is a data reference");
        assert_eq!(g.layers[0].plots[0].y, plotted);
        assert_eq!(p.plotted_books(graph), vec![main]);
        assert!(p.dependents(auxiliary).is_empty());
    }

    #[test]
    fn auxiliary_self_references_do_not_duplicate_existing_plot_columns() {
        let (mut p, _, graph, _, _) = auxiliary_fixture();
        let existing = p.graph(graph).unwrap().referenced_columns();
        let plot = &mut p.graph_mut(graph).unwrap().layers[0].plots[0];
        let (x, y) = (plot.x.unwrap(), plot.y);
        plot.x_error = Some(y);
        plot.y_base = Some(y);
        plot.size_from = Some(y);
        plot.color_from = Some(y);
        plot.parallel.color = Some(y);
        plot.treemap.categories.push(y);
        plot.treemap.order_column = Some(y);
        plot.sunburst.categories.push(y);
        p.set_graph_slicer_columns(graph, vec![(y, vec!["2".into()]), (x, vec!["1".into()])]).unwrap();
        assert_eq!(p.graph(graph).unwrap().referenced_columns(), existing);
    }

    #[test]
    fn auxiliary_references_follow_the_legacy_order_and_are_added_only_once() {
        let (mut p, main, _, auxiliary, column) = auxiliary_fixture();
        let y = p.workbook(main).unwrap().sheets[0].columns[1].id;
        let y2 = p.add_column(main, 0, Designation::Y, ColumnData::numeric(vec![5.0, 6.0])).unwrap();
        let graph = p.plot_columns(Template::Line, &[y, y2]).unwrap();
        let existing = p.graph(graph).unwrap().referenced_columns();
        assert_eq!(existing[0], existing[2], "the old list retains shared-X occurrences");
        let other = p.add_column(auxiliary, 0, Designation::Y, ColumnData::numeric(vec![7.0, 8.0])).unwrap();
        let layer = &mut p.graph_mut(graph).unwrap().layers[0];
        layer.plots[0].color_from = Some(column);
        layer.plots[0].size_from = Some(column);
        layer.plots[1].x_error = Some(other);
        layer.plots[1].size_from = Some(column);
        let columns = p.graph(graph).unwrap().referenced_columns();
        assert_eq!(&columns[..existing.len()], existing.as_slice());
        assert_eq!(&columns[existing.len()..], &[column, other]);
    }
}
