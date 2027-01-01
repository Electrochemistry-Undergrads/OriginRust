//! Graph > Browser Graph (T410; Origin 2020b's Browser Graph, browsing across sheets as in 2024): one plot of a
//! graph steps through a list of similarly structured datasets, one shown at a time, with the previous / next
//! buttons of the bar above the graph. The datasets are either the Y columns of the plot's sheet, or the column
//! in the same place in every sheet of its workbook. Each dataset keeps the X (and Y error) column its sheet
//! gives it; showing another one rescales the layer to it.
//!
//! Argos's choices (Origin 2020b not measured here, Origin 2016 has no browser graph): one browsed plot per
//! graph, or by sheet or book every plot of its layer stepping together (T489); "the same place" is the column with
//! the same short name, else the one at the same position; a step is an undo step, as other graph edits are.

use crate::column::Designation;
use crate::graph::Graph;
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::worksheet::Worksheet;
use serde::{Deserialize, Serialize};

/// What the browser steps through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrowseBy {
    /// The Y columns of the plot's sheet.
    Columns,
    /// The column in the same place in every sheet of the workbook.
    Sheets,
    /// The column in the same place of the same sheet in every workbook (T456).
    Books,
}

/// One dataset of a browser.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrowserItem {
    pub x: Option<ColumnId>,
    pub y: ColumnId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y_error: Option<ColumnId>,
}

/// The column a browser was made on (T410): its place is what a sheet or book without a dataset in the list is
/// searched for. The column shown now cannot tell it, as another sheet may have given a column of another name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrowsedFrom {
    pub y: ColumnId,
    /// Its short name and its position in its sheet.
    pub name: String,
    pub at: usize,
    /// The name of its sheet and that sheet's position in its workbook.
    pub sheet: String,
    pub sheet_at: usize,
}

/// A graph's browser (in [`Graph::browser`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphBrowser {
    pub by: BrowseBy,
    /// The browsed plot: its layer and its index in that layer.
    pub layer: usize,
    pub plot: usize,
    pub items: Vec<BrowserItem>,
    /// The dataset shown.
    pub current: usize,
    /// Further plots of the layer that step with it (T489): each plot's index and its datasets, one per dataset of
    /// `items`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<BrowsedPlot>,
    /// The column it was made on; missing in older projects, where the column shown stands in for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<BrowsedFrom>,
}

/// A further browsed plot (T489).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrowsedPlot {
    pub plot: usize,
    pub items: Vec<BrowserItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<BrowsedFrom>,
}

impl GraphBrowser {
    /// "Y3 (2 of 5)": what the bar above the graph says, for the datasets stored with the browser.
    pub fn caption(&self, project: &Project) -> String {
        self.caption_for(project, &self.items, self.current)
    }

    /// The caption for the datasets `items` with `current` shown (T410): see [`GraphBrowser::live_items`].
    pub fn caption_for(&self, project: &Project, items: &[BrowserItem], current: usize) -> String {
        if items.get(current).is_none() {
            return String::new();
        }
        format!("{} ({} of {})", self.name_of(project, &items[current]), current + 1, items.len())
    }

    /// The name of dataset `i` of the stored datasets, as the browser lists it (T410).
    pub fn item_name(&self, project: &Project, i: usize) -> String {
        self.items.get(i).map_or_else(String::new, |item| self.name_of(project, item))
    }

    /// The name of dataset `item` as the browser lists it (T410): the column, with its sheet or book in brackets when
    /// the browser steps through sheets or books. Empty when the column is gone.
    pub fn name_of(&self, project: &Project, item: &BrowserItem) -> String {
        match project.locate(item.y) {
            Some((_, sheet, col)) if self.by == BrowseBy::Sheets => format!("[{}] {}", sheet.name, col.display_name()),
            Some((book, _, col)) if self.by == BrowseBy::Books => format!("[{}] {}", book.name, col.display_name()),
            Some((_, _, col)) => col.display_name().to_string(),
            None => String::new(),
        }
    }

