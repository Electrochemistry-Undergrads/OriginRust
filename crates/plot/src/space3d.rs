//! 3D XYZ layers (T155, graphing spec "3D Scatter and 3D Trajectory"): the plots read X, Y and the Z
//! column named in `Plot::size_from`, and are drawn as a fixed orthographic view of the XYZ box.
//!
//! The data box is the nice range of each of the three variables, mapped to the cube -1..1. A point
//! of the cube is turned by the layer's azimuth about the vertical Z axis and tilted by its elevation:
//! `u = x cos a - y sin a` across the page, `w = z cos e + (x sin a + y cos a) sin e` up the page. The
//! layer's own X and Y axes are hidden and run over `-SPACE3D_EXTENT..SPACE3D_EXTENT`, so the view always fits.

use crate::LayerGeometry;
use crate::data::PlotData;
use crate::fonts::TextMeasurer;
use crate::scene::{self, Item, Stroke};
use crate::ticks::{self, ResolvedAxis};
use argos_core::graph::{Axis, Camera3d, GridFill, Layer, ScaleKind, Space3dCoords, Surface3d};
use argos_core::{Color, Project};
use std::borrow::Cow;

/// The resolved range, ticks and labels of X, Y and Z.
pub(crate) struct DataBox {
    pub axes: [ResolvedAxis; 3],
}

impl DataBox {
    fn unit(&self, dim: usize, v: f64) -> f64 {
        let a = &self.axes[dim];
        // the axis' own mapping: a reversed or a logarithmic axis moves the point, not the box
        if a.max > a.min { 2.0 * a.to_unit(v) - 1.0 } else { 0.0 }
    }

    /// Where walls and bars stand, in the cube's units: the value zero, also when it lies outside the
    /// box (Origin draws them on to it); an axis without a zero (a log scale) stands them on its lower limit.
    /// With a perspective camera a base on the side of the eye is kept in front of it: its depth stays within
    /// half the eye distance, so its points neither turn negative nor infinite. A base away from the eye stays.
    fn zero(&self, c: &Space3dCoords) -> f64 {
        let u = self.unit(2, 0.0);
        let u = if u.is_finite() { u.clamp(-100.0, 100.0) } else { self.unit(2, self.axes[2].min) };
        match &c.camera {
            Some(camera) if camera.distance.is_some_and(|d| d > 0.0) => {
                let d = camera.distance.unwrap_or(1.0);
                let rows = camera_rows(camera, c.xyy);
                // A base corner's depth is at most `across` plus `along` times its height.
                let (across, along) = (rows[0][2].abs() + rows[1][2].abs(), rows[2][2].abs());
                // the depth grows with `u * rows[2][2]` towards the eye
                let towards_eye = u * rows[2][2] > 0.0;
                if along > 0.0 && towards_eye {
                    let lim = ((d / 2.0 - across) / along).max(1.0);
                    u.signum() * u.abs().min(lim)
                } else {
                    u
                }
            }
            _ => u,
        }
    }
}

/// The end points of a 3D vector plot's arrows in data units (T157); `None` for other plots.
fn vector_ends(
    project: &Project,
    plot: &argos_core::graph::Plot,
    x: &[f64],
    y: &[f64],
    z: &[f64],
) -> Option<Vec<[f64; 3]>> {
    let spec = plot.decor.vector.as_ref().filter(|_| plot.kind == argos_core::graph::PlotKind::VectorXyxy)?;
    let col = |id| project.numeric(id).unwrap_or_default();
    let (a, b, c) = (col(spec.a), col(spec.b), col(spec.c?));
    let at = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(f64::NAN);
    Some(
        (0..x.len().min(y.len()).min(z.len()))
            .map(|r| {
                let d = [at(a, r), at(b, r), at(c, r)];
                if spec.delta { [x[r] + d[0], y[r] + d[1], z[r] + d[2]] } else { d }
            })
            .collect(),
    )
}

/// Row `r`'s X and Y in the cube (NaN when missing).
fn xyz_unit(project: &Project, layer: &Layer, plot: &argos_core::graph::Plot, b: &DataBox, r: usize) -> (f64, f64) {
    match xyz(project, layer, plot) {
        Some((x, y, _)) => (x.get(r).map_or(f64::NAN, |v| b.unit(0, *v)), y.get(r).map_or(f64::NAN, |v| b.unit(1, *v))),
        None => (f64::NAN, f64::NAN),
    }
}

/// Half the width of a 3D ribbon (T161) along the depth axis, in depth steps.
const RIBBON_HALF: f64 = 0.25;

/// The corners of a 3D ternary floor (T173) in the cube's units, as the 2D ternary layer has them:
/// Z = 1 at the front left, X = 1 at the front right, Y = 1 at the back. The triangle is equilateral.
const TERNARY_Z: (f64, f64) = (-1.0, -1.0);
const TERNARY_X: (f64, f64) = (1.0, -1.0);
const TERNARY_Y: (f64, f64) = (0.0, 0.732_050_807_568_877_2);

/// The place on the ternary floor (T173) of the fractions `fx` and `fy` (and `1 - fx - fy`).
fn ternary_floor(fx: f64, fy: f64) -> (f64, f64) {
    let fz = 1.0 - fx - fy;
    (fx * TERNARY_X.0 + fy * TERNARY_Y.0 + fz * TERNARY_Z.0, fx * TERNARY_X.1 + fy * TERNARY_Y.1 + fz * TERNARY_Z.1)
}

/// True for a point of the cube -1..1: points outside a set axis range (T164) are not drawn.
fn inside(p: [f64; 3]) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() <= 1.0 + 1e-9)
}

/// The page position (in data units of the hidden axes) of a point of the cube -1..1.
///
/// With Origin's camera the projected box runs from -1 to 1 up the page and is centred across it, so the
/// layer's hidden X axis spans the frame's width over its height and the Y axis -1 to 1.
pub(crate) fn view(c: &Space3dCoords, p: [f64; 3]) -> (f64, f64) {
    let Some(camera) = &c.camera else {
        let [x, y, z] = p;
        let (sa, ca) = c.azimuth_deg.to_radians().sin_cos();
        let (se, ce) = c.elevation_deg.to_radians().sin_cos();
        return (x * ca - y * sa, z * ce + (x * sa + y * ca) * se);
    };
    let rows = camera_rows(camera, c.xyy);
    let project = |p: [f64; 3]| {
        let v = turned(&rows, p);
        let s = camera.distance.map_or(1.0, |d| d / (d - v[2]));
        (v[0] * s, v[1] * s)
    };
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for k in 0..8 {
        let corner = [0, 1, 2].map(|i| if k >> i & 1 == 1 { 1.0 } else { -1.0 });
        let (x, y) = project(corner);
        (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
    }
    let (x, y) = project(p);
    let scale = 2.0 / (y1 - y0).max(1e-9);
    ((x - (x0 + x1) / 2.0) * scale, (y - (y0 + y1) / 2.0) * scale)
}

/// Where the three axes of the cube point in the view (right, up, towards the viewer), each with its
/// length. Origin turns its axes (X, up = Z, depth = -Y) by the X angle about the page's horizontal, the
/// Y angle about the line to the viewer and the Z angle about the vertical, in that order. In an XYY layer
/// the values stand on Origin's Y axis and the plots follow one another along its Z axis.
fn camera_rows(camera: &Camera3d, xyy: bool) -> [[f64; 3]; 3] {
    let axis = |k: usize| {
        let mut v = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]][k];
        for (angle, (i, j)) in camera.rotation_deg.iter().zip([(1, 2), (0, 1), (2, 0)]) {
            let (s, c) = angle.to_radians().sin_cos();
            (v[i], v[j]) = (c * v[i] - s * v[j], s * v[i] + c * v[j]);
        }
        v.map(|x| x * camera.lengths[k])
    };
    if xyy { [axis(0), axis(2).map(|x| -x), axis(1)] } else { [axis(0), axis(1), axis(2)] }
}

fn turned(rows: &[[f64; 3]; 3], p: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| p[0] * rows[0][i] + p[1] * rows[1][i] + p[2] * rows[2][i])
}

/// How far a direction or a point of the cube lies from the viewer; larger is farther.
fn farness(c: &Space3dCoords, p: [f64; 3]) -> f64 {
    match &c.camera {
        Some(camera) => -turned(&camera_rows(camera, c.xyy), p)[2],
        None => {
            let (sa, ca) = c.azimuth_deg.to_radians().sin_cos();
            p[0] * sa + p[1] * ca
        }
    }
}

type Columns<'a> = (Cow<'a, [f64]>, Cow<'a, [f64]>, Cow<'a, [f64]>);

/// The X, Y and Z values of a plot: X from its X column or the row numbers. In an XYY layer (T158)
/// the plot's own values are Z and its Y is its depth: the first plot farthest back (`n`), the last
/// in front (1).
fn xyz<'a>(project: &'a Project, layer: &Layer, plot: &argos_core::graph::Plot) -> Option<Columns<'a>> {
    let data = project.numeric(plot.y)?;
    let x = match plot.x.and_then(|id| project.numeric(id)) {
        Some(x) => Cow::Borrowed(x),
        None => Cow::Owned((1..=data.len()).map(|r| r as f64).collect()),
    };
    if layer.coords.space3d().is_some_and(|c| c.ternary) {
        // 3D Ternary (T173): the composition's place on the triangular floor, the height as Z.
        let third = project.numeric(plot.size_from?)?;
        let height = project.numeric(plot.color_from?)?;
        let n = data.len().min(x.len()).min(third.len()).min(height.len());
        let (mut px, mut py) = (vec![f64::NAN; n], vec![f64::NAN; n]);
        for r in 0..n {
            if let Some((fx, fy)) = crate::ternary::normalise(x[r], data[r], third[r]) {
                (px[r], py[r]) = ternary_floor(fx, fy);
            }
        }
        return Some((Cow::Owned(px), Cow::Owned(py), Cow::Borrowed(&height[..n])));
    }
    if layer.coords.space3d().is_some_and(|c| c.xyy) {
        let k = layer.plots.iter().position(|p| std::ptr::eq(p, plot))?;
        let depth = (layer.plots.len() - k) as f64;
        return Some((x, Cow::Owned(vec![depth; data.len()]), Cow::Borrowed(data)));
    }
    let z = project.numeric(plot.size_from?)?;
    Some((x, Cow::Borrowed(data), Cow::Borrowed(z)))
}

/// The scale of one edge of a box: the 3D Axis window's From, To and Increment (T164), else automatic.
/// `exact` is Origin's view, which keeps the range as given. `dim` is 0, 1 or 2 for X, Y and Z.
fn resolve_box_axis(a: &Axis, e: (f64, f64), c: &Space3dCoords, dim: usize, exact: bool) -> ResolvedAxis {
    let (s, kind) = (&c.scales[dim], c.kinds[dim]);
    let step = s.step.filter(|_| kind == ScaleKind::Linear);
    let a = Axis { min: s.from, max: s.to, major_step: step, scale: kind, reverse: c.reversed[dim], ..a.clone() };
    let r = ticks::resolve_axis(&a, Some(e));
    if kind != ScaleKind::Linear {
        return r;
    }
    // About five steps along each edge of the box: its edges are short, so the 2D axes' tick
    // density would crowd the labels.
    if exact && s.step.is_none() && r.max > r.min {
        // Origin's view: about eight steps, on the multiples of a round number inside the range.
        let step = ticks::nice_step((r.max - r.min) / 8.0);
        let (major, step) = ticks::linear_major((r.min / step - 1e-9).ceil() * step, r.max, step, ticks::on_dates(&a));
        let labels = ticks::linear_labels(&a, &major, step);
        return ResolvedAxis { step, major, minor: Vec::new(), labels, ..r };
    }
    if s.step.is_some() || r.major.len() <= 7 || r.max <= r.min || exact {
        return r;
    }
    let step = ticks::nice_step((r.max - r.min) / 5.0);
    let min = s.from.unwrap_or((r.min / step).floor() * step);
    let max = s.to.unwrap_or((r.max / step).ceil() * step);
    let (major, step) = ticks::linear_major(min, max, step, ticks::on_dates(&a));
    let labels = ticks::linear_labels(&a, &major, step);
    ResolvedAxis { min, max, step, major, minor: Vec::new(), labels, ..r }
}

/// The data box of a 3D layer: the nice ranges of the visible plots' X, Y and Z; `None` without data.
pub(crate) fn data_box(project: &Project, layer: &Layer) -> Option<DataBox> {
    let mut ext = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    for plot in layer.plots.iter().filter(|p| p.visible) {
        let Some((x, y, z)) = xyz(project, layer, plot) else { continue };
        let ends = vector_ends(project, plot, &x, &y, &z);
        for r in 0..x.len().min(y.len()).min(z.len()) {
            let start = [x[r], y[r], z[r]];
            for v in std::iter::once(start).chain(ends.as_ref().and_then(|e| e.get(r).copied())) {
                if v.iter().all(|v| v.is_finite()) {
                    for (e, v) in ext.iter_mut().zip(v) {
                        *e = (e.0.min(v), e.1.max(v));
                    }
                }
            }
        }
    }
    if let Some(g) = field_grid(project, layer) {
        let z = g.z.iter().filter(|v| v.is_finite()).fold((f64::MAX, f64::MIN), |e, &v| (e.0.min(v), e.1.max(v)));
        ext = [g.extent(true), g.extent(false), z];
    }
    if ext.iter().any(|e| e.0 > e.1) {
        return None;
    }
    let coords = layer.coords.space3d().copied().unwrap_or_default();
    let exact = coords.camera.is_some();
    let resolve = |a: &Axis, dim: usize| resolve_box_axis(a, ext[dim], &coords, dim, exact);
    let mut axes = [resolve(&layer.x_axis, 0), resolve(&layer.y_axis, 1), resolve(&layer.y_axis, 2)];
    // 3D Ternary (T173): the floor is the triangle itself, in the cube's own units.
    if layer.coords.space3d().is_some_and(|c| c.ternary) {
        for a in &mut axes[..2] {
            *a = ResolvedAxis {
                min: -1.0,
                max: 1.0,
                step: 0.5,
                major: Vec::new(),
                minor: Vec::new(),
                labels: Vec::new(),
                ..a.clone()
            };
        }
    }
    // XYY (T158): the depth axis has one tick per plot, labelled with the plot's name.
    if layer.coords.space3d().is_some_and(|c| c.xyy) && !layer.plots.is_empty() {
        let n = layer.plots.len();
        let major: Vec<f64> = (1..=n).map(|d| d as f64).collect();
        let labels = (1..=n).map(|d| project.plot_label(&layer.plots[n - d])).collect();
        let r = axes[1].clone();
        axes[1] = ResolvedAxis { min: 0.5, max: n as f64 + 0.5, step: 1.0, major, minor: Vec::new(), labels, ..r };
    }
    Some(DataBox { axes })
}

