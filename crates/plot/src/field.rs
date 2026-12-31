//! Heat maps and contour plots of matrices and of XYZ columns. The rules (levels, colours, the
//! colour scale, what was measured in Origin 2016) are in `docs/spec/matrices.md`, section
//! "Graphs".

use crate::LayerGeometry;
use crate::Rect;
use crate::fonts::TextMeasurer;
use crate::plots::line_stroke;
use crate::scene::{Anchor, Item, Stroke, line_to, move_to};
use crate::text;
use argos_core::contour_mesh::{ContourData, ContourMesh, ContourPlane};
use argos_core::graph::{
    FieldKind, FieldPalette, FieldPlot, FieldSource, Font, LevelTable, LineStyle, Page, ScaleLabels,
};
use argos_core::matrix::spaced;
use argos_core::matrix_convert::xyz_to_matrix;
use argos_core::{Color, Project};
use std::collections::HashMap;

mod mesh;

/// The numbers of a field with the coordinates of its columns and rows, or the triangles of scattered points.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldGrid {
    pub rows: usize,
    pub cols: usize,
    pub x_from: f64,
    pub x_to: f64,
    pub y_from: f64,
    pub y_to: f64,
    /// Row by row.
    pub z: Vec<f64>,
    pub x_label: String,
    pub y_label: String,
    pub z_label: String,
    /// Blocks around the cell centres (a heat map) instead of contours.
    pub cells: bool,
    /// A contour drawn on triangles: there are no rows and columns then, and the coordinates above are the range
    /// of the points.
    pub mesh: Option<Box<ContourMesh>>,
    /// Set by `wrap_full_circle` when the grid goes once round a circle: `Some(true)` for the columns (angles on X),
    /// `Some(false)` for the rows. The last column (row) is then at the same place as the first: a copy of it, or the
    /// data's own values a full turn on.
    pub wrapped: Option<bool>,
}

impl FieldGrid {
    /// Closes a polar grid round the circle (T399): when the angles (the columns when `angle_on_x`, else
    /// the rows) are even steps in degrees that stop one step short of a full turn, the first column (row)
    /// is repeated one step past the last, so the wedge from the last angle back to the first is filled.
    /// Angles that already go a full turn (`circle` in the layer's unit: 0 to 360) keep their values and are only
    /// marked as closed.
    pub fn wrap_full_circle(&mut self, angle_on_x: bool, circle: f64) {
        let (from, to, n) =
            if angle_on_x { (self.x_from, self.x_to, self.cols) } else { (self.y_from, self.y_to, self.rows) };
        if n < 2 {
            return;
        }
        if ((to - from).abs() - circle).abs() < 1e-6 * circle {
            self.wrapped = Some(angle_on_x);
            return;
        }
        let step = (to - from) / (n - 1) as f64;
        if !(step > 0.0 && ((to + step - from) - 360.0).abs() < 1e-6 * 360.0) {
            return;
        }
        if angle_on_x {
            let cols = self.cols;
            let mut z = Vec::with_capacity(self.rows * (cols + 1));
            for r in 0..self.rows {
                z.extend_from_slice(&self.z[r * cols..(r + 1) * cols]);
                z.push(self.z[r * cols]);
            }
            self.z = z;
            self.cols += 1;
            self.x_to = to + step;
            self.wrapped = Some(true);
        } else {
            let first: Vec<f64> = self.z[..self.cols].to_vec();
            self.z.extend(first);
            self.rows += 1;
            self.y_to = to + step;
            self.wrapped = Some(false);
        }
    }

    pub fn x_at(&self, c: usize) -> f64 {
        spaced(self.x_from, self.x_to, c, self.cols)
    }

    pub fn y_at(&self, r: usize) -> f64 {
        spaced(self.y_from, self.y_to, r, self.rows)
    }

    fn step(from: f64, to: f64, n: usize) -> f64 {
        if n > 1 { (to - from) / (n - 1) as f64 } else { 1.0 }
    }

    /// The part of an axis the field covers: the coordinates of the first and last column (or
    /// row), widened by half a cell on both sides for blocks.
    pub fn extent(&self, x_axis: bool) -> (f64, f64) {
        let (from, to, n) =
            if x_axis { (self.x_from, self.x_to, self.cols) } else { (self.y_from, self.y_to, self.rows) };
        let (lo, hi) = (from.min(to), from.max(to));
        if self.cells {
            let half = Self::step(from, to, n).abs() / 2.0;
            (lo - half, hi + half)
        } else {
            (lo, hi)
        }
    }

    pub(crate) fn at(&self, r: usize, c: usize) -> f64 {
        self.z[r * self.cols + c]
    }

    fn z_range(&self) -> Option<(f64, f64)> {
        let mut r: Option<(f64, f64)> = None;
        let z = self.mesh.as_ref().map_or(&self.z, |m| &m.mesh.z);
        for &v in z.iter().filter(|v| v.is_finite()) {
            r = Some(r.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v))));
        }
        r
    }
}

/// The numbers a layer draws its contour from: `resolve`, and a polar grid closed round the circle (T399) as the
/// drawing has it, so that the extracted lines are the drawn ones.
pub(crate) fn drawn_grid(project: &Project, field: &FieldPlot, layer: &argos_core::graph::Layer) -> Option<FieldGrid> {
    let mut grid = resolve(project, field, ContourPlane::of(layer))?;
    if let Some(polar) = layer.coords.polar()
        && !polar.radar
    {
        grid.wrap_full_circle(polar.radius == argos_core::graph::RadiusColumn::Y, polar.angle_unit.circle());
    }
    Some(grid)
}

/// Whether a layer is a contour plot whose lines can be extracted: a contour of a field, not a 3D surface.
pub fn is_contour_layer(layer: &argos_core::graph::Layer) -> bool {
    layer.coords.space3d().is_none() && layer.field.as_ref().is_some_and(|f| f.kind == FieldKind::Contour)
}

/// Reads the field's numbers from the project; `None` when the source is missing, empty, or XYZ
/// columns that do not form a grid for a heat map or a surface for a contour. `plane` is the layer's.
pub(crate) fn resolve(project: &Project, field: &FieldPlot, plane: ContourPlane) -> Option<FieldGrid> {
    let cells = field.kind == FieldKind::Cells;
    match &field.source {
        FieldSource::Matrix { window, sheet } => {
            let s = project.matrix_book(*window)?.sheets.get(*sheet)?;
            let z = s.values();
            if z.is_empty() {
                return None;
            }
            Some(FieldGrid {
                rows: s.rows,
                cols: s.cols,
                x_from: s.x_from,
                x_to: s.x_to,
                y_from: s.y_from,
                y_to: s.y_to,
                z: z.to_vec(),
                x_label: s.x.title(),
                y_label: s.y.title(),
                z_label: s.z.title(),
                cells,
                mesh: None,
                wrapped: None,
            })
        }
        FieldSource::Cells { columns, first_row, end_row, rows_along_x } => {
            let columns: Vec<Option<&[f64]>> = columns.iter().map(|&c| project.numeric(c)).collect();
            let (across, up) = (columns.len(), end_row.checked_sub(*first_row)?);
            let value = |column: usize, row: usize| {
                columns[column].and_then(|v| v.get(first_row + row)).copied().unwrap_or(f64::NAN)
            };
            let (rows, cols) = if *rows_along_x { (across, up) } else { (up, across) };
            if rows == 0 || cols == 0 || rows.saturating_mul(cols) > argos_core::matrix::MAX_CELLS {
                return None;
            }
            let z = (0..rows)
                .flat_map(|r| (0..cols).map(move |c| (r, c)))
                .map(|(r, c)| if *rows_along_x { value(r, c) } else { value(c, r) })
                .collect();
            Some(FieldGrid {
                rows,
                cols,
                x_from: 1.0,
                x_to: cols as f64,
                y_from: 1.0,
                y_to: rows as f64,
                z,
                x_label: String::new(),
                y_label: String::new(),
                z_label: String::new(),
                cells,
                mesh: None,
                wrapped: None,
            })
        }
        FieldSource::Xyz { x, y, z } | FieldSource::Ternary { a: x, b: y, z, .. } => {
            let data = if cells {
                let grid = xyz_to_matrix(project.numeric(*x)?, project.numeric(*y)?, project.numeric(*z)?, "").ok()?;
                ContourData::Grid(Box::new(grid))
            } else {
                ContourData::read(project, field, plane).ok()?
            };
            let label = |id| project.column(id).map(|c| c.axis_title()).unwrap_or_default();
            let (x_label, y_label, z_label) = (label(*x), label(*y), label(*z));
            Some(match data {
                ContourData::Grid(m) => FieldGrid {
                    rows: m.rows,
                    cols: m.cols,
                    x_from: m.x_from,
                    x_to: m.x_to,
                    y_from: m.y_from,
                    y_to: m.y_to,
                    z: m.values().to_vec(),
                    x_label,
                    y_label,
                    z_label,
                    cells,
                    mesh: None,
                    wrapped: None,
                },
                ContourData::Mesh(m) => FieldGrid {
                    rows: 0,
                    cols: 0,
                    x_from: m.x.0,
                    x_to: m.x.1,
                    y_from: m.y.0,
                    y_to: m.y.1,
                    z: Vec::new(),
                    x_label,
                    y_label,
                    z_label,
                    cells,
                    mesh: Some(m),
                    wrapped: None,
                },
            })
        }
    }
}

