//! Window > Duplicate (Batch Plotting) (T99), as Origin 2016's, measured on 2026-11-16
//! (`docs/spec/graphing.md`, "Batch plotting"):
//!
//! - **Duplicate with New Sheets/Books...** opens "Select Worksheet" (the other sheets, Match Plot Columns
//!   by Column Index, Graph Short Name and Long Name `<auto>`). Picking `[Book1]Sheet2` for a graph of
//!   Sheet1's B made Graph2, long name "Graph1 - Copy", plotting Sheet2's B: the plots take the columns at
//!   the same positions in the chosen sheet.
//! - **Duplicate with New Columns...** opens "Select Column - [Book1]Sheet1" (the sheet's other Y columns,
//!   Use Associated X ticked). Picking C made a copy plotting C against its X column A, titles and legend
//!   following.
//! - Origin then asks whether to rescale the axes to the new data (Yes by default); the copies rescale.

use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError, Window};
use crate::worksheet::Worksheet;
use std::collections::HashMap;

/// How the columns of another sheet are matched to the graph's (Origin's "Match Plot Columns by").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatchBy {
    #[default]
    ColumnIndex,
    ShortName,
    LongName,
}

impl MatchBy {
    pub const ALL: [MatchBy; 3] = [MatchBy::ColumnIndex, MatchBy::ShortName, MatchBy::LongName];

    pub fn name(self) -> &'static str {
        match self {
            MatchBy::ColumnIndex => "Column Index",
            MatchBy::ShortName => "Short Name",
            MatchBy::LongName => "Long Name",
        }
    }
}

/// How the sheets of another book are matched to the ones the graph plots from (a graph that is copied with
/// whole books).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatchSheets {
    #[default]
    Index,
    Name,
}

impl MatchSheets {
    pub const ALL: [MatchSheets; 2] = [MatchSheets::Index, MatchSheets::Name];

    pub fn name(self) -> &'static str {
        match self {
            MatchSheets::Index => "Sheet Index",
            MatchSheets::Name => "Sheet Name",
        }
    }
}

/// The column of `target` that stands for column `i` of `source`.
fn matching_column(source: &Worksheet, i: usize, target: &Worksheet, by: MatchBy) -> Option<ColumnId> {
    let col = source.columns.get(i)?;
    let found = match by {
        MatchBy::ColumnIndex => target.columns.get(i),
        MatchBy::ShortName => target.columns.iter().find(|t| t.short_name.eq_ignore_ascii_case(&col.short_name)),
        MatchBy::LongName => target.columns.iter().find(|t| !col.long_name.is_empty() && t.long_name == col.long_name),
    };
    found.map(|t| t.id)
}

impl Project {
    /// The sheets of the source book ([`Project::graph_source_sheet`]) that the X and Y columns of the graph's
    /// plots stand on, in sheet order.
    pub fn graph_source_sheets(&self, graph: WindowId) -> Vec<usize> {
        let (Some((book, _)), Some(g)) = (self.graph_source_sheet(graph), self.graph(graph)) else {
            return Vec::new();
        };
        let Some(b) = self.workbook(book) else { return Vec::new() };
        let plots = || g.layers.iter().flat_map(|l| &l.plots);
        let on = |s: &Worksheet| plots().any(|p| s.column(p.y).is_some() || p.x.is_some_and(|x| s.column(x).is_some()));
        b.sheets.iter().enumerate().filter(|(_, s)| on(s)).map(|(i, _)| i).collect()
    }