/// The From, To and Increment the box of a 3D layer shows on its X, Y and Z axes (T164, for the 3D
/// Axis window); `None` for a layer that is not 3D or has no data.
pub fn space3d_scales(project: &Project, layer: &Layer) -> Option<[(f64, f64, f64); 3]> {
    layer.coords.space3d()?;
    let b = data_box(project, layer)?;
    Some(b.axes.map(|a| (a.min, a.max, a.step)))
}

/// Turns a plot's X, Y and Z rows into their place in the view. Rows without a Z are left out. `slicer` is the Graph
/// Slicer's filter of the plot, which 3D bars need by itself.
pub(crate) fn columns(
    pd: &mut PlotData,
    project: &Project,
    layer: &Layer,
    c: &Space3dCoords,
    b: &DataBox,
    slicer: Option<&argos_core::rowfilter::RowFilter>,
) {
    let n = pd.y.len();
    let (mut us, mut ws) = (vec![f64::NAN; n], vec![f64::NAN; n]);
    if let Some((x, y, z)) = xyz(project, layer, pd.plot) {
        for r in 0..n.min(x.len()).min(y.len()).min(z.len()) {
            let p = [b.unit(0, x[r]), b.unit(1, y[r]), b.unit(2, z[r])];
            if inside(p) {
                (us[r], ws[r]) = view(c, p);
            }
        }
    }
    // Z error bars (T156): a change of Z moves a point straight up the page, by `2 cos e / (Z range)`
    // per unit, so the 2D error bars draw them.
    let up = view(c, [0.0, 0.0, 1.0]).1 - view(c, [0.0; 3]).1;
    let z_axis = &b.axes[2];
    let per_z = if z_axis.max > z_axis.min { 2.0 * up / (z_axis.max - z_axis.min) } else { 0.0 };
    pd.err = pd
        .plot
        .y_error
        .and_then(|id| project.numeric(id))
        .map(|e| Cow::Owned((0..n).map(|r| e.get(r).map_or(f64::NAN, |v| v * per_z)).collect()));
    // 3D bars (T156): from the floor of the box under the point to the point, drawn from the back
    // to the front so that nearer bars cover farther ones. The rows are reordered for that, so masks
    // and row filters do not apply to 3D bars; the rows the Graph Slicer hides get no place before that (T444).
    if pd.plot.kind == argos_core::graph::PlotKind::Column {
        for r in (0..n).filter(|&r| slicer.is_some_and(|f| !f.passes(r))) {
            (us[r], ws[r]) = (f64::NAN, f64::NAN);
        }
        let cube: Vec<(f64, f64)> = (0..n).map(|r| xyz_unit(project, layer, pd.plot, b, r)).collect();
        let depth = |r: usize| farness(c, [cube[r].0, cube[r].1, 0.0]);
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&p, &q| depth(q).total_cmp(&depth(p)));
        let floor: Vec<f64> = order
            .iter()
            .map(|&r| {
                let (x, y) = cube[r];
                if x.is_finite() && y.is_finite() { view(c, [x, y, -1.0]).1 } else { f64::NAN }
            })
            .collect();
        us = order.iter().map(|&r| us[r]).collect();
        ws = order.iter().map(|&r| ws[r]).collect();
        pd.err =
            pd.err.take().map(|e| Cow::Owned(order.iter().map(|&r| e.get(r).copied().unwrap_or(f64::NAN)).collect()));
        pd.stack = Some((floor, ws.clone()));
        pd.mask = None;
        pd.filters.clear();
    } else if pd.plot.kind == argos_core::graph::PlotKind::Area && c.ribbons {
        // 3D Ribbons (T161): the curve at its depth, widened to half a depth step, from a quarter
        // step in front of it to a quarter step behind.
        pd.ribbon = xyz(project, layer, pd.plot).map(|(x, y, z)| {
            (0..n)
                .map(|r| {
                    let cube = match (x.get(r), y.get(r), z.get(r)) {
                        (Some(&x), Some(&y), Some(&z)) => [b.unit(0, x), b.unit(1, y), b.unit(2, z)],
                        _ => [f64::NAN; 3],
                    };
                    let at = |dy: f64| {
                        let p = [cube[0], b.unit(1, y.get(r).copied().unwrap_or(f64::NAN) + dy), cube[2]];
                        if inside(p) { view(c, p) } else { (f64::NAN, f64::NAN) }
                    };
                    RibbonRow { edges: [at(-RIBBON_HALF), at(RIBBON_HALF)], depth: farness(c, [cube[0], cube[1], 0.0]) }
                })
                .collect()
        });
        pd.stack = None;
    } else if pd.plot.kind == argos_core::graph::PlotKind::Area {
        // 3D Walls (T158): the area of a curve down to the floor of the box, at the curve's depth.
        let floor = (0..n)
            .map(|r| {
                let (x, y) = xyz_unit(project, layer, pd.plot, b, r);
                if x.is_finite() && y.is_finite() { view(c, [x, y, -1.0]).1 } else { f64::NAN }
            })
            .collect();
        pd.stack = Some((floor, ws.clone()));
    } else {
        pd.stack = None;
    }
    // 3D surfaces (T166): the points joined into triangles over X and Y.
    if let Some(style) = c.surface {
        pd.surface = xyz(project, layer, pd.plot).map(|(x, y, z)| surface(c, b, style, &x, &y, &z));
    }
    // 3D vectors (T157): the arrows end at their end points in the view.
    if let (Some((x, y, z)), Some(v)) = (xyz(project, layer, pd.plot), pd.vector.as_mut())
        && let Some(ends) = vector_ends(project, pd.plot, &x, &y, &z)
    {
        let rows = (0..n)
            .map(|r| match ends.get(r) {
                Some(e) => view(c, [b.unit(0, e[0]), b.unit(1, e[1]), b.unit(2, e[2])]),
                None => (f64::NAN, f64::NAN),
            })
            .collect();
        v.rows = crate::vector_plot::VectorRows::Xy(rows);
    }
    // In Origin's own view the walls, ribbons and bars of an XYY layer are solids that the box draws,
    // all plots together from the back to the front.
    if is_solid(c, pd.plot.kind) {
        us.fill(f64::NAN);
        ws.fill(f64::NAN);
        (pd.stack, pd.ribbon, pd.err) = (None, None, None);
    }
    pd.x = Some(Cow::Owned(us));
    pd.y = Cow::Owned(ws);
    pd.x_format = None;
    pd.xerr = None;
    // The Z column places the points; it sizes no symbol.
    pd.size_z = None;
}

/// The triangles of a 3D surface (T166), farthest first, and the Z range its colour map spans.
#[derive(Clone, Debug)]
pub(crate) struct SurfaceData {
    pub style: Surface3d,
    /// Each triangle's corners in the units of the hidden axes, and its mean Z in data units.
    pub triangles: Vec<([(f64, f64); 3], f64)>,
    /// The same triangles flat on the floor of the box, for a projection (T168); empty otherwise.
    pub floor: Vec<([(f64, f64); 3], f64)>,
    /// The walls of X or Y Constant with Base (T170), farthest first: each a curve of Z and the
    /// floor under it, as one polygon; empty for the other styles.
    pub walls: Vec<Vec<(f64, f64)>>,
    pub z_range: (f64, f64),
}

/// Joins the points of a plot inside the box into a Delaunay triangulation over X and Y (in the
/// box's units, so that both axes weigh alike). Of points with the same X and Y the first is kept.
/// Fewer than three points, or points all on a line, make no triangle.
fn surface(c: &Space3dCoords, b: &DataBox, style: Surface3d, x: &[f64], y: &[f64], z: &[f64]) -> SurfaceData {
    let mut seen = std::collections::HashSet::new();
    let mut points: Vec<([f64; 3], f64)> = Vec::new();
    for r in 0..x.len().min(y.len()).min(z.len()) {
        let p = [b.unit(0, x[r]), b.unit(1, y[r]), b.unit(2, z[r])];
        if inside(p) && seen.insert((x[r].to_bits(), y[r].to_bits())) {
            points.push((p, z[r]));
        }
    }
    let z_range = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    if let Surface3d::XConstant | Surface3d::YConstant = style {
        let walls = constant_walls(c, &points, style == Surface3d::XConstant);
        return SurfaceData { style, triangles: Vec::new(), floor: Vec::new(), walls, z_range };
    }
    let flat: Vec<(f64, f64)> = points.iter().map(|(p, _)| (p[0], p[1])).collect();
    let mut triangles: Vec<(f64, ([(f64, f64); 3], f64))> = argos_calc::xyzarea::delaunay(&flat)
        .unwrap_or_default()
        .into_iter()
        .map(|t| {
            let depth = t.iter().map(|&i| farness(c, [points[i].0[0], points[i].0[1], 0.0])).sum::<f64>();
            let mean_z = t.iter().map(|&i| points[i].1).sum::<f64>() / 3.0;
            (depth, (t.map(|i| view(c, points[i].0)), mean_z))
        })
        .collect();
    triangles.sort_by(|p, q| q.0.total_cmp(&p.0));
    // Colormap Surface with Projection (T168): each triangle again at Z = the floor of the box.
    let floor = match style {
        Surface3d::ColorMapProjection => argos_calc::xyzarea::delaunay(&flat)
            .unwrap_or_default()
            .into_iter()
            .map(|t| {
                let mean_z = t.iter().map(|&i| points[i].1).sum::<f64>() / 3.0;
                (t.map(|i| view(c, [points[i].0[0], points[i].0[1], -1.0])), mean_z)
            })
            .collect(),
        _ => Vec::new(),
    };
    SurfaceData { style, triangles: triangles.into_iter().map(|t| t.1).collect(), floor, walls: Vec::new(), z_range }
}

/// X or Y Constant with Base (T170): the points (in the box's units) of each X value (`by_x`) or Y
/// value joined in order of the other coordinate into a curve of Z, closed down along the floor of
/// the box. Groups of one point draw nothing. Farthest first, by the mean depth of the curve.
fn constant_walls(c: &Space3dCoords, points: &[([f64; 3], f64)], by_x: bool) -> Vec<Vec<(f64, f64)>> {
    let (key, along) = if by_x { (0, 1) } else { (1, 0) };
    let mut groups: std::collections::BTreeMap<u64, Vec<[f64; 3]>> = std::collections::BTreeMap::new();
    for (p, _) in points {
        // The box units of equal data values are equal, so their bits group them.
        groups.entry((p[key] + 0.0).to_bits()).or_default().push(*p);
    }
    let mut walls: Vec<(f64, Vec<(f64, f64)>)> = groups
        .into_values()
        .filter(|g| g.len() >= 2)
        .map(|mut g| {
            g.sort_by(|a, b| a[along].total_cmp(&b[along]));
            let depth = g.iter().map(|p| farness(c, [p[0], p[1], 0.0])).sum::<f64>() / g.len() as f64;
            let mut poly: Vec<(f64, f64)> = g.iter().map(|p| view(c, *p)).collect();
            poly.extend(g.iter().rev().map(|p| view(c, [p[0], p[1], -1.0])));
            (depth, poly)
        })
        .collect();
    walls.sort_by(|p, q| q.0.total_cmp(&p.0));
    walls.into_iter().map(|w| w.1).collect()
}

/// Draws a 3D surface (T166): its triangles from the farthest to the nearest, filled as its style
/// says and edged with the plot's line.
pub(crate) fn draw_surface(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let Some(s) = &pd.surface else { return };
    let plot = pd.plot;
    let stroke = (plot.line.width_pt > 0.0).then(|| crate::plots::line_stroke(&plot.line));
    let path = |corners: &[(f64, f64); 3]| {
        let mut d = String::new();
        for (k, &(x, y)) in corners.iter().enumerate() {
            let (px, py) = geom.data_to_page(x, y);
            if k == 0 { scene::move_to(&mut d, px, py) } else { scene::line_to(&mut d, px, py) }
        }
        d.push('Z');
        d
    };
    let mapped = |z: f64| crate::plots::map_color(crate::plots::z_fraction(s.z_range, z));
    // The projection (T168) first, under the surface: the colour map without mesh lines, each
    // triangle edged in its own colour so that no seams show between them.
    for (corners, mean_z) in &s.floor {
        let c = mapped(*mean_z);
        out.push(Item::Path { d: path(corners), fill: Some(c), stroke: Some(Stroke::solid(c, 0.25)) });
    }
    for wall in &s.walls {
        let mut d = String::new();
        for (k, &(x, y)) in wall.iter().enumerate() {
            let (px, py) = geom.data_to_page(x, y);
            if k == 0 { scene::move_to(&mut d, px, py) } else { scene::line_to(&mut d, px, py) }
        }
        d.push('Z');
        out.push(Item::Path { d, fill: Some(plot.symbol.color), stroke: stroke.clone() });
    }
    for (corners, mean_z) in &s.triangles {
        let fill = match s.style {
            Surface3d::ColorMap | Surface3d::ColorMapProjection => Some(mapped(*mean_z)),
            Surface3d::ColorFill | Surface3d::XConstant | Surface3d::YConstant => Some(plot.symbol.color),
            Surface3d::WireFrame => None,
            Surface3d::WireSurface => Some(Color::WHITE),
        };
        if fill.is_none() && stroke.is_none() {
            continue;
        }
        out.push(Item::Path { d: path(corners), fill, stroke: stroke.clone() });
    }
}

/// One row of a 3D ribbon (T161): its front and back edge points in the units of the hidden axes,
/// and its depth in the view (larger is farther).
#[derive(Clone, Copy, Debug)]
pub(crate) struct RibbonRow {
    pub edges: [(f64, f64); 2],
    pub depth: f64,
}