/// The cells of a layer's heat map or contour plot (T189, the 2D Integrate gadget): each grid
/// point's X, Y and Z (missing values left out), and the area one cell covers (|dX dY|). A contour on
/// triangles is read at evenly spaced places. `None` for a layer without a field or with an empty one.
pub fn field_cells(project: &Project, layer: &argos_core::graph::Layer) -> Option<(Vec<[f64; 3]>, f64)> {
    let mut grid = resolve(project, layer.field.as_ref()?, ContourPlane::of(layer))?;
    if let Some(m) = grid.mesh.take() {
        (grid.cols, grid.rows, grid.z) = m.sample(0, 0);
    }
    let dx = FieldGrid::step(grid.x_from, grid.x_to, grid.cols).abs();
    let dy = FieldGrid::step(grid.y_from, grid.y_to, grid.rows).abs();
    let cells = (0..grid.rows)
        .flat_map(|r| (0..grid.cols).map(move |c| (r, c)))
        .map(|(r, c)| [grid.x_at(c), grid.y_at(r), grid.at(r, c)])
        .filter(|p| p[2].is_finite())
        .collect();
    Some((cells, dx * dy))
}

// ----- levels -------------------------------------------------------------------------------

/// The largest of 1, 2, 5 times a power of ten that is not above `v` (`v` > 0).
fn nice_floor(v: f64) -> f64 {
    let e = v.log10().floor();
    let base = 10f64.powf(e);
    let m = v / base;
    // Guard against 10^e being a hair too large or small for `v` (log10 rounding).
    let m = if m >= 10.0 - 1e-12 { 10.0 } else { m };
    base * if m >= 5.0 {
        5.0
    } else if m >= 2.0 {
        2.0
    } else {
        1.0
    }
}

/// The quantum the ends of an automatic colour scale are multiples of: a "nice" 1, 2 or 5 times a power of ten
/// picked from the span of the data. Measured in Origin (graphing spec 27c): the quantum is 1 for spans from
/// 192 up to 384, 2 up to 896, 5 up to 1920 and 10 from there, the same in every decade.
fn range_quantum(span: f64) -> f64 {
    let x = span / 128.0;
    let mut e = x.log10().floor();
    let mut m = x / 10f64.powf(e);
    // Guard against 10^e being a hair too large or small for `x` (log10 rounding).
    if m >= 10.0 - 1e-9 {
        e += 1.0;
        m /= 10.0;
    }
    let p = 10f64.powf(e);
    if m < 1.5 - 1e-9 {
        // 5 x 10^(e - 1), not 0.5 x 10^e: the two differ in the last bit, which decides ends on a multiple.
        5.0 * 10f64.powf(e - 1.0)
    } else if m < 3.0 - 1e-9 {
        p
    } else if m < 7.0 - 1e-9 {
        2.0 * p
    } else {
        5.0 * p
    }
}

/// The range of Z that the colour scale covers when the user did not set one: the lowest value rounded down and
/// the highest rounded up to a multiple of [`range_quantum`] (measured in Origin). Equal values are first widened by
/// 10 % of the value on both sides, and the widened pair is rounded the same way; all zeros give -1 to 1.
pub(crate) fn auto_range(mut lo: f64, mut hi: f64) -> (f64, f64) {
    if hi <= lo {
        if lo == 0.0 {
            return (-1.0, 1.0);
        }
        let pad = 0.1 * lo.abs();
        (lo, hi) = (lo - pad, hi + pad);
    }
    let span = hi - lo;
    if !(span > 0.0 && span.is_finite()) {
        return (lo, hi);
    }
    let q = range_quantum(span);
    // The quotients are rounded as they come, without a tolerance: of all the variants tried this follows Origin best,
    // but not on every end that is a multiple of the quantum in decimal and not in binary (graphing 27c). The highest
    // value stays as it is when it is a multiple already (Origin's labels show the float noise that follows from this:
    // z from -3.3 to 3.3 has a middle label of -4.441E-16), or when it is below zero, less than half a quantum under
    // the next multiple and that multiple is not zero (a maximum just under zero always goes up to zero).
    let top = hi / q;
    let near = hi < 0.0 && top.ceil() != 0.0 && top.ceil() - top < 0.5;
    // Adding 0.0 turns the -0.0 of a maximum just under zero into 0.
    let hi = if top == top.ceil() || near { hi } else { top.ceil() * q + 0.0 };
    ((lo / q).floor() * q, hi)
}

/// The range of Z that the colour scale of a contour plot or heat map covers when the user did not set
/// one, for the cells of a matrix (cells without a number are not part of the data: Origin's scale of a
/// matrix with missing cells starts at the lowest and ends at the highest number that is there). `None`
/// when there is no number.
pub fn contour_scale_range(z: &[f64]) -> Option<(f64, f64)> {
    let (lo, hi) = z
        .iter()
        .filter(|v| v.is_finite())
        .fold(None, |r: Option<(f64, f64)>, &v| Some(r.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v)))))?;
    Some(auto_range(lo, hi))
}

/// The levels of a field: `n = major * minor` bands between `lo` and `hi`, or the levels of a table.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct Levels<'a> {
    pub lo: f64,
    pub hi: f64,
    pub major: usize,
    pub minor: usize,
    pub table: Option<&'a LevelTable>,
}

impl Levels<'_> {
    pub fn bands(&self) -> usize {
        self.table.map_or(self.major * self.minor, |t| t.colors.len())
    }

    /// The colour of band `k`.
    fn color(&self, palette: FieldPalette, k: usize) -> Color {
        self.table.map_or_else(|| band_color(palette, k, self.bands()), |t| t.colors[k])
    }

    /// The colour of the filled places without a number. Origin's defaults for plots of a matrix (measured: contour
    /// and gray map dark red, heat map royal blue); other sources have holes only, unless the table says otherwise.
    fn color_missing(&self, field: &FieldPlot) -> Option<Color> {
        let matrix = matches!(field.source, FieldSource::Matrix { .. });
        match self.table {
            Some(t) => t.missing.filter(|_| matrix || matches!(field.source, FieldSource::Cells { .. })),
            None => matrix.then(|| match field.palette {
                FieldPalette::BlueWhiteRed => Color::rgb(0, 0, 160),
                _ => Color::rgb(128, 0, 0),
            }),
        }
    }

    /// The colour of values beyond the scale, if they are drawn.
    pub(crate) fn color_beyond(&self, field: &FieldPlot, above: bool) -> Option<Color> {
        match self.table {
            Some(t) => {
                if above {
                    t.above
                } else {
                    t.below
                }
            }
            None => {
                Some(field.above_color.filter(|_| above).unwrap_or_else(|| out_of_range_color(field.palette, above)))
            }
        }
    }

    /// The value at the lower edge of band `k` (`k = bands` is the highest level).
    pub fn boundary(&self, k: usize) -> f64 {
        if let Some(t) = self.table {
            return t.values[k];
        }
        self.lo + k as f64 * (self.hi - self.lo) / self.bands() as f64
    }

    /// The value of major level `j` (0 = lowest, `major` = highest).
    pub fn major_level(&self, j: usize) -> f64 {
        self.lo + j as f64 * (self.hi - self.lo) / self.major as f64
    }

    /// The band a value is in: `Err(false)` below the scale, `Err(true)` above it. The ends of the scale are sums of
    /// steps, so a value that is beyond one by its rounding only is in the scale: the lowest data value 1.7 is not
    /// below an automatic lower end of 1.7000000000000002.
    pub fn band(&self, v: f64) -> Result<usize, bool> {
        let slack = if self.table.is_some() { 0.0 } else { (self.hi - self.lo) * 1e-11 };
        if v < self.lo - slack {
            return Err(false);
        }
        if v > self.hi + slack {
            return Err(true);
        }
        let n = self.bands();
        if let Some(t) = self.table {
            return Ok(t.values.partition_point(|level| *level <= v).saturating_sub(1).min(n - 1));
        }
        let k = ((v - self.lo) / (self.hi - self.lo) * n as f64).floor();
        Ok((k.max(0.0) as usize).min(n - 1))
    }
}

