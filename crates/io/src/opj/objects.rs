//! Drawn objects of a graph layer (opj-format.md 14.4): lines and arrows, rectangles and circles, with the places
//! that annotations are attached to.

use super::details::ReferenceLine;
use super::graph::{ANN_COLOR_AT, color_code, f64_at, u8_at, u16_at, u32_at};
use super::window::WinAnnotation;
use argos_core::color::Color;
use argos_core::graph::{Axis, Dash, ScaleKind};
use argos_core::shape::{Shape, ShapeKind};

/// Class of an annotation: the byte in its header.
const ANN_CLASS_AT: usize = 0x02;
/// Setting objects and pictures.
const CLASS_EMBEDDED: u8 = 0x23;
const CLASS_LINE: u8 = 0x22;
const CLASS_BOX: u8 = 0x21;
/// Set for an object that lies behind the data.
const CLASS_BEHIND_BIT: u8 = 0x10;
/// Where the numbers of an object's place are measured (low nibble of the flag byte `0x28`).
const ATTACH_AT: usize = 0x28;
// The style block of a line.
/// The transparency of a box in percent, behind its colour in the header.
const TRANSPARENCY_AT: usize = ANN_COLOR_AT + 4;
const LINE_POINTS_AT: usize = 0x00;
const LINE_DASH_AT: usize = 0x12;
const LINE_WIDTH_AT: usize = 0x13;
const LINE_X_AT: usize = 0x20;
const LINE_Y_AT: usize = 0x40;
const LINE_BEGIN_AT: usize = 0x60;
const LINE_END_AT: usize = 0x6C;
const LINE_STYLE_LEN: usize = 0x78;
/// How many times larger than stored the head of a line of 1 pt would be; it is never smaller than stored.
const HEAD_PER_LINE_WIDTH: f64 = 0.75;
/// An arrow head that is a bar across the end of the line.
const HEAD_BAR: u32 = 7;
// The style block of a box.
const BOX_SHAPE_AT: usize = 0x00;
const BOX_WIDTH_AT: usize = 0x05;
const BOX_DASH_AT: usize = 0x08;
const BOX_FILL_AT: usize = 0x42;
const BOX_CIRCLE: u8 = 2;
/// Widths are stored in 1/500 point.
const PER_POINT: f64 = 500.0;
/// Straight pieces that a curved line is drawn with.
const CURVE_PIECES: usize = 16;

/// The frame of the layer that holds the objects.
pub(super) struct Place<'a> {
    /// Left, top, width and height in points.
    pub frame: (f64, f64, f64, f64),
    /// Page width and height in points.
    pub page: (f64, f64),
    pub x: &'a Axis,
    pub y: &'a Axis,
    /// The factor that the layer draws its lines with.
    pub scale: f64,
}

/// The place of an axis value as a fraction of the axis, `None` for a value the scale cannot show.
fn along(axis: &Axis, v: f64) -> Option<f64> {
    let on = |v: f64| match axis.scale {
        ScaleKind::Linear => Some(v),
        ScaleKind::Log10 | ScaleKind::Ln | ScaleKind::Log2 => (v > 0.0).then(|| v.log10()),
        _ => None,
    };
    let (lo, hi) = (on(axis.min?)?, on(axis.max?)?);
    let f = (on(v)? - lo) / (hi - lo);
    f.is_finite().then_some(f)
}

impl Place<'_> {
    /// A stored point as fractions of the layer frame. The numbers are fractions of the frame (0), of the page (1) or
    /// values of the axes (2).
    pub(super) fn point(&self, attach: u8, x: f64, y: f64) -> Option<(f64, f64)> {
        let (l, t, w, h) = self.frame;
        let p = match attach & 0x0F {
            0 => (x, y),
            1 => ((x * self.page.0 - l) / w, (y * self.page.1 - t) / h),
            2 => (along(self.x, x)?, 1.0 - along(self.y, y)?),
            _ => return None,
        };
        (p.0.is_finite() && p.1.is_finite() && p.0.abs() < 100.0 && p.1.abs() < 100.0).then_some(p)
    }
}

