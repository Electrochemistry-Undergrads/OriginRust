//! Plot > Statistics > 2D Kernel Density (T116, T289, T782; rules in `docs/spec/graphing.md`, section 38): the
//! bivariate Gaussian density of one Y column against its X column as a contour or image plot, with the points of
//! lowest density on top. The density itself is `argos_calc::kde2d`; the drawing recomputes it from the columns.

use crate::Color;
use crate::graph::{AutoRange, FieldKind, PlotKind, SymbolShape};
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::template::Template;
pub use argos_calc::kde2d::{GRID_2D, Kde2dDensity, Kde2dMethod, Kde2dOptions, MAX_GRID_2D, MIN_GRID_2D};
use serde::{Deserialize, Serialize};

/// How many of the points are drawn on the density (Number of Points to Display of Origin's dialog).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kde2dPoints {
    /// The N points of lowest density.
    Lowest(u32),
    All,
}

impl Default for Kde2dPoints {
    /// Origin's default: no points.
    fn default() -> Self {
        Kde2dPoints::Lowest(0)
    }
}

impl std::str::FromStr for Kde2dPoints {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.trim().eq_ignore_ascii_case("all") {
            return Ok(Kde2dPoints::All);
        }
        s.trim().parse().map(Kde2dPoints::Lowest).map_err(|_| format!("'{s}' is not a number of points or all"))
    }
}

/// The settings of a 2D kernel density plot, those of Origin's `plot_kde2` dialog.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kde2dStyle {
    pub method: Kde2dMethod,
    pub density: Kde2dDensity,
    /// Number of Grid Points in X/Y.
    pub grid: u32,
    /// The Grid Range; `None` is Auto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_max: Option<f64>,
    pub points: Kde2dPoints,
    /// Read the density at the points from the grid instead of summing over every point.
    pub interpolate: bool,
    /// Plot Type: Contour or Image (cells).
    pub kind: FieldKind,
    /// Colour by the 4th root of the density, which brings out its low parts.
    pub fourth_root: bool,
    /// Show the colour scale beside the frame.
    pub scale: bool,
}

impl Default for Kde2dStyle {
    fn default() -> Self {
        Kde2dStyle {
            method: Kde2dMethod::Bivariate,
            density: Kde2dDensity::Exact,
            grid: GRID_2D as u32,
            x_min: None,
            x_max: None,
            y_min: None,
            y_max: None,
            points: Kde2dPoints::default(),
            interpolate: false,
            kind: FieldKind::Contour,
            fourth_root: false,
            scale: true,
        }
    }
}

impl Kde2dStyle {
    /// Sets the plot type with its colouring: a contour plot is coloured by the density (as the scale of Origin's
    /// published picture shows), an image by the density's 4th root (as the help text says).
    pub fn set_kind(&mut self, kind: FieldKind) {
        self.kind = kind;
        self.fourth_root = kind == FieldKind::Cells;
    }

    pub fn options(&self) -> Kde2dOptions {
        Kde2dOptions {
            method: self.method,
            density: self.density,
            grid: self.grid as usize,
            x: (self.x_min, self.x_max),
            y: (self.y_min, self.y_max),
        }
    }
}

impl Project {
    /// The 2D kernel density of `ys[0]` against its X column with Origin's defaults.
    pub fn plot_kde2d(&mut self, ys: &[ColumnId]) -> Result<WindowId, ProjectError> {
        self.plot_kde2d_with(ys, Kde2dStyle::default())
    }

    /// The columns of a 2D kernel density of `ys`: the X column and the one Y column.
    pub fn kde2d_columns(&self, ys: &[ColumnId]) -> Result<(ColumnId, ColumnId), ProjectError> {
        let &[y] = ys else { return Err(ProjectError::Kde2dColumns) };
        let (_, sheet, _) = self.locate(y).ok_or(ProjectError::NoSuchColumn(y))?;
        let x = sheet.column_index(y).and_then(|i| sheet.x_for(i)).ok_or(ProjectError::Kde2dColumns)?;
        Ok((x.id, y))
    }