pub(crate) fn levels<'a>(field: &'a FieldPlot, grid: &FieldGrid) -> Option<Levels<'a>> {
    if let Some(t) = field.table.as_ref().filter(|t| t.is_valid()) {
        let (lo, hi) = (t.values[0], t.values[t.values.len() - 1]);
        return Some(Levels { lo, hi, major: t.colors.len(), minor: 1, table: Some(t) });
    }
    let (dlo, dhi) = grid.z_range()?;
    let (alo, ahi) = auto_range(dlo, dhi);
    let (lo, hi) = (field.levels.min.unwrap_or(alo), field.levels.max.unwrap_or(ahi));
    let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
    if !(lo.is_finite() && hi.is_finite()) || lo == hi {
        return None;
    }
    Some(Levels {
        lo,
        hi,
        major: field.levels.major.max(1) as usize,
        minor: field.levels.minor.max(1) as usize,
        table: None,
    })
}

/// A level as the colour scale writes it: `digits` significant digits (trailing zeros kept), in
/// the form 1.234E+05 when the exponent is below -3 or reaches `digits`; an exact zero is `0.000`.
pub(crate) fn format_level(v: f64, digits: usize) -> String {
    if v == 0.0 {
        return "0.000".to_string();
    }
    if !v.is_finite() {
        return String::new();
    }
    let sci = format!("{:.*e}", digits - 1, v);
    let (mantissa, exp) = sci.split_once('e').expect("exponent form");
    let e: i32 = exp.parse().expect("integer exponent");
    if e < -3 || e >= digits as i32 {
        format!("{mantissa}E{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
    } else {
        let decimals = (digits as i32 - 1 - e).max(0) as usize;
        format!("{v:.decimals$}")
    }
}

// ----- colours ------------------------------------------------------------------------------

fn lerp_color(a: (f64, f64, f64), b: (f64, f64, f64), t: f64) -> (f64, f64, f64) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
}

/// The colour of band `k` of `n` (0 = lowest): the palette read at `k / (n - 1)`. Gray is Origin's
/// palette of 32 grays, black to white: band `k` takes gray `i = min(floor(32 k / (n - 1)), 31)`, whose
/// level is the 5-bit `i` widened to 8 bits, `(i << 3) | (i >> 2)` (measured exactly on a Gray Scale Map
/// of 48 bands).
pub(crate) fn band_color(palette: FieldPalette, k: usize, n: usize) -> Color {
    if palette == FieldPalette::Gray {
        let i = if n > 1 { (k * 32 / (n - 1)).min(31) } else { 16 } as u8;
        let g = (i << 3) | (i >> 2);
        return Color::rgb(g, g, g);
    }
    let t = if n > 1 { k as f64 / (n - 1) as f64 } else { 0.5 };
    let stops: &[(f64, f64, f64)] = match palette {
        FieldPalette::Rainbow => {
            &[(0.0, 0.0, 255.0), (0.0, 255.0, 255.0), (0.0, 255.0, 0.0), (255.0, 255.0, 0.0), (255.0, 0.0, 0.0)]
        }
        FieldPalette::BlueWhiteRed => &[(0.0, 0.0, 255.0), (255.0, 255.0, 255.0), (255.0, 0.0, 0.0)],
        FieldPalette::Gray => &[(0.0, 0.0, 0.0), (255.0, 255.0, 255.0)],
        FieldPalette::RainbowReversed => {
            &[(255.0, 0.0, 0.0), (255.0, 255.0, 0.0), (0.0, 255.0, 0.0), (0.0, 255.0, 255.0), (0.0, 0.0, 255.0)]
        }
    };
    let x = t * (stops.len() - 1) as f64;
    let i = (x.floor() as usize).min(stops.len() - 2);
    let c = lerp_color(stops[i], stops[i + 1], x - i as f64);
    Color::rgb(c.0.round() as u8, c.1.round() as u8, c.2.round() as u8)
}

/// The colour of values below and above the scale (gray: blue above and red below, measured).
fn out_of_range_color(palette: FieldPalette, above: bool) -> Color {
    match (palette, above) {
        (FieldPalette::Rainbow, false) => Color::BLACK,
        // Origin's polar contour (measured): light gray above, black below.
        (FieldPalette::RainbowReversed, true) => Color::rgb(192, 192, 192),
        (FieldPalette::RainbowReversed, false) => Color::BLACK,
        (FieldPalette::Gray, true) => Color::rgb(0, 0, 255),
        (FieldPalette::Gray, false) => Color::rgb(255, 0, 0),
        _ => Color::WHITE,
    }
}

// ----- geometry helpers ---------------------------------------------------------------------

type P = (f64, f64);

fn page(geom: &LayerGeometry, p: P) -> P {
    geom.data_to_page(p.0, p.1)
}

fn push_poly(d: &mut String, pts: &[P], geom: &LayerGeometry) {
    for (i, p) in pts.iter().enumerate() {
        let q = page(geom, *p);
        if i == 0 {
            move_to(d, q.0, q.1);
        } else {
            line_to(d, q.0, q.1);
        }
    }
    d.push('Z');
}

/// The polygon of band `[a, b]` inside the cell with corners `c` (counter-clockwise: lower left,
/// lower right, upper right, upper left, or three of them) and values `v`: the corners that are in the band and, on
/// every edge, the places where the edge reaches `a` or `b`, in order around the cell.
pub(crate) fn band_polygon(c: &[P], v: &[f64], a: f64, b: f64) -> Vec<P> {
    let mut out: Vec<P> = Vec::with_capacity(8);
    for i in 0..c.len() {
        let j = (i + 1) % c.len();
        let (zi, zj) = (v[i], v[j]);
        if zi >= a && zi <= b {
            out.push(c[i]);
        }
        let mut ts: Vec<f64> = Vec::new();
        for level in [a, b] {
            if (zi < level && zj > level) || (zi > level && zj < level) {
                ts.push((level - zi) / (zj - zi));
            }
        }
        ts.sort_by(f64::total_cmp);
        for t in ts {
            out.push((c[i].0 + (c[j].0 - c[i].0) * t, c[i].1 + (c[j].1 - c[i].1) * t));
        }
    }
    out.dedup_by(|p, q| (p.0 - q.0).abs() < 1e-12 && (p.1 - q.1).abs() < 1e-12);
    out
}

// ----- drawing ------------------------------------------------------------------------------

/// What `draw` needs besides the plot.
pub(crate) struct Env<'a> {
    pub page: &'a Page,
    pub measurer: &'a dyn TextMeasurer,
}

/// Draws the field into `plots` (inside the layer's clip) and its colour scale into `overlay`.
pub(crate) fn draw(
    plots: &mut Vec<Item>,
    overlay: &mut Vec<Item>,
    field: &FieldPlot,
    grid: &FieldGrid,
    geom: &LayerGeometry,
    env: &Env,
) {
    let Some(lv) = levels(field, grid) else { return };
    draw_fill(plots, field, grid, geom);
    if field.lines && field.kind == FieldKind::Contour {
        draw_lines(plots, field, grid, geom, &lv, env);
    }
    if let (Some(style), FieldKind::Contour) = (field.border.as_ref(), field.kind) {
        draw_border(plots, style, grid, geom);
    }
    if field.is_xyz_contour() {
        mesh::draw_data(plots, field, grid, geom);
    }
    if field.scale.visible && field.fill {
        draw_scale(overlay, field, grid, geom, &lv, env);
    }
}

/// Draws the filled cells or bands of the field.
pub(crate) fn draw_fill(out: &mut Vec<Item>, field: &FieldPlot, grid: &FieldGrid, geom: &LayerGeometry) {
    if field.fill
        && let Some(lv) = levels(field, grid)
    {
        match field.kind {
            FieldKind::Cells => draw_cells(out, field, grid, geom, &lv),
            FieldKind::Contour => match &grid.mesh {
                Some(m) => mesh::draw_bands(out, field, m, geom, &lv),
                None => draw_bands(out, field, grid, geom, &lv),
            },
        }
    }
}

/// Draws the colour scale of the field.
pub(crate) fn draw_scale_of(out: &mut Vec<Item>, field: &FieldPlot, grid: &FieldGrid, geom: &LayerGeometry, env: &Env) {
    if let Some(lv) = levels(field, grid) {
        draw_scale(out, field, grid, geom, &lv, env);
    }
}

/// The most blocks a heat map is drawn with; see [`draw_cells`].
const MOST_BLOCKS: usize = 200_000;