    /// The datasets the browser steps through now, and the one shown (T410): the list is read again from the project,
    /// so a column added or removed since the browser was made is in or out of it; a sheet or book keeps the column
    /// the stored list has for it. `current` is the dataset of the browsed plot; the list is empty when the plot or
    /// its datasets are gone.
    pub fn live_items(&self, project: &Project, graph: WindowId) -> (Vec<BrowserItem>, usize) {
        let Some(y) = project.graph(graph).and_then(|g| g.layers.get(self.layer)?.plots.get(self.plot)).map(|p| p.y)
        else {
            return (Vec::new(), 0);
        };
        project
            .live_datasets(y, self.by, &self.items, self.from.as_ref())
            .map(|(list, at, _)| (list, at))
            .unwrap_or_default()
    }
}

impl Graph {
    /// Every column a browser lists, so that File > Append and other renumbering keep them.
    pub(crate) fn remap_browser(&mut self, f: &dyn Fn(ColumnId) -> ColumnId) {
        if let Some(b) = &mut self.browser {
            for it in b.items.iter_mut().chain(b.others.iter_mut().flat_map(|o| o.items.iter_mut())) {
                it.x = it.x.map(f);
                it.y = f(it.y);
                it.y_error = it.y_error.map(f);
            }
            for from in b.from.iter_mut().chain(b.others.iter_mut().filter_map(|o| o.from.as_mut())) {
                from.y = f(from.y);
            }
        }
    }
}

impl Project {
    /// The datasets a browser of `by` lists for a plot of column `y`, and which of them is `y`'s.
    pub fn browser_items(&self, y: ColumnId, by: BrowseBy) -> Result<(Vec<BrowserItem>, usize), ProjectError> {
        self.datasets(y, by, &[], &self.browsed_from(y)?)
    }

    /// The place of column `y`, for a browser made on it.
    fn browsed_from(&self, y: ColumnId) -> Result<BrowsedFrom, ProjectError> {
        let (book, sheet, col) = self.locate(y).ok_or(ProjectError::NoSuchColumn(y))?;
        Ok(BrowsedFrom {
            y,
            name: col.short_name.clone(),
            at: sheet.columns.iter().position(|c| c.id == y).unwrap_or(0),
            sheet: sheet.name.clone(),
            sheet_at: book.sheets.iter().position(|s| std::ptr::eq(s, sheet)).unwrap_or(0),
        })
    }

    /// The datasets now of a browsed plot that shows `y`, which of them is `y`'s, and the column they start from.
    /// `stored` and `from` are what the browser holds; they do not count when the plot was given a column that is
    /// not among its datasets.
    fn live_datasets(
        &self,
        y: ColumnId,
        by: BrowseBy,
        stored: &[BrowserItem],
        from: Option<&BrowsedFrom>,
    ) -> Result<(Vec<BrowserItem>, usize, BrowsedFrom), ProjectError> {
        let known = stored.iter().any(|it| it.y == y);
        let from = match from.filter(|_| known) {
            Some(from) => from.clone(),
            None => self.browsed_from(y)?,
        };
        let (items, current) = self.datasets(y, by, if known { stored } else { &[] }, &from)?;
        Ok((items, current, from))
    }

