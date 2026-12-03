//! Plot > Graph Maker (T640; Origin 2023's Graph Maker, first slice, Sheaf's own layout): a graph made by putting
//! columns of a sheet into slots instead of selecting them first. X (one column, else each Y's own X), Y (one or
//! more), Color (a numeric column whose values colour the points through the colour map) and Size (a numeric column
//! whose values size the points) with a plot type. The graph is the plot type's graph of the Y columns
//! ([`Project::plot_columns`]), its plots then taking the chosen X, colour and size columns.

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
        let spec = GraphMakerSpec { kind: Template::Scatter, x: Some(t), ys: vec![y1, y2], color: Some(z), size: None };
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
}