/// For each dot of a row (or column) of a picture the number of the cell there, and where the picture begins and ends.
/// `cells` are the two ends of every cell on the page, in rising order. Cells of one size are a dot each; others (on a
/// logarithmic axis, or with an axis break) are looked up for 4096 dots over the part of the page they and the layer
/// (`from` to `to`) share.
fn dots(cells: &[(f64, f64)], from: f64, to: f64) -> Option<(Vec<Option<usize>>, f64, f64)> {
    let (first, last) = (cells.first()?.0, cells.last()?.1);
    let n = cells.len();
    let size = (last - first) / n as f64;
    let equal = |i: usize| {
        let at = first + size * i as f64;
        (cells[i].0 - at).abs() < 0.01 && (cells[i].1 - at - size).abs() < 0.01
    };
    if size > 0.0 && (0..n).all(equal) {
        return Some(((0..n).map(Some).collect(), first, last));
    }
    // An end without a place on the axis is not finite; such cells are left out.
    let placed: Vec<(usize, (f64, f64))> =
        cells.iter().copied().enumerate().filter(|(_, c)| c.0.is_finite() && c.1.is_finite()).collect();
    let (a, b) = (placed.first()?.1.0.max(from), placed.last()?.1.1.min(to));
    if a >= b {
        return None;
    }
    const DOTS: usize = 4096;
    let cell_at = |i: usize| {
        let at = a + (b - a) * (i as f64 + 0.5) / DOTS as f64;
        let k = placed.partition_point(|(_, c)| c.0 <= at).checked_sub(1)?;
        Some(placed[k]).filter(|(_, c)| at <= c.1).map(|(cell, _)| cell)
    };
    Some(((0..DOTS).map(cell_at).collect(), a, b))
}

/// A heat map as one picture, from the ends of its columns (`x`) and rows (`y`) on the page and the colour of a cell.
fn picture(
    x: &[(f64, f64)],
    y: &[(f64, f64)],
    clip: Rect,
    color: impl Fn(usize, usize) -> Option<Color>,
) -> Option<Item> {
    let (across, left, right) = dots(x, clip.x, clip.x + clip.w)?;
    let (down, top, bottom) = dots(y, clip.y, clip.y + clip.h)?;
    let mut rgba = Vec::with_capacity(across.len() * down.len() * 4);
    for r in &down {
        for c in &across {
            let c = r.zip(*c).and_then(|(r, c)| color(r, c)).unwrap_or(Color { r: 0, g: 0, b: 0, a: 0 });
            rgba.extend_from_slice(&[c.r, c.g, c.b, c.a]);
        }
    }
    let raster = crate::Raster { width: across.len() as u32, height: down.len() as u32, rgba };
    let png = crate::raster::encode_png(&raster, 72.0).ok()?;
    let rect = Rect { x: left, y: top, w: right - left, h: bottom - top };
    Some(Item::Image { rect, png: std::sync::Arc::new(png), blocks: true })
}

fn draw_cells(out: &mut Vec<Item>, field: &FieldPlot, grid: &FieldGrid, geom: &LayerGeometry, lv: &Levels) {
    let half_x = FieldGrid::step(grid.x_from, grid.x_to, grid.cols) / 2.0;
    let half_y = FieldGrid::step(grid.y_from, grid.y_to, grid.rows) / 2.0;
    // A little more than the cell to the right and down, so that no hairline of the background
    // shows between blocks (the blocks are painted from the top left, so the next ones cover the
    // extra).
    const OVERLAP: f64 = 0.8;
    // The page extent of a cell along X (left, right) and along Y (top, bottom).
    let across = |c: usize| {
        let (a, b) = (geom.data_to_page(grid.x_at(c) - half_x, 0.0).0, geom.data_to_page(grid.x_at(c) + half_x, 0.0).0);
        (a.min(b), a.max(b))
    };
    let down = |r: usize| {
        let (a, b) = (geom.data_to_page(0.0, grid.y_at(r) - half_y).1, geom.data_to_page(0.0, grid.y_at(r) + half_y).1);
        (a.min(b), a.max(b))
    };
    let mut rows: Vec<usize> = (0..grid.rows).collect();
    rows.sort_by(|&a, &b| down(a).0.total_cmp(&down(b).0));
    let mut cols: Vec<usize> = (0..grid.cols).collect();
    cols.sort_by(|&a, &b| across(a).0.total_cmp(&across(b).0));
    // the band of a cell; `None` without a number
    let band_of = |r: usize, c: usize| Some(grid.at(r, c)).filter(|v| !v.is_nan()).map(|v| lv.band(v));
    let color_of = |band: Option<Result<usize, bool>>| match band {
        Some(Ok(k)) => Some(lv.color(field.palette, k)),
        Some(Err(above)) => lv.color_beyond(field, above),
        None => lv.color_missing(field),
    };
    // Blocks as wide as neighbouring cells of one band. So many that each is smaller than a dot are one picture: no
    // program can work with a million shapes, and reading them back for a PNG or PDF fails.
    let blocks: usize =
        rows.iter().map(|&r| 1 + cols.windows(2).filter(|w| band_of(r, w[0]) != band_of(r, w[1])).count()).sum();
    if blocks > MOST_BLOCKS {
        let x: Vec<(f64, f64)> = cols.iter().map(|&c| across(c)).collect();
        let y: Vec<(f64, f64)> = rows.iter().map(|&r| down(r)).collect();
        out.extend(picture(&x, &y, geom.clip, |r, c| color_of(band_of(rows[r], cols[c]))));
        return;
    }
    for &r in &rows {
        let (top, bottom) = down(r);
        let mut i = 0;
        while i < cols.len() {
            let band = band_of(r, cols[i]);
            let mut end = i + 1;
            while end < cols.len() && band_of(r, cols[end]) == band {
                end += 1;
            }
            let color = color_of(band);
            let (left, right) = (across(cols[i]).0, across(cols[end - 1]).1);
            if color.is_some() && [left, right, top, bottom].iter().all(|v| v.is_finite()) {
                let rect = Rect { x: left, y: top, w: right - left + OVERLAP, h: bottom - top + OVERLAP };
                out.push(Item::Rect { rect, fill: color, stroke: None });
            }
            i = end;
        }
    }
}

fn draw_bands(out: &mut Vec<Item>, field: &FieldPlot, grid: &FieldGrid, geom: &LayerGeometry, lv: &Levels) {
    let n = lv.bands();
    let below = lv.color_beyond(field, false);
    let above = lv.color_beyond(field, true);
    // Each band reaches a little into the next one, which is painted after it: no hairline of the
    // background shows between bands.
    let reach = |k: usize| (lv.boundary(k + 1) - lv.boundary(k)) * 0.05;
    // The ends of the scale are sums of steps: a value beyond one by rounding only is on it.
    let slack = (lv.hi - lv.lo) * 1e-11;
    let on_end = |z: f64| {
        if z < lv.lo && z >= lv.lo - slack {
            lv.lo
        } else if z > lv.hi && z <= lv.hi + slack {
            lv.hi
        } else {
            z
        }
    };
    let mut under = String::new();
    let mut paths: Vec<String> = vec![String::new(); n];
    let mut over = String::new();
    let mut holes = String::new();
    let straight = geom.polar.is_none() && geom.ternary.is_none();
    for r in 0..grid.rows.saturating_sub(1) {
        // Neighbours of a row that lie in one band as a whole are drawn as one block: the band and the first cell.
        let mut block: Option<(usize, usize)> = None;
        let whole = |paths: &mut [String], block: Option<(usize, usize)>, end: usize| {
            if let Some((k, from)) = block {
                let (x0, x1, y0, y1) = (grid.x_at(from), grid.x_at(end), grid.y_at(r), grid.y_at(r + 1));
                push_poly(&mut paths[k], &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], geom);
            }
        };
        for c in 0..grid.cols.saturating_sub(1) {
            let z = [grid.at(r, c), grid.at(r, c + 1), grid.at(r + 1, c + 1), grid.at(r + 1, c)];
            let (least, most) =
                (z.iter().fold(f64::INFINITY, |a, z| a.min(*z)), z.iter().fold(f64::NEG_INFINITY, |a, z| a.max(*z)));
            // A cell at or below 0 has no place on a logarithmic axis and must not take its neighbours with it.
            let placed = || {
                [(c, r), (c + 1, r + 1)].iter().all(|&(c, r)| {
                    let (x, y) = page(geom, (grid.x_at(c), grid.y_at(r)));
                    x.is_finite() && y.is_finite()
                })
            };
            let inside = straight && !z.iter().any(|z| z.is_nan()) && least >= lv.lo && most <= lv.hi && placed();
            let band = if inside {
                lv.band(least).ok().filter(|k| lv.band(most) == Ok(*k) && lv.boundary(*k) <= least)
            } else {
                None
            };
            if block.map(|b| b.0) != band {
                whole(&mut paths, block.take(), c);
                block = band.map(|k| (k, c));
            }
            if band.is_some() {
                continue;
            }
            let mut corners = vec![
                (grid.x_at(c), grid.y_at(r)),
                (grid.x_at(c + 1), grid.y_at(r)),
                (grid.x_at(c + 1), grid.y_at(r + 1)),
                (grid.x_at(c), grid.y_at(r + 1)),
            ];
            let mut v: Vec<f64> =
                [grid.at(r, c), grid.at(r, c + 1), grid.at(r + 1, c + 1), grid.at(r + 1, c)].map(on_end).to_vec();
            // One corner without a number: the triangle of the other three is drawn, the rest of the
            // cell is a hole (measured). More: the whole cell is one.
            let empty: Vec<usize> = (0..4).filter(|&i| v[i].is_nan()).collect();
            if let [i] = empty[..] {
                push_poly(&mut holes, &[corners[(i + 3) % 4], corners[i], corners[(i + 1) % 4]], geom);
                corners.remove(i);
                v.remove(i);
            } else if !empty.is_empty() {
                push_poly(&mut holes, &corners, geom);
                continue;
            }
            let (zmin, zmax) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), z| (a.min(*z), b.max(*z)));
            let cut = |path: &mut String, a: f64, b: f64| {
                let poly = band_polygon(&corners, &v, a, b);
                if poly.len() >= 3 {
                    push_poly(path, &poly, geom);
                }
            };
            if zmin < lv.lo && below.is_some() {
                cut(&mut under, f64::NEG_INFINITY, lv.lo + reach(0));
            }
            if zmax > lv.hi && above.is_some() {
                cut(&mut over, lv.hi, f64::INFINITY);
            }
            if zmin > lv.hi || zmax < lv.lo {
                continue;
            }
            let k_lo = lv.band(zmin).unwrap_or(0);
            let k_hi = lv.band(zmax).unwrap_or(n - 1);
            for (k, path) in paths.iter_mut().enumerate().take(k_hi + 1).skip(k_lo) {
                let a = lv.boundary(k);
                let b = if k + 1 < n {
                    lv.boundary(k + 1) + reach(k)
                } else if above.is_some() {
                    lv.hi + reach(k)
                } else {
                    lv.hi
                };
                cut(path, a, b);
            }
        }
        whole(&mut paths, block, grid.cols.saturating_sub(1));
    }
    let bands = paths.into_iter().enumerate().map(|(k, d)| (d, Some(lv.color(field.palette, k))));
    let first = [(holes, lv.color_missing(field)), (under, below)];
    for (d, fill) in first.into_iter().chain(bands).chain([(over, above)]) {
        if !d.is_empty() && fill.is_some() {
            out.push(Item::Path { d, fill, stroke: None });
        }
    }
}