    /// Duplicate with whole books (T99): one copy of `graph` per book of `books`. Every column of the source book,
    /// on whichever sheet it stands, becomes the matching column of the matching sheet. A column without a match, and one
    /// of another book, is kept. A book in which none of the plots' Y columns has a match is refused, and nothing is made.
    pub fn batch_plot_books(
        &mut self,
        graph: WindowId,
        books: &[WindowId],
        sheets: MatchSheets,
        by: MatchBy,
    ) -> Result<Vec<WindowId>, ProjectError> {
        let (sb, _) = self.graph_source_sheet(graph).ok_or(ProjectError::NoSuchWindow(graph))?;
        let source = self.workbook(sb).ok_or(ProjectError::NoSuchWindow(sb))?;
        let g = self.graph(graph).ok_or(ProjectError::NoSuchWindow(graph))?;
        let ys: Vec<ColumnId> = g.layers.iter().flat_map(|l| &l.plots).map(|p| p.y).collect();
        let mut maps = Vec::new();
        for &book in books {
            let target = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
            let mut map = HashMap::new();
            for (i, from) in source.sheets.iter().enumerate() {
                let to = match sheets {
                    MatchSheets::Index => target.sheets.get(i),
                    MatchSheets::Name => target.sheets.iter().find(|s| s.name.eq_ignore_ascii_case(&from.name)),
                };
                let Some(to) = to else { continue };
                for (k, column) in from.columns.iter().enumerate() {
                    if let Some(id) = matching_column(from, k, to, by) {
                        map.insert(column.id, id);
                    }
                }
            }
            if !ys.iter().any(|y| map.contains_key(y)) {
                return Err(ProjectError::NoMatchingColumns(target.name.clone()));
            }
            maps.push(map);
        }
        Ok(maps.iter().filter_map(|m| self.duplicate_graph_with(graph, &|c| m.get(&c).copied())).collect())
    }

    /// The sheet a graph plots from (its first plot's), as (book, sheet index).
    pub fn graph_source_sheet(&self, graph: WindowId) -> Option<(WindowId, usize)> {
        let g = self.graph(graph)?;
        let y = g.layers.iter().flat_map(|l| &l.plots).map(|p| p.y).next()?;
        let (b, s, _) = self.locate(y)?;
        Some((b.id, b.sheets.iter().position(|x| std::ptr::eq(x, s))?))
    }

    /// A copy of `graph` named as Origin's ("<long name or name> - Copy") with every column mapped by
    /// `map` (columns it gives `None` for are kept), its axes rescaled. Returns the new graph.
    fn duplicate_graph_with(
        &mut self,
        graph: WindowId,
        map: &dyn Fn(ColumnId) -> Option<ColumnId>,
    ) -> Option<WindowId> {
        let Window::Graph(mut g) = self.window(graph)?.clone() else { return None };
        let title = if g.long_name.is_empty() { g.name.clone() } else { g.long_name.clone() };
        g.remap_columns(&|column| map(column).unwrap_or(column));
        for l in &mut g.layers {
            for a in [&mut l.x_axis, &mut l.y_axis] {
                a.min = None;
                a.max = None;
            }
        }
        g.long_name = format!("{title} - Copy");
        Some(self.adopt_graph(g))
    }

    /// Duplicate with New Sheets/Books: one copy of `graph` per sheet of `sheets`, plotting the columns
    /// of that sheet matched by `by`. A plot whose column has no match keeps its column.
    pub fn batch_plot_sheets(
        &mut self,
        graph: WindowId,
        sheets: &[(WindowId, usize)],
        by: MatchBy,
    ) -> Result<Vec<WindowId>, ProjectError> {
        let (sb, ss) = self.graph_source_sheet(graph).ok_or(ProjectError::NoSuchWindow(graph))?;
        let source = self.workbook(sb).and_then(|b| b.sheets.get(ss)).ok_or(ProjectError::NoSuchWindow(sb))?.clone();
        let mut made = Vec::new();
        for &(book, sheet) in sheets {
            let target =
                self.workbook(book).and_then(|b| b.sheets.get(sheet)).ok_or(ProjectError::NoSuchLayer(sheet))?.clone();
            let map =
                |c: ColumnId| -> Option<ColumnId> { matching_column(&source, source.column_index(c)?, &target, by) };
            made.extend(self.duplicate_graph_with(graph, &map));
        }
        Ok(made)
    }

