//! Plot > Graph Maker (T640; Origin 2023's Graph Maker, first slice, Argos's own layout): a graph made by putting
//! columns of a sheet into slots instead of selecting them first. X (one column, else each Y's own X), Y (one or
//! more), Color (a numeric column whose values colour the points through the colour map) and Size (a numeric column
//! whose values size the points) with a plot type. The graph is the plot type's graph of the Y columns
//! ([`Project::plot_columns`]), its plots then taking the chosen X, colour and size columns.
//!
//! **Group** (T641): with a group column the rows are split by its categories (its cells as text, in order of first
//! appearance; rows with an empty group cell are left out) into a new sheet of the book, `GraphMaker1` ..: for each
//! category and Y column an X column (the chosen X, else the Y's own X, else none), the Y column named
//! `Y: category`, and the Color and Size columns of those rows (designation Disregard). One plot per Y and category;
//! the source data is not changed.
//!
//! **Panel** (T642): with a panel column the split goes by panel category too (and by group within it), and the graph
//! has one panel per panel category that has rows ([`Project::plot_panels`] in a near-square grid,
//! [`crate::panels::PanelLayout::grid`]); without a group the legend names the panel category.

use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::template::Template;

/// The plot types the Graph Maker offers, with their names (T645 added the last six).
pub const KINDS: [(Template, &str); 10] = [
    (Template::Scatter, "Scatter"),
    (Template::Line, "Line"),
    (Template::LineSymbol, "Line + Symbol"),
    (Template::Column, "Column"),
    (Template::Area, "Area"),
    (Template::Bar, "Bar"),
    (Template::StackedColumn, "Stacked Column"),
    (Template::Histogram, "Histogram"),
    (Template::BoxChart, "Box Chart"),
    (Template::Violin, "Violin"),
];

/// Whether a plot type draws Y against an X column (T645): histograms, box charts and violins draw the Y values'
/// distribution, so the X slot is not applied to them.
pub fn uses_x(kind: Template) -> bool {
    !matches!(kind, Template::Histogram | Template::BoxChart | Template::Violin)
}

/// What the Graph Maker's slots hold.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphMakerSpec {
    pub kind: Template,
    pub x: Option<ColumnId>,
    pub ys: Vec<ColumnId>,
    pub color: Option<ColumnId>,
    pub size: Option<ColumnId>,
    /// T641: one plot per category of this column.
    pub group: Option<ColumnId>,
    /// T642: one panel per category of this column.
    pub panel: Option<ColumnId>,
}

impl Project {
    /// The Graph Maker's graph (T640): `spec.kind`'s graph of the Y columns, every plot taking the X, colour and
    /// size columns given. Colour and size need numbers.
    pub fn graph_maker(&mut self, spec: &GraphMakerSpec) -> Result<WindowId, ProjectError> {
        if spec.ys.is_empty() {
            return Err(ProjectError::GraphMaker("put at least one column into Y"));
        }
        for (slot, what) in
            [(spec.color, "the Color column needs numbers"), (spec.size, "the Size column needs numbers")]
        {
            if let Some(c) = slot {
                self.column(c).ok_or(ProjectError::NoSuchColumn(c))?;
                if self.numeric(c).is_none() {
                    return Err(ProjectError::GraphMaker(what));
                }
            }
        }
        if let Some(x) = spec.x {
            self.column(x).ok_or(ProjectError::NoSuchColumn(x))?;
        }
        if spec.group.is_some() || spec.panel.is_some() {
            return self.graph_maker_split(spec);
        }
        let graph = self.plot_columns(spec.kind, &spec.ys)?;
        if let Some(layer) = self.graph_mut(graph).and_then(|g| g.layers.first_mut()) {
            for plot in &mut layer.plots {
                if spec.x.is_some() && uses_x(spec.kind) {
                    plot.x = spec.x;
                }
                plot.color_from = spec.color;
                plot.size_from = spec.size;
            }
        }
        Ok(graph)
    }
}

/// The split columns of one category and Y column (T641).
struct Piece {
    x: Option<(crate::ColumnData, String)>,
    y: (crate::ColumnData, String),
    color: Option<crate::ColumnData>,
    size: Option<crate::ColumnData>,
}