/// An end of a marching-squares segment: the grid edge it lies on. `(horizontal, row, col)`: a
/// horizontal edge joins `(row, col)` and `(row, col + 1)`, a vertical one `(row, col)` and `(row + 1, col)`.
type EdgeId = (bool, usize, usize);

/// The polylines of the level `level`: each is a list of points in data coordinates and whether it
/// closes on itself.
fn level_lines(grid: &FieldGrid, level: f64) -> Vec<(Vec<P>, bool)> {
    let point = |e: EdgeId| -> P {
        let (horizontal, r, c) = e;
        let (r2, c2) = if horizontal { (r, c + 1) } else { (r + 1, c) };
        let (z1, z2) = (grid.at(r, c), grid.at(r2, c2));
        let t = (level - z1) / (z2 - z1);
        let (x1, y1) = (grid.x_at(c), grid.y_at(r));
        let (x2, y2) = (grid.x_at(c2), grid.y_at(r2));
        (x1 + (x2 - x1) * t, y1 + (y2 - y1) * t)
    };
    let mut segs: Vec<(EdgeId, EdgeId)> = Vec::new();
    for r in 0..grid.rows.saturating_sub(1) {
        for c in 0..grid.cols.saturating_sub(1) {
            let z = [grid.at(r, c), grid.at(r, c + 1), grid.at(r + 1, c + 1), grid.at(r + 1, c)];
            if z.iter().any(|v| v.is_nan()) {
                continue;
            }
            let above = z.map(|v| v >= level);
            // Edges in order around the cell: bottom, right, top, left.
            let edges: [EdgeId; 4] = [(true, r, c), (false, r, c + 1), (true, r + 1, c), (false, r, c)];
            let crossing: Vec<usize> = (0..4).filter(|&i| above[i] != above[(i + 1) % 4]).collect();
            match crossing.len() {
                2 => segs.push((edges[crossing[0]], edges[crossing[1]])),
                4 => {
                    // A saddle: the centre decides which corners are joined.
                    let centre = z.iter().sum::<f64>() / 4.0;
                    if (centre >= level) == above[0] {
                        // The centre is like corner 0: corners 1 and 3 are cut off.
                        segs.push((edges[0], edges[1]));
                        segs.push((edges[2], edges[3]));
                    } else {
                        segs.push((edges[3], edges[0]));
                        segs.push((edges[1], edges[2]));
                    }
                }
                _ => {}
            }
        }
    }
    // Join the segments end to end.
    let mut by_end: HashMap<EdgeId, Vec<usize>> = HashMap::new();
    for (i, (a, b)) in segs.iter().enumerate() {
        by_end.entry(*a).or_default().push(i);
        by_end.entry(*b).or_default().push(i);
    }
    let mut used = vec![false; segs.len()];
    let mut out = Vec::new();
    let mut starts: Vec<usize> = (0..segs.len()).collect();
    // Open lines start at an end that no other segment shares.
    starts.sort_by_key(|&i| {
        let (a, b) = segs[i];
        let open = by_end[&a].len() == 1 || by_end[&b].len() == 1;
        (!open, i)
    });
    for s in starts {
        if used[s] {
            continue;
        }
        used[s] = true;
        let (a, b) = segs[s];
        // Start from the unshared end when there is one.
        let (first, mut tail) = if by_end[&a].len() == 1 {
            (a, b)
        } else if by_end[&b].len() == 1 {
            (b, a)
        } else {
            (a, b)
        };
        let mut ids = vec![first, tail];
        loop {
            let next = by_end[&tail].iter().copied().find(|&i| !used[i]);
            let Some(i) = next else { break };
            used[i] = true;
            let (p, q) = segs[i];
            tail = if p == tail { q } else { p };
            ids.push(tail);
            if tail == first {
                break;
            }
        }
        let closed = ids.len() > 2 && ids.first() == ids.last();
        if closed {
            ids.pop();
        }
        out.push((ids.into_iter().map(point).collect(), closed));
    }
    out
}

fn draw_lines(out: &mut Vec<Item>, field: &FieldPlot, grid: &FieldGrid, geom: &LayerGeometry, lv: &Levels, env: &Env) {
    let stroke = line_stroke(&field.line);
    if stroke.width <= 0.0 {
        return;
    }
    let mut labels: Vec<(f64, P, f64)> = Vec::new();
    let mut d = String::new();
    for (j, level) in drawn_levels(lv) {
        let lines: Vec<(Vec<P>, bool)> = lines_at(grid, level, geom)
            .into_iter()
            .filter_map(|(pts, closed)| Some((line_on_page(&pts, geom)?, closed)))
            .collect();
        let mut best: Option<(f64, Vec<P>)> = None;
        for (page_pts, closed) in lines {
            for (i, p) in page_pts.iter().enumerate() {
                if i == 0 {
                    move_to(&mut d, p.0, p.1);
                } else {
                    line_to(&mut d, p.0, p.1);
                }
            }
            if closed {
                d.push('Z');
            }
            let mut length: f64 = page_pts.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
            if closed {
                let (a, b) = (page_pts[0], page_pts[page_pts.len() - 1]);
                length += (a.0 - b.0).hypot(a.1 - b.1);
            }
            if best.as_ref().is_none_or(|(l, _)| length > *l) {
                best = Some((length, page_pts));
            }
        }
        if field.labels
            && let Some((length, pts)) = best
        {
            // Neighbouring levels are labelled at different places along their lines, so that the
            // labels of tightly nested lines do not run into each other.
            let fraction = 0.2 + 0.6 * (j as f64 * 0.618_033_988_75).fract();
            labels.push((level, point_at(&pts, length, fraction), length));
        }
    }
    if !d.is_empty() {
        out.push(Item::Path { d, fill: None, stroke: Some(Stroke { ..stroke }) });
    }
    let font = field.label_font.clone();
    for [x, y, level] in lv.table.iter().flat_map(|t| &t.labels) {
        let at = page(geom, (*x, *y));
        let baseline = at.1 + (text::ASCENT - text::DESCENT) / 2.0 * font.size_pt;
        let label = format_level(*level, 4);
        text::place(out, env.measurer, &label, &font, font.size_pt, (at.0, baseline), Anchor::Middle, 0.0);
    }
    for (level, at, length) in labels {
        let text_w = text::width(env.measurer, &format_level(level, 2), &font, font.size_pt);
        if length < text_w * 1.5 {
            continue;
        }
        let h = font.size_pt;
        let pad = 1.5;
        out.push(Item::Rect {
            rect: Rect {
                x: at.0 - text_w / 2.0 - pad,
                y: at.1 - h / 2.0 - pad / 2.0,
                w: text_w + 2.0 * pad,
                h: h + pad,
            },
            fill: Some(Color::WHITE),
            stroke: None,
        });
        let baseline = at.1 + (text::ASCENT - text::DESCENT) / 2.0 * h;
        text::place(out, env.measurer, &format_level(level, 2), &font, h, (at.0, baseline), Anchor::Middle, 0.0);
    }
}