    /// Duplicate with New Columns: one copy of `graph` per column of `columns`, its plots of the graph's
    /// first Y column taking that column (and, with `associated_x`, that column's X column).
    pub fn batch_plot_columns(
        &mut self,
        graph: WindowId,
        columns: &[ColumnId],
        associated_x: bool,
    ) -> Result<Vec<WindowId>, ProjectError> {
        let g = self.graph(graph).ok_or(ProjectError::NoSuchWindow(graph))?;
        let first = g.layers.iter().flat_map(|l| &l.plots).next().ok_or(ProjectError::NoSuchWindow(graph))?;
        let (old_y, old_x) = (first.y, first.x);
        let mut made = Vec::new();
        for &c in columns {
            let x = if associated_x {
                let (_, sheet, _) = self.locate(c).ok_or(ProjectError::NoSuchColumn(c))?;
                sheet.column_index(c).and_then(|i| sheet.x_for(i)).map(|x| x.id)
            } else {
                None
            };
            let map = move |id: ColumnId| -> Option<ColumnId> {
                if id == old_y {
                    Some(c)
                } else if Some(id) == old_x {
                    x
                } else {
                    None
                }
            };
            made.extend(self.duplicate_graph_with(graph, &map));
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};
    use crate::template::Template;

    /// Origin's probe: Book1 Sheet1 A 1..4, B 10..40, C 5..8; Sheet2 A 1..4, B 100..400, C 50..80;
    /// Graph1 plots Sheet1's B.
    fn project() -> (Project, WindowId, WindowId, Vec<ColumnId>) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let mut ids = Vec::new();
        for (d, v) in [
            (Designation::X, vec![1.0, 2.0, 3.0, 4.0]),
            (Designation::Y, vec![10.0, 20.0, 30.0, 40.0]),
            (Designation::Y, vec![5.0, 6.0, 7.0, 8.0]),
        ] {
            ids.push(p.add_column(b, 0, d, ColumnData::numeric(v)).unwrap());
        }
        p.workbook_mut(b).unwrap().sheets.push(Worksheet::new("Sheet2"));
        for (d, v) in [
            (Designation::X, vec![1.0, 2.0, 3.0, 4.0]),
            (Designation::Y, vec![100.0, 200.0, 300.0, 400.0]),
            (Designation::Y, vec![50.0, 60.0, 70.0, 80.0]),
        ] {
            ids.push(p.add_column(b, 1, d, ColumnData::numeric(v)).unwrap());
        }
        let g = p.plot_columns(Template::Line, &[ids[1]]).unwrap();
        (p, b, g, ids)
    }

    #[test]
    fn with_new_sheets_plots_the_same_positions_of_the_other_sheet() {
        let (mut p, b, g, ids) = project();
        p.graph_mut(g).unwrap().layers[0].y_axis.max = Some(42.0);
        let made = p.batch_plot_sheets(g, &[(b, 1)], MatchBy::ColumnIndex).unwrap();
        assert_eq!(made.len(), 1);
        let copy = p.graph(made[0]).unwrap();
        let name = p.graph(g).unwrap().name.clone();
        assert_eq!(copy.long_name, format!("{name} - Copy"));
        let plot = &copy.layers[0].plots[0];
        assert_eq!((plot.x, plot.y), (Some(ids[3]), ids[4]), "Sheet2's A and B");
        assert_eq!(copy.layers[0].y_axis.max, None, "rescaled to the new data");
        // The original is untouched.
        assert_eq!(p.graph(g).unwrap().layers[0].plots[0].y, ids[1]);
    }

    #[test]
    fn with_new_columns_plots_each_column_against_its_x() {
        let (mut p, _, g, ids) = project();
        let made = p.batch_plot_columns(g, &[ids[2]], true).unwrap();
        let plot = &p.graph(made[0]).unwrap().layers[0].plots[0];
        assert_eq!((plot.x, plot.y), (Some(ids[0]), ids[2]), "C against A");
        let by_name = p.batch_plot_sheets(g, &[(p.graph_source_sheet(g).unwrap().0, 1)], MatchBy::ShortName).unwrap();
        assert_eq!(p.graph(by_name[0]).unwrap().layers[0].plots[0].y, ids[4]);
    }

    /// A graph of B of Sheet1 and B of Sheet2, and a second book with the same two sheets in the order given.
    fn two_sheet_graph(second: [&str; 2]) -> (Project, WindowId, WindowId, Vec<ColumnId>, Vec<ColumnId>) {
        let (mut p, b, g, ids) = project();
        let mut plot = p.graph(g).unwrap().layers[0].plots[0].clone();
        (plot.x, plot.y) = (Some(ids[3]), ids[4]);
        p.graph_mut(g).unwrap().layers[0].plots.push(plot);
        assert_eq!(p.graph_source_sheets(g), [0, 1]);
        let other = p.add_workbook("");
        p.workbook_mut(other).unwrap().sheets[0].name = second[0].into();
        p.workbook_mut(other).unwrap().sheets.push(Worksheet::new(second[1]));
        let mut new = Vec::new();
        for sheet in 0..2 {
            for d in [Designation::X, Designation::Y, Designation::Y] {
                new.push(p.add_column(other, sheet, d, ColumnData::numeric(vec![7.0, 8.0])).unwrap());
            }
        }
        assert_ne!(b, other);
        (p, g, other, ids, new)
    }

