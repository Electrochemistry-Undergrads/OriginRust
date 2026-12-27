//! Contour plots of XYZ worksheet columns that are not a complete grid: the triangles they are drawn on
//! (`docs/spec/matrices.md`, section 6, "From XYZ columns").

use crate::graph::{ContourBoundary, Coords, FieldPlot, FieldSource, Layer, RadiusColumn};
use crate::ids::ColumnId;
use crate::matrix::{MatrixError, MatrixSheet};
use crate::matrix_convert::xyz_to_matrix;
use crate::project::Project;
use argos_calc::tricontour::{Outline, Point, TriMesh};
use std::cell::RefCell;
use std::sync::Arc;

/// The plane the points are joined in. The columns of a polar or ternary layer are no X and Y: they are first
/// placed where they stand on the page (Origin's published rule for angle and radius).
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum ContourPlane {
    /// X and Y as they are.
    Flat,
    /// Angle and radius; the angle of a full turn.
    Polar { circle: f64 },
    /// The fractions of A and B in an equilateral triangle.
    Ternary,
}

impl ContourPlane {
    pub fn of(layer: &Layer) -> ContourPlane {
        match &layer.coords {
            Coords::Polar(p) if !p.radar && p.radius == RadiusColumn::Y => {
                ContourPlane::Polar { circle: p.angle_unit.circle() }
            }
            Coords::Ternary(_) => ContourPlane::Ternary,
            _ => ContourPlane::Flat,
        }
    }

    /// The place in the plane of a point given in the units of the layer's axes.
    pub fn place(self, (x, y): Point) -> Point {
        match self {
            ContourPlane::Flat => (x, y),
            ContourPlane::Polar { circle } => {
                let (sin, cos) = (x / circle * std::f64::consts::TAU).sin_cos();
                (y * cos, y * sin)
            }
            ContourPlane::Ternary => (x + y / 2.0, y * 0.75f64.sqrt()),
        }
    }

    /// The point in the units of the layer's axes that stands at a place in the plane.
    pub fn axes(self, (u, v): Point) -> Point {
        match self {
            ContourPlane::Flat => (u, v),
            ContourPlane::Polar { circle } => (v.atan2(u) / std::f64::consts::TAU * circle, u.hypot(v)),
            ContourPlane::Ternary => {
                let b = v / 0.75f64.sqrt();
                (u - b / 2.0, b)
            }
        }
    }
}

/// The triangles of a contour plot of XYZ columns.
#[derive(Clone, Debug, PartialEq)]
pub struct ContourMesh {
    /// Points in the plane, with their triangles.
    pub mesh: Arc<TriMesh>,
    pub plane: ContourPlane,
    /// The custom boundary in the plane, when there is a usable one.
    pub outline: Option<Outline>,
    /// The range of the points in the units of the layer's axes.
    pub x: (f64, f64),
    pub y: (f64, f64),
}

/// The columns as a matrix when they fill a grid of at least two columns and two rows without a gap.
pub fn complete_grid(x: &[f64], y: &[f64], z: &[f64]) -> Option<MatrixSheet> {
    let m = xyz_to_matrix(x, y, z, "").ok()?;
    (m.rows > 1 && m.cols > 1 && m.values().iter().all(|v| v.is_finite())).then_some(m)
}

/// What a contour plot of XYZ columns is drawn from.
#[derive(Clone, Debug, PartialEq)]
pub enum ContourData {
    Grid(Box<MatrixSheet>),
    Mesh(Box<ContourMesh>),
}

impl ContourData {
    /// XYZ columns that fill a grid are drawn like a matrix, unless the plot shows its triangles or has a custom
    /// boundary; everything else is drawn on triangles.
    pub fn read(project: &Project, field: &FieldPlot, plane: ContourPlane) -> Result<ContourData, MatrixError> {
        if let FieldSource::Xyz { x, y, z } = field.source
            && !field.xyz.show_triangles
            && field.xyz.boundary.is_none()
            && let (Some(x), Some(y), Some(z)) = (project.numeric(x), project.numeric(y), project.numeric(z))
            && let Some(grid) = complete_grid(x, y, z)
        {
            return Ok(ContourData::Grid(Box::new(grid)));
        }
        Ok(ContourData::Mesh(Box::new(ContourMesh::read(project, field, plane)?)))
    }
}