/// The reference lines at values of the X and of the Y axis as lines across the frame.
pub(super) fn reference_lines([x, y]: &[Vec<ReferenceLine>; 2], place: &Place<'_>) -> Vec<Shape> {
    let line = |r: &ReferenceLine, from: (f64, f64), to: (f64, f64)| {
        let mut s = Shape::new(ShapeKind::Line, from, to);
        (s.color, s.width_pt, s.dash) = (r.color, r.width_pt * place.scale, r.dash);
        s
    };
    let inside = |f: &f64| (-1e-6..=1.0 + 1e-6).contains(f);
    let across = x.iter().filter_map(|r| {
        let f = along(place.x, r.value).filter(inside)?;
        Some(line(r, (f, 0.0), (f, 1.0)))
    });
    let level = y.iter().filter_map(|r| {
        let f = 1.0 - along(place.y, r.value).filter(inside)?;
        Some(line(r, (0.0, f), (1.0, f)))
    });
    across.chain(level).collect()
}

fn width_at(b: &[u8], at: usize) -> f64 {
    (f64::from(u16_at(b, at)) / PER_POINT).clamp(0.0, 50.0)
}

/// Points of a cubic curve through its first and last control point.
fn curve_points(c: [(f64, f64); 4]) -> Vec<(f64, f64)> {
    (0..=CURVE_PIECES)
        .map(|i| {
            let t = i as f64 / CURVE_PIECES as f64;
            let s = 1.0 - t;
            let w = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
            c.iter().zip(w).fold((0.0, 0.0), |a, (p, w)| (a.0 + p.0 * w, a.1 + p.1 * w))
        })
        .collect()
}

/// Whether an annotation is a picture put on the graph, such as a copy of another graph (Origin names it `EMF`).
pub(super) fn is_picture(a: &WinAnnotation) -> bool {
    u8_at(&a.header, ANN_CLASS_AT) & !CLASS_BEHIND_BIT == CLASS_EMBEDDED && a.name(24).starts_with("EMF")
}

/// The shapes that draw an annotation: none for one that is not a drawn object. `group` is the number that the pieces
/// of one object get.
pub(super) fn shapes(a: &WinAnnotation, place: &Place<'_>, group: u32) -> Vec<Shape> {
    let class = u8_at(&a.header, ANN_CLASS_AT);
    let mut out = match class & !CLASS_BEHIND_BIT {
        CLASS_LINE => line(a, place, group),
        CLASS_BOX => boxed(a, place).into_iter().collect(),
        _ => Vec::new(),
    };
    for shape in &mut out {
        shape.behind_data = class & CLASS_BEHIND_BIT != 0;
    }
    out
}