/// Draws a 3D ribbon (T161): one quadrilateral per pair of consecutive rows, filled with the plot's
/// fill colour and edged with its line, the farthest first.
pub(crate) fn draw_ribbon(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let Some(rows) = &pd.ribbon else { return };
    let plot = pd.plot;
    let stroke = (plot.line.width_pt > 0.0).then(|| crate::plots::line_stroke(&plot.line));
    let shown: Vec<usize> = pd.rows().filter(|&r| r < rows.len()).collect();
    let ok = |r: &RibbonRow| r.edges.iter().all(|p| p.0.is_finite() && p.1.is_finite());
    let mut quads: Vec<(f64, [(f64, f64); 4])> = shown
        .windows(2)
        .filter(|w| w[1] == w[0] + 1 && ok(&rows[w[0]]) && ok(&rows[w[1]]))
        .map(|w| {
            let (p, q) = (rows[w[0]], rows[w[1]]);
            (p.depth + q.depth, [p.edges[0], q.edges[0], q.edges[1], p.edges[1]])
        })
        .collect();
    quads.sort_by(|p, q| q.0.total_cmp(&p.0));
    for (_, quad) in quads {
        let mut d = String::new();
        for (k, &(x, y)) in quad.iter().enumerate() {
            let (px, py) = geom.data_to_page(x, y);
            if k == 0 { scene::move_to(&mut d, px, py) } else { scene::line_to(&mut d, px, py) }
        }
        d.push('Z');
        out.push(Item::Path { d, fill: Some(plot.symbol.color), stroke: stroke.clone() });
    }
}

fn page(geom: &LayerGeometry, (x, y): (f64, f64)) -> (f64, f64) {
    geom.data_to_page(x, y)
}

/// The twelve edges of the box, -1..1 on each axis, in page points of the layer's geometry, with the view's turn
/// and tilt (T172). The mouse turn draws only these while the drag lasts, not the whole picture.
pub fn space3d_box_edges(geom: &LayerGeometry, c: &Space3dCoords) -> [[(f64, f64); 2]; 12] {
    let corner = |k: usize| [0, 1, 2].map(|i| if k >> i & 1 == 1 { 1.0 } else { -1.0 });
    let mut out = [[(0.0, 0.0); 2]; 12];
    let mut n = 0;
    for k in 0..8 {
        for axis in 0..3 {
            if k >> axis & 1 == 0 {
                out[n] = [page(geom, view(c, corner(k))), page(geom, view(c, corner(k | 1 << axis)))];
                n += 1;
            }
        }
    }
    out
}

fn line(out: &mut Vec<Item>, geom: &LayerGeometry, c: &Space3dCoords, a: [f64; 3], b: [f64; 3], stroke: &Stroke) {
    let mut d = String::new();
    let (p, q) = (page(geom, view(c, a)), page(geom, view(c, b)));
    scene::move_to(&mut d, p.0, p.1);
    scene::line_to(&mut d, q.0, q.1);
    out.push(Item::Path { d, fill: None, stroke: Some(stroke.clone()) });
}

/// The names that title the three axes when their title is Auto (T164): the column names of the first visible
/// plot, or for a matrix the names the view draws ('X Axis Title' and so on when the matrix names none).
pub fn space3d_titles(project: &Project, layer: &Layer) -> [String; 3] {
    if let Some(g) = field_grid(project, layer) {
        let names = [g.x_label, g.y_label, g.z_label];
        return std::array::from_fn(|k| {
            let axis = ["X", "Y", "Z"][k];
            if names[k].is_empty() { format!("{axis} Axis Title") } else { names[k].clone() }
        });
    }
    let name = |id: Option<argos_core::ColumnId>| {
        id.and_then(|id| project.column(id)).map(|c| c.axis_title()).unwrap_or_default()
    };
    let coords = layer.coords.space3d();
    let xyy = coords.is_some_and(|c| c.xyy);
    let ternary = coords.is_some_and(|c| c.ternary);
    match layer.plots.iter().find(|p| p.visible) {
        // XYY (T158): the depth axis names its plots at the ticks; Z is the first plot's column.
        Some(p) if xyy => [name(p.x), String::new(), name(Some(p.y))],
        // A ternary's height is its colour column (T173); its Z corner keeps the third part's name.
        Some(p) if ternary => [name(p.x), name(Some(p.y)), name(p.color_from)],
        Some(p) => [name(p.x), name(Some(p.y)), name(p.size_from)],
        None => Default::default(),
    }
}

/// The titles that title the three axes: the automatic names unless the layer sets a title (T164). Without a camera
/// (and for a ternary, whose box has none) the X and Y titles of the axes are used too (not the Y of an XYY layer,
/// whose depth axis names its plots); a set title that is empty draws nothing. With a camera `label_camera_box`
/// takes X and Y from the axes itself.
fn titles(project: &Project, layer: &Layer) -> [String; 3] {
    let mut names = space3d_titles(project, layer);
    if let Some(c) = layer.coords.space3d().filter(|c| c.camera.is_none() || c.ternary) {
        let y = (!c.xyy).then_some(&layer.y_axis);
        for (dim, axis) in [(0, Some(&layer.x_axis)), (1, y)] {
            if let Some(t) = axis.and_then(|a| a.title.as_ref()) {
                names[dim].clone_from(t);
            }
        }
    }
    if let Some(t) = &layer.z_title {
        names[2].clone_from(t);
    }
    names
}

/// The prism of a 3D ternary layer (T173): the triangular floor with grid lines at every 0.2 of
/// each part, the three upright edges and the top triangle, the fractions along the floor's sides,
/// the column names at the corners and the height's ticks and title up the leftmost upright edge.
#[allow(clippy::too_many_arguments)]
fn draw_ternary_box(
    grid: &mut Vec<Item>,
    overlay: &mut Vec<Item>,
    project: &Project,
    layer: &Layer,
    geom: &LayerGeometry,
    c: &Space3dCoords,
    m: &dyn TextMeasurer,
    b: &DataBox,
) {
    let edge = Stroke::solid(Color::BLACK, 0.75);
    let gridline = Stroke::solid(Color::rgb(192, 192, 192), 0.5);
    let at = |(x, y): (f64, f64), z: f64| [x, y, z];
    let floor = |fx: f64, fy: f64| at(ternary_floor(fx, fy), -1.0);
    let steps = [0.2, 0.4, 0.6, 0.8];
    for f in steps {
        line(grid, geom, c, floor(f, 0.0), floor(f, 1.0 - f), &gridline);
        line(grid, geom, c, floor(0.0, f), floor(1.0 - f, f), &gridline);
        line(grid, geom, c, floor(1.0 - f, 0.0), floor(0.0, 1.0 - f), &gridline);
    }
    let corners = [TERNARY_Z, TERNARY_X, TERNARY_Y];
    for k in 0..3 {
        let (p, q) = (corners[k], corners[(k + 1) % 3]);
        line(grid, geom, c, at(p, -1.0), at(q, -1.0), &edge);
        line(grid, geom, c, at(p, 1.0), at(q, 1.0), &edge);
        line(grid, geom, c, at(p, -1.0), at(p, 1.0), &edge);
    }
    let font = &layer.x_axis.tick_font;
    let title_font = &layer.x_axis.title_font;
    // Labels are pushed outwards from the middle of the prism.
    let centroid = ((TERNARY_Z.0 + TERNARY_X.0 + TERNARY_Y.0) / 3.0, (TERNARY_Z.1 + TERNARY_X.1 + TERNARY_Y.1) / 3.0);
    let centre = page(geom, view(c, at(centroid, 0.0)));
    let place = |out: &mut Vec<Item>, p: [f64; 3], text: &str, font: &argos_core::graph::Font, gap: f64| {
        let q = page(geom, view(c, p));
        let (dx, dy) = (q.0 - centre.0, q.1 - centre.1);
        let len = (dx * dx + dy * dy).sqrt().max(1e-9);
        let w = crate::text::width(m, text, font, font.size_pt);
        let (x, y) = (q.0 + dx / len * gap - w / 2.0, q.1 + dy / len * gap);
        crate::text::place_label(out, m, text, font, (x, y), 0.0, &|_| None);
    };
    // The fractions along the sides: X along Z-X, Y along X-Y, Z along Y-Z, as the 2D layer runs them.
    // A side behind the middle of the floor puts its labels under the data, which can hide them.
    let (sa, ca) = c.azimuth_deg.to_radians().sin_cos();
    let depth = |(x, y): (f64, f64)| x * sa + y * ca;
    let behind = |p: (f64, f64), q: (f64, f64)| depth(((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0)) > depth(centroid);
    let sides: [(bool, Box<dyn Fn(f64) -> [f64; 3]>); 3] = [
        (behind(TERNARY_Z, TERNARY_X), Box::new(|f| floor(f, 0.0))),
        (behind(TERNARY_X, TERNARY_Y), Box::new(|f| floor(1.0 - f, f))),
        (behind(TERNARY_Y, TERNARY_Z), Box::new(|f| floor(0.0, 1.0 - f))),
    ];
    for (back, at_f) in &sides {
        let out = if *back { &mut *grid } else { &mut *overlay };
        for f in steps {
            place(out, at_f(f), &argos_core::format::format_general(f, 6), font, font.size_pt);
        }
    }
    // The titles at the corners: X and Y take the axes' titles or the parts' column names, Z the third part's
    // column name. The height's ticks go up the leftmost upright edge, its title beside them.
    let plot = layer.plots.iter().find(|p| p.visible);
    let names = titles(project, layer);
    let name = |id: Option<argos_core::ColumnId>| {
        id.and_then(|id| project.column(id)).map(|c| c.axis_title()).unwrap_or_default()
    };
    let gap = font.size_pt + 2.5 * title_font.size_pt;
    let corner_names = [names[0].clone(), names[1].clone(), name(plot.and_then(|p| p.size_from))];
    for (corner, text) in [TERNARY_X, TERNARY_Y, TERNARY_Z].into_iter().zip(corner_names) {
        if !text.is_empty() {
            place(overlay, at(corner, -1.0), &text, title_font, gap);
        }
    }
    let left = *corners.iter().min_by(|p, q| view(c, at(**p, 0.0)).0.total_cmp(&view(c, at(**q, 0.0)).0)).unwrap();
    let z_axis = &b.axes[2];
    for (v, label) in z_axis.major.iter().zip(&z_axis.labels) {
        place(overlay, at(left, b.unit(2, *v)), label, font, font.size_pt);
    }
    if !names[2].is_empty() {
        place(overlay, at(left, 0.0), &names[2], title_font, gap);
    }
}

/// The box of a 3D layer: the three back planes with grid lines at the major ticks in `grid`, and the
/// tick labels and axis titles on the front edges in `overlay`.
pub(crate) fn draw_box(
    grid: &mut Vec<Item>,
    overlay: &mut Vec<Item>,
    project: &Project,
    layer: &Layer,
    geom: &LayerGeometry,
    c: &Space3dCoords,
    m: &dyn TextMeasurer,
) {
    let Some(b) = data_box(project, layer) else { return };
    if c.ternary {
        draw_ternary_box(grid, overlay, project, layer, geom, c, m, &b);
        return;
    }
    // The far side of each horizontal axis.
    let far = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].map(|e| if farness(c, e) >= 0.0 { 1.0 } else { -1.0 });
    let edge = Stroke::solid(Color::BLACK, 0.75);
    let gridline = Stroke::solid(Color::rgb(192, 192, 192), 0.5);
    let ticks_of = |dim: usize| -> Vec<(f64, String)> {
        let a = &b.axes[dim];
        a.major.iter().zip(&a.labels).map(|(v, l)| (b.unit(dim, *v), l.clone())).collect()
    };
    // Back planes: x = far x, y = far y, and the floor z = -1.
    let [fx, fy] = far;
    for (u, _) in ticks_of(0) {
        line(grid, geom, c, [u, fy, -1.0], [u, fy, 1.0], &gridline);
        line(grid, geom, c, [u, -fy, -1.0], [u, fy, -1.0], &gridline);
    }
    for (v, _) in ticks_of(1) {
        line(grid, geom, c, [fx, v, -1.0], [fx, v, 1.0], &gridline);
        line(grid, geom, c, [-fx, v, -1.0], [fx, v, -1.0], &gridline);
    }
    for (w, _) in ticks_of(2) {
        line(grid, geom, c, [-fx, fy, w], [fx, fy, w], &gridline);
        line(grid, geom, c, [fx, -fy, w], [fx, fy, w], &gridline);
    }
    // The outline of the three planes.
    let corners = [
        ([-fx, fy, -1.0], [fx, fy, -1.0]),
        ([fx, -fy, -1.0], [fx, fy, -1.0]),
        ([-fx, -fy, -1.0], [-fx, fy, -1.0]),
        ([-fx, -fy, -1.0], [fx, -fy, -1.0]),
        ([fx, fy, -1.0], [fx, fy, 1.0]),
        ([-fx, fy, -1.0], [-fx, fy, 1.0]),
        ([fx, -fy, -1.0], [fx, -fy, 1.0]),
        ([-fx, fy, 1.0], [fx, fy, 1.0]),
        ([fx, -fy, 1.0], [fx, fy, 1.0]),
    ];
    for (a, z) in corners {
        line(grid, geom, c, a, z, &edge);
    }
    if c.camera.is_some() {
        label_camera_box(overlay, project, layer, geom, c, m, &b, far);
        draw_solids(grid, project, layer, geom, c, &b);
        return;
    }
    // Tick labels and titles on the front edges: X along y = near, Y along x = near (both on the
    // floor), Z up the near-x, far-y edge.
    let font = &layer.x_axis.tick_font;
    let title_font = &layer.x_axis.title_font;
    let centre = page(geom, (0.0, 0.0));
    let place = |out: &mut Vec<Item>, at: [f64; 3], text: &str, font: &argos_core::graph::Font, gap: f64| {
        let p = page(geom, view(c, at));
        let (dx, dy) = (p.0 - centre.0, p.1 - centre.1);
        let len = (dx * dx + dy * dy).sqrt().max(1e-9);
        let w = crate::text::width(m, text, font, font.size_pt);
        let (x, y) = (p.0 + dx / len * gap - w / 2.0, p.1 + dy / len * gap);
        crate::text::place_label(out, m, text, font, (x, y), 0.0, &|_| None);
    };
    let names = titles(project, layer);
    let edges: [(usize, Box<dyn Fn(f64) -> [f64; 3]>); 3] = [
        (0, Box::new(move |t| [t, -fy, -1.0])),
        (1, Box::new(move |t| [-fx, t, -1.0])),
        (2, Box::new(move |t| [-fx, fy, t])),
    ];
    // Where two labelled edges meet, one label is enough: X leaves out its end at the Y edge, Z its
    // bottom at the floor.
    let shared = |dim: usize, t: f64| match dim {
        0 => (t + fx).abs() < 1e-9,
        2 => t <= -1.0 + 1e-9,
        _ => false,
    };
    for (dim, at) in &edges {
        for (t, label) in ticks_of(*dim).into_iter().filter(|(t, _)| !shared(*dim, *t)) {
            place(overlay, at(t), &label, font, font.size_pt);
        }
        if !names[*dim].is_empty() {
            place(overlay, at(0.0), &names[*dim], title_font, font.size_pt + 2.5 * title_font.size_pt);
        }
    }
}

