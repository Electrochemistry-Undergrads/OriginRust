//! Graph > Add Function Graph... (T119). Built from Origin's documented behaviour, **not measured**
//! (Origin's COM automation was unregistered on the test machine on 2026-11-16; `docs/spec/graphing.md`,
//! "Add Function Graph"): the curve of y = f(x), written in Argos's expression language with the
//! variable `x`, at evenly spaced points over an X range, drawn as a line in a layer of the graph.
//!
//! Origin keeps such a curve as a function dataset; Argos writes its points to a new worksheet (`FuncN`,
//! columns x and y, the y column's long name the function) so that the curve is an ordinary plot.

use crate::column::{ColumnData, Designation};
use crate::graph::PlotKind;
use crate::ids::WindowId;
use crate::project::{Project, ProjectError};

/// The points of y = `expr` at `points` evenly spaced X values from `from` to `to`; a point where the
/// function has no value is NaN.
pub fn sample(expr: &str, from: f64, to: f64, points: usize) -> Result<(Vec<f64>, Vec<f64>), ProjectError> {
    let xs = spaced(from, to, points, "an X range")?;
    let ys = evaluate(expr, "x", &xs, "")?;
    Ok((xs, ys))
}

/// The parametric curve x = `x_expr`(t), y = `y_expr`(t) at `points` evenly spaced values of t from `from` to
/// `to` (T213). Returns t, x and y. A formula that is wrong says which one it is: "x(t): " or "y(t): ".
pub fn sample_parametric(
    x_expr: &str,
    y_expr: &str,
    from: f64,
    to: f64,
    points: usize,
) -> Result<(Vec<f64>, Vec<f64>, Vec<f64>), ProjectError> {
    let t = spaced(from, to, points, "a range of t")?;
    let xs = evaluate(x_expr, "t", &t, "x(t): ")?;
    let ys = evaluate(y_expr, "t", &t, "y(t): ")?;
    Ok((t, xs, ys))
}

/// `points` values from `from` to `to`, evenly spaced; the range must have some width.
fn spaced(from: f64, to: f64, points: usize, range: &str) -> Result<Vec<f64>, ProjectError> {
    if points < 2 || !from.is_finite() || !to.is_finite() || from == to {
        return Err(ProjectError::FunctionGraph(format!("give two or more points over {range} of some width")));
    }
    Ok((0..points).map(|k| from + (to - from) * k as f64 / (points - 1) as f64).collect())
}

/// The value of `expr` with the variable `var` at each of `at`; `prefix` starts each error message.
fn evaluate(expr: &str, var: &str, at: &[f64], prefix: &str) -> Result<Vec<f64>, ProjectError> {
    let f = argos_expr::Expr::parse(expr).map_err(|e| ProjectError::FunctionGraph(format!("{prefix}{e}")))?;
    at.iter()
        .map(|&v| {
            let host = argos_expr::SimpleHost::new().var(var, v);
            f.eval(&host).map_err(|e| ProjectError::FunctionGraph(format!("{prefix}{e}")))
        })
        .collect()
}

impl Project {
    /// Adds the curve of y = `expr` from `from` to `to` (`points` points) to layer `layer` of `graph`, its
    /// points in a new worksheet. Returns the worksheet's workbook.
    pub fn add_function_graph(
        &mut self,
        graph: WindowId,
        layer: usize,
        expr: &str,
        (from, to): (f64, f64),
        points: usize,
    ) -> Result<WindowId, ProjectError> {
        let layers = self.graph(graph).ok_or(ProjectError::NoSuchWindow(graph))?.layers.len();
        if layer >= layers {
            return Err(ProjectError::NoSuchLayer(layer));
        }
        let (xs, ys) = sample(expr, from, to, points)?;
        let book = self.add_workbook(&format!("y = {expr}"));
        let name = self.unique_name("Func");
        if let Some(b) = self.workbook_mut(book) {
            b.name = name;
        }
        let x = self.add_column(book, 0, Designation::X, ColumnData::numeric(xs))?;
        let y = self.add_column(book, 0, Designation::Y, ColumnData::numeric(ys))?;
        if let Some(c) = self.column_mut(x) {
            c.long_name = "x".into();
        }
        if let Some(c) = self.column_mut(y) {
            c.long_name = expr.to_string();
        }
        self.add_plot_xy(graph, layer, Some(x), y, None)?;
        if let Some(p) = self.graph_mut(graph).and_then(|g| g.layers[layer].plots.last_mut()) {
            p.kind = PlotKind::Line;
        }
        Ok(book)
    }