/// The rows `rs` of column `c`: text for a text column, numbers otherwise.
fn take(p: &Project, c: ColumnId, rs: &[usize]) -> crate::ColumnData {
    use crate::ColumnData;
    match p.column(c).map(|c| &c.data) {
        Some(ColumnData::Text(v)) => {
            ColumnData::text(rs.iter().map(|&r| v.get(r).cloned().unwrap_or_default()).collect())
        }
        _ => {
            let v = p.numeric(c).unwrap_or_default();
            ColumnData::numeric(rs.iter().map(|&r| v.get(r).copied().unwrap_or(f64::NAN)).collect())
        }
    }
}

/// A column's long name, else its short name.
fn label(p: &Project, c: ColumnId) -> String {
    p.column(c)
        .map(|c| if c.long_name.is_empty() { c.short_name.clone() } else { c.long_name.clone() })
        .unwrap_or_default()
}

impl Project {
    /// The Graph Maker split by Group and/or Panel categories (T641, T642): the split sheet, one plot per Y and group
    /// category, and with a Panel column one panel per panel category in a grid.
    fn graph_maker_split(&mut self, spec: &GraphMakerSpec) -> Result<WindowId, ProjectError> {
        use crate::Designation;
        let book = self.locate(spec.ys[0]).ok_or(ProjectError::NoSuchColumn(spec.ys[0]))?.0.id;
        // Each Y's X: the chosen one, else its own (the X column to its left).
        let xs: Vec<Option<ColumnId>> = spec
            .ys
            .iter()
            .map(|&y| {
                // T645: the distribution kinds take no X column.
                if !uses_x(spec.kind) {
                    return None;
                }
                spec.x.or_else(|| {
                    let (_, s, _) = self.locate(y)?;
                    let i = s.columns.iter().position(|c| c.id == y)?;
                    s.x_for(i).map(|c| c.id)
                })
            })
            .collect();
        let rows = spec.ys.iter().filter_map(|y| self.column(*y)).map(|c| c.len()).max().unwrap_or(0);
        // The categories of a column (first appearance) and each row's category; `None` for no column (one level
        // of every row).
        let levels_of = |p: &Project, c: Option<ColumnId>| -> Result<(Vec<String>, Vec<Option<usize>>), ProjectError> {
            let Some(c) = c else { return Ok((vec![String::new()], vec![Some(0); rows])) };
            let col = p.column(c).ok_or(ProjectError::NoSuchColumn(c))?;
            let mut names: Vec<String> = Vec::new();
            let mut of_row = Vec::with_capacity(rows);
            for r in 0..rows.max(col.len()) {
                of_row.push(crate::indexed::level_text(col, r).map(|l| match names.iter().position(|n| *n == l) {
                    Some(k) => k,
                    None => {
                        names.push(l);
                        names.len() - 1
                    }
                }));
            }
            Ok((names, of_row))
        };
        let (panels, panel_of) = levels_of(self, spec.panel)?;
        let (groups, group_of) = levels_of(self, spec.group)?;
        if (spec.panel.is_some() && panels.is_empty()) || (spec.group.is_some() && groups.is_empty()) {
            return Err(ProjectError::GraphMaker("the Group or Panel column has no categories"));
        }
        // One piece per panel, group and Y that has rows.
        let mut pieces: Vec<(usize, Piece)> = Vec::new();
        for (pi, panel) in panels.iter().enumerate() {
            for (gi, group) in groups.iter().enumerate() {
                let rs: Vec<usize> = (0..rows)
                    .filter(|&r| {
                        panel_of.get(r).copied().flatten() == Some(pi) && group_of.get(r).copied().flatten() == Some(gi)
                    })
                    .collect();
                if rs.is_empty() {
                    continue;
                }
                // The legend names the group category, else (panels only) the panel category.
                let tag = if spec.group.is_some() { group } else { panel };
                for (&y, x) in spec.ys.iter().zip(&xs) {
                    pieces.push((
                        pi,
                        Piece {
                            x: x.map(|x| (take(self, x, &rs), label(self, x))),
                            y: (take(self, y, &rs), format!("{}: {tag}", label(self, y))),
                            color: spec.color.map(|c| take(self, c, &rs)),
                            size: spec.size.map(|c| take(self, c, &rs)),
                        },
                    ));
                }
            }
        }
        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let name = crate::analysis::free_sheet_name(&b.sheets, "GraphMaker");
        b.sheets.push(crate::worksheet::Worksheet::new(&name));
        let sheet = b.sheets.len() - 1;
        let mut new_ys: Vec<(usize, ColumnId)> = Vec::new();
        let mut extras = Vec::new();
        for (panel, piece) in pieces {
            if let Some((data, long)) = piece.x {
                let id = self.add_column(book, sheet, Designation::X, data)?;
                if let Some(c) = self.column_mut(id) {
                    c.long_name = long;
                }
            }
            let (data, long) = piece.y;
            let y = self.add_column(book, sheet, Designation::Y, data)?;
            if let Some(c) = self.column_mut(y) {
                c.long_name = long;
            }
            let mut extra = [None, None];
            for (k, (d, long)) in [(piece.color, "Color"), (piece.size, "Size")].into_iter().enumerate() {
                if let Some(d) = d {
                    let id = self.add_column(book, sheet, Designation::Disregard, d)?;
                    if let Some(c) = self.column_mut(id) {
                        c.long_name = long.to_string();
                    }
                    extra[k] = Some(id);
                }
            }
            new_ys.push((panel, y));
            extras.push(extra);
        }
        let graph = if spec.panel.is_some() {
            // T642: one panel per panel category that has rows, in a near-square grid.
            let mut per_panel: Vec<Vec<ColumnId>> = vec![Vec::new(); panels.len()];
            for (pi, y) in &new_ys {
                per_panel[*pi].push(*y);
            }
            per_panel.retain(|g| !g.is_empty());
            let n = per_panel.len();
            let cols = (n as f64).sqrt().ceil().max(1.0) as usize;
            let grid_rows = n.div_ceil(cols);
            let frame = spec.kind.new_graph(WindowId(0), "").layers[0].frame;
            let layout = crate::panels::PanelLayout::grid(grid_rows, cols, &frame);
            self.plot_panels(spec.kind, &per_panel, &layout)?
        } else {
            let ys: Vec<ColumnId> = new_ys.iter().map(|(_, y)| *y).collect();
            self.plot_columns(spec.kind, &ys)?
        };
        if let Some(g) = self.graph_mut(graph) {
            for plot in g.layers.iter_mut().flat_map(|l| &mut l.plots) {
                if let Some(k) = new_ys.iter().position(|(_, y)| *y == plot.y) {
                    plot.color_from = extras[k][0];
                    plot.size_from = extras[k][1];
                }
            }
        }
        Ok(graph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColumnData, Designation};

    #[test]
    fn the_slots_make_the_graph() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let t = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let y1 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![4.0, 5.0, 6.0])).unwrap();
        let y2 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![7.0, 8.0, 9.0])).unwrap();
        let z = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.1, 0.5, 0.9])).unwrap();
        let names = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["a".into(); 3])).unwrap();
        // Column t (a Y column) as X; two Y columns coloured by z.
        let spec = GraphMakerSpec {
            kind: Template::Scatter,
            x: Some(t),
            ys: vec![y1, y2],
            color: Some(z),
            size: None,
            group: None,
            panel: None,
        };
        let g = p.graph_maker(&spec).unwrap();
        let plots = &p.graph(g).unwrap().layers[0].plots;
        assert_eq!(plots.len(), 2);
        assert!(plots.iter().all(|pl| pl.x == Some(t) && pl.color_from == Some(z) && pl.size_from.is_none()));
        assert_eq!((plots[0].y, plots[1].y), (y1, y2));
        // No Y, or text as colour, is refused.
        let none = GraphMakerSpec { ys: vec![], ..spec.clone() };
        assert!(p.graph_maker(&none).is_err());
        let text = GraphMakerSpec { color: Some(names), ..spec };
        assert_eq!(p.graph_maker(&text), Err(ProjectError::GraphMaker("the Color column needs numbers")));
    }

    #[test]
    fn a_group_column_splits_the_rows_into_one_plot_per_category() {
        // T641: X t, Y v, group g with categories b, a (first appearance), and an empty group cell left out.
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
        let v = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0, 30.0, 40.0, 50.0])).unwrap();
        let cats: Vec<String> = ["b", "a", "b", "", "a"].iter().map(|s| s.to_string()).collect();
        let g = p.add_column(book, 0, Designation::Y, ColumnData::text(cats)).unwrap();
        let spec = GraphMakerSpec {
            kind: Template::Scatter,
            x: None,
            ys: vec![v],
            color: None,
            size: None,
            group: Some(g),
            panel: None,
        };
        let graph = p.graph_maker(&spec).unwrap();
        let plots = p.graph(graph).unwrap().layers[0].plots.clone();
        assert_eq!(plots.len(), 2);
        let wb = p.workbook(book).unwrap();
        assert_eq!(wb.sheets.len(), 2, "a new sheet holds the split rows");
        assert!(wb.sheets[1].name.starts_with("GraphMaker"), "{}", wb.sheets[1].name);
        let ys: Vec<String> = plots.iter().map(|pl| p.column(pl.y).unwrap().long_name.clone()).collect();
        assert_eq!(ys, ["B: b", "B: a"]);
        assert_eq!(p.numeric(plots[0].y).unwrap(), [10.0, 30.0]);
        assert_eq!(p.numeric(plots[0].x.unwrap()).unwrap(), [1.0, 3.0], "its own X, split the same way");
        assert_eq!(p.numeric(plots[1].y).unwrap(), [20.0, 50.0]);
        // The source data is unchanged.
        assert_eq!(p.numeric(v).unwrap(), [10.0, 20.0, 30.0, 40.0, 50.0]);
    }

    #[test]
    fn distribution_kinds_take_no_x_and_split_by_group() {
        // T645: a box chart grouped by g: one box per category, no X column in the split sheet.
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let v = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![5.0, 6.0, 7.0, 8.0])).unwrap();
        let cats: Vec<String> = ["a", "b", "a", "b"].iter().map(|s| s.to_string()).collect();
        let g = p.add_column(book, 0, Designation::Y, ColumnData::text(cats)).unwrap();
        let spec = GraphMakerSpec {
            kind: Template::BoxChart,
            x: None,
            ys: vec![v],
            color: None,
            size: None,
            group: Some(g),
            panel: None,
        };
        let graph = p.graph_maker(&spec).unwrap();
        let plots = &p.graph(graph).unwrap().layers[0].plots;
        assert_eq!(plots.len(), 2, "one box per category");
        assert!(plots.iter().all(|pl| pl.x.is_none()));
        let split = &p.workbook(book).unwrap().sheets[1];
        assert!(split.columns.iter().all(|c| c.designation != Designation::X), "no X columns for a box chart");
        // Every kind of the list makes a graph of two Y columns.
        for (kind, name) in KINDS {
            let spec = GraphMakerSpec { kind, ys: vec![v, v], group: None, ..spec.clone() };
            assert!(p.graph_maker(&spec).is_ok(), "{name}");
        }
        assert!(!uses_x(Template::Histogram) && uses_x(Template::Area));
    }

    #[test]
    fn a_panel_column_makes_one_panel_per_category() {
        // T642: panels by site (north, south), groups by dose (lo, hi) inside them.
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0])).unwrap();
        let v = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0])).unwrap();
        let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
        let site = p
            .add_column(book, 0, Designation::Y, text(&["north", "north", "south", "south", "north", "south"]))
            .unwrap();
        let dose = p.add_column(book, 0, Designation::Y, text(&["lo", "hi", "lo", "hi", "lo", "lo"])).unwrap();
        let spec = GraphMakerSpec {
            kind: Template::Scatter,
            x: None,
            ys: vec![v],
            color: None,
            size: None,
            group: Some(dose),
            panel: Some(site),
        };
        let graph = p.graph_maker(&spec).unwrap();
        let g = p.graph(graph).unwrap();
        let layers: Vec<Vec<String>> = g
            .layers
            .iter()
            .map(|l| l.plots.iter().map(|pl| p.column(pl.y).unwrap().long_name.clone()).collect())
            .collect();
        assert_eq!(layers.len(), 2, "one panel per site");
        assert_eq!(layers[0], ["B: lo", "B: hi"]);
        assert_eq!(layers[1], ["B: lo", "B: hi"]);
        assert_eq!(p.numeric(g.layers[0].plots[0].y).unwrap(), [1.0, 5.0], "north and lo");
        assert_eq!(p.numeric(g.layers[1].plots[0].y).unwrap(), [3.0, 6.0], "south and lo");
        // Panels alone: the legend names the panel category.
        let spec = GraphMakerSpec { group: None, ..spec };
        let graph = p.graph_maker(&spec).unwrap();
        let first = &p.graph(graph).unwrap().layers[0].plots[0];
        assert_eq!(p.column(first.y).unwrap().long_name, "B: north");
    }
}