    /// The datasets of `by` for a plot that shows `y`: a sheet or book with a column in `stored` keeps it, another
    /// one gives the column in the place `from`.
    fn datasets(
        &self,
        y: ColumnId,
        by: BrowseBy,
        stored: &[BrowserItem],
        from: &BrowsedFrom,
    ) -> Result<(Vec<BrowserItem>, usize), ProjectError> {
        let (book, sheet, _) = self.locate(y).ok_or(ProjectError::NoSuchColumn(y))?;
        let item = |s: &Worksheet, i: usize| BrowserItem {
            x: s.x_for(i).map(|c| c.id),
            y: s.columns[i].id,
            y_error: s.y_error_for(i).map(|c| c.id),
        };
        // The column shown or stored, if the sheet has it.
        let kept = |s: &Worksheet| {
            let shown = s.columns.iter().position(|c| c.id == y);
            shown.or_else(|| s.columns.iter().position(|c| c.data.is_numeric() && stored.iter().any(|it| it.y == c.id)))
        };
        // The column in the same place of a sheet: the same short name, else the same position; numbers only.
        let same_place = |s: &Worksheet| {
            let named = s.columns.iter().position(|c| c.short_name.eq_ignore_ascii_case(&from.name));
            let i = named.or_else(|| (from.at < s.columns.len()).then_some(from.at))?;
            s.columns[i].data.is_numeric().then_some(i)
        };
        let items: Vec<BrowserItem> = match by {
            BrowseBy::Columns => sheet
                .columns
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.id == y || c.id == from.y || (c.designation == Designation::Y && c.data.is_numeric())
                })
                .map(|(i, _)| item(sheet, i))
                .collect(),
            BrowseBy::Sheets => {
                book.sheets.iter().filter_map(|s| Some(item(s, kept(s).or_else(|| same_place(s))?))).collect()
            }
            // The sheet with the same name in each workbook, else the one at the same position.
            BrowseBy::Books => self
                .workbooks()
                .filter_map(|b| {
                    if let Some((s, i)) = b.sheets.iter().find_map(|s| Some((s, kept(s)?))) {
                        return Some(item(s, i));
                    }
                    let named = b.sheets.iter().find(|s| s.name.eq_ignore_ascii_case(&from.sheet));
                    let s = named.or_else(|| b.sheets.get(from.sheet_at))?;
                    Some(item(s, same_place(s)?))
                })
                .collect(),
        };
        let current = items.iter().position(|it| it.y == y).unwrap_or(0);
        if items.len() < 2 {
            return Err(ProjectError::BrowserNeedsTwo);
        }
        Ok((items, current))
    }

    /// The datasets `its` of another plot put in the order of the browsed plot's `items` (T489): for each of them the
    /// one in the same workbook, or by sheets in the sheet at the same position of its own workbook. `None` when one
    /// is missing, or when the plot, which shows `y`, does not show the one for `current`.
    fn lined_up(
        &self,
        by: BrowseBy,
        items: &[BrowserItem],
        current: usize,
        its: &[BrowserItem],
        y: ColumnId,
    ) -> Option<Vec<BrowserItem>> {
        let place = |it: &BrowserItem| {
            let (book, sheet, _) = self.locate(it.y)?;
            match by {
                BrowseBy::Books => self.workbooks().position(|b| b.id == book.id),
                _ => book.sheets.iter().position(|s| std::ptr::eq(s, sheet)),
            }
        };
        let of = |want: &BrowserItem| {
            let at = place(want)?;
            its.iter().find(|it| place(it) == Some(at)).copied()
        };
        let list: Vec<BrowserItem> = items.iter().map(of).collect::<Option<_>>()?;
        (list.get(current)?.y == y).then_some(list)
    }

    /// Makes plot `plot` of layer `layer` of graph `graph` a browser of `by`; returns how many datasets it
    /// steps through. Fewer than two is refused.
    pub fn set_graph_browser(
        &mut self,
        graph: WindowId,
        layer: usize,
        plot: usize,
        by: BrowseBy,
    ) -> Result<usize, ProjectError> {
        self.set_graph_browser_all(graph, layer, plot, by, false)
    }

    /// [`Project::set_graph_browser`], with `all` (T489, by sheet or book only) every other plot of the layer stepping
    /// with it to its own column in the same sheet or book; a plot without a column for one of them, or that shows
    /// another sheet or book now, is left out.
    pub fn set_graph_browser_all(
        &mut self,
        graph: WindowId,
        layer: usize,
        plot: usize,
        by: BrowseBy,
        all: bool,
    ) -> Result<usize, ProjectError> {
        let g = self.graph(graph).ok_or(ProjectError::NoSuchWindow(graph))?;
        let l = g.layers.get(layer).ok_or(ProjectError::NoSuchPlot(plot))?;
        let y = l.plots.get(plot).ok_or(ProjectError::NoSuchPlot(plot))?.y;
        let (items, current) = self.browser_items(y, by)?;
        let from = Some(self.browsed_from(y)?);
        let n = items.len();
        let mut others = Vec::new();
        if all && by != BrowseBy::Columns {
            for (k, p) in l.plots.iter().enumerate().filter(|(k, _)| *k != plot) {
                if let Ok((its, _)) = self.browser_items(p.y, by)
                    && let Some(items) = self.lined_up(by, &items, current, &its, p.y)
                {
                    others.push(BrowsedPlot { plot: k, items, from: self.browsed_from(p.y).ok() });
                }
            }
        }
        let g = self.graph_mut(graph).ok_or(ProjectError::NoSuchWindow(graph))?;
        g.browser = Some(GraphBrowser { by, layer, plot, items, current, others, from });
        Ok(n)
    }

    /// Shows dataset `to` of graph `graph`'s browser: the browsed plot reads its columns and the layer
    /// rescales to it.
    pub fn browse_graph(&mut self, graph: WindowId, to: usize) -> Result<(), ProjectError> {
        // Everything is checked before anything changes. The datasets are read from the project again (T410), so
        // `to` is a place in the list the bar shows.
        let g = self.graph(graph).ok_or(ProjectError::NoSuchWindow(graph))?;
        let b = g.browser.as_ref().ok_or(ProjectError::NoBrowser)?;
        let (layer, plot, by) = (b.layer, b.plot, b.by);
        let l = g.layers.get(layer).ok_or(ProjectError::NoSuchPlot(plot))?;
        let y = l.plots.get(plot).ok_or(ProjectError::NoSuchPlot(plot))?.y;
        let (items, current, from) = self.live_datasets(y, by, &b.items, b.from.as_ref())?;
        let item = *items.get(to).ok_or(ProjectError::NoBrowser)?;
        self.column(item.y).ok_or(ProjectError::NoSuchColumn(item.y))?;
        // The plots that step with it (T489) are read again as well; one that no longer lines up is left out.
        let kept: Vec<BrowsedPlot> = b
            .others
            .iter()
            .filter_map(|o| {
                let y = l.plots.get(o.plot)?.y;
                let (its, _, from) = self.live_datasets(y, by, &o.items, o.from.as_ref()).ok()?;
                let items = self.lined_up(by, &items, current, &its, y)?;
                Some(BrowsedPlot { plot: o.plot, items, from: Some(from) })
            })
            .collect();
        let others: Vec<(usize, BrowserItem)> = kept.iter().map(|o| (o.plot, o.items[to])).collect();
        let g = self.graph_mut(graph).ok_or(ProjectError::NoSuchWindow(graph))?;
        if let Some(b) = g.browser.as_mut() {
            b.items = items;
            b.current = to;
            b.others = kept;
            b.from = Some(from);
        }
        let l = &mut g.layers[layer];
        // T489: the plots stepping with it take their own datasets
        for (k, it) in std::iter::once((plot, item)).chain(others) {
            if let Some(p) = l.plots.get_mut(k) {
                p.x = it.x;
                p.y = it.y;
                p.y_error = it.y_error;
            }
        }
        for a in [&mut l.x_axis, &mut l.y_axis] {
            a.min = None;
            a.max = None;
        }
        Ok(())
    }

    /// Removes graph `graph`'s browser; the plot keeps the dataset it shows. False when it had none.
    pub fn clear_graph_browser(&mut self, graph: WindowId) -> bool {
        self.graph_mut(graph).is_some_and(|g| g.browser.take().is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::ColumnData;
    use crate::template::Template;

    #[test]
    fn a_browser_steps_through_the_y_columns_of_the_sheet() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let y1 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let err = p.add_column(b, 0, Designation::YError, ColumnData::numeric(vec![0.1, 0.1])).unwrap();
        let y2 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0])).unwrap();
        let _text = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["a".into(), "b".into()])).unwrap();
        let y3 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0, 6.0])).unwrap();
        let g = p.plot_columns(Template::Line, &[y2]).unwrap();
        p.graph_mut(g).unwrap().layers[0].y_axis.max = Some(30.0);
        assert_eq!(p.set_graph_browser(g, 0, 0, BrowseBy::Columns).unwrap(), 3, "the text column is no dataset");
        let br = p.graph(g).unwrap().browser.clone().unwrap();
        assert_eq!(br.items.iter().map(|i| i.y).collect::<Vec<_>>(), [y1, y2, y3]);
        assert_eq!(br.current, 1);
        assert_eq!(br.items[0].y_error, Some(err));
        p.browse_graph(g, 0).unwrap();
        let graph = p.graph(g).unwrap();
        let plot = &graph.layers[0].plots[0];
        assert_eq!((plot.x, plot.y, plot.y_error), (Some(x), y1, Some(err)));
        assert_eq!(graph.layers[0].y_axis.max, None, "rescaled to the dataset");
        assert!(graph.browser.as_ref().unwrap().caption(&p).ends_with("(1 of 3)"));
        assert!(p.browse_graph(g, 3).is_err());
        // It saves with the project.
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.graph(g).unwrap().browser.as_ref().unwrap().current, 0);
        assert!(p.clear_graph_browser(g));
        assert_eq!(p.graph(g).unwrap().layers[0].plots[0].y, y1, "the plot keeps the dataset it shows");
        assert!(!p.clear_graph_browser(g));
    }

    #[test]
    fn the_list_follows_the_columns_added_and_removed() {
        // T410: the list is read from the project again, so a column added to the sheet joins it and a removed one
        // leaves it; stepping reads it again too.
        let mut p = Project::new();
        let b = p.add_workbook("");
        let ys: Vec<ColumnId> = (0..3)
            .map(|k| p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![k as f64, 1.0])).unwrap())
            .collect();
        let g = p.plot_columns(Template::Line, &[ys[0]]).unwrap();
        p.set_graph_browser(g, 0, 0, BrowseBy::Columns).unwrap();
        let ids = |items: &[BrowserItem]| items.iter().map(|i| i.y).collect::<Vec<_>>();
        let browser = |p: &Project| p.graph(g).unwrap().browser.clone().unwrap();
        assert_eq!(ids(&browser(&p).live_items(&p, g).0), ys);
        let y4 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![9.0, 9.0])).unwrap();
        assert_eq!(ids(&browser(&p).live_items(&p, g).0), [ys[0], ys[1], ys[2], y4]);
        p.workbook_mut(b).unwrap().sheets[0].columns.retain(|c| c.id != ys[1]);
        let (items, current) = browser(&p).live_items(&p, g);
        assert_eq!(ids(&items), [ys[0], ys[2], y4]);
        assert_eq!(current, 0);
        p.browse_graph(g, 2).unwrap();
        assert_eq!(p.graph(g).unwrap().layers[0].plots[0].y, y4);
        assert_eq!(browser(&p).live_items(&p, g).1, 2);
        assert!(browser(&p).caption(&p).ends_with("(3 of 3)"));
    }

    /// A workbook with one sheet per entry; each column is Y with two numbers and the given short name.
    fn book_of(p: &mut Project, sheets: &[&[&str]]) -> (WindowId, Vec<Vec<ColumnId>>) {
        let b = p.add_workbook("");
        let mut ids = Vec::new();
        for (s, names) in sheets.iter().enumerate() {
            if s > 0 {
                p.workbook_mut(b).unwrap().sheets.push(Worksheet::new(format!("Sheet{}", s + 1)));
            }
            let mut row = Vec::new();
            for name in *names {
                let id = p.add_column(b, s, Designation::Y, ColumnData::numeric(vec![s as f64, 1.0])).unwrap();
                p.column_mut(id).unwrap().short_name = name.to_string();
                row.push(id);
            }
            ids.push(row);
        }
        (b, ids)
    }

    fn live(p: &Project, g: WindowId) -> (Vec<ColumnId>, usize) {
        let (items, current) = p.graph(g).unwrap().browser.as_ref().unwrap().live_items(p, g);
        (items.iter().map(|i| i.y).collect(), current)
    }

    fn shown(p: &Project, g: WindowId) -> Vec<ColumnId> {
        p.graph(g).unwrap().layers[0].plots.iter().map(|pl| pl.y).collect()
    }

    #[test]
    fn a_step_to_a_column_of_another_name_keeps_the_list() {
        // Sheet2 has no B, so its dataset is the one at B's position, C; the list stays the one of B.
        let mut p = Project::new();
        let (b, c) = book_of(&mut p, &[&["A", "B", "C"], &["A", "C", "D"], &["A", "B", "C"]]);
        let g = p.plot_columns(Template::Line, &[c[0][1]]).unwrap();
        p.set_graph_browser(g, 0, 0, BrowseBy::Sheets).unwrap();
        let list = vec![c[0][1], c[1][1], c[2][1]];
        for (to, want) in [(1, c[1][1]), (2, c[2][1]), (1, c[1][1])] {
            p.browse_graph(g, to).unwrap();
            assert_eq!(shown(&p, g), [want]);
            assert_eq!(live(&p, g), (list.clone(), to));
        }
        // The browser remembers B after saving, and when the column it was made on is gone: a new sheet gives its B.
        let mut p: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        p.workbook_mut(b).unwrap().sheets.remove(0);
        p.workbook_mut(b).unwrap().sheets.push(Worksheet::new("New"));
        for name in ["C", "B"] {
            let id = p.add_column(b, 2, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
            p.column_mut(id).unwrap().short_name = name.to_string();
        }
        let new_b = p.workbook(b).unwrap().sheets[2].columns[1].id;
        assert_eq!(live(&p, g), (vec![c[1][1], c[2][1], new_b], 0));
        p.browse_graph(g, 2).unwrap();
        assert_eq!(shown(&p, g), [new_b]);
    }

    #[test]
    fn a_step_to_another_book_keeps_the_list() {
        let mut p = Project::new();
        let (_, one) = book_of(&mut p, &[&["A", "B", "C"]]);
        let (_, two) = book_of(&mut p, &[&["A", "C"]]);
        let g = p.plot_columns(Template::Line, &[one[0][1]]).unwrap();
        p.set_graph_browser(g, 0, 0, BrowseBy::Books).unwrap();
        p.browse_graph(g, 1).unwrap();
        assert_eq!(live(&p, g), (vec![one[0][1], two[0][1]], 1));
        p.browse_graph(g, 0).unwrap();
        assert_eq!(shown(&p, g), [one[0][1]]);
    }

    #[test]
    fn the_browsed_column_stays_in_the_list_when_it_is_no_y_column() {
        let mut p = Project::new();
        let (_, c) = book_of(&mut p, &[&["A", "B", "C"]]);
        let g = p.plot_columns(Template::Line, &[c[0][0]]).unwrap();
        p.column_mut(c[0][0]).unwrap().designation = Designation::Disregard;
        p.set_graph_browser(g, 0, 0, BrowseBy::Columns).unwrap();
        p.browse_graph(g, 2).unwrap();
        assert_eq!(live(&p, g), (c[0].clone(), 2));
    }

    #[test]
    fn a_plot_given_a_column_outside_the_list_gets_that_columns_list() {
        let mut p = Project::new();
        let (_, c) = book_of(&mut p, &[&["A", "B"], &["A", "B"]]);
        let g = p.plot_columns(Template::Line, &[c[0][0]]).unwrap();
        p.set_graph_browser(g, 0, 0, BrowseBy::Sheets).unwrap();
        p.graph_mut(g).unwrap().layers[0].plots[0].y = c[0][1];
        assert_eq!(live(&p, g), (vec![c[0][1], c[1][1]], 0));
    }

    #[test]
    fn plots_stepping_together_never_show_different_sheets() {
        // T489: A and B of Sheet2 step together; then Sheet1's A and Sheet3's B become text, so that the lists are
        // Sheet2, Sheet3 and Sheet1, Sheet2: as long as each other, but of other sheets.
        let text = || ColumnData::text(vec!["a".into()]);
        let mut p = Project::new();
        let (_, c) = book_of(&mut p, &[&["A", "B"], &["A", "B"], &["A", "B"]]);
        let g = p.plot_columns(Template::Line, &[c[1][0], c[1][1]]).unwrap();
        p.set_graph_browser_all(g, 0, 0, BrowseBy::Sheets, true).unwrap();
        p.column_mut(c[0][0]).unwrap().data = text();
        // B still has every sheet A has, so both step, to the same sheet.
        let mut both = p.clone();
        both.browse_graph(g, 1).unwrap();
        assert_eq!(shown(&both, g), [c[2][0], c[2][1]]);
        both.browse_graph(g, 0).unwrap();
        assert_eq!(shown(&both, g), [c[1][0], c[1][1]]);
        // Without a B for Sheet3 that plot is left out, and keeps its data from then on.
        p.column_mut(c[2][1]).unwrap().data = text();
        p.browse_graph(g, 1).unwrap();
        assert!(p.graph(g).unwrap().browser.as_ref().unwrap().others.is_empty());
        p.browse_graph(g, 0).unwrap();
        assert_eq!(shown(&p, g), [c[1][0], c[1][1]]);
    }

    #[test]
    fn a_browser_by_sheet_takes_the_same_column_of_every_sheet() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let mut ys = Vec::new();
        for s in 0..3 {
            if s > 0 {
                p.workbook_mut(b).unwrap().sheets.push(crate::worksheet::Worksheet::new(format!("Sheet{}", s + 1)));
            }
            p.add_column(b, s, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
            ys.push(p.add_column(b, s, Designation::Y, ColumnData::numeric(vec![s as f64, 1.0])).unwrap());
        }
        let g = p.plot_columns(Template::Scatter, &[ys[1]]).unwrap();
        p.set_graph_browser(g, 0, 0, BrowseBy::Sheets).unwrap();
        let br = p.graph(g).unwrap().browser.clone().unwrap();
        assert_eq!(br.items.iter().map(|i| i.y).collect::<Vec<_>>(), ys);
        assert_eq!(br.current, 1);
        assert!(br.caption(&p).starts_with("[Sheet2] "), "{}", br.caption(&p));
        // The list of the bar (T410) names each dataset as the caption does, and nothing past the end.
        assert!(br.item_name(&p, 2).starts_with("[Sheet3] "), "{}", br.item_name(&p, 2));
        assert_eq!(br.item_name(&p, 9), "");
        // Across workbooks (T456): the same column of Sheet1 in another book with the same layout.
        let other = p.add_workbook("");
        p.add_column(other, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let y_other = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![7.0, 8.0])).unwrap();
        let g3 = p.plot_columns(Template::Scatter, &[ys[0]]).unwrap();
        p.set_graph_browser(g3, 0, 0, BrowseBy::Books).unwrap();
        let br = p.graph(g3).unwrap().browser.clone().unwrap();
        assert_eq!(br.items.iter().map(|i| i.y).collect::<Vec<_>>(), [ys[0], y_other]);
        let other_name = p.workbook(other).unwrap().name.clone();
        p.browse_graph(g3, 1).unwrap();
        let br = p.graph(g3).unwrap().browser.clone().unwrap();
        assert!(br.caption(&p).starts_with(&format!("[{other_name}] ")), "{}", br.caption(&p));
        // A lone column is nothing to browse.
        let other = p.add_workbook("");
        let lone = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        let g2 = p.plot_columns(Template::Line, &[lone]).unwrap();
        assert!(p.set_graph_browser(g2, 0, 0, BrowseBy::Columns).is_err());
    }

    #[test]
    fn all_plots_of_a_layer_step_through_the_sheets_together() {
        // T489: three sheets with X, A and B; a graph of A and B of Sheet1 browses by sheet with both plots
        let mut p = Project::new();
        let b = p.add_workbook("");
        let (mut a_cols, mut b_cols) = (Vec::new(), Vec::new());
        for s in 0..3 {
            if s > 0 {
                p.workbook_mut(b).unwrap().sheets.push(crate::worksheet::Worksheet::new(format!("Sheet{}", s + 1)));
            }
            p.add_column(b, s, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
            a_cols.push(p.add_column(b, s, Designation::Y, ColumnData::numeric(vec![s as f64, 1.0])).unwrap());
            b_cols.push(p.add_column(b, s, Designation::Y, ColumnData::numeric(vec![1.0, s as f64])).unwrap());
        }
        let g = p.plot_columns(Template::Line, &[a_cols[0], b_cols[0]]).unwrap();
        assert_eq!(p.set_graph_browser_all(g, 0, 0, BrowseBy::Sheets, true).unwrap(), 3);
        let br = p.graph(g).unwrap().browser.clone().unwrap();
        assert_eq!((br.others.len(), br.others[0].plot), (1, 1));
        p.browse_graph(g, 2).unwrap();
        let ys: Vec<ColumnId> = p.graph(g).unwrap().layers[0].plots.iter().map(|pl| pl.y).collect();
        assert_eq!(ys, [a_cols[2], b_cols[2]], "both plots show Sheet3");
        // by columns there are no plots stepping together; without `all`, one plot steps alone
        p.set_graph_browser_all(g, 0, 0, BrowseBy::Columns, true).unwrap();
        assert!(p.graph(g).unwrap().browser.as_ref().unwrap().others.is_empty());
        p.set_graph_browser(g, 0, 0, BrowseBy::Sheets).unwrap();
        assert!(p.graph(g).unwrap().browser.as_ref().unwrap().others.is_empty());
        // it saves with the project
        p.set_graph_browser_all(g, 0, 0, BrowseBy::Sheets, true).unwrap();
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.graph(g).unwrap().browser, p.graph(g).unwrap().browser);
    }
}