/// Ticks, tick labels and axis titles of a box in Origin's own view: X and Y along the near edges of
/// the floor, the values up the outer upright edge (at the left for a surface or points, at the right for
/// XYY plots, as Origin's templates have them). The labelled edges are drawn heavier.
#[allow(clippy::too_many_arguments)]
fn label_camera_box(
    out: &mut Vec<Item>,
    project: &Project,
    layer: &Layer,
    geom: &LayerGeometry,
    c: &Space3dCoords,
    m: &dyn TextMeasurer,
    b: &DataBox,
    [fx, fy]: [f64; 2],
) {
    let edge = Stroke::solid(Color::BLACK, 1.5);
    // The matrix's names or the columns', then the set titles (the X and Y of the axes, the Z title).
    let mut names = titles(project, layer);
    for (name, axis) in names.iter_mut().zip([&layer.x_axis, &layer.y_axis]) {
        if let Some(t) = axis.title.as_ref().filter(|_| !c.xyy) {
            name.clone_from(t);
        }
    }
    // The upright edge for the values: the one farther to the left (or right) of the two free ones.
    let uprights = [[fx, -fy], [-fx, fy]];
    let across = |p: &[f64; 2]| view(c, [p[0], p[1], 0.0]).0;
    let side = if c.xyy { 1.0 } else { -1.0 };
    let z = if across(&uprights[0]) * side >= across(&uprights[1]) * side { uprights[0] } else { uprights[1] };
    // Each labelled edge: the axis, the point at a place along it, the direction out of the box.
    let outward_z = if (z[0] - fx).abs() < 1e-9 { [0.0, z[1], 0.0] } else { [z[0], 0.0, 0.0] };
    type Edge = (usize, [f64; 3], [f64; 3]);
    let mut edges: Vec<Edge> = vec![(0, [0.0, -fy, -1.0], [0.0, -fy, 0.0]), (2, [z[0], z[1], 0.0], outward_z)];
    edges.push((1, [-fx, 0.0, -1.0], [-fx, 0.0, 0.0]));
    for (dim, at, outward) in edges {
        let along = |t: f64| {
            let mut p = at;
            p[dim] = t;
            p
        };
        line(out, geom, c, along(-1.0), along(1.0), &edge);
        let shifted = |p: [f64; 3], by: f64| [0, 1, 2].map(|i| p[i] + outward[i] * by);
        // The direction out of the box on the page.
        let direction = |p: [f64; 3]| {
            let (a, z) = (page(geom, view(c, p)), page(geom, view(c, shifted(p, 0.1))));
            let (dx, dy) = (z.0 - a.0, z.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt().max(1e-9);
            (a, (dx / len, dy / len))
        };
        let font = &layer.x_axis.tick_font;
        let axis = &b.axes[dim];
        let mut widest: f64 = 0.0;
        for (v, label) in axis.major.iter().zip(&axis.labels) {
            let p = along(b.unit(dim, *v));
            if !inside(p) {
                continue;
            }
            line(out, geom, c, p, shifted(p, 0.07), &edge);
            let (q, (dx, dy)) = direction(shifted(p, 0.07));
            let w = crate::text::width(m, label, font, font.size_pt);
            widest = widest.max(w * dx.abs() + font.size_pt * dy.abs());
            let x = q.0 + dx * (3.0 + w / 2.0) - w / 2.0;
            let y = q.1 + dy * (3.0 + font.size_pt / 2.0) + 0.35 * font.size_pt;
            crate::text::place_label(out, m, label, font, (x, y), 0.0, &|_| None);
        }
        // XYY: the values' title is the first plot's column, and the depth axis has none.
        let title = &names[dim];
        if title.is_empty() || (c.xyy && dim == 1) {
            continue;
        }
        let font = &layer.x_axis.title_font;
        let (a, z) = (page(geom, view(c, along(-1.0))), page(geom, view(c, along(1.0))));
        // Along the edge, never upside down.
        let mut angle = (a.1 - z.1).atan2(z.0 - a.0).to_degrees();
        if angle > 90.5 {
            angle -= 180.0;
        } else if angle <= -89.5 {
            angle += 180.0;
        }
        let (q, (dx, dy)) = direction(shifted(at, 0.07));
        let gap = widest + font.size_pt + 6.0;
        let w = crate::text::width(m, title, font, font.size_pt);
        let (sin, cos) = angle.to_radians().sin_cos();
        let centre = (q.0 + dx * gap, q.1 + dy * gap);
        let x = centre.0 - cos * w / 2.0 + sin * 0.35 * font.size_pt;
        let y = centre.1 + sin * w / 2.0 + cos * 0.35 * font.size_pt;
        crate::text::place_label(out, m, title, font, (x, y), angle, &|_| None);
    }
}

/// The plot kinds that are solids in Origin's view of an XYY layer.
fn is_solid(c: &Space3dCoords, kind: argos_core::graph::PlotKind) -> bool {
    use argos_core::graph::PlotKind as K;
    c.camera.is_some() && c.xyy && matches!(kind, K::Area | K::Column)
}

/// A face of a solid: its corners in the cube and the direction out of the solid.
type Face = (Vec<[f64; 3]>, [f64; 3]);

/// The faces of the block between two cross sections at `x0 < x1`, each with its own bottom and top, over
/// the depth `near..far`: the top, the bottom, the two long sides and the two ends.
fn block([x0, x1]: [f64; 2], [y0, y1]: [f64; 2], [b0, b1]: [f64; 2], [t0, t1]: [f64; 2]) -> [Face; 6] {
    [
        (vec![[x0, y0, t0], [x1, y0, t1], [x1, y1, t1], [x0, y1, t0]], [0.0, 0.0, 1.0]),
        (vec![[x0, y0, b0], [x1, y0, b1], [x1, y1, b1], [x0, y1, b0]], [0.0, 0.0, -1.0]),
        (vec![[x0, y0, b0], [x1, y0, b1], [x1, y0, t1], [x0, y0, t0]], [0.0, -1.0, 0.0]),
        (vec![[x0, y1, b0], [x1, y1, b1], [x1, y1, t1], [x0, y1, t0]], [0.0, 1.0, 0.0]),
        (vec![[x0, y0, b0], [x0, y1, b0], [x0, y1, t0], [x0, y0, t0]], [-1.0, 0.0, 0.0]),
        (vec![[x1, y0, b1], [x1, y1, b1], [x1, y1, t1], [x1, y0, t1]], [1.0, 0.0, 0.0]),
    ]
}

/// A bar from `floor` to the value `z`, which may lie below it.
fn bar_block(x: [f64; 2], y: [f64; 2], floor: f64, z: f64) -> [Face; 6] {
    let x = [x[0].min(x[1]), x[0].max(x[1])];
    block(x, y, [floor.min(z); 2], [floor.max(z); 2])
}

/// The part of a wall between two rows (x, value), in two pieces where it crosses `floor`; each piece is
/// ordered by x and lies on one side of the floor.
fn wall_parts(p: (f64, f64), q: (f64, f64), floor: f64) -> Vec<((f64, f64), (f64, f64))> {
    let (p, q) = if p.0 <= q.0 { (p, q) } else { (q, p) };
    if (p.1 - floor) * (q.1 - floor) < 0.0 {
        let cut = (p.0 + (q.0 - p.0) * (floor - p.1) / (q.1 - p.1), floor);
        vec![(p, cut), (cut, q)]
    } else {
        vec![(p, q)]
    }
}

fn face_path(geom: &LayerGeometry, c: &Space3dCoords, corners: &[[f64; 3]]) -> String {
    let mut d = String::new();
    for (k, p) in corners.iter().enumerate() {
        let (x, y) = page(geom, view(c, *p));
        if k == 0 { scene::move_to(&mut d, x, y) } else { scene::line_to(&mut d, x, y) }
    }
    d.push('Z');
    d
}

/// The faces of one solid that are turned towards the viewer.
fn draw_faces(out: &mut Vec<Item>, geom: &LayerGeometry, c: &Space3dCoords, faces: &[Face], [fill, edge]: [Color; 2]) {
    let edge = Stroke::solid(edge, 0.5);
    for (corners, normal) in faces {
        if farness(c, *normal) < 0.0 {
            out.push(Item::Path { d: face_path(geom, c, corners), fill: Some(fill), stroke: Some(edge.clone()) });
        }
    }
}

/// The smallest step between neighbouring X values, in the cube's units.
fn spacing(mut values: Vec<f64>) -> f64 {
    values.retain(|v| v.is_finite());
    values.sort_by(f64::total_cmp);
    let step = values.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 1e-9).fold(f64::MAX, f64::min);
    if step.is_finite() && step < 2.0 { step } else { 0.2 }
}

/// Origin's default bar width in percent of the spacing of XYY bars.
const XYY_BAR_WIDTH: f64 = 0.8;

/// The walls, ribbons and bars of an XYY layer in Origin's view, the farthest plot first.
fn draw_solids(
    out: &mut Vec<Item>,
    project: &Project,
    layer: &Layer,
    geom: &LayerGeometry,
    c: &Space3dCoords,
    b: &DataBox,
) {
    let mut plots: Vec<_> = layer.plots.iter().filter(|p| p.visible && is_solid(c, p.kind)).collect();
    let depth_of = |p: &argos_core::graph::Plot| {
        xyz(project, layer, p).and_then(|(_, y, _)| y.first().copied()).map_or(0.0, |v| b.unit(1, v))
    };
    plots.sort_by(|p, q| farness(c, [0.0, depth_of(q), 0.0]).total_cmp(&farness(c, [0.0, depth_of(p), 0.0])));
    let floor = b.zero(c);
    // The outline of the plane at zero, on which walls and bars stand, when it is not the floor of the box:
    // its far edges go under them, its near edges over them.
    let at = |x: f64, y: f64| [x, y, floor];
    let outline = [
        (at(-1.0, -1.0), at(1.0, -1.0), [0.0, -1.0, 0.0]),
        (at(1.0, -1.0), at(1.0, 1.0), [1.0, 0.0, 0.0]),
        (at(1.0, 1.0), at(-1.0, 1.0), [0.0, 1.0, 0.0]),
        (at(-1.0, 1.0), at(-1.0, -1.0), [-1.0, 0.0, 0.0]),
    ];
    let stand = !plots.is_empty() && !c.ribbons && (floor + 1.0).abs() > 1e-9;
    let edges = |out: &mut Vec<Item>, far: bool| {
        let black = Stroke::solid(Color::BLACK, 0.75);
        for (p, q, _) in outline.iter().filter(|e| stand && (farness(c, e.2) >= 0.0) == far) {
            line(out, geom, c, *p, *q, &black);
        }
    };
    edges(out, true);
    for plot in plots {
        let Some((x, _, z)) = xyz(project, layer, plot) else { continue };
        let at = depth_of(plot);
        let half = RIBBON_HALF * 2.0 / (b.axes[1].max - b.axes[1].min).max(1e-9);
        let depth = [at - half, at + half];
        let rows: Vec<(f64, f64)> =
            (0..x.len().min(z.len())).map(|r| (b.unit(0, x[r]), b.unit(2, z[r]).clamp(-1.0, 1.0))).collect();
        let shown = |x: f64| x.is_finite() && x.abs() <= 1.0 + 1e-9;
        let (fill, edge) = (plot.symbol.color, plot.line.color);
        if plot.kind == argos_core::graph::PlotKind::Column {
            let w = XYY_BAR_WIDTH * spacing(rows.iter().map(|r| r.0).collect()) / 2.0;
            let mut bars: Vec<_> = rows.iter().filter(|r| shown(r.0) && r.1.is_finite()).collect();
            bars.sort_by(|p, q| farness(c, [q.0, at, 0.0]).total_cmp(&farness(c, [p.0, at, 0.0])));
            for &&(x, z) in &bars {
                draw_faces(out, geom, c, &bar_block([x - w, x + w], depth, floor, z), [fill, edge]);
            }
            continue;
        }
        let pairs = rows.windows(2).filter(|w| w.iter().all(|r| shown(r.0) && r.1.is_finite()));
        let mut parts: Vec<_> = if c.ribbons {
            pairs.map(|w| (w[0], w[1])).collect()
        } else {
            pairs.flat_map(|w| wall_parts(w[0], w[1], floor)).collect()
        };
        parts.sort_by(|p, q| farness(c, [q.0.0, at, 0.0]).total_cmp(&farness(c, [p.0.0, at, 0.0])));
        // where a part begins and ends: an end of a wall is drawn where no other part goes on, at the
        // ends of the data and beside a missing value
        let mut starts: Vec<f64> = parts.iter().map(|p| p.0.0).collect();
        let mut ends: Vec<f64> = parts.iter().map(|p| p.1.0).collect();
        starts.sort_by(f64::total_cmp);
        ends.sort_by(f64::total_cmp);
        let open = |at: &[f64], x: f64| at.binary_search_by(|v| v.total_cmp(&x)).is_err();
        for ((x0, z0), (x1, z1)) in parts {
            if c.ribbons {
                // a ribbon is the top alone, seen from either side
                let top = &block([x0, x1], depth, [z0, z1], [z0, z1])[0].0;
                out.push(Item::Path {
                    d: face_path(geom, c, top),
                    fill: Some(fill),
                    stroke: Some(Stroke::solid(edge, 0.5)),
                });
                continue;
            }
            let faces = block([x0, x1], depth, [z0.min(floor), z1.min(floor)], [z0.max(floor), z1.max(floor)]);
            // the ends of the wall only, not the cuts between its parts
            let [top, bottom, near, far, left, right] = faces;
            let mut shown_faces = vec![top, bottom, near, far];
            shown_faces.extend(open(&ends, x0).then_some(left));
            shown_faces.extend(open(&starts, x1).then_some(right));
            draw_faces(out, geom, c, &shown_faces, [fill, edge]);
        }
    }
    edges(out, false);
}