    fn plotted(p: &Project, g: WindowId) -> Vec<(Option<ColumnId>, ColumnId)> {
        p.graph(g).unwrap().layers[0].plots.iter().map(|p| (p.x, p.y)).collect()
    }

    #[test]
    fn a_whole_book_replaces_the_columns_of_every_sheet() {
        let (mut p, g, other, ids, new) = two_sheet_graph(["Sheet1", "Sheet2"]);
        let made = p.batch_plot_books(g, &[other], MatchSheets::Index, MatchBy::ColumnIndex).unwrap();
        assert_eq!(made.len(), 1);
        assert_eq!(plotted(&p, made[0]), [(Some(new[0]), new[1]), (Some(new[3]), new[4])]);
        assert_eq!(plotted(&p, g), [(Some(ids[0]), ids[1]), (Some(ids[3]), ids[4])], "the original stays");
        assert!(p.graph(made[0]).unwrap().long_name.ends_with(" - Copy"));
    }

    #[test]
    fn sheets_of_a_book_can_be_matched_by_name() {
        let (mut p, g, other, _, new) = two_sheet_graph(["sheet2", "Sheet1"]);
        let made = p.batch_plot_books(g, &[other], MatchSheets::Name, MatchBy::ShortName).unwrap();
        assert_eq!(plotted(&p, made[0]), [(Some(new[3]), new[4]), (Some(new[0]), new[1])]);
    }

    #[test]
    fn a_book_with_one_of_the_sheets_keeps_the_rest_and_one_without_any_is_refused() {
        let (mut p, g, other, ids, new) = two_sheet_graph(["Sheet1", "Notes"]);
        let made = p.batch_plot_books(g, &[other], MatchSheets::Name, MatchBy::ColumnIndex).unwrap();
        assert_eq!(plotted(&p, made[0]), [(Some(new[0]), new[1]), (Some(ids[3]), ids[4])]);
        let empty = p.add_workbook("");
        let before = p.graphs().count();
        let e = p.batch_plot_books(g, &[other, empty], MatchSheets::Index, MatchBy::ColumnIndex).unwrap_err();
        assert!(e.to_string().contains(&p.workbook(empty).unwrap().name), "{e}");
        assert_eq!(p.graphs().count(), before, "nothing is made, not even for the book that fits");
    }

    #[test]
    fn batch_sheets_replace_auxiliary_columns_with_the_target_sheet() {
        use crate::graph::{LabelForm, TickLabelSource};
        for by in MatchBy::ALL {
            let (mut p, b, g, ids) = project();
            for sheet in &mut p.workbook_mut(b).unwrap().sheets {
                for (i, column) in sheet.columns.iter_mut().enumerate() {
                    column.long_name = format!("Signal {i}");
                }
            }
            let layer = &mut p.graph_mut(g).unwrap().layers[0];
            let plot = &mut layer.plots[0];
            plot.y_base = Some(ids[2]);
            plot.size_from = Some(ids[2]);
            plot.color_from = Some(ids[2]);
            plot.decor.labels.form = LabelForm::Column { column: ids[2] };
            layer.x_axis.tick_label_source = TickLabelSource::Column { column: ids[2] };
            let source = p.graph(g).unwrap().clone();
            let book = p.workbook(b).unwrap().clone();
            let made = p.batch_plot_sheets(g, &[(b, 1)], by).unwrap();
            let layer = &p.graph(made[0]).unwrap().layers[0];
            let plot = &layer.plots[0];
            assert_eq!(plot.color_from, Some(ids[5]), "{by:?}: colour data must follow the new sheet");
            assert_eq!(plot.size_from, Some(ids[5]), "{by:?}: bubble size must follow the new sheet");
            assert_eq!(plot.y_base, Some(ids[5]));
            assert_eq!(plot.decor.labels.form, LabelForm::Column { column: ids[5] });
            assert_eq!(layer.x_axis.tick_label_source, TickLabelSource::Column { column: ids[5] });
            assert_eq!(p.graph(g).unwrap(), &source);
            assert_eq!(p.workbook(b).unwrap(), &book);
        }
    }