/// The levels whose lines are drawn, with their index: the table's lines, or the major levels without the ends.
fn drawn_levels(lv: &Levels) -> Vec<(usize, f64)> {
    match lv.table {
        Some(t) => t.lines.iter().filter_map(|&k| Some((k, *t.values.get(k)?))).collect(),
        None => (1..lv.major).map(|j| (j, lv.major_level(j))).collect(),
    }
}

/// The lines of a level in the units of the axes, and whether each one closes on itself: what is drawn and what
/// is extracted. A contour of triangles is cut by its boundary and by the hole of a polar layer.
fn lines_at(grid: &FieldGrid, level: f64, geom: &LayerGeometry) -> Vec<(Vec<P>, bool)> {
    match &grid.mesh {
        Some(m) => mesh::level_lines(m, level, geom),
        None => level_lines(grid, level),
    }
}

/// A level line on the page, or `None` when it is not drawn: a single point, or a line with a point that has no place on
/// the page (0 on a logarithmic axis).
fn line_on_page(pts: &[P], geom: &LayerGeometry) -> Option<Vec<P>> {
    let pts: Vec<P> = pts.iter().map(|p| page(geom, *p)).collect();
    (pts.len() >= 2 && pts.iter().all(|p| p.0.is_finite() && p.1.is_finite())).then_some(pts)
}

/// Moves each end of the pieces that is less than about a millionth of a point from an earlier end onto that one: the
/// same corner worked out along two different lines differs in its last digits.
fn weld_ends(segs: &[(P, P)]) -> Vec<(P, P)> {
    const NEAR_PT: f64 = 1e-6;
    let mut seen: HashMap<(i64, i64), P> = HashMap::new();
    let mut weld = |p: P| -> P {
        let (i, j) = ((p.0 / NEAR_PT).round() as i64, (p.1 / NEAR_PT).round() as i64);
        // Two near ends can be on both sides of the edge between two squares, so the squares around are searched too.
        let near = (-1..=1)
            .flat_map(|di| (-1..=1).map(move |dj| (i.saturating_add(di), j.saturating_add(dj))))
            .find_map(|square| seen.get(&square).copied());
        near.unwrap_or_else(|| *seen.entry((i, j)).or_insert(p))
    };
    segs.iter().map(|&(a, b)| (weld(a), weld(b))).collect()
}

/// Joins pieces of line on the page that share an end (but for rounding) into polylines, each closed when it comes
/// back to its start. A dash runs on along a polyline, but restarts at every piece, so the border is joined before it
/// is drawn.
pub(crate) fn join_segments(segs: &[(P, P)]) -> Vec<(Vec<P>, bool)> {
    let segs = weld_ends(segs);
    let key = |p: P| (p.0.to_bits(), p.1.to_bits());
    let mut by_end: HashMap<(u64, u64), Vec<usize>> = HashMap::new();
    for (i, (a, b)) in segs.iter().enumerate() {
        by_end.entry(key(*a)).or_default().push(i);
        by_end.entry(key(*b)).or_default().push(i);
    }
    let mut used = vec![false; segs.len()];
    // The next unused piece at `end`, and its other end.
    let walk = |used: &mut Vec<bool>, end: P| -> Option<P> {
        let i = by_end[&key(end)].iter().copied().find(|&i| !used[i])?;
        used[i] = true;
        let (p, q) = segs[i];
        Some(if key(p) == key(end) { q } else { p })
    };
    let mut out = Vec::new();
    for (s, &(a, b)) in segs.iter().enumerate() {
        if used[s] {
            continue;
        }
        used[s] = true;
        if key(a) == key(b) {
            continue;
        }
        // Forward from b until the chain ends or comes back to a.
        let mut fwd = vec![b];
        let mut closed = false;
        let mut tail = b;
        while let Some(next) = walk(&mut used, tail) {
            if key(next) == key(a) {
                closed = true;
                break;
            }
            fwd.push(next);
            tail = next;
        }
        let mut pts = vec![a];
        if !closed {
            // Backward from a: the pieces found are prepended in reverse.
            let mut back = Vec::new();
            let mut tail = a;
            while let Some(next) = walk(&mut used, tail) {
                back.push(next);
                tail = next;
            }
            pts = back.into_iter().rev().chain(pts).collect();
        }
        pts.extend(fwd);
        out.push((pts, closed));
    }
    out
}

/// Writes polylines as subpaths of `d`: each one from its first point to its last, closed with `Z` when it closes.
pub(crate) fn write_polylines(d: &mut String, lines: &[(Vec<P>, bool)]) {
    for (pts, closed) in lines {
        for (i, p) in pts.iter().enumerate() {
            if i == 0 {
                move_to(d, p.0, p.1);
            } else {
                line_to(d, p.0, p.1);
            }
        }
        if *closed {
            d.push('Z');
        }
    }
}

/// The line along the border of the drawn cells of a grid: the sides of the polygons of the cells with at least
/// three values that no other such polygon shares, joined into lines. A cell with a missing value is a triangle of the
/// other three, so its diagonal is border too. A grid that goes once round a circle has its last column (row) read as
/// the first one, so the seam is border only where one of the cells beside it is not drawn.
fn grid_border_path(grid: &FieldGrid, geom: &LayerGeometry) -> String {
    use std::collections::BTreeMap;
    // The place of a corner, with the last column (row) of a closed grid moved to the first one.
    let node = |(r, c): (usize, usize)| -> (usize, usize) {
        match grid.wrapped {
            Some(true) if c + 1 == grid.cols => (r, 0),
            Some(false) if r + 1 == grid.rows => (0, c),
            _ => (r, c),
        }
    };
    let id = |p: (usize, usize)| {
        let (r, c) = node(p);
        r * grid.cols + c
    };
    // Per side: how many polygons have it, and its ends.
    let mut sides: BTreeMap<(usize, usize), (usize, (usize, usize), (usize, usize))> = BTreeMap::new();
    for r in 0..grid.rows.saturating_sub(1) {
        for c in 0..grid.cols.saturating_sub(1) {
            let live: Vec<(usize, usize)> = [(r, c), (r, c + 1), (r + 1, c + 1), (r + 1, c)]
                .into_iter()
                .filter(|&(r, c)| grid.at(r, c).is_finite())
                .collect();
            if live.len() < 3 {
                continue;
            }
            for k in 0..live.len() {
                let (a, b) = (live[k], live[(k + 1) % live.len()]);
                let key = (id(a).min(id(b)), id(a).max(id(b)));
                sides.entry(key).and_modify(|e| e.0 += 1).or_insert((1, node(a), node(b)));
            }
        }
    }
    let segs: Vec<(P, P)> = sides
        .into_values()
        .filter(|s| s.0 == 1)
        .map(|(_, a, b)| (page(geom, (grid.x_at(a.1), grid.y_at(a.0))), page(geom, (grid.x_at(b.1), grid.y_at(b.0)))))
        .collect();
    let mut d = String::new();
    write_polylines(&mut d, &join_segments(&segs));
    d
}

/// The border of the drawn area in the style of the line (`FieldPlot::border`).
fn draw_border(out: &mut Vec<Item>, style: &LineStyle, grid: &FieldGrid, geom: &LayerGeometry) {
    if style.width_pt <= 0.0 {
        return;
    }
    let d = match &grid.mesh {
        Some(m) => mesh::border_path(m, geom),
        None => grid_border_path(grid, geom),
    };
    if !d.is_empty() {
        out.push(Item::Path { d, fill: None, stroke: Some(line_stroke(style)) });
    }
}

