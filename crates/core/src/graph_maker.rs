//! Plot > Graph Maker (T640; Origin 2023's Graph Maker, first slice, Sheaf's own layout): a graph made by putting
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

use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::template::Template;

/// The plot types the Graph Maker offers, with their names.
pub const KINDS: [(Template, &str); 4] = [
    (Template::Scatter, "Scatter"),
    (Template::Line, "Line"),
    (Template::LineSymbol, "Line + Symbol"),
    (Template::Column, "Column"),
];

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
        if let Some(group) = spec.group {
            return self.graph_maker_grouped(spec, group);
        }
        let graph = self.plot_columns(spec.kind, &spec.ys)?;
        if let Some(layer) = self.graph_mut(graph).and_then(|g| g.layers.first_mut()) {
            for plot in &mut layer.plots {
                if spec.x.is_some() {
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
    /// The grouped Graph Maker (T641): the split sheet and one plot per Y and category.
    fn graph_maker_grouped(&mut self, spec: &GraphMakerSpec, group: ColumnId) -> Result<WindowId, ProjectError> {
        use crate::Designation;
        let gcol = self.column(group).ok_or(ProjectError::NoSuchColumn(group))?.clone();
        let book = self.locate(spec.ys[0]).ok_or(ProjectError::NoSuchColumn(spec.ys[0]))?.0.id;
        // Each Y's X: the chosen one, else its own (the X column to its left).
        let xs: Vec<Option<ColumnId>> = spec
            .ys
            .iter()
            .map(|&y| {
                spec.x.or_else(|| {
                    let (_, s, _) = self.locate(y)?;
                    let i = s.columns.iter().position(|c| c.id == y)?;
                    s.x_for(i).map(|c| c.id)
                })
            })
            .collect();
        let mut levels: Vec<(String, Vec<usize>)> = Vec::new();
        for r in 0..gcol.len() {
            let Some(level) = crate::indexed::level_text(&gcol, r) else { continue };
            match levels.iter_mut().find(|(l, _)| *l == level) {
                Some((_, rs)) => rs.push(r),
                None => levels.push((level, vec![r])),
            }
        }
        if levels.is_empty() {
            return Err(ProjectError::GraphMaker("the Group column has no categories"));
        }
        let mut pieces = Vec::new();
        for (level, rs) in &levels {
            for (&y, x) in spec.ys.iter().zip(&xs) {
                pieces.push(Piece {
                    x: x.map(|x| (take(self, x, rs), label(self, x))),
                    y: (take(self, y, rs), format!("{}: {level}", label(self, y))),
                    color: spec.color.map(|c| take(self, c, rs)),
                    size: spec.size.map(|c| take(self, c, rs)),
                });
            }
        }
        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let name = crate::analysis::free_sheet_name(&b.sheets, "GraphMaker");
        b.sheets.push(crate::worksheet::Worksheet::new(&name));
        let sheet = b.sheets.len() - 1;
        let mut new_ys = Vec::new();
        let mut extras = Vec::new();
        for piece in pieces {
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
            new_ys.push(y);
            extras.push(extra);
        }
        let graph = self.plot_columns(spec.kind, &new_ys)?;
        if let Some(layer) = self.graph_mut(graph).and_then(|g| g.layers.first_mut()) {
            for plot in &mut layer.plots {
                if let Some(k) = new_ys.iter().position(|y| *y == plot.y) {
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
        let spec =
            GraphMakerSpec { kind: Template::Scatter, x: None, ys: vec![v], color: None, size: None, group: Some(g) };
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
}