    #[test]
    fn batch_sheets_retarget_plot_annotations_and_offsets() {
        use crate::graph::{PlotOffset, SlopeAnnotation};
        let (mut p, b, g, ids) = project();
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        let mut offset = PlotOffset::new(ids[1]);
        offset.follows = Some(ids[2]);
        offset.x = 7.0;
        layer.plot_offsets.push(offset);
        let mut slope = SlopeAnnotation::new(ids[1], 0, 2);
        slope.x = Some(ids[0]);
        layer.slopes.push(slope);
        layer.x_axis.rug.plot = Some(ids[1]);
        layer.y_axis.rug_opposite.plot = Some(ids[1]);
        let made = p.batch_plot_sheets(g, &[(b, 1)], MatchBy::ColumnIndex).unwrap();
        let layer = &p.graph(made[0]).unwrap().layers[0];
        assert_eq!(layer.plot_offsets[0].column, ids[4]);
        assert_eq!(layer.plot_offsets[0].follows, Some(ids[5]));
        assert_eq!(layer.plot_offsets[0].x, 7.0);
        assert_eq!(layer.slopes[0].plot, ids[4]);
        assert_eq!(layer.slopes[0].x, Some(ids[3]));
        assert_eq!((layer.slopes[0].row_a, layer.slopes[0].row_b), (0, 2));
        assert_eq!(layer.x_axis.rug.plot, Some(ids[4]));
        assert_eq!(layer.y_axis.rug_opposite.plot, Some(ids[4]));
    }

    #[test]
    fn batch_columns_retarget_shared_y_references_and_keep_external_data() {
        use crate::graph::{LabelForm, TickLabelSource};
        let (mut p, _, g, ids) = project();
        let external = p.add_workbook("External");
        let external = p.add_column(external, 0, Designation::Y, ColumnData::numeric(vec![9.0; 4])).unwrap();
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        let plot = &mut layer.plots[0];
        plot.color_from = Some(ids[1]);
        plot.size_from = Some(external);
        plot.decor.labels.form = LabelForm::Column { column: ids[1] };
        layer.x_axis.tick_label_source = TickLabelSource::Column { column: ids[1] };
        let source = p.graph(g).unwrap().clone();
        let made = p.batch_plot_columns(g, &[ids[2]], false).unwrap();
        let layer = &p.graph(made[0]).unwrap().layers[0];
        assert_eq!(layer.plots[0].color_from, Some(ids[2]));
        assert_eq!(layer.plots[0].size_from, Some(external), "unrelated source stays external");
        assert_eq!(layer.plots[0].x, Some(ids[0]), "associated X is off");
        assert_eq!(layer.plots[0].decor.labels.form, LabelForm::Column { column: ids[2] });
        assert_eq!(layer.x_axis.tick_label_source, TickLabelSource::Column { column: ids[2] });
        assert_eq!(p.graph(g).unwrap(), &source);
    }

    #[test]
    fn batch_sheets_keep_unmatched_and_external_auxiliary_references() {
        use crate::graph::LabelForm;
        let (mut p, b, g, ids) = project();
        p.workbook_mut(b).unwrap().sheets[1].columns[2].short_name = "Different".into();
        let external = p.add_workbook("External");
        let external = p.add_column(external, 0, Designation::Y, ColumnData::numeric(vec![9.0; 4])).unwrap();
        let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[0];
        plot.color_from = Some(ids[2]);
        plot.size_from = Some(external);
        plot.decor.labels.form = LabelForm::Column { column: ids[2] };
        let made = p.batch_plot_sheets(g, &[(b, 1)], MatchBy::ShortName).unwrap();
        let plot = &p.graph(made[0]).unwrap().layers[0].plots[0];
        assert_eq!(plot.y, ids[4]);
        assert_eq!(plot.color_from, Some(ids[2]), "unmatched source retains existing fallback");
        assert_eq!(plot.size_from, Some(external));
        assert_eq!(plot.decor.labels.form, LabelForm::Column { column: ids[2] });
    }
}