/// The numbers of the matrix that a layer with a grid shows.
fn field_grid(project: &Project, layer: &Layer) -> Option<crate::field::FieldGrid> {
    layer.coords.space3d()?.grid?;
    crate::field::resolve(project, layer.field.as_ref()?, argos_core::contour_mesh::ContourPlane::Flat)
}

/// The surface or the bars of a matrix, its cells painted from the farthest to the nearest so that nearer
/// ones hide the ones behind, and the colour scale.
pub(crate) fn draw_grid3d(
    out: &mut Vec<Item>,
    overlay: &mut Vec<Item>,
    layer: &Layer,
    grid: &crate::field::FieldGrid,
    geom: &LayerGeometry,
    c: &Space3dCoords,
    env: &crate::field::Env,
) {
    let (Some(style), Some(field)) = (c.grid, layer.field.as_ref()) else { return };
    let Some(b) = grid_box(layer, grid) else { return };
    let levels = crate::field::levels(field, grid);
    let color_at = |z: f64| {
        let t = field.table.as_ref();
        t.and_then(|t| t.color_of(z)).or_else(|| {
            let l = levels.as_ref()?;
            let k = l.band(z).ok()?;
            Some(crate::field::band_color(field.palette, k, l.bands()))
        })
    };
    let unit = |x: f64, y: f64, z: f64| [b.unit(0, x), b.unit(1, y), b.unit(2, z).clamp(-1.0, 1.0)];
    let line = (style.line_width_pt > 0.0).then(|| Stroke::solid(style.line_color, style.line_width_pt));
    if let Some([wx, wy]) = style.bars {
        let dx = (grid.x_to - grid.x_from).abs() / (grid.cols.max(2) - 1) as f64 * wx / 2.0;
        let dy = (grid.y_to - grid.y_from).abs() / (grid.rows.max(2) - 1) as f64 * wy / 2.0;
        let mut bars: Vec<(f64, f64, f64)> = (0..grid.rows)
            .flat_map(|r| (0..grid.cols).map(move |k| (grid.x_at(k), grid.y_at(r), grid.at(r, k))))
            .filter(|b| b.2.is_finite())
            .collect();
        let far = |p: &(f64, f64, f64)| farness(c, [b.unit(0, p.0), b.unit(1, p.1), 0.0]);
        bars.sort_by(|p, q| far(q).total_cmp(&far(p)));
        let floor = b.zero(c);
        for (x, y, z) in bars {
            let (lo, hi) = (unit(x - dx, y - dy, z), unit(x + dx, y + dy, z));
            if lo.iter().chain(&hi).all(|v| v.is_finite()) {
                let depth = [lo[1].min(hi[1]), lo[1].max(hi[1])];
                let faces = bar_block([lo[0], hi[0]], depth, floor, lo[2]);
                let colors = [color_at(z).unwrap_or(Color::WHITE), Color::rgb(128, 128, 128)];
                draw_faces(out, geom, c, &faces, colors);
            }
        }
    } else if grid.rows > 1 && grid.cols > 1 {
        // The corners of each cell: (column, row) counter-clockwise from the lower left.
        const CORNERS: [(usize, usize); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];
        let mut cells: Vec<(f64, usize, usize)> = (0..grid.rows - 1)
            .flat_map(|r| (0..grid.cols - 1).map(move |k| (r, k)))
            .map(|(r, k)| {
                let x = (grid.x_at(k) + grid.x_at(k + 1)) / 2.0;
                let y = (grid.y_at(r) + grid.y_at(r + 1)) / 2.0;
                (farness(c, [b.unit(0, x), b.unit(1, y), 0.0]), r, k)
            })
            .collect();
        cells.sort_by(|p, q| q.0.total_cmp(&p.0));
        for (_, r, k) in cells {
            let xy = CORNERS.map(|(i, j)| (grid.x_at(k + i), grid.y_at(r + j)));
            let v = CORNERS.map(|(i, j)| grid.at(r + j, k + i));
            if v.iter().any(|v| !v.is_finite()) {
                continue;
            }
            let corners: Vec<[f64; 3]> = (0..4).map(|i| unit(xy[i].0, xy[i].1, v[i])).collect();
            // a value a log axis cannot show
            if corners.iter().flatten().any(|v| !v.is_finite()) {
                continue;
            }
            let fill_face = |out: &mut Vec<Item>, points: &[[f64; 3]], fill: Color| {
                // the seam stroke keeps the background from showing between neighbours
                let seam = Some(Stroke::solid(fill, 0.3));
                out.push(Item::Path { d: face_path(geom, c, points), fill: Some(fill), stroke: seam });
            };
            match style.fill {
                GridFill::None => {}
                GridFill::Color { top, bottom } => {
                    // the side seen: the turn of the cell's diagonals on the page
                    let p: Vec<(f64, f64)> = corners.iter().map(|p| view(c, *p)).collect();
                    let turn = (p[2].0 - p[0].0) * (p[3].1 - p[1].1) - (p[2].1 - p[0].1) * (p[3].0 - p[1].0);
                    // one reversed horizontal axis mirrors the cell, and the turn with it
                    let mirrored = b.axes[0].reversed != b.axes[1].reversed;
                    fill_face(out, &corners, if (turn >= 0.0) != mirrored { top } else { bottom });
                }
                GridFill::Levels => {
                    let Some(l) = levels.as_ref() else { continue };
                    // the height at a point inside the cell (linear along its edges)
                    let height = |(x, y): (f64, f64)| {
                        let tx = (x - xy[0].0) / (xy[1].0 - xy[0].0);
                        let ty = (y - xy[0].1) / (xy[3].1 - xy[0].1);
                        (v[0] * (1.0 - tx) + v[1] * tx) * (1.0 - ty) + (v[3] * (1.0 - tx) + v[2] * tx) * ty
                    };
                    let (lo, hi) = v.iter().fold((f64::MAX, f64::MIN), |e, &v| (e.0.min(v), e.1.max(v)));
                    for band in 0..l.bands() {
                        let (from, to) = (l.boundary(band), l.boundary(band + 1));
                        if to < lo || from > hi {
                            continue;
                        }
                        let polygon = crate::field::band_polygon(&xy, &v, from, to);
                        if polygon.len() < 3 {
                            continue;
                        }
                        let points: Vec<[f64; 3]> = polygon.iter().map(|&p| unit(p.0, p.1, height(p))).collect();
                        fill_face(out, &points, color_at((from + to) / 2.0).unwrap_or(Color::WHITE));
                    }
                    // Heights beyond the scale are drawn in the colours `below` and `above`, as the 2D bands do
                    // (field.rs, `draw_bands`); without a colour they are left out.
                    let beyond = [
                        (lo < l.lo, l.color_beyond(field, false), f64::NEG_INFINITY, l.lo),
                        (hi > l.hi, l.color_beyond(field, true), l.hi, f64::INFINITY),
                    ];
                    for (outside, colour, from, to) in beyond {
                        let Some(colour) = colour.filter(|_| outside) else { continue };
                        let polygon = crate::field::band_polygon(&xy, &v, from, to);
                        if polygon.len() >= 3 {
                            let points: Vec<[f64; 3]> = polygon.iter().map(|&p| unit(p.0, p.1, height(p))).collect();
                            fill_face(out, &points, colour);
                        }
                    }
                }
            }
            if let Some(stroke) = &line {
                let edges =
                    [(0, 1, style.x_lines), (1, 2, style.y_lines), (3, 2, style.x_lines), (0, 3, style.y_lines)];
                let mut d = String::new();
                for (i, j, _) in edges.iter().filter(|e| e.2) {
                    let (p, q) = (page(geom, view(c, corners[*i])), page(geom, view(c, corners[*j])));
                    scene::move_to(&mut d, p.0, p.1);
                    scene::line_to(&mut d, q.0, q.1);
                }
                if !d.is_empty() {
                    out.push(Item::Path { d, fill: None, stroke: Some(stroke.clone()) });
                }
            }
            if let Some([along_x, along_y]) = style.sides {
                let floor = |p: [f64; 3]| [p[0], p[1], -1.0];
                // the way out of the data's low X and low Y sides in the box
                let [ox, oy] = [0, 1].map(|i| if b.axes[i].reversed { -1.0 } else { 1.0 });
                let walls = [
                    (r == 0, 0, 1, [0.0, -oy, 0.0], along_x),
                    (r + 2 == grid.rows, 3, 2, [0.0, oy, 0.0], along_x),
                    (k == 0, 0, 3, [-ox, 0.0, 0.0], along_y),
                    (k + 2 == grid.cols, 1, 2, [ox, 0.0, 0.0], along_y),
                ];
                for (_, i, j, normal, color) in walls.into_iter().filter(|w| w.0) {
                    if farness(c, normal) < 0.0 {
                        let side = [corners[i], corners[j], floor(corners[j]), floor(corners[i])];
                        fill_face(out, &side, color);
                    }
                }
            }
        }
    }
    if let Some(l) = levels.as_ref().filter(|_| field.scale.visible) {
        crate::field::draw_scale(overlay, field, grid, geom, l, env);
    }
}