    /// Adds the parametric curve x = `x_expr`(t), y = `y_expr`(t) from t = `from` to `to` (`points` points) to
    /// layer `layer` of `graph` (T213). Its worksheet has t first, disregarded, so that the plot takes x from
    /// the second column; the rows keep the order of t. Returns the worksheet's workbook.
    pub fn add_parametric_function(
        &mut self,
        graph: WindowId,
        layer: usize,
        x_expr: &str,
        y_expr: &str,
        (from, to): (f64, f64),
        points: usize,
    ) -> Result<WindowId, ProjectError> {
        let layers = self.graph(graph).ok_or(ProjectError::NoSuchWindow(graph))?.layers.len();
        if layer >= layers {
            return Err(ProjectError::NoSuchLayer(layer));
        }
        let (t, xs, ys) = sample_parametric(x_expr, y_expr, from, to, points)?;
        let book = self.add_workbook(&format!("x = {x_expr}, y = {y_expr}"));
        let name = self.unique_name("Func");
        if let Some(b) = self.workbook_mut(book) {
            b.name = name;
        }
        let t_col = self.add_column(book, 0, Designation::Disregard, ColumnData::numeric(t))?;
        let x = self.add_column(book, 0, Designation::X, ColumnData::numeric(xs))?;
        let y = self.add_column(book, 0, Designation::Y, ColumnData::numeric(ys))?;
        for (id, long) in [(t_col, "t"), (x, x_expr), (y, y_expr)] {
            if let Some(c) = self.column_mut(id) {
                c.long_name = long.to_string();
            }
        }
        self.add_plot_xy(graph, layer, Some(x), y, None)?;
        if let Some(p) = self.graph_mut(graph).and_then(|g| g.layers[layer].plots.last_mut()) {
            p.kind = PlotKind::Line;
        }
        Ok(book)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::Template;

    #[test]
    fn the_function_is_sampled_into_a_worksheet_and_plotted_as_a_line() {
        let (xs, ys) = sample("x^2 + 1", 0.0, 2.0, 5).unwrap();
        assert_eq!(xs, [0.0, 0.5, 1.0, 1.5, 2.0]);
        assert_eq!(ys, [1.0, 1.25, 2.0, 3.25, 5.0]);
        assert!(sample("x +", 0.0, 1.0, 10).is_err(), "a syntax error is reported");
        assert!(sample("x", 1.0, 1.0, 10).is_err());
        let mut p = Project::new();
        let g = p.add_graph(Template::Scatter);
        let book = p.add_function_graph(g, 0, "sin(x)", (0.0, 10.0), 100).unwrap();
        let wb = p.workbook(book).unwrap();
        assert_eq!((wb.name.as_str(), wb.long_name.as_str()), ("Func1", "y = sin(x)"));
        let plot = &p.graph(g).unwrap().layers[0].plots[0];
        assert_eq!(plot.kind, PlotKind::Line);
        assert_eq!(p.numeric(plot.y).unwrap().len(), 100);
        assert!(p.add_function_graph(g, 3, "x", (0.0, 1.0), 10).is_err());
    }

    #[test]
    fn a_parametric_curve_is_sampled_in_t_and_plotted_from_its_x_and_y_columns() {
        use std::f64::consts::PI;
        let (t, x, y) = sample_parametric("cos(t)", "sin(t)", 0.0, 2.0 * PI, 5).unwrap();
        assert_eq!(t.len(), 5);
        let quarter = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (1.0, 0.0)];
        for (k, (ex, ey)) in quarter.iter().enumerate() {
            assert!((x[k] - ex).abs() < 1e-12 && (y[k] - ey).abs() < 1e-12, "row {k}: ({}, {})", x[k], y[k]);
        }
        // x is not in order: the rows stay as calculated.
        let (_, x, y) = sample_parametric("t^2", "t", -1.0, 1.0, 3).unwrap();
        assert_eq!((x, y), (vec![1.0, 0.0, 1.0], vec![-1.0, 0.0, 1.0]));
        let wrong = sample_parametric("t +", "t", 0.0, 1.0, 10).unwrap_err().to_string();
        assert!(wrong.contains("x(t)"), "{wrong}");
        let wrong = sample_parametric("t", "u", 0.0, 1.0, 10).unwrap_err().to_string();
        assert!(wrong.contains("y(t)"), "{wrong}");
        let empty = sample_parametric("t", "t", 1.0, 1.0, 10).unwrap_err().to_string();
        assert!(empty.contains("a range of t"), "{empty}");
        assert!(sample_parametric("t", "t", 0.0, 1.0, 1).is_err(), "one sample is refused");
        // A point with no value is NaN in its column, and the row stays.
        let (_, x, _) = sample_parametric("sqrt(t)", "t", -1.0, 1.0, 3).unwrap();
        assert!(x[0].is_nan() && x[2] == 1.0);
    }

    #[test]
    fn a_parametric_function_graph_is_one_line_plot_of_t_disregarded() {
        let mut p = Project::new();
        let g = p.add_graph(Template::Scatter);
        let book = p.add_parametric_function(g, 0, "cos(t)", "sin(t)", (0.0, 6.0), 100).unwrap();
        let wb = p.workbook(book).unwrap();
        assert_eq!((wb.name.as_str(), wb.long_name.as_str()), ("Func1", "x = cos(t), y = sin(t)"));
        let plot = &p.graph(g).unwrap().layers[0].plots[0];
        assert_eq!(plot.kind, PlotKind::Line);
        let (x, y) = (p.numeric(plot.x.unwrap()).unwrap(), p.numeric(plot.y).unwrap());
        assert_eq!(x.len(), 100);
        assert!(x.iter().zip(y).all(|(a, b)| (a * a + b * b - 1.0).abs() < 1e-12));
        let columns = &p.workbook(book).unwrap().sheets[0].columns;
        assert_eq!(columns.len(), 3);
        let t_col = p.column(columns[0].id).unwrap();
        assert_eq!((t_col.designation, t_col.long_name.as_str()), (Designation::Disregard, "t"));
        assert_eq!(plot.x, Some(columns[1].id), "the plot's X is the second column, not t");
        assert!(p.add_parametric_function(g, 3, "t", "t", (0.0, 1.0), 10).is_err());
        assert_eq!(p.workbooks().count(), 1, "a refused call leaves no book behind");
    }
}