/// Compositions as fractions of their sum, of A and of B; NaN where the sum is not above zero.
fn fractions(a: &[f64], b: &[f64], c: &[f64]) -> (Vec<f64>, Vec<f64>) {
    a.iter()
        .zip(b)
        .zip(c)
        .map(|((a, b), c)| {
            let sum = a + b + c;
            if sum.is_finite() && sum > 0.0 { (a / sum, b / sum) } else { (f64::NAN, f64::NAN) }
        })
        .unzip()
}

impl ContourMesh {
    /// Triangulates the columns of an XYZ or ternary contour in `plane`.
    pub fn read(project: &Project, field: &FieldPlot, plane: ContourPlane) -> Result<ContourMesh, MatrixError> {
        let column = |id: ColumnId| {
            project.numeric(id).ok_or_else(|| MatrixError::Invalid("a column of the contour plot is missing".into()))
        };
        let (xs, ys, zs);
        let (x, y, z): (&[f64], &[f64], &[f64]) = match &field.source {
            FieldSource::Xyz { x, y, z } => (column(*x)?, column(*y)?, column(*z)?),
            FieldSource::Ternary { a, b, c, z } => {
                (xs, ys) = fractions(column(*a)?, column(*b)?, column(*c)?);
                zs = column(*z)?;
                (&xs, &ys, zs)
            }
            _ => return Err(MatrixError::Invalid("the contour plot does not show XYZ columns".into())),
        };
        let n = x.len().min(y.len()).min(z.len());
        let (mut x_range, mut y_range) = ((f64::INFINITY, f64::NEG_INFINITY), (f64::INFINITY, f64::NEG_INFINITY));
        let (mut u, mut v) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for i in 0..n {
            if x[i].is_finite() && y[i].is_finite() && z[i].is_finite() {
                x_range = (x_range.0.min(x[i]), x_range.1.max(x[i]));
                y_range = (y_range.0.min(y[i]), y_range.1.max(y[i]));
            }
            let p = plane.place((x[i], y[i]));
            u.push(p.0);
            v.push(p.1);
        }
        let mesh = triangulate(u, v, &z[..n])?;
        let ternary = matches!(field.source, FieldSource::Ternary { .. });
        let outline = field.xyz.boundary.and_then(|b| outline(project, b, plane, ternary));
        Ok(ContourMesh { mesh, plane, outline, x: x_range, y: y_range })
    }

    /// Reads the surface at `cols` x `rows` evenly spaced places over the range of the points, row by row; missing
    /// outside the triangles and outside the custom boundary. 0 takes a number from the number of points.
    pub fn sample(&self, cols: usize, rows: usize) -> (usize, usize, Vec<f64>) {
        let auto = ((4.0 * (self.mesh.points.len() as f64).sqrt()).round() as usize).clamp(50, 250);
        let (cols, rows) = (if cols == 0 { auto } else { cols }, if rows == 0 { auto } else { rows });
        let reader = self.mesh.reader();
        let value = |r: usize, c: usize| {
            let at = (
                crate::matrix::spaced(self.x.0, self.x.1, c, cols),
                crate::matrix::spaced(self.y.0, self.y.1, r, rows),
            );
            let p = self.plane.place(at);
            let inside = self.outline.as_ref().is_none_or(|o| o.contains(p));
            if inside { reader.at(p).unwrap_or(f64::NAN) } else { f64::NAN }
        };
        (cols, rows, (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))).map(|(r, c)| value(r, c)).collect())
    }
}

/// The points of the last triangulations and their triangles, the newest last.
type Recent = Vec<([Vec<f64>; 3], Arc<TriMesh>)>;

/// How many triangulations are kept.
const KEPT: usize = 4;

thread_local! {
    static RECENT: RefCell<Recent> = const { RefCell::new(Vec::new()) };
}