/// The data box of a matrix: the layer's set scales, else the ranges of the grid.
fn grid_box(layer: &Layer, g: &crate::field::FieldGrid) -> Option<DataBox> {
    let coords = *layer.coords.space3d()?;
    let z = g.z.iter().filter(|v| v.is_finite()).fold((f64::MAX, f64::MIN), |e, &v| (e.0.min(v), e.1.max(v)));
    let extents = [g.extent(true), g.extent(false), z];
    let axes = [0, 1, 2].map(|i| {
        let axis = if i == 0 { &layer.x_axis } else { &layer.y_axis };
        resolve_box_axis(axis, extents[i], &coords, i, true)
    });
    (z.0 <= z.1).then_some(DataBox { axes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::graph::{Coords, Space3dScale};

    #[test]
    fn the_view_turns_and_tilts_the_cube() {
        let front = Space3dCoords { azimuth_deg: 0.0, elevation_deg: 0.0, ..Default::default() };
        assert_eq!(view(&front, [1.0, 1.0, 1.0]), (1.0, 1.0), "seen from the front, depth vanishes");
        let c = Space3dCoords::default();
        let corners = [-1.0, 1.0];
        for x in corners {
            for y in corners {
                for z in corners {
                    let (u, w) = view(&c, [x, y, z]);
                    let e = argos_core::template::SPACE3D_EXTENT;
                    assert!(u.abs() <= e && w.abs() <= e, "({x}, {y}, {z}) fits");
                }
            }
        }
        // Higher Z is higher on the page.
        assert!(view(&c, [0.0, 0.0, 1.0]).1 > view(&c, [0.0, 0.0, -1.0]).1);
    }

    #[test]
    fn a_3d_scatter_places_the_points_in_the_view_and_draws_the_box() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 5.0, 10.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 10.0, 20.0])).unwrap();
        let z = p.add_column(b, 0, Designation::Z, ColumnData::numeric(vec![0.0, 50.0, 100.0])).unwrap();
        p.column_mut(z).unwrap().long_name = "Height".into();
        let g = p.plot_columns(Template::Scatter3d, &[y]).unwrap();
        let graph = p.graph(g).unwrap();
        let layer = &graph.layers[0];
        assert!(layer.coords.space3d().is_some());
        assert_eq!((layer.plots[0].x, layer.plots[0].size_from), (Some(x), Some(z)));
        let c = *layer.coords.space3d().unwrap();
        let layers = crate::data::collect_graph(&p, graph);
        let pd = &layers[0].plots[0];
        // Each row is its X, Y and Z mapped into the data box's cube, then turned and tilted.
        let b = data_box(&p, layer).unwrap();
        let px = pd.x.as_deref().unwrap();
        for (r, v) in [[0.0, 0.0, 0.0], [5.0, 10.0, 50.0], [10.0, 20.0, 100.0]].iter().enumerate() {
            let want = view(&c, [b.unit(0, v[0]), b.unit(1, v[1]), b.unit(2, v[2])]);
            assert!((px[r] - want.0).abs() < 1e-9 && (pd.y[r] - want.1).abs() < 1e-9, "row {r}");
        }
        assert!(b.axes[2].min <= 0.0 && b.axes[2].max >= 100.0, "the Z range holds the data");
        assert!(pd.y[2] > pd.y[0], "higher Z is higher on the page");
        assert!(pd.size_z.is_none(), "Z sizes no symbol");
        let svg = crate::tests::svg_of(&p, g);
        let t = crate::tests::texts(&crate::tests::doc(&svg));
        for want in ["Height", "100", "20", "10"] {
            assert!(t.iter().any(|s| s == want), "{want} in {t:?}");
        }
        // The trajectory joins the points.
        let g = p.plot_columns(Template::Trajectory3d, &[y]).unwrap();
        assert_eq!(p.graph(g).unwrap().layers[0].plots[0].kind, argos_core::graph::PlotKind::LineSymbol);
    }

    #[test]
    fn z_error_bars_and_bars_from_the_floor() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 0.0, 1.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 1.0, 1.0])).unwrap();
        let z = p.add_column(b, 0, Designation::Z, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let e = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.5; 4])).unwrap();
        let g = p.plot_columns(Template::Scatter3dError, &[y]).unwrap();
        let graph = p.graph(g).unwrap();
        assert_eq!((graph.layers[0].plots[0].size_from, graph.layers[0].plots[0].y_error), (Some(z), Some(e)));
        let layers = crate::data::collect_graph(&p, graph);
        let pd = &layers[0].plots[0];
        let bx = data_box(&p, &graph.layers[0]).unwrap();
        let c = *graph.layers[0].coords.space3d().unwrap();
        let per_z = 2.0 * c.elevation_deg.to_radians().cos() / (bx.axes[2].max - bx.axes[2].min);
        let err = pd.err.as_deref().unwrap();
        assert!(err.iter().all(|v| (v - 0.5 * per_z).abs() < 1e-12), "{err:?}");

        let g = p.plot_columns(Template::Bars3d, &[y]).unwrap();
        let graph = p.graph(g).unwrap();
        let layers = crate::data::collect_graph(&p, graph);
        let pd = &layers[0].plots[0];
        let (floor, top) = pd.stack.as_ref().expect("bars stand on the floor");
        assert!(floor.iter().zip(top).all(|(f, t)| f < t));
        // Back to front: the depth falls along the drawn rows. A bar's floor is at
        // w = -cos e + depth sin e, so the floor itself falls too.
        let depth: Vec<f64> = floor
            .iter()
            .map(|w| (w + c.elevation_deg.to_radians().cos()) / c.elevation_deg.to_radians().sin())
            .collect();
        assert!(depth.windows(2).all(|w| w[0] >= w[1] - 1e-12), "{depth:?}");
    }

    #[test]
    fn the_slicer_hides_the_3d_bars_of_its_rows() {
        // T444: the bars are put in order from back to front; a hidden row's bar is left out wherever it goes.
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 0.0, 1.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 1.0, 1.0])).unwrap();
        p.add_column(b, 0, Designation::Z, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let names = ["a", "b", "b", "a"].iter().map(|s| s.to_string()).collect();
        let groups = p.add_column(b, 0, Designation::Y, ColumnData::text(names)).unwrap();
        let g = p.plot_columns(Template::Bars3d, &[y]).unwrap();
        let bars = |p: &Project| -> Vec<(f64, f64)> {
            let layers = crate::data::collect_graph(p, p.graph(g).unwrap());
            let pd = &layers[0].plots[0];
            let x = pd.x.as_deref().unwrap();
            pd.rows().map(|r| (x[r], pd.y[r])).filter(|(x, y)| x.is_finite() && y.is_finite()).collect()
        };
        let all = bars(&p);
        assert_eq!(all.len(), 4);
        // The places of the rows of 'a' (Z = 1 and 4), read from the points of the same columns.
        let scatter = p.plot_columns(Template::Scatter3d, &[y]).unwrap();
        let coords = p.graph(g).unwrap().layers[0].coords;
        p.graph_mut(scatter).unwrap().layers[0].coords = coords;
        let points = crate::data::collect_graph(&p, p.graph(scatter).unwrap());
        let place = |r: usize| (points[0].plots[0].x.as_deref().unwrap()[r], points[0].plots[0].y[r]);
        let mut want = vec![place(0), place(3)];
        drop(points);
        p.set_graph_slicer(g, groups, vec!["a".into()]).unwrap();
        let mut shown = bars(&p);
        let order = |a: &(f64, f64), b: &(f64, f64)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1));
        want.sort_by(order);
        shown.sort_by(order);
        assert_eq!(shown, want);
        p.clear_graph_slicer(g);
        assert_eq!(bars(&p), all);
    }

    #[test]
    fn vectors_3d_end_at_their_end_points_or_deltas() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        let col = |p: &mut Project, d, v: Vec<f64>| p.add_column(b, 0, d, ColumnData::numeric(v)).unwrap();
        col(&mut p, Designation::X, vec![0.0, 1.0]);
        let y = col(&mut p, Designation::Y, vec![0.0, 1.0]);
        col(&mut p, Designation::Z, vec![0.0, 1.0]);
        col(&mut p, Designation::Y, vec![0.5, 0.5]);
        col(&mut p, Designation::Y, vec![0.5, 0.5]);
        col(&mut p, Designation::Y, vec![2.0, 2.0]);
        for (template, end) in [(Template::Vector3dXyz, [0.5, 0.5, 2.0]), (Template::Vector3dDelta, [0.5, 0.5, 2.0])] {
            let g = p.plot_columns(template, &[y]).unwrap();
            let graph = p.graph(g).unwrap();
            let layer = &graph.layers[0];
            let c = *layer.coords.space3d().unwrap();
            let bx = data_box(&p, layer).unwrap();
            assert!(bx.axes[2].max >= 2.0, "the box holds the arrow ends");
            let layers = crate::data::collect_graph(&p, graph);
            let v = layers[0].plots[0].vector.as_ref().expect("vector data");
            let crate::vector_plot::VectorRows::Xy(rows) = &v.rows else { panic!("end points") };
            // Row 0 starts at (0, 0, 0): its end is the end columns, or the start plus the deltas.
            let want = view(&c, [bx.unit(0, end[0]), bx.unit(1, end[1]), bx.unit(2, end[2])]);
            assert!((rows[0].0 - want.0).abs() < 1e-9 && (rows[0].1 - want.1).abs() < 1e-9, "{template:?}");
            if template == Template::Vector3dDelta {
                let w1 = view(&c, [bx.unit(0, 1.5), bx.unit(1, 1.5), bx.unit(2, 3.0)]);
                assert!((rows[1].0 - w1.0).abs() < 1e-9 && (rows[1].1 - w1.1).abs() < 1e-9, "deltas add to row 1");
            }
        }
        // Too few columns after Y.
        let short = p.add_workbook("Short");
        p.add_column(short, 0, Designation::X, ColumnData::numeric(vec![1.0])).unwrap();
        let y2 = p.add_column(short, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        assert!(p.plot_columns(Template::Vector3dXyz, &[y2]).is_err());
    }

    #[test]
    fn xyy_puts_each_column_at_its_own_depth_and_walls_stand_on_the_floor() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        let ys: Vec<_> = (0..3)
            .map(|k| p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0 + k as f64; 3])).unwrap())
            .collect();
        for (k, y) in ys.iter().enumerate() {
            p.column_mut(*y).unwrap().long_name = format!("S{k}");
        }
        let g = p.plot_columns(Template::Walls3d, &ys).unwrap();
        let graph = p.graph(g).unwrap();
        let layer = &graph.layers[0];
        assert!(layer.coords.space3d().is_some_and(|c| c.xyy));
        assert_eq!(layer.plots.len(), 3);
        let bx = data_box(&p, layer).unwrap();
        // The depth axis: one tick per plot, the first plot farthest back (depth 3).
        assert_eq!(bx.axes[1].major, [1.0, 2.0, 3.0]);
        assert_eq!(bx.axes[1].labels, ["S2", "S1", "S0"]);
        let c = *layer.coords.space3d().unwrap();
        let layers = crate::data::collect_graph(&p, graph);
        for (k, pd) in layers[0].plots.iter().enumerate() {
            let depth = (3 - k) as f64;
            let want = view(&c, [bx.unit(0, 0.0), bx.unit(1, depth), bx.unit(2, 1.0 + k as f64)]);
            let px = pd.x.as_deref().unwrap();
            assert!((px[0] - want.0).abs() < 1e-9 && (pd.y[0] - want.1).abs() < 1e-9, "plot {k}");
            let (floor, top) = pd.stack.as_ref().expect("a wall stands on the floor");
            assert!(floor.iter().zip(top).all(|(f, t)| f < t));
        }
        let titles = titles(&p, layer);
        assert_eq!((titles[1].as_str(), titles[2].as_str()), ("", "S0"));
    }

    #[test]
    fn ribbons_are_strips_at_each_depth_drawn_back_to_front() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0, 3.0])).unwrap();
        let ys: Vec<_> = (0..2)
            .map(|k| {
                p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 3.0 + k as f64, 2.0, 4.0])).unwrap()
            })
            .collect();
        let g = p.plot_columns(Template::Ribbons3d, &ys).unwrap();
        let graph = p.graph(g).unwrap();
        let layer = &graph.layers[0];
        let c = *layer.coords.space3d().unwrap();
        assert!(c.xyy && c.ribbons);
        let bx = data_box(&p, layer).unwrap();
        let layers = crate::data::collect_graph(&p, graph);
        let geom = crate::layout::graph_geometry(&p, graph, &layers, &crate::FixedMetrics).remove(0);
        for (k, pd) in layers[0].plots.iter().enumerate() {
            assert!(pd.stack.is_none(), "a ribbon does not stand on the floor");
            let rows = pd.ribbon.as_ref().expect("a ribbon");
            let depth = (2 - k) as f64;
            // Row 1: a quarter step in front of and behind the plot's depth.
            let z = bx.unit(2, 3.0 + k as f64);
            let front = view(&c, [bx.unit(0, 1.0), bx.unit(1, depth - RIBBON_HALF), z]);
            let back = view(&c, [bx.unit(0, 1.0), bx.unit(1, depth + RIBBON_HALF), z]);
            let close = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
            assert!(close(rows[1].edges[0], front) && close(rows[1].edges[1], back), "plot {k}");
            // Three quads, farthest (largest X, as sin a > 0) first.
            let mut out = Vec::new();
            draw_ribbon(&mut out, pd, &geom);
            assert_eq!(out.len(), 3);
            let first_x = |item: &Item| match item {
                Item::Path { d, fill: Some(_), stroke: Some(_) } => {
                    d.trim_start_matches('M').split([' ', 'L']).next().unwrap().parse::<f64>().unwrap()
                }
                other => panic!("a filled and edged quad, not {other:?}"),
            };
            let xs: Vec<f64> = out.iter().map(first_x).collect();
            assert!(xs[0] > xs[1] && xs[1] > xs[2], "back to front: {xs:?}");
        }
    }

    #[test]
    fn set_scales_fix_the_box_and_points_outside_are_not_drawn() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::graph::Coords;
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        p.add_column(b, 0, Designation::Z, ColumnData::numeric(vec![1.0, 5.0, 9.0])).unwrap();
        let g = p.plot_columns(Template::Scatter3d, &[y]).unwrap();
        let auto = space3d_scales(&p, &p.graph(g).unwrap().layers[0]).unwrap();
        assert!(auto[2].0 <= 1.0 && auto[2].1 >= 9.0, "automatic Z: {auto:?}");
        if let Coords::Space3d(c) = &mut p.graph_mut(g).unwrap().layers[0].coords {
            c.scales[2] = Space3dScale { from: Some(0.0), to: Some(6.0), step: Some(2.0) };
        }
        let graph = p.graph(g).unwrap();
        let layer = &graph.layers[0];
        let bx = data_box(&p, layer).unwrap();
        assert_eq!((bx.axes[2].min, bx.axes[2].max), (0.0, 6.0));
        assert_eq!(bx.axes[2].major, [0.0, 2.0, 4.0, 6.0]);
        assert_eq!(space3d_scales(&p, layer).unwrap()[2], (0.0, 6.0, 2.0));
        let layers = crate::data::collect_graph(&p, graph);
        let pd = &layers[0].plots[0];
        // Z = 9 is above To = 6: that point is left out.
        assert!(pd.y[0].is_finite() && pd.y[1].is_finite() && pd.y[2].is_nan());
    }

    #[test]
    fn surfaces_join_the_points_into_triangles_drawn_back_to_front() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::graph::Surface3d;
        use argos_core::template::Template;
        // A 3 x 3 grid, plus a repeat of the first point (left out) and a point with no Z.
        let (mut xs, mut ys, mut zs) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..3 {
            for j in 0..3 {
                xs.push(i as f64);
                ys.push(j as f64);
                zs.push((i * j) as f64);
            }
        }
        xs.extend([0.0, 5.0]);
        ys.extend([0.0, 5.0]);
        zs.extend([7.0, f64::NAN]);
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
        p.add_column(b, 0, Designation::Z, ColumnData::numeric(zs)).unwrap();
        for (t, style) in [
            (Template::ColorMapSurface3d, Surface3d::ColorMap),
            (Template::ColorFillSurface3d, Surface3d::ColorFill),
            (Template::WireFrame3d, Surface3d::WireFrame),
            (Template::WireSurface3d, Surface3d::WireSurface),
            (Template::ColorMapProjection3d, Surface3d::ColorMapProjection),
        ] {
            let g = p.plot_columns(t, &[y]).unwrap();
            let graph = p.graph(g).unwrap();
            let layer = &graph.layers[0];
            assert_eq!(layer.coords.space3d().unwrap().surface, Some(style));
            // The mesh keeps the template's black line; the plot colour fills (red first).
            let plot = &layer.plots[0];
            assert_eq!(plot.line.color, argos_core::Color::BLACK);
            assert_eq!(plot.symbol.color, argos_core::Color::rgb(255, 0, 0));
            let layers = crate::data::collect_graph(&p, graph);
            let pd = &layers[0].plots[0];
            let s = pd.surface.as_ref().expect("a surface");
            // Nine distinct points on a grid make eight triangles; the Z range is 0..4.
            assert_eq!(s.triangles.len(), 8, "{t:?}");
            assert_eq!(s.z_range, (0.0, 4.0));
            let geom = crate::layout::graph_geometry(&p, graph, &layers, &crate::FixedMetrics).remove(0);
            let mut out = Vec::new();
            draw_surface(&mut out, pd, &geom);
            // A projection (T168) draws the triangles again on the floor first, with no mesh.
            if style == Surface3d::ColorMapProjection {
                assert_eq!(s.floor.len(), 8);
                // Every corner is a grid point seen at the floor of the box (Z unit -1).
                let c = *layer.coords.space3d().unwrap();
                let bx = data_box(&p, layer).unwrap();
                let grid: Vec<(f64, f64)> = (0..3)
                    .flat_map(|i| (0..3).map(move |j| (i as f64, j as f64)))
                    .map(|(x, y)| view(&c, [bx.unit(0, x), bx.unit(1, y), -1.0]))
                    .collect();
                let on_floor =
                    |q: &(f64, f64)| grid.iter().any(|g| (g.0 - q.0).abs() < 1e-9 && (g.1 - q.1).abs() < 1e-9);
                assert!(s.floor.iter().all(|(t, _)| t.iter().all(on_floor)));
                assert_eq!(out.len(), 16);
                assert!(
                    out[..8]
                        .iter()
                        .all(|i| matches!(i, Item::Path { fill: Some(f), stroke: Some(st), .. } if st.color == *f))
                );
                out.drain(..8);
            } else {
                assert!(s.floor.is_empty());
            }
            assert_eq!(out.len(), 8);
            let fills: Vec<_> =
                out.iter().map(|i| if let Item::Path { fill, .. } = i { *fill } else { None }).collect();
            match style {
                Surface3d::WireFrame => assert!(fills.iter().all(Option::is_none)),
                Surface3d::WireSurface => assert!(fills.iter().all(|f| *f == Some(argos_core::Color::WHITE))),
                Surface3d::ColorFill => assert!(fills.iter().all(|f| *f == Some(plot.symbol.color))),
                // Mean Z 0 (blue) to 4 (red): the colours differ.
                Surface3d::ColorMap | Surface3d::ColorMapProjection => {
                    assert!(fills.windows(2).any(|w| w[0] != w[1]))
                }
                // Walls, not triangles: their own test.
                Surface3d::XConstant | Surface3d::YConstant => unreachable!(),
            }
        }
        // Farthest first: at azimuth 40 the far corner is at the largest X and Y.
        let g = p.plot_columns(Template::ColorFillSurface3d, &[y]).unwrap();
        let graph = p.graph(g).unwrap();
        let layers = crate::data::collect_graph(&p, graph);
        let tris = &layers[0].plots[0].surface.as_ref().unwrap().triangles;
        // Z = X * Y: the far corner (2, 2) has the largest Z, the near corner (0, 0) the smallest.
        assert!(tris.first().unwrap().1 > tris.last().unwrap().1);
    }

    #[test]
    fn constant_with_base_draws_one_wall_per_x_or_y_value_back_to_front() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::graph::Surface3d;
        use argos_core::template::Template;
        // Three X values by four Y values, in a shuffled row order, and a point alone in X and Y (no wall).
        let mut rows = Vec::new();
        for j in [2, 0, 3, 1] {
            for i in 0..3 {
                rows.push((i as f64, j as f64, (i + j) as f64));
            }
        }
        rows.push((9.0, 9.0, 1.0));
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(rows.iter().map(|r| r.0).collect())).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(rows.iter().map(|r| r.1).collect())).unwrap();
        p.add_column(b, 0, Designation::Z, ColumnData::numeric(rows.iter().map(|r| r.2).collect())).unwrap();
        for (t, style, walls, points) in
            [(Template::XConstant3d, Surface3d::XConstant, 3, 4), (Template::YConstant3d, Surface3d::YConstant, 4, 3)]
        {
            let g = p.plot_columns(t, &[y]).unwrap();
            let graph = p.graph(g).unwrap();
            let layer = &graph.layers[0];
            let c = *layer.coords.space3d().unwrap();
            assert_eq!(c.surface, Some(style));
            let bx = data_box(&p, layer).unwrap();
            let layers = crate::data::collect_graph(&p, graph);
            let pd = &layers[0].plots[0];
            let s = pd.surface.as_ref().unwrap();
            assert!(s.triangles.is_empty());
            assert_eq!(s.walls.len(), walls, "{t:?}");
            // Each wall: the curve in order of the other coordinate, then the floor back.
            assert!(s.walls.iter().all(|w| w.len() == 2 * points));
            let at = |x: f64, y: f64, z: f64| view(&c, [bx.unit(0, x), bx.unit(1, y), bx.unit(2, z)]);
            let floor = |x: f64, y: f64| view(&c, [bx.unit(0, x), bx.unit(1, y), -1.0]);
            let close = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
            // The last wall is the nearest: X = 0 (or Y = 0) at azimuth 40.
            let near = s.walls.last().unwrap();
            if style == Surface3d::XConstant {
                assert!(close(near[0], at(0.0, 0.0, 0.0)) && close(near[3], at(0.0, 3.0, 3.0)));
                assert!(close(near[4], floor(0.0, 3.0)) && close(near[7], floor(0.0, 0.0)));
            } else {
                assert!(close(near[0], at(0.0, 0.0, 0.0)) && close(near[2], at(2.0, 0.0, 2.0)));
            }
            let geom = crate::layout::graph_geometry(&p, graph, &layers, &crate::FixedMetrics).remove(0);
            let mut out = Vec::new();
            draw_surface(&mut out, pd, &geom);
            assert_eq!(out.len(), walls);
            assert!(
                out.iter().all(
                    |i| matches!(i, Item::Path { fill: Some(f), stroke: Some(_), .. } if *f == pd.plot.symbol.color)
                )
            );
        }
    }

    #[test]
    fn every_turn_and_tilt_keeps_the_points_inside_the_frame() {
        // T172: the view can be turned all round and tilted from the side to above.
        use argos_core::column::{ColumnData, Designation};
        use argos_core::graph::Coords;
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0, 3.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![3.0, 1.0, 2.0, 0.0])).unwrap();
        p.add_column(b, 0, Designation::Z, ColumnData::numeric(vec![1.0, 5.0, 9.0, 2.0])).unwrap();
        let g = p.plot_columns(Template::Bars3d, &[y]).unwrap();
        for azimuth in [-180.0, -120.0, -45.0, 0.0, 40.0, 90.0, 135.0, 180.0] {
            for elevation in [0.0, 25.0, 60.0, 90.0] {
                if let Coords::Space3d(c) = &mut p.graph_mut(g).unwrap().layers[0].coords {
                    (c.azimuth_deg, c.elevation_deg) = (azimuth, elevation);
                }
                let graph = p.graph(g).unwrap();
                let layers = crate::data::collect_graph(&p, graph);
                let pd = &layers[0].plots[0];
                let x = pd.x.as_deref().unwrap();
                // The turned cube stays within the hidden axes' -1.8..1.8 (SPACE3D_EXTENT).
                for (u, w) in x.iter().zip(pd.y.iter()) {
                    assert!(u.abs() <= 1.8 && w.abs() <= 1.8, "{azimuth}/{elevation}: ({u}, {w})");
                }
                let scene = crate::layout::build_scene(&p, g, &crate::FixedMetrics).unwrap();
                assert!(!scene.layers[0].grid.is_empty(), "the box is drawn at {azimuth}/{elevation}");
            }
        }
    }

    #[test]
    fn a_ternary_surface_stands_on_the_triangle_with_the_height_as_z() {
        // T173: X, Y and Z are the parts, the column after Z the height.
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let (mut a, mut bb, mut cc, mut h) = (vec![], vec![], vec![], vec![]);
        for i in 0..=4 {
            for j in 0..=(4 - i) {
                // Parts that do not sum to 1 are normalised.
                a.push(2.0 * i as f64);
                bb.push(2.0 * j as f64);
                cc.push(2.0 * (4 - i - j) as f64);
                h.push((i * j) as f64);
            }
        }
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        let xa = p.add_column(b, 0, Designation::X, ColumnData::numeric(a)).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(bb)).unwrap();
        let zc = p.add_column(b, 0, Designation::Y, ColumnData::numeric(cc)).unwrap();
        let hc = p.add_column(b, 0, Designation::Y, ColumnData::numeric(h)).unwrap();
        let g = p.plot_columns(Template::TernarySurface3d, &[y]).unwrap();
        let graph = p.graph(g).unwrap();
        let layer = &graph.layers[0];
        let c = *layer.coords.space3d().unwrap();
        assert!(c.ternary && c.surface == Some(argos_core::graph::Surface3d::ColorMap));
        let plot = &layer.plots[0];
        assert_eq!((plot.x, plot.size_from, plot.color_from), (Some(xa), Some(zc), Some(hc)));
        let (x, yv, z) = xyz(&p, layer, plot).unwrap();
        // Row 0 is all Z (the front left corner), the last row all X (front right); the height is Z.
        assert_eq!((x[0], yv[0]), TERNARY_Z);
        let last = x.len() - 1;
        assert!((x[last] - TERNARY_X.0).abs() < 1e-12 && (yv[last] - TERNARY_X.1).abs() < 1e-12);
        assert_eq!(z[6], 1.0);
        let bx = data_box(&p, layer).unwrap();
        assert_eq!((bx.axes[0].min, bx.axes[0].max, bx.axes[1].min, bx.axes[1].max), (-1.0, 1.0, -1.0, 1.0));
        assert!(bx.axes[0].major.is_empty());
        // 15 points on the triangle: 16 triangles.
        let layers = crate::data::collect_graph(&p, graph);
        assert_eq!(layers[0].plots[0].surface.as_ref().unwrap().triangles.len(), 16);
        // The prism: 3 x 4 grid lines and 9 edges, plus the back side's labels.
        let scene = crate::layout::build_scene(&p, g, &crate::FixedMetrics).unwrap();
        assert!(scene.layers[0].grid.len() >= 21);
    }

    #[test]
    fn origins_camera_turns_the_axes_as_origin_stores_them_and_fills_the_height() {
        // The matrices Origin stores behind the angles of its matrix and XYY templates.
        let camera = |rotation_deg| Camera3d { rotation_deg, distance: None, lengths: [1.0; 3] };
        for (angles, want) in [
            ([12.1, -10.2, -38.9], [[0.7659, -0.1771, 0.6180], [0.6429, 0.2063, -0.7376], [0.0031, 0.9623, 0.2719]]),
            ([67.5, 21.3, 138.7], [[-0.6999, 0.3633, -0.6149], [-0.0004, 0.8608, 0.5090], [0.7142, 0.3565, -0.6023]]),
        ] {
            let rows = camera_rows(&camera(angles), false);
            for (row, want) in rows.iter().zip(want) {
                assert!(row.iter().zip(want).all(|(a, b)| (a - b).abs() < 3e-4), "{angles:?}: {rows:?}");
            }
        }
        let c = Space3dCoords {
            camera: Some(Camera3d { distance: Some(6.5), ..camera([12.1, -10.2, -38.9]) }),
            ..Default::default()
        };
        let corners: Vec<(f64, f64)> =
            (0..8).map(|k| view(&c, [0, 1, 2].map(|i| if k >> i & 1 == 1 { 1.0 } else { -1.0 }))).collect();
        let range =
            |v: Vec<f64>| (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max));
        let (lo, hi) = range(corners.iter().map(|p| p.1).collect());
        assert!((lo + 1.0).abs() < 1e-12 && (hi - 1.0).abs() < 1e-12);
        let (lo, hi) = range(corners.iter().map(|p| p.0).collect());
        assert!((lo + hi).abs() < 1e-12, "centred across");
    }

    #[test]
    fn a_matrix_is_drawn_as_cells_from_the_back_and_as_bars() {
        use argos_core::graph::{FieldSource, Grid3d};
        use argos_core::template::FieldTemplate;
        let mut p = Project::new();
        let id = p.add_matrix_book("Book");
        let sheet = &mut p.matrix_book_mut(id).unwrap().sheets[0];
        *sheet = argos_core::matrix::MatrixSheet::from_values(
            "S",
            0,
            3,
            4,
            (0..12).map(f64::from).collect(),
            (0.0, 3.0),
            (0.0, 2.0),
        )
        .unwrap();
        let source = FieldSource::Matrix { window: id, sheet: 0 };
        let mut g = FieldTemplate::ContourFill.new_graph(argos_core::WindowId(0), "G", source);
        let grid = |bars| Grid3d {
            fill: GridFill::Color { top: Color::WHITE, bottom: Color::WHITE },
            line_color: Color::BLACK,
            line_width_pt: 0.5,
            x_lines: true,
            y_lines: true,
            sides: None,
            bars,
        };
        let camera = Camera3d { rotation_deg: [12.1, -10.2, -38.9], distance: Some(6.5), lengths: [1.0; 3] };
        for (bars, faces) in [(None, 6), (Some([0.5, 0.5]), 12 * 3)] {
            g.layers[0].coords =
                Coords::Space3d(Space3dCoords { camera: Some(camera), grid: Some(grid(bars)), ..Default::default() });
            let field = g.layers[0].field.as_ref().unwrap();
            let data = crate::field::resolve(&p, field, argos_core::contour_mesh::ContourPlane::Flat).unwrap();
            let layers = crate::data::collect_graph(&p, &g);
            let geom = crate::layout::graph_geometry(&p, &g, &layers, &crate::FixedMetrics).remove(0);
            let (mut out, mut over) = (Vec::new(), Vec::new());
            let env = crate::field::Env { page: &g.page, measurer: &crate::FixedMetrics };
            draw_grid3d(&mut out, &mut over, &g.layers[0], &data, &geom, g.layers[0].coords.space3d().unwrap(), &env);
            let filled = out.iter().filter(|i| matches!(i, Item::Path { fill: Some(_), .. })).count();
            assert_eq!(filled, faces, "{bars:?}");
        }
    }

    #[test]
    fn a_colour_mapped_surface_paints_values_beyond_its_levels_in_below_and_above() {
        use argos_core::graph::{FieldSource, Grid3d, LevelTable};
        use argos_core::template::FieldTemplate;
        let mut p = Project::new();
        let id = p.add_matrix_book("Book");
        let sheet = &mut p.matrix_book_mut(id).unwrap().sheets[0];
        *sheet = argos_core::matrix::MatrixSheet::from_values(
            "S",
            0,
            3,
            4,
            (0..12).map(f64::from).collect(),
            (0.0, 3.0),
            (0.0, 2.0),
        )
        .unwrap();
        let source = FieldSource::Matrix { window: id, sheet: 0 };
        let mut g = FieldTemplate::ContourFill.new_graph(argos_core::WindowId(0), "G", source);
        // The values run from 0 to 11; the levels 3 and 6 leave the values below 3 and above 6 out of the bands.
        let (below, mid, above) = (Color::rgb(0, 0, 255), Color::rgb(255, 0, 0), Color::rgb(0, 255, 0));
        g.layers[0].field.as_mut().unwrap().table = Some(LevelTable {
            values: vec![3.0, 6.0],
            colors: vec![mid],
            below: Some(below),
            above: Some(above),
            missing: None,
            lines: Vec::new(),
            labels: Vec::new(),
        });
        let camera = Camera3d { rotation_deg: [12.1, -10.2, -38.9], distance: Some(6.5), lengths: [1.0; 3] };
        let grid = Grid3d {
            fill: GridFill::Levels,
            line_color: Color::BLACK,
            line_width_pt: 0.0,
            x_lines: false,
            y_lines: false,
            sides: None,
            bars: None,
        };
        g.layers[0].coords =
            Coords::Space3d(Space3dCoords { camera: Some(camera), grid: Some(grid), ..Default::default() });
        let field = g.layers[0].field.as_ref().unwrap();
        let data = crate::field::resolve(&p, field, argos_core::contour_mesh::ContourPlane::Flat).unwrap();
        let layers = crate::data::collect_graph(&p, &g);
        let geom = crate::layout::graph_geometry(&p, &g, &layers, &crate::FixedMetrics).remove(0);
        let (mut out, mut over) = (Vec::new(), Vec::new());
        let env = crate::field::Env { page: &g.page, measurer: &crate::FixedMetrics };
        draw_grid3d(&mut out, &mut over, &g.layers[0], &data, &geom, g.layers[0].coords.space3d().unwrap(), &env);
        let filled = |c: Color| out.iter().filter(|i| matches!(i, Item::Path { fill: Some(f), .. } if *f == c)).count();
        assert!(filled(mid) > 0, "the band between the levels");
        assert!(filled(below) > 0, "the values below the lowest level");
        assert!(filled(above) > 0, "the values above the highest level");
    }

    #[test]
    fn a_reversed_or_log_axis_moves_the_points_not_the_box() {
        let mut c = Space3dCoords::default();
        c.scales[0] = Space3dScale { from: Some(-2.0), to: Some(2.0), step: None };
        c.scales[2] = Space3dScale { from: Some(1.0), to: Some(100.0), step: None };
        (c.reversed[0], c.kinds[2]) = (true, ScaleKind::Log10);
        let axis = plain_axis();
        let b = DataBox { axes: [0, 1, 2].map(|i| resolve_box_axis(&axis, (0.0, 1.0), &c, i, true)) };
        assert_eq!((b.unit(0, -2.0), b.unit(0, 2.0)), (1.0, -1.0));
        assert!(b.unit(2, 10.0).abs() < 1e-9);
        // a log axis has no zero: walls and bars stand on its lower limit
        assert_eq!(b.zero(&Space3dCoords::default()), -1.0);
    }

    #[test]
    fn a_base_behind_the_eye_is_pulled_in_front_of_it() {
        use argos_core::graph::Camera3d;
        // the usual view of an OpenGL graph; the zero of a Z axis from -70 to -60 lies at 13 in the cube, on the eye's side
        let mut c = Space3dCoords::default();
        c.scales[2] = Space3dScale { from: Some(-70.0), to: Some(-60.0), step: None };
        c.camera = Some(Camera3d { rotation_deg: [12.1, -10.2, -38.9], distance: Some(6.5), lengths: [1.0; 3] });
        let axis = plain_axis();
        let b = DataBox { axes: [0, 1, 2].map(|i| resolve_box_axis(&axis, (0.0, 1.0), &c, i, true)) };
        let z = b.zero(&c);
        assert!(z > 0.0 && z < 13.0, "{z}");
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let (u, v) = view(&c, [x, y, z]);
            assert!(u.is_finite() && v.is_finite() && u.abs() < 10.0 && v.abs() < 10.0, "{u} {v}");
        }
    }

    #[test]
    fn a_base_away_from_the_eye_stays_where_the_zero_is() {
        use argos_core::graph::Camera3d;
        // XYY walls, the Z axis from 5 to 10: the zero lies at -3 in the cube, on the far side of an eye at 3
        let mut c = Space3dCoords { xyy: true, ..Default::default() };
        c.scales[2] = Space3dScale { from: Some(5.0), to: Some(10.0), step: None };
        c.camera = Some(Camera3d { rotation_deg: [67.5, 21.3, 138.7], distance: Some(3.0), lengths: [1.0; 3] });
        let axis = plain_axis();
        let b = DataBox { axes: [0, 1, 2].map(|i| resolve_box_axis(&axis, (0.0, 1.0), &c, i, true)) };
        assert!((b.zero(&c) + 3.0).abs() < 1e-9, "{}", b.zero(&c));
    }

    #[test]
    fn bars_and_walls_reach_from_zero_to_values_on_either_side() {
        let mut c = Space3dCoords::default();
        c.scales[2] = Space3dScale { from: Some(4.0), to: Some(14.0), step: None };
        let axis = plain_axis();
        let b = DataBox { axes: [0, 1, 2].map(|i| resolve_box_axis(&axis, (0.0, 1.0), &c, i, true)) };
        // zero lies below the box
        assert!((b.zero(&Space3dCoords::default()) + 1.8).abs() < 1e-9);
        let [top, bottom, ..] = bar_block([0.1, -0.1], [0.0, 0.1], 0.0, -0.5);
        assert!(top.0.iter().all(|p| p[2] == 0.0) && bottom.0.iter().all(|p| p[2] == -0.5));
        assert_eq!(wall_parts((0.0, 1.0), (1.0, -1.0), 0.0), [((0.0, 1.0), (0.5, 0.0)), ((0.5, 0.0), (1.0, -1.0))]);
        assert_eq!(wall_parts((1.0, 2.0), (0.0, 1.0), 0.0), [((0.0, 1.0), (1.0, 2.0))]);
    }

    #[test]
    fn box_edges_turn_with_the_view_and_stay_in_the_frame() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        p.add_column(b, 0, Designation::Z, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        let g = p.plot_columns(Template::Scatter3d, &[y]).unwrap();
        let geom = &crate::layout_geometry(&p, g).unwrap()[0];
        let c = *p.graph(g).unwrap().layers[0].coords.space3d().unwrap();
        let edges =
            |azimuth_deg, elevation_deg| space3d_box_edges(geom, &Space3dCoords { azimuth_deg, elevation_deg, ..c });
        let f = geom.frame;
        let inside = |q: &(f64, f64)| {
            q.0 >= f.x - 1e-9 && q.0 <= f.x + f.w + 1e-9 && q.1 >= f.y - 1e-9 && q.1 <= f.y + f.h + 1e-9
        };
        // Seen from the front and level, the box is a square: the edges along Y collapse to points.
        let flat = edges(0.0, 0.0);
        assert!(flat.iter().flatten().all(inside));
        let points = flat.iter().filter(|e| (e[0].0 - e[1].0).abs() < 1e-9 && (e[0].1 - e[1].1).abs() < 1e-9);
        assert_eq!(points.count(), 4, "the four edges along Y");
        // Turned and tilted, no edge is a point, and the edges are other points.
        let turned = edges(40.0, 25.0);
        assert!(turned.iter().flatten().all(inside));
        assert!(turned.iter().all(|e| (e[0].0 - e[1].0).abs() > 1e-9 || (e[0].1 - e[1].1).abs() > 1e-9));
        assert_ne!(flat, turned);
    }

    #[test]
    fn set_titles_name_the_axes_and_an_empty_one_draws_nothing() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 5.0, 10.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 10.0, 20.0])).unwrap();
        let z = p.add_column(b, 0, Designation::Z, ColumnData::numeric(vec![0.0, 50.0, 100.0])).unwrap();
        p.column_mut(z).unwrap().long_name = "Height".into();
        p.column_mut(x).unwrap().long_name = "Span".into();
        p.column_mut(y).unwrap().long_name = "Width".into();
        let g = p.plot_columns(Template::Scatter3d, &[y]).unwrap();
        let svg_texts = |p: &Project| crate::tests::texts(&crate::tests::doc(&crate::tests::svg_of(p, g)));
        // Automatic titles: the column names, as before any title is set.
        let t = svg_texts(&p);
        for want in ["Span", "Width", "Height"] {
            assert!(t.iter().any(|s| s == want), "{want} in {t:?}");
        }
        {
            let layer = &mut p.graph_mut(g).unwrap().layers[0];
            layer.x_axis.title = Some("Time".into());
            layer.y_axis.title = Some("Depth".into());
            layer.z_title = Some("Load".into());
        }
        let t = svg_texts(&p);
        for want in ["Time", "Depth", "Load"] {
            assert!(t.iter().any(|s| s == want), "{want} in {t:?}");
        }
        // The Y column stays in the legend, so only the X and Z names are gone.
        for gone in ["Span", "Height"] {
            assert!(!t.iter().any(|s| s == gone), "{gone} still in {t:?}");
        }
        // An empty title draws nothing; the automatic name is only used when no title is set.
        p.graph_mut(g).unwrap().layers[0].z_title = Some(String::new());
        let t = svg_texts(&p);
        assert!(!t.iter().any(|s| s == "Load" || s == "Height"), "{t:?}");
        assert_eq!(space3d_titles(&p, &p.graph(g).unwrap().layers[0])[2], "Height");
    }

    #[test]
    fn xyy_takes_no_y_title_from_its_axis_but_a_z_title() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        let ys: Vec<_> = (0..2)
            .map(|k| p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0 + k as f64; 3])).unwrap())
            .collect();
        let g = p.plot_columns(Template::Walls3d, &ys).unwrap();
        {
            let layer = &mut p.graph_mut(g).unwrap().layers[0];
            layer.x_axis.title = Some("Time".into());
            layer.y_axis.title = Some("Depth".into());
            layer.z_title = Some("Load".into());
        }
        let graph = p.graph(g).unwrap();
        let t = titles(&p, &graph.layers[0]);
        assert_eq!(t[0], "Time");
        assert_eq!(t[1], "", "the depth axis names its plots");
        assert_eq!(t[2], "Load");
    }

    #[test]
    fn a_ternary_takes_its_titles_and_its_height_is_the_colour_column() {
        use argos_core::column::{ColumnData, Designation};
        use argos_core::template::Template;
        let (mut a, mut bb, mut cc, mut h) = (vec![], vec![], vec![], vec![]);
        for i in 0..=4 {
            for j in 0..=(4 - i) {
                a.push(2.0 * i as f64);
                bb.push(2.0 * j as f64);
                cc.push(2.0 * (4 - i - j) as f64);
                h.push((i * j) as f64);
            }
        }
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        let xa = p.add_column(b, 0, Designation::X, ColumnData::numeric(a)).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(bb)).unwrap();
        let zc = p.add_column(b, 0, Designation::Y, ColumnData::numeric(cc)).unwrap();
        let hc = p.add_column(b, 0, Designation::Y, ColumnData::numeric(h)).unwrap();
        p.column_mut(xa).unwrap().long_name = "Span".into();
        p.column_mut(y).unwrap().long_name = "Width".into();
        p.column_mut(zc).unwrap().long_name = "Part".into();
        p.column_mut(hc).unwrap().long_name = "Height".into();
        let g = p.plot_columns(Template::TernarySurface3d, &[y]).unwrap();
        let svg_texts = |p: &Project| crate::tests::texts(&crate::tests::doc(&crate::tests::svg_of(p, g)));
        // Automatic: the corners and the height name their columns, the height being the colour column.
        let t = svg_texts(&p);
        for want in ["Span", "Width", "Part", "Height"] {
            assert!(t.iter().any(|s| s == want), "{want} in {t:?}");
        }
        assert_eq!(space3d_titles(&p, &p.graph(g).unwrap().layers[0])[2], "Height");
        {
            let layer = &mut p.graph_mut(g).unwrap().layers[0];
            layer.x_axis.title = Some("Time".into());
            layer.y_axis.title = Some("Depth".into());
            layer.z_title = Some("Load".into());
        }
        // The set titles replace the X and Y corner names and the height; the third corner keeps its column.
        let t = svg_texts(&p);
        for want in ["Time", "Depth", "Load", "Part"] {
            assert!(t.iter().any(|s| s == want), "{want} in {t:?}");
        }
        // The Y column stays in the legend, so only the X and height names are gone.
        for gone in ["Span", "Height"] {
            assert!(!t.iter().any(|s| s == gone), "{gone} still in {t:?}");
        }
    }

    #[test]
    fn an_imported_matrix_names_its_axes_as_the_view_draws_them() {
        use argos_core::graph::{FieldSource, Grid3d};
        use argos_core::template::FieldTemplate;
        let mut p = Project::new();
        let id = p.add_matrix_book("Book");
        let sheet = &mut p.matrix_book_mut(id).unwrap().sheets[0];
        *sheet = argos_core::matrix::MatrixSheet::from_values(
            "S",
            0,
            3,
            4,
            (0..12).map(f64::from).collect(),
            (0.0, 3.0),
            (0.0, 2.0),
        )
        .unwrap();
        let source = FieldSource::Matrix { window: id, sheet: 0 };
        let mut g = FieldTemplate::ContourFill.new_graph(argos_core::WindowId(0), "G", source);
        let grid = Grid3d {
            fill: GridFill::Color { top: Color::WHITE, bottom: Color::WHITE },
            line_color: Color::BLACK,
            line_width_pt: 0.5,
            x_lines: true,
            y_lines: true,
            sides: None,
            bars: None,
        };
        let camera = Camera3d { rotation_deg: [12.1, -10.2, -38.9], distance: Some(6.5), lengths: [1.0; 3] };
        g.layers[0].coords =
            Coords::Space3d(Space3dCoords { camera: Some(camera), grid: Some(grid), ..Default::default() });
        let layer = &g.layers[0];
        // The names the view draws: the matrix's own, and 'X Axis Title' and so on where it names none.
        let field = layer.field.as_ref().unwrap();
        let drawn = crate::field::resolve(&p, field, argos_core::contour_mesh::ContourPlane::Flat).unwrap();
        let want: Vec<String> = [drawn.x_label, drawn.y_label, drawn.z_label]
            .into_iter()
            .zip(["X", "Y", "Z"])
            .map(|(name, axis)| if name.is_empty() { format!("{axis} Axis Title") } else { name })
            .collect();
        assert_eq!(space3d_titles(&p, layer).to_vec(), want);
        assert!(want.iter().all(|s| !s.is_empty()));
    }

    fn plain_axis() -> Axis {
        let source = argos_core::graph::FieldSource::Matrix { window: argos_core::WindowId(0), sheet: 0 };
        let g = argos_core::template::FieldTemplate::ContourFill.new_graph(argos_core::WindowId(0), "G", source);
        g.layers[0].x_axis.clone()
    }
}