/// The point `fraction` of the way along a polyline of total length `length`.
fn point_at(pts: &[P], length: f64, fraction: f64) -> P {
    let mut left = length * fraction;
    for w in pts.windows(2) {
        let seg = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        if seg >= left && seg > 0.0 {
            let t = left / seg;
            return (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
        }
        left -= seg;
    }
    pts[pts.len() / 2]
}

/// The labels of the colour scale: how far up the bar each one stands (0 to 1) and its value.
fn scale_labels(lv: &Levels, labels: Option<ScaleLabels>) -> Vec<(f64, f64)> {
    let n = lv.bands();
    match labels {
        None => (0..=lv.major).map(|j| (j as f64 / lv.major as f64, lv.major_level(j))).collect(),
        Some(ScaleLabels::Every { step }) => {
            let step = step.max(1);
            let top = std::iter::once(n).filter(|n| n % step != 0);
            (0..=n).step_by(step).chain(top).map(|k| (k as f64 / n as f64, lv.boundary(k))).collect()
        }
        Some(ScaleLabels::Round) => {
            let step = nice_floor((lv.hi - lv.lo) / 8.0);
            let first = (lv.lo / step - 1e-9).ceil() as i64;
            let last = (lv.hi / step + 1e-9).floor() as i64;
            let place = |v: f64| {
                let k = lv.band(v).unwrap_or(0);
                let (a, b) = (lv.boundary(k), lv.boundary(k + 1));
                (k as f64 + ((v - a) / (b - a)).clamp(0.0, 1.0)) / n as f64
            };
            (first..=last).map(|i| i as f64 * step).map(|v| (place(v), v)).collect()
        }
    }
}

/// The colour scale: a bar at the right of the frame as tall as the frame, with a cell for values
/// above the scale at its top and one for values below it at its bottom, a tick and a label at each
/// major level, and a title above. Positions follow what Origin 2016 draws on a page of the same
/// proportions: the bar starts 0.0875 of the page width right of the frame and is 0.04625 of it wide,
/// each end cell is as tall as one band (measured with 5, 15, 30 and 48 bands).
pub(crate) fn draw_scale(
    out: &mut Vec<Item>,
    field: &FieldPlot,
    grid: &FieldGrid,
    geom: &LayerGeometry,
    lv: &Levels,
    env: &Env,
) {
    let f = geom.frame;
    let place = field.scale.place;
    let (bar_x, bar_y) =
        place.map_or((f.x + f.w + 0.0875 * env.page.width_pt, f.y), |p| (f.x + p.x * f.w, f.y + p.y * f.h));
    let (bar_w, bar_h) = place.map_or((0.04625 * env.page.width_pt, f.h), |p| (p.width_pt, p.height * f.h));
    let n = lv.bands();
    // each cell beyond the scale is as tall as a band
    let end = if place.is_none_or(|p| p.ends) { bar_h / (n + 2) as f64 } else { 0.0 };
    let (top, bottom) = (bar_y + end, bar_y + bar_h - end);
    let black = Stroke::solid(Color::BLACK, 0.75);
    // The cells beyond the scale.
    if end > 0.0 {
        for (above, y) in [(true, bar_y), (false, bottom)] {
            let fill = lv.color_beyond(field, above);
            out.push(Item::Rect { rect: Rect { x: bar_x, y, w: bar_w, h: end }, fill, stroke: None });
        }
    }
    let band_h = (bottom - top) / n as f64;
    for k in 0..n {
        // Band 0 is at the bottom; a little extra height hides hairlines between bands.
        let y = bottom - (k + 1) as f64 * band_h;
        out.push(Item::Rect {
            rect: Rect { x: bar_x, y, w: bar_w, h: band_h + if k + 1 < n { 0.3 } else { 0.0 } },
            fill: Some(lv.color(field.palette, k)),
            stroke: None,
        });
    }
    let whole = Rect { x: bar_x, y: bar_y, w: bar_w, h: bar_h };
    out.push(Item::Rect { rect: whole, fill: None, stroke: Some(black.clone()) });
    let font: &Font = &field.scale.font;
    let size = font.size_pt;
    // the length of the ticks and the distance of the labels from the bar
    let (tick, gap) = match place {
        None => (3.0, 6.0),
        Some(p) if p.ticks => (0.47 * size, 1.1 * size),
        Some(_) => (0.0, 0.1 * size),
    };
    for (fraction, value) in scale_labels(lv, place.map(|p| p.labels)) {
        let y = bottom - (bottom - top) * fraction;
        if tick > 0.0 {
            let mut d = String::new();
            move_to(&mut d, bar_x + bar_w, y);
            line_to(&mut d, bar_x + bar_w + tick, y);
            out.push(Item::Path { d, fill: None, stroke: Some(black.clone()) });
        }
        let label = format_level(value, 4);
        let baseline = y + (text::ASCENT - text::DESCENT) / 2.0 * size;
        text::place(out, env.measurer, &label, font, size, (bar_x + bar_w + gap, baseline), Anchor::Start, 0.0);
    }
    let title = field.scale.title.clone().unwrap_or_else(|| grid.z_label.clone());
    if !title.is_empty() {
        let tsize = field.scale.title_font.size_pt;
        // a label at the top of the bar reaches up into the place of the title
        let at_top = place.is_some() && scale_labels(lv, place.map(|p| p.labels)).last().is_some_and(|l| l.0 > 0.999);
        let over = if at_top { (0.55 * size - end).max(0.0) } else { 0.0 };
        text::place(
            out,
            env.measurer,
            &title,
            &field.scale.title_font,
            tsize,
            (bar_x + bar_w / 2.0, bar_y - 0.45 * tsize - over),
            Anchor::Middle,
            0.0,
        );
    }
}

/// One level of a contour plot and its lines, in the units of the axes (what is drawn, not page or log units).
#[derive(Clone, Debug, PartialEq)]
pub struct ContourLevel {
    pub level: f64,
    /// Each line's points, and whether it closes on itself.
    pub lines: Vec<(Vec<(f64, f64)>, bool)>,
}

/// The level lines of the contour plot of `layer` (Extract Contour Lines): the lines drawn at each level, with the
/// same function as the drawing. Refused for a heat map, a 3D surface, and a plot that shows no lines.
pub fn contour_lines(
    project: &Project,
    graph: argos_core::WindowId,
    layer: usize,
) -> Result<Vec<ContourLevel>, String> {
    let l = project.graph(graph).and_then(|g| g.layers.get(layer)).ok_or("The layer is missing")?;
    if !is_contour_layer(l) {
        return Err("Only a contour plot has contour lines".into());
    }
    let field = l.field.as_ref().ok_or("Only a contour plot has contour lines")?;
    if !field.lines {
        return Err("The contour shows no lines: turn on its lines to extract them".into());
    }
    let geom = crate::layout_geometry(project, graph).map_err(|e| e.to_string())?;
    let geom = geom.get(layer).ok_or("The layer has no geometry")?;
    let grid = drawn_grid(project, field, l).ok_or("The contour has no data to draw")?;
    let lv = levels(field, &grid).ok_or("The contour has no levels to draw")?;
    // The angles of a polar contour of triangles are taken from the data's range and unwrapped along each line.
    let polar = match (&grid.mesh, ContourPlane::of(l)) {
        (Some(m), ContourPlane::Polar { circle }) => Some((m.x.0, circle)),
        _ => None,
    };
    Ok(drawn_levels(&lv)
        .into_iter()
        .map(|(_, level)| {
            let lines = lines_at(&grid, level, geom)
                .into_iter()
                .filter(|(pts, _)| line_on_page(pts, geom).is_some())
                .map(|(mut pts, closed)| {
                    if let Some((start, circle)) = polar {
                        unwrap_angles(&mut pts, start, circle, closed);
                        // The closing point is in the list now.
                        return (pts, false);
                    }
                    (pts, closed)
                })
                .collect();
            ContourLevel { level, lines }
        })
        .collect())
}

/// Brings the angles of a polar line into the data's range (from `start` over one turn of `circle`), then moves each
/// following point by whole turns so that no step is longer than half a turn. A closed line gets its closing point
/// as the last point, at the turn where the line ends (the caller then does not close it again).
fn unwrap_angles(pts: &mut Vec<(f64, f64)>, start: f64, circle: f64, closed: bool) {
    let mut prev: Option<f64> = None;
    for p in pts.iter_mut() {
        let a = match prev {
            None => start + (p.0 - start).rem_euclid(circle),
            Some(q) => p.0 - circle * ((p.0 - q) / circle).round(),
        };
        p.0 = a;
        prev = Some(a);
    }
    if closed && pts.len() >= 2 {
        let first = pts[0];
        let turns = pts.last().map_or(0.0, |p| ((p.0 - first.0) / circle).round());
        pts.push((first.0 + circle * turns, first.1));
    }
}

/// The columns of extracted contour lines: per level with lines, its X and Y, one row per point. A closed line
/// repeats its first point at the end; an empty row (NaN) separates two lines of one level.
pub fn contour_columns(levels: &[ContourLevel]) -> Vec<(f64, Vec<f64>, Vec<f64>)> {
    levels
        .iter()
        .filter(|l| !l.lines.is_empty())
        .map(|l| {
            let (mut xs, mut ys) = (Vec::new(), Vec::new());
            for (i, (pts, closed)) in l.lines.iter().enumerate() {
                if i > 0 {
                    xs.push(f64::NAN);
                    ys.push(f64::NAN);
                }
                for p in pts.iter().chain(closed.then(|| &pts[0])) {
                    xs.push(p.0);
                    ys.push(p.1);
                }
            }
            (l.level, xs, ys)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_of_the_data_is_rounded_out_to_a_quantum_of_a_two_hundredth_of_the_span() {
        // Measured in Origin 2016 (see docs/spec/matrices.md): data range -> range of the scale.
        let cases = [
            ((-4.961526564226862, 9.9409890610831), (-5.0, 9.95)),
            ((0.1234567, 0.8765432), (0.122, 0.878)),
            ((13.37, 98.76), (13.2, 98.8)),
            ((-0.0456, 0.0789), (-0.046, 0.079)),
            ((1234.5, 9876.5), (1220.0, 9880.0)),
            ((-73.1, 12.9), (-73.2, 13.0)),
            ((0.00123, 0.00987), (0.00122, 0.00988)),
            ((-99123.0, 200456.0), (-100000.0, 201000.0)),
            ((0.0, 7.3), (0.0, 7.3)),
            ((-0.02214, 0.02214), (-0.0222, 0.0222)),
            ((0.1234567, 12.1234567), (0.1, 12.15)),
            ((0.1234567, 23.1234567), (0.1, 23.2)),
            ((0.1234567, 43.1234567), (0.0, 43.2)),
            ((0.1234567, 70.1234567), (0.0, 70.2)),
        ];
        for ((lo, hi), (want_lo, want_hi)) in cases {
            let (a, b) = auto_range(lo, hi);
            assert!((a - want_lo).abs() < 1e-9 * want_lo.abs().max(1e-3), "{lo} -> {a}, Origin {want_lo}");
            assert!((b - want_hi).abs() < 1e-9 * want_hi.abs().max(1e-3), "{hi} -> {b}, Origin {want_hi}");
        }
    }

    #[test]
    #[allow(clippy::approx_constant)] // 3.14159 is a measured input, not pi.
    fn a_constant_matrix_is_widened_by_ten_percent_and_rounded() {
        // Origin, contour plot of a 3 x 3 matrix of one value (graphing 27c): value -> range of the scale.
        let cases: [(f64, (f64, f64)); 7] = [
            (4.0, (3.6, 4.4)),
            (123.45, (111.1, 135.8)),
            (1234.5, (1111.0, 1358.0)),
            (-1234.5, (-1358.0, -1111.05)),
            (3.14159, (2.826, 3.456)),
            (0.0, (-1.0, 1.0)),
            (5e-7, (4.495e-7, 5.5e-7)),
        ];
        for (v, (want_lo, want_hi)) in cases {
            let (a, b) = contour_scale_range(&[v; 9]).unwrap();
            let tol = 1e-9 * want_hi.abs().max(want_lo.abs());
            assert!((a - want_lo).abs() <= tol && (b - want_hi).abs() <= tol, "{v}: {a}..{b}");
        }
    }

    #[test]
    fn levels_are_written_with_four_significant_digits() {
        // Labels of Origin's colour scales.
        for (v, s) in [
            (0.122, "0.1220"),
            (98.8, "98.80"),
            (9880.0, "9880"),
            (8.75e-4, "8.750E-04"),
            (0.00122, "0.001220"),
            (0.01650, "0.01650"),
            (2.01e5, "2.010E+05"),
            (12880.0, "1.288E+04"),
            (100.0625, "100.1"),
            (-8.55, "-8.550"),
            (0.0, "0.000"),
            (-4.44089209850063e-16, "-4.441E-16"),
            (7.3, "7.300"),
        ] {
            assert_eq!(format_level(v, 4), s, "{v}");
        }
        assert_eq!(format_level(-3.505, 2), "-3.5");
        assert_eq!(format_level(4.0, 2), "4.0");
        assert_eq!(format_level(-0.5149999999999997, 2), "-0.51");
    }

    #[test]
    fn major_levels_reproduce_the_float_noise_of_origins_labels() {
        // z from -3.3 to 3.3: Origin's middle label reads -4.441E-16, not 0.
        let (lo, hi) = auto_range(-3.3, 3.3);
        let lv = Levels { lo, hi, major: 8, minor: 5, table: None };
        assert_eq!(format_level(lv.major_level(4), 4), "-4.441E-16");
        assert_eq!(format_level(lv.major_level(0), 4), "-3.300");
    }

    #[test]
    fn band_colours_follow_the_palettes_measured_in_origin() {
        // Origin's 48 bands: blue at the bottom, red at the top, green and yellow in the middle.
        assert_eq!(band_color(FieldPalette::Rainbow, 0, 48), Color::rgb(0, 0, 255));
        assert_eq!(band_color(FieldPalette::Rainbow, 47, 48), Color::rgb(255, 0, 0));
        // Band 24 (measured (0, 255, 41) and band 23 (0,255,16)): green, within 6 levels.
        let c = band_color(FieldPalette::Rainbow, 24, 48);
        assert!(c.g > 245 && c.b < 40 && c.r < 40, "{c:?}");
        // The heat map: blue, white in the middle (measured (247, 247, 255) and (255, 247, 247)), red.
        // Origin's Gray Scale Map, 48 bands, from the bottom of its colour scale (measured; each gray
        // covers 2 or 1 bands).
        let origin: [(u8, usize); 32] = [
            (0, 2),
            (8, 1),
            (16, 2),
            (24, 1),
            (33, 2),
            (41, 1),
            (49, 2),
            (57, 1),
            (66, 2),
            (74, 1),
            (82, 2),
            (90, 1),
            (99, 2),
            (107, 1),
            (115, 2),
            (123, 1),
            (132, 1),
            (140, 2),
            (148, 1),
            (156, 2),
            (165, 1),
            (173, 2),
            (181, 1),
            (189, 2),
            (198, 1),
            (206, 2),
            (214, 1),
            (222, 2),
            (231, 1),
            (239, 2),
            (247, 1),
            (255, 2),
        ];
        let want: Vec<u8> = origin.iter().flat_map(|&(g, n)| std::iter::repeat_n(g, n)).collect();
        let grays: Vec<u8> = (0..48).map(|k| band_color(FieldPalette::Gray, k, 48).r).collect();
        assert_eq!(grays, want);
        assert_eq!(out_of_range_color(FieldPalette::Gray, true), Color::rgb(0, 0, 255));
        assert_eq!(out_of_range_color(FieldPalette::Gray, false), Color::rgb(255, 0, 0));
        assert_eq!(band_color(FieldPalette::BlueWhiteRed, 0, 30), Color::rgb(0, 0, 255));
        assert_eq!(band_color(FieldPalette::BlueWhiteRed, 29, 30), Color::rgb(255, 0, 0));
        let c = band_color(FieldPalette::BlueWhiteRed, 14, 30);
        assert!(c.r > 240 && c.g > 240 && c.b == 255, "{c:?}");
    }

    #[test]
    fn a_band_polygon_cuts_the_cell_along_the_levels() {
        let c = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        // z grows with x from 0 to 1: the band 0.25..0.75 is the strip x in 0.25..0.75.
        let poly = band_polygon(&c, &[0.0, 1.0, 1.0, 0.0], 0.25, 0.75);
        assert_eq!(poly.len(), 4);
        assert!(poly.iter().all(|p| (p.0 - 0.25).abs() < 1e-12 || (p.0 - 0.75).abs() < 1e-12));
        // A cell wholly inside the band is the whole square.
        assert_eq!(band_polygon(&c, &[0.5; 4], 0.0, 1.0).len(), 4);
        // A cell wholly outside gives nothing.
        assert!(band_polygon(&c, &[0.5; 4], 2.0, 3.0).len() < 3);
    }

    #[test]
    fn level_lines_join_into_one_closed_loop_around_a_peak() {
        let n = 21;
        let mut z = Vec::new();
        for r in 0..n {
            for c in 0..n {
                let (x, y) = (c as f64 - 10.0, r as f64 - 10.0);
                z.push(10.0 - (x * x + y * y).sqrt());
            }
        }
        let grid = FieldGrid {
            rows: n,
            cols: n,
            x_from: -10.0,
            x_to: 10.0,
            y_from: -10.0,
            y_to: 10.0,
            z,
            x_label: String::new(),
            y_label: String::new(),
            z_label: String::new(),
            cells: false,
            mesh: None,
            wrapped: None,
        };
        let lines = level_lines(&grid, 5.0);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].1, "closed");
        // All points are on the circle of radius 5 (within the linear interpolation).
        for p in &lines[0].0 {
            assert!((p.0.hypot(p.1) - 5.0).abs() < 0.1, "{p:?}");
        }
        // A level outside the data gives no line.
        assert!(level_lines(&grid, 20.0).is_empty());
    }
}