/// Triangulates the points, or finds their triangles among the last ones made: a picture asks several times, and an open
/// Plot Details window with every frame.
fn triangulate(u: Vec<f64>, v: Vec<f64>, z: &[f64]) -> Result<Arc<TriMesh>, MatrixError> {
    let same = |a: &[f64], b: &[f64]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits());
    let found = RECENT.with_borrow(|r| {
        r.iter().find(|([a, b, c], _)| same(a, &u) && same(b, &v) && same(c, z)).map(|(_, m)| Arc::clone(m))
    });
    if let Some(mesh) = found {
        return Ok(mesh);
    }
    let mesh = Arc::new(TriMesh::new(&u, &v, z).map_err(|e| MatrixError::Invalid(e.to_string()))?);
    RECENT.with_borrow_mut(|r| {
        if r.len() == KEPT {
            r.remove(0);
        }
        r.push(([u, v, z.to_vec()], Arc::clone(&mesh)));
    });
    Ok(mesh)
}

/// The custom boundary in the plane; `None` (the boundary of the data) while a column is not chosen or is missing,
/// or when it holds no outline.
fn outline(project: &Project, b: ContourBoundary, plane: ContourPlane, ternary: bool) -> Option<Outline> {
    let (x, y) = (project.numeric(b.x?)?, project.numeric(b.y?)?);
    let (xs, ys) = if ternary { fractions(x, y, project.numeric(b.z?)?) } else { (x.to_vec(), y.to_vec()) };
    let (u, v): (Vec<f64>, Vec<f64>) = xs.into_iter().zip(ys).map(|p| plane.place(p)).unzip();
    Outline::new(&u, &v)
}

/// Whether the columns of a custom boundary are chosen and hold an outline (three different points or more).
pub fn is_outline(project: &Project, b: ContourBoundary, ternary: bool) -> bool {
    outline(project, b, ContourPlane::Flat, ternary).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_leads_back_to_its_point() {
        for plane in [ContourPlane::Flat, ContourPlane::Polar { circle: 360.0 }, ContourPlane::Ternary] {
            for p in [(0.25, 0.5), (0.0, 1.0), (0.7, 0.1)] {
                let q = plane.axes(plane.place(p));
                assert!((p.0 - q.0).abs() < 1e-13 && (p.1 - q.1).abs() < 1e-13, "{plane:?}: {p:?} {q:?}");
            }
        }
        // The corners A, B and C of a ternary layer are equally far apart.
        let [a, b, c] = [(1.0, 0.0), (0.0, 1.0), (0.0, 0.0)].map(|p| ContourPlane::Ternary.place(p));
        for (p, q) in [(a, b), (b, c), (c, a)] {
            assert!(((p.0 - q.0).hypot(p.1 - q.1) - 1.0).abs() < 1e-15);
        }
    }

    #[test]
    fn the_same_points_are_triangulated_once() {
        let (x, y, z) = (vec![0.0, 1.0, 0.0, 2.0], vec![0.0, 0.0, 1.0, 2.0], [1.0, 2.0, 3.0, f64::NAN]);
        let first = triangulate(x.clone(), y.clone(), &z).unwrap();
        assert!(Arc::ptr_eq(&first, &triangulate(x.clone(), y.clone(), &z).unwrap()));
        let other = triangulate(x.clone(), y.clone(), &[1.0, 2.0, 3.0, 4.0]).unwrap();
        assert_eq!((first.points.len(), other.points.len()), (3, 4));
        for k in 0..KEPT {
            triangulate(x.clone(), y.clone(), &[1.0, 2.0, 3.0, 10.0 + k as f64]).unwrap();
        }
        assert!(!Arc::ptr_eq(&first, &triangulate(x, y, &z).unwrap()), "old ones are dropped");
    }

    #[test]
    fn only_a_grid_without_gaps_is_a_grid() {
        let (x, y) = ([0.0, 1.0, 0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0, 2.0, 2.0]);
        let mut z = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        assert_eq!(complete_grid(&x, &y, &z).map(|m| (m.rows, m.cols)), Some((3, 2)));
        assert!(complete_grid(&x[..5], &y[..5], &z[..5]).is_none());
        z[2] = f64::NAN;
        assert!(complete_grid(&x, &y, &z).is_none());
        assert!(complete_grid(&x[..2], &y[..2], &z[..2]).is_none());
    }
}