fn line(a: &WinAnnotation, place: &Place<'_>, group: u32) -> Vec<Shape> {
    let b = &a.block1;
    if b.len() < LINE_STYLE_LEN {
        return Vec::new();
    }
    let attach = u8_at(&a.header, ATTACH_AT);
    let point = |k: usize| place.point(attach, f64_at(b, LINE_X_AT + 8 * k), f64_at(b, LINE_Y_AT + 8 * k));
    let points = if u8_at(b, LINE_POINTS_AT) == 4 {
        [point(0), point(1), point(2), point(3)]
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .map(|c| curve_points([c[0], c[1], c[2], c[3]]))
    } else {
        point(0).zip(point(1)).map(|(p, q)| vec![p, q])
    };
    let Some(points) = points else { return Vec::new() };
    let mut style = Shape::new(ShapeKind::Line, (0.0, 0.0), (0.0, 0.0));
    if let Some(c) = color_code(&a.header, ANN_COLOR_AT) {
        style.color = c;
    }
    style.width_pt = width_at(b, LINE_WIDTH_AT);
    style.dash = Dash::ALL.get(usize::from(u8_at(b, LINE_DASH_AT))).copied().unwrap_or(Dash::Solid);
    // the head of a wide line grows with it (measured on lines of 2, 4 and 4.5 pt)
    let scale = (HEAD_PER_LINE_WIDTH * style.width_pt).max(1.0) * place.scale;
    style.width_pt *= place.scale;
    let pieces = points.len() - 1;
    let mut out: Vec<Shape> =
        points.windows(2).map(|w| Shape { x1: w[0].0, y1: w[0].1, x2: w[1].0, y2: w[1].1, ..style.clone() }).collect();
    let (_, _, fw, fh) = place.frame;
    // the head at the start turns the first piece round when the line has several
    for (at, last) in [(LINE_BEGIN_AT, false), (LINE_END_AT, true)] {
        let (kind, across, length) =
            (u32_at(b, at), f64::from(u32_at(b, at + 4)) / PER_POINT, f64::from(u32_at(b, at + 8)) / PER_POINT);
        if kind == 0 {
            continue;
        }
        let i = if last { pieces - 1 } else { 0 };
        if kind == HEAD_BAR {
            let s = &out[i];
            let (end, d) = if last {
                ((s.x2, s.y2), (s.x2 - s.x1, s.y2 - s.y1))
            } else {
                ((s.x1, s.y1), (s.x1 - s.x2, s.y1 - s.y2))
            };
            let (dx, dy) = (d.0 * fw, d.1 * fh);
            let len = dx.hypot(dy);
            if len > 0.0 {
                let (nx, ny) = (-dy / len * across / 2.0 / fw, dx / len * across / 2.0 / fh);
                out.push(Shape {
                    x1: end.0 - nx,
                    y1: end.1 - ny,
                    x2: end.0 + nx,
                    y2: end.1 + ny,
                    dash: Dash::Solid,
                    ..style.clone()
                });
            }
            continue;
        }
        let s = &mut out[i];
        if length > 0.0 && length <= 200.0 {
            s.head_pt = length * scale;
            s.head_width_pt = Some(across * scale).filter(|w| *w > 0.0 && *w <= 200.0);
        }
        if last {
            s.kind = ShapeKind::Arrow;
        } else if s.kind == ShapeKind::Line
            && pieces == 1
            && u32_at(b, LINE_END_AT) != 0
            && u32_at(b, LINE_END_AT) != HEAD_BAR
        {
            s.head_at_start = true;
        } else {
            (s.x1, s.y1, s.x2, s.y2) = (s.x2, s.y2, s.x1, s.y1);
            s.kind = ShapeKind::Arrow;
        }
    }
    if out.len() > 1 {
        out.iter_mut().for_each(|s| s.group = Some(group));
    }
    out
}

fn boxed(a: &WinAnnotation, place: &Place<'_>) -> Option<Shape> {
    let b = &a.block1;
    if b.len() < BOX_FILL_AT + 4 {
        return None;
    }
    let (l, t, r, btm) = super::graph::annotation_rect_pt(a);
    if r <= l && btm <= t {
        return None;
    }
    let (fl, ft, fw, fh) = place.frame;
    let kind = if u8_at(b, BOX_SHAPE_AT) == BOX_CIRCLE { ShapeKind::Ellipse } else { ShapeKind::Rectangle };
    let mut s = Shape::new(kind, ((l - fl) / fw, (t - ft) / fh), ((r - fl) / fw, (btm - ft) / fh));
    let opaque = 1.0 - f64::from(u8_at(&a.header, TRANSPARENCY_AT).min(100)) / 100.0;
    let seen = |c: Color| Color::rgba(c.r, c.g, c.b, (255.0 * opaque).round() as u8);
    s.fill = color_code(b, BOX_FILL_AT).map(seen);
    s.dash = Dash::ALL.get(usize::from(u8_at(b, BOX_DASH_AT))).copied().unwrap_or(Dash::Solid);
    match color_code(&a.header, ANN_COLOR_AT) {
        Some(c) => {
            s.color = seen(c);
            s.width_pt = width_at(b, BOX_WIDTH_AT) * place.scale;
        }
        // no border
        None => s.width_pt = 0.0,
    }
    (s.fill.is_some() || s.width_pt > 0.0).then_some(s)
}