    /// Whether the columns `x` and `y` (without their masked cells) have a density with the settings of `style`; the error says why not.
    pub fn check_kde2d(&self, x: ColumnId, y: ColumnId, style: &Kde2dStyle) -> Result<(), ProjectError> {
        let numbers =
            |id: ColumnId| self.column(id).and_then(|c| c.numeric_unmasked()).ok_or(ProjectError::Kde2dColumns);
        // The binned estimate has the same refusals and is quick for many points.
        let options = Kde2dOptions { density: Kde2dDensity::Binned, ..style.options() };
        argos_calc::kde2d::density_2d(&numbers(x)?, &numbers(y)?, &options)
            .map(|_| ())
            .map_err(|e| ProjectError::Kde2d(e.to_string()))
    }

    /// The 2D kernel density of `ys[0]` against its X column. Refuses columns that have no density, saying why.
    pub fn plot_kde2d_with(&mut self, ys: &[ColumnId], style: Kde2dStyle) -> Result<WindowId, ProjectError> {
        let (x, y) = self.kde2d_columns(ys)?;
        self.check_kde2d(x, y, &style)?;
        let (book, _, _) = self.locate(y).ok_or(ProjectError::NoSuchColumn(y))?;
        let name = book.title_for_graph();
        let id = self.add_graph(Template::Kde2d);
        self.add_plot_xy(id, 0, Some(x), y, None)?;
        let g = self.graph_mut(id).expect("the graph was just added");
        let layer = &mut g.layers[0];
        // The grid fills the frame.
        layer.x_axis.auto_range = AutoRange::Tight;
        layer.y_axis.auto_range = AutoRange::Tight;
        let plot = &mut layer.plots[0];
        plot.kind = PlotKind::Kde2d;
        plot.decor.kde2d = Some(style);
        // The points: the red dots of Origin's published picture.
        plot.auto_color = false;
        plot.symbol.shape = SymbolShape::Circle;
        plot.symbol.size_pt = 5.0;
        plot.symbol.color = Color::rgb(255, 0, 0);
        plot.symbol.filled = true;
        g.long_name = name;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};

    #[test]
    fn the_density_plot_is_a_contour_without_points() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0, 1.0, 3.0])).unwrap();
        let flat = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0, 2.0, 2.0])).unwrap();
        let text = p.add_column(b, 0, Designation::Y, ColumnData::Text(vec!["a".to_string()].into())).unwrap();
        let g = p.plot_columns(Template::Kde2d, &[y]).unwrap();
        let plots = &p.graph(g).unwrap().layers[0].plots;
        assert_eq!(plots.len(), 1);
        assert_eq!((plots[0].kind, plots[0].x, plots[0].y), (PlotKind::Kde2d, Some(x), y));
        let s = plots[0].decor.kde2d.unwrap();
        assert_eq!(s, Kde2dStyle::default());
        assert_eq!((s.kind, s.points, s.grid, s.fourth_root), (FieldKind::Contour, Kde2dPoints::Lowest(0), 32, false));
        let windows = p.graphs().count();
        assert!(p.plot_columns(Template::Kde2d, &[y, x]).is_err());
        assert!(p.plot_columns(Template::Kde2d, &[text]).is_err());
        let e = p.plot_columns(Template::Kde2d, &[flat]).unwrap_err().to_string();
        assert!(e.contains("Y values that differ"), "{e}");
        let e = p.plot_kde2d_with(&[y], Kde2dStyle { x_min: Some(9.0), ..s }).unwrap_err().to_string();
        assert!(e.contains("minimum"), "{e}");
        assert_eq!(p.graphs().count(), windows, "a refusal leaves no graph behind");
    }

    #[test]
    fn settings_are_saved_and_missing_ones_are_origins_defaults() {
        let mut s = Kde2dStyle { points: Kde2dPoints::All, x_min: Some(-1.5), grid: 64, ..Kde2dStyle::default() };
        s.set_kind(FieldKind::Cells);
        assert!(s.fourth_root);
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Kde2dStyle>(&text).unwrap(), s);
        assert_eq!(serde_json::from_str::<Kde2dStyle>("{}").unwrap(), Kde2dStyle::default());
        assert_eq!("All".parse(), Ok(Kde2dPoints::All));
        assert_eq!("20".parse(), Ok(Kde2dPoints::Lowest(20)));
        assert!("-1".parse::<Kde2dPoints>().is_err());
    }
}
