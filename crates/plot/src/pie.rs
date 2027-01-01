//! Origin's two other pies (graphing spec 14.17, 14.21): the 3D colour pie, an ellipse seen from
//! above at a slant with a side band, and the flat black and white pie whose slices carry hatch
//! patterns. The flat colour pie stays in `plots.rs`.
//!
//! The scene has no clip item, so a hatch is computed against the slice outline: [`hatch`] cuts
//! parallel lines against any simple polygon and returns the pieces inside it.

use crate::LayerGeometry;
use crate::Rect;
use crate::data::{PieData, PlotData};
use crate::scene::{Anchor, Item, Stroke, TextItem, line_to, move_to, push_num};
use argos_core::Color;
use argos_core::graph::PieStyle;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Height of the ellipse over its width in the 3D pie (measured in Origin: 0.5455).
pub(crate) const SLANT: f64 = 0.5455;
/// Thickness of the 3D pie's side band over the ellipse's width (measured: 0.278 of the radius).
const BAND: f64 = 0.139;
/// Where the 3D pie's first slice starts, clockwise from 12 o'clock (measured in Origin: the first
/// boundary of four equal slices lies 32.4 degrees below 3 o'clock).
const START_3D: f64 = 122.4 * PI / 180.0;

/// A share as Origin prints it on a pie: at most two decimals, trailing zeros dropped (measured:
/// `18.6%`, `25%`, `33.33%`).
pub(crate) fn share_text(percent: f64) -> String {
    let s = format!("{percent:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{s}%")
}

/// What the label of slice `i` shows (T837, the Labels tab): the ticked parts joined with ", " in the order
/// category, value, percentage, or `None` when none is ticked. A category longer than 24 characters is cut to 23
/// and an ellipsis, as the legend cuts it. The order, the separator and the cut are Argos's choice, not measured.
fn slice_label(pie: &PieData, i: usize, percent: f64) -> Option<String> {
    let s = &pie.style;
    let mut parts = Vec::new();
    if s.label_category {
        let name = &pie.names[i];
        parts.push(if name.chars().count() > 24 {
            format!("{}\u{2026}", name.chars().take(23).collect::<String>())
        } else {
            name.clone()
        });
    }
    if s.label_value {
        parts.push(pie.value_texts[i].clone());
    }
    if s.label_percent {
        parts.push(share_text(percent));
    }
    // An empty part (a blank category cell) is left out, so that no comma stands alone in the label (T837).
    parts.retain(|p| !p.is_empty());
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// The legend's measures: the width of the column (capped to 40% of the frame), the font size and
/// row height (shrunk so every row fits in the frame's height) and the longest name in characters.
struct LegendBox {
    width: f64,
    fs: f64,
    row: f64,
    chars: usize,
}

fn legend_box(pie: &PieData, f: Rect) -> LegendBox {
    let n = pie.names.len().max(1) as f64;
    let fs = pie.legend_font.size_pt.min((f.h - 0.5 * pie.legend_font.size_pt) / (1.15 * n)).max(3.0);
    let longest = pie.names.iter().map(|n| n.chars().count()).max().unwrap_or(0);
    // Origin's samples are two font sizes wide and one high, in rows 1.15 font sizes apart (measured).
    let wanted = longest as f64 * 0.55 * fs + 2.4 * fs + fs;
    let width = wanted.min(0.4 * f.w);
    let chars = (((width - 3.4 * fs) / (0.55 * fs)).floor().max(1.0)) as usize;
    LegendBox { width, fs, row: 1.15 * fs, chars }
}

fn arc_to(d: &mut String, rx: f64, ry: f64, sweep: bool, x: f64, y: f64) {
    d.push('A');
    push_num(d, rx);
    d.push(' ');
    push_num(d, ry);
    d.push_str(if sweep { " 0 0 1 " } else { " 0 0 0 " });
    push_num(d, x);
    d.push(' ');
    push_num(d, y);
}

/// The outline of a slice of the ellipse (`rx`, `ry`) round (`cx`, `cy`), as path data.
fn slice_path(cx: f64, cy: f64, rx: f64, ry: f64, from: f64, to: f64) -> String {
    let point = |a: f64| (cx + rx * a.sin(), cy - ry * a.cos());
    let mut d = String::new();
    if to - from >= TAU - 1e-9 {
        move_to(&mut d, cx, cy - ry);
        arc_to(&mut d, rx, ry, true, cx, cy + ry);
        arc_to(&mut d, rx, ry, true, cx, cy - ry);
    } else {
        let (p, q) = (point(from), point(to));
        move_to(&mut d, cx, cy);
        line_to(&mut d, p.0, p.1);
        d.push('A');
        push_num(&mut d, rx);
        d.push(' ');
        push_num(&mut d, ry);
        d.push_str(if to - from > PI { " 0 1 1 " } else { " 0 0 1 " });
        push_num(&mut d, q.0);
        d.push(' ');
        push_num(&mut d, q.1);
    }
    d.push('Z');
    d
}

/// The thickness the Pie Geometry box shows for the 3D colour pie while no view angle is set: its measured band
/// (0.278 of the radius) in % of the radius at its own slant, so that typing it keeps the band as it is.
pub const PIE_THICKNESS_3D_SHOWN: f64 = 33.2;

/// The projection of a pie: `ratio` is the height of the ellipse over its width, and the returned band is the height
/// of the side band on the page, in the units of the page. A flat pie (view 90, or none for the flat kinds) has no
/// band. The 3D colour pie keeps its measured slant and band when neither view nor thickness is set.
pub(crate) fn projection(colour_3d: bool, style: &PieStyle, rx: f64) -> (f64, f64) {
    let (ratio, cos_v) = match style.view_angle_deg {
        Some(v) => {
            let v = v.clamp(10.0, 90.0).to_radians();
            (v.sin(), v.cos())
        }
        None if colour_3d => (SLANT, (1.0 - SLANT * SLANT).sqrt()),
        None => (1.0, 0.0),
    };
    if ratio >= 1.0 - 1e-12 {
        return (1.0, 0.0);
    }
    let band = match style.thickness_pct {
        None if colour_3d && style.view_angle_deg.is_none() => BAND * 2.0 * rx,
        t => t.unwrap_or(33.0) / 100.0 * rx * cos_v,
    };
    (ratio, band)
}

/// Where the first slice starts, in radians clockwise from 12 o'clock: Starting Azimuth (degrees clockwise from 3 o'clock
/// on the page, which stays so with counter-clockwise slices) plus 90 degrees; without it the kind's own start.
fn start_angle(colour_3d: bool, style: &PieStyle) -> f64 {
    match style.start_azimuth_deg {
        Some(az) => (az + 90.0).to_radians(),
        None if colour_3d => START_3D,
        None => 0.0,
    }
}

/// One slice as drawn: where its sweep starts and ends, in radians clockwise from 12 o'clock (a counter-clockwise
/// pie has `end < start`), the middle of the sweep, and the page offset of an exploded slice (x right, y down; zero
/// when whole).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wedge {
    pub start: f64,
    pub end: f64,
    pub mid: f64,
    pub offset: (f64, f64),
    pub exploded: bool,
}

/// The slices of a pie: `values` (positive) from `start` (radians, clockwise from 12 o'clock), clockwise or
/// counter-clockwise, each sweep proportional to its value. An exploded slice moves `displacement` (its length
/// in the plane of the disk) along its middle; `ratio` is the ellipse's height over its width, so the move on the
/// page is `(d cos m, d sin m * ratio)` in azimuth terms (see the tests for the numbers).
pub(crate) fn wedges(
    values: &[f64],
    start: f64,
    ccw: bool,
    exploded: &[bool],
    displacement: f64,
    ratio: f64,
) -> Vec<Wedge> {
    let total: f64 = values.iter().sum();
    let mut cur = start;
    values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let w = v / total * TAU;
            let from = cur;
            let to = if ccw { from - w } else { from + w };
            cur = to;
            let mid = (from + to) / 2.0;
            let is_out = exploded.get(i).copied().unwrap_or(false);
            let offset =
                if is_out { (displacement * mid.sin(), -displacement * ratio * mid.cos()) } else { (0.0, 0.0) };
            Wedge { start: from, end: to, mid, offset, exploded: is_out }
        })
        .collect()
}

/// The slices of a pie with its settings: the explode rows are worksheet rows, matched to the slices' rows.
fn slice_wedges(pie: &PieData, colour_3d: bool, ratio: f64, rx: f64) -> Vec<Wedge> {
    let exploded: Vec<bool> = pie.rows.iter().map(|r| pie.style.explode.contains(r)).collect();
    wedges(
        &pie.values,
        start_angle(colour_3d, &pie.style),
        pie.style.counter_clockwise,
        &exploded,
        pie.style.displacement_pct / 100.0 * rx,
        ratio,
    )
}

/// The pie's solid: the top ellipse (`rx`, `ry`) round (`cx`, `cy`) and the side band `t` below it.
#[derive(Clone, Copy)]
pub(crate) struct Body {
    pub(crate) cx: f64,
    pub(crate) cy: f64,
    pub(crate) rx: f64,
    pub(crate) ry: f64,
    pub(crate) t: f64,
}

impl Body {
    /// The centre of the top of a slice: moved with the slice when it is exploded.
    fn centre(&self, w: &Wedge) -> (f64, f64) {
        (self.cx + w.offset.0, self.cy + w.offset.1)
    }

    /// The point of the top's rim at angle `a` (clockwise from 12 o'clock) round `c`.
    fn point(&self, c: (f64, f64), a: f64) -> (f64, f64) {
        (c.0 + self.rx * a.sin(), c.1 - self.ry * a.cos())
    }
}

/// The lower and the higher angle of a slice's sweep.
fn bounds(w: &Wedge) -> (f64, f64) {
    (w.start.min(w.end), w.start.max(w.end))
}

/// The top of a slice as path data.
fn top_path(body: &Body, w: &Wedge) -> String {
    let (lo, hi) = bounds(w);
    let c = body.centre(w);
    slice_path(c.0, c.1, body.rx, body.ry, lo, hi)
}

/// Where the share of a slice is printed: outside its middle, and below the band on the front half.
fn label_point(body: &Body, w: &Wedge) -> (f64, f64) {
    let c = body.centre(w);
    let drop = if w.mid.cos() < 0.0 { body.t } else { 0.0 };
    (c.0 + 1.12 * body.rx * w.mid.sin(), c.1 - 1.12 * body.ry * w.mid.cos() + drop)
}

/// The side faces of the body: the front rim part of each slice (angles 90 to 270 degrees), and for each exploded
/// slice the cut face at each edge that faces the viewer and meets a slice at another offset. Without an exploded
/// slice they come in slice order, as before T837; with one they are sorted back to front by the page height of
/// the middle of their lower edge.
fn side_items(body: &Body, wedges: &[Wedge], colors: &[Color], outline: &Stroke) -> Vec<Item> {
    side_keyed(body, wedges, colors, outline).into_iter().map(|(_, item)| item).collect()
}

/// [`side_items`] with the sort key of each face (the page height of the middle of its lower edge), in draw order.
pub(crate) fn side_keyed(body: &Body, wedges: &[Wedge], colors: &[Color], outline: &Stroke) -> Vec<(f64, Item)> {
    let (rx, ry, t) = (body.rx, body.ry, body.t);
    if t <= 0.0 {
        return Vec::new();
    }
    let n = wedges.len();
    let mut items: Vec<(f64, Item)> = Vec::new();
    for (i, w) in wedges.iter().enumerate() {
        let (lo, hi) = bounds(w);
        let c = body.centre(w);
        // The turns -3 to 3 cover every front half a slice can reach; the ones without overlap add nothing.
        for k in -3..=3 {
            let turn = k as f64 * TAU;
            let (a, b) = (lo.max(FRAC_PI_2 + turn), hi.min(PI + FRAC_PI_2 + turn));
            if b <= a {
                continue;
            }
            let (p, q) = (body.point(c, a), body.point(c, b));
            let mut d = String::new();
            move_to(&mut d, p.0, p.1);
            arc_to(&mut d, rx, ry, true, q.0, q.1);
            line_to(&mut d, q.0, q.1 + t);
            arc_to(&mut d, rx, ry, false, p.0, p.1 + t);
            d.push('Z');
            let key = c.1 - ry * (0.5 * (a + b)).cos() + t;
            items.push((key, Item::Path { d, fill: Some(colors[i]), stroke: Some(outline.clone()) }));
        }
    }
    if n >= 2 {
        for (i, w) in wedges.iter().enumerate() {
            let prev = (i + n - 1) % n;
            let next = (i + 1) % n;
            // A clockwise slice meets its previous slice at its lower edge; a counter-clockwise one its next.
            let (lo_nb, hi_nb) = if w.start <= w.end { (prev, next) } else { (next, prev) };
            let (lo, hi) = bounds(w);
            let c = body.centre(w);
            // The outward normal of the lower edge points away from the viewer when sin < 0, that of the higher
            // edge when sin > 0 (the angles are measured from 12 o'clock, so cos(azimuth) = sin(angle)).
            for (e, nb, visible) in [(lo, lo_nb, lo.sin() < 0.0), (hi, hi_nb, hi.sin() > 0.0)] {
                if !visible || wedges[nb].offset == w.offset {
                    continue;
                }
                let rim = body.point(c, e);
                let mut d = String::new();
                move_to(&mut d, c.0, c.1);
                line_to(&mut d, rim.0, rim.1);
                line_to(&mut d, rim.0, rim.1 + t);
                line_to(&mut d, c.0, c.1 + t);
                d.push('Z');
                let key = 0.5 * (c.1 + rim.1) + t;
                items.push((key, Item::Path { d, fill: Some(colors[i]), stroke: Some(outline.clone()) }));
            }
        }
    }
    if wedges.iter().any(|w| w.exploded) {
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    items
}

/// The 3D colour pie.
pub(crate) fn draw_pie_3d(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let Some(pie) = &pd.pie else { return };
    let f = geom.frame;
    out.push(Item::Rect { rect: f, fill: None, stroke: Some(Stroke::solid(Color::BLACK, 1.0)) });
    if pie.values.iter().sum::<f64>() <= 0.0 {
        return;
    }
    // Origin centres the pie (top and band together) in the frame; its radius is a quarter of the
    // frame's width, or less in a tall frame (measured: 0.254 of the width, 0.349 of the height).
    let rx = (0.254 * f.w).min(0.349 * f.h).max(5.0);
    let (ratio, t) = projection(true, &pie.style, rx);
    let (cx, cy) = (f.x + 0.5 * f.w, f.y + 0.5 * f.h - 0.5 * t);
    let body = Body { cx, cy, rx, ry: ratio * rx, t };
    let outline = Stroke::solid(Color::BLACK, 0.5);
    let wedges = slice_wedges(pie, true, ratio, rx);
    // The band has the slice's own colour, as in Origin.
    out.extend(side_items(&body, &wedges, &pie.colors, &outline));
    for (i, w) in wedges.iter().enumerate() {
        out.push(Item::Path { d: top_path(&body, w), fill: Some(pie.colors[i]), stroke: Some(outline.clone()) });
    }
    let labels = wedges
        .iter()
        .map(|w| {
            let (x, y) = label_point(&body, w);
            let (lo, hi) = bounds(w);
            (hi - lo, x, y, w.mid, w.offset)
        })
        .collect();
    place_labels(out, pie, f, labels, (&body, &wedges), (cx, cy + 0.5 * t, 1.12 * rx, 1.12 * (body.ry + 0.5 * t)));
    let colors = pie.colors.clone();
    legend(out, pie, f, &mut |out, rect, i| {
        out.push(Item::Rect { rect, fill: Some(colors[i]), stroke: Some(outline.clone()) });
    });
}

/// The 2D black and white pie: white slices with a hatch pattern each.
pub(crate) fn draw_pie_bw(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let Some(pie) = &pd.pie else { return };
    let f = geom.frame;
    out.push(Item::Rect { rect: f, fill: None, stroke: Some(Stroke::solid(Color::BLACK, 1.0)) });
    if pie.values.iter().sum::<f64>() <= 0.0 {
        return;
    }
    // Centred in the frame, as Origin draws it (measured: radius 0.349 of the frame's height).
    let r = (0.349 * f.h).min(0.259 * f.w).max(5.0);
    let (ratio, t) = projection(false, &pie.style, r);
    let (cx, cy) = (f.x + 0.5 * f.w, f.y + 0.5 * f.h);
    let body = Body { cx, cy, rx: r, ry: ratio * r, t };
    let outline = Stroke::solid(Color::BLACK, 0.5);
    let wedges = slice_wedges(pie, false, ratio, r);
    let white = vec![Color::WHITE; wedges.len()];
    out.extend(side_items(&body, &wedges, &white, &outline));
    let mut labels = Vec::new();
    for (i, w) in wedges.iter().enumerate() {
        let (lo, hi) = bounds(w);
        let c = body.centre(w);
        // The slice as a polygon (the arc in steps of about 1 degree) for the hatch.
        let steps = (((hi - lo) / 0.0175).ceil() as usize).max(2);
        let mut poly: Vec<(f64, f64)> = Vec::new();
        if hi - lo < TAU - 1e-9 {
            poly.push(c);
        }
        poly.extend((0..=steps).map(|k| body.point(c, lo + (hi - lo) * k as f64 / steps as f64)));
        let d = top_path(&body, w);
        out.push(Item::Path { d: d.clone(), fill: Some(Color::WHITE), stroke: None });
        pattern(out, &poly, i);
        out.push(Item::Path { d, fill: None, stroke: Some(outline.clone()) });
        let (x, y) = label_point(&body, w);
        labels.push((hi - lo, x, y, w.mid, w.offset));
    }
    place_labels(out, pie, f, labels, (&body, &wedges), (cx, cy + 0.5 * t, 1.12 * r, 1.12 * (body.ry + 0.5 * t)));
    legend(out, pie, f, &mut |out, rect, i| {
        out.push(Item::Rect { rect, fill: Some(Color::WHITE), stroke: None });
        let (x1, y1) = (rect.x + rect.w, rect.y + rect.h);
        pattern(out, &[(rect.x, rect.y), (x1, rect.y), (x1, y1), (rect.x, y1)], i);
        out.push(Item::Rect { rect, fill: None, stroke: Some(outline.clone()) });
    });
}

/// Origin's pie: a pie of 70 % of the frame height, a little left of the middle, slices clockwise
/// from 12 o'clock outlined in black, each labelled outside with its share to two decimals, a
/// legend of squares and names at the top right, and a black frame around the layer (measured).
/// Each slice is followed by its label, as before T837.
pub(crate) fn draw_pie_flat(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let Some(pie) = &pd.pie else { return };
    let f = geom.frame;
    out.push(Item::Rect { rect: f, fill: None, stroke: Some(Stroke::solid(Color::BLACK, 1.0)) });
    let total: f64 = pie.values.iter().sum();
    if total <= 0.0 {
        return;
    }
    let r = 0.35 * f.h.min(f.w);
    let (ratio, t) = projection(false, &pie.style, r);
    let (cx, cy) = (f.x + 0.42 * f.w, f.y + 0.5 * f.h);
    let body = Body { cx, cy, rx: r, ry: ratio * r, t };
    let outline = Stroke::solid(Color::BLACK, 0.5);
    let wedges = slice_wedges(pie, false, ratio, r);
    out.extend(side_items(&body, &wedges, &pie.colors, &outline));
    for (i, w) in wedges.iter().enumerate() {
        out.push(Item::Path { d: top_path(&body, w), fill: Some(pie.colors[i]), stroke: Some(outline.clone()) });
        // The share, outside the slice, next to its middle.
        let (x, y) = label_point(&body, w);
        let size = pie.label_font.size_pt;
        let anchor = if w.mid.sin() > 0.3 {
            Anchor::Start
        } else if w.mid.sin() < -0.3 {
            Anchor::End
        } else {
            Anchor::Middle
        };
        if let Some(text) = slice_label(pie, i, pie.values[i] / total * 100.0) {
            out.push(Item::Text(TextItem {
                x,
                y: y + 0.35 * size,
                text,
                family: pie.label_font.family.clone(),
                size,
                bold: pie.label_font.bold,
                italic: pie.label_font.italic,
                color: pie.label_font.color,
                anchor,
                rotate_ccw: 0.0,
            }));
        }
    }
    // The legend: a square and the name of each slice, from the top right corner down.
    let fs = pie.legend_font.size_pt;
    let row = 1.3 * fs;
    let width = pie.names.iter().map(|n| n.chars().count()).max().unwrap_or(0) as f64 * 0.55 * fs + 2.4 * fs;
    let x0 = f.x + f.w - width - 0.5 * fs;
    for (i, name) in pie.names.iter().enumerate() {
        let y = f.y + 0.5 * fs + i as f64 * row;
        out.push(Item::Rect {
            rect: Rect { x: x0, y, w: fs, h: fs },
            fill: Some(pie.colors[i]),
            stroke: Some(outline.clone()),
        });
        out.push(Item::Text(TextItem {
            x: x0 + 1.4 * fs,
            y: y + 0.8 * fs,
            text: name.clone(),
            family: pie.legend_font.family.clone(),
            size: fs,
            bold: pie.legend_font.bold,
            italic: pie.legend_font.italic,
            color: pie.legend_font.color,
            anchor: Anchor::Start,
            rotate_ccw: 0.0,
        }));
    }
}

/// How far exploded slices reach to the right (or left) of the pie's middle at the height of a line of text centred on
/// `y`, their side band included; `skip` is left out. None when no exploded slice is there.
fn exploded_reach(body: &Body, wedges: &[Wedge], skip: Option<usize>, y: f64, half: f64, right: bool) -> Option<f64> {
    let side = if right { 1.0 } else { -1.0 };
    let mut reach: Option<f64> = None;
    for (_, w) in wedges.iter().enumerate().filter(|(i, w)| w.exploded && Some(*i) != skip) {
        let (lo, hi) = bounds(w);
        let c = body.centre(w);
        // the rim in steps of about 1 degree, then both straight edges
        let steps = (((hi - lo) / 0.0175).ceil() as usize).max(2);
        let rim = (0..=steps).map(|k| body.point(c, lo + (hi - lo) * k as f64 / steps as f64));
        let edges = [lo, hi].into_iter().flat_map(|a| {
            let end = body.point(c, a);
            (0..50).map(move |k| {
                let u = k as f64 / 50.0;
                (c.0 + u * (end.0 - c.0), c.1 + u * (end.1 - c.1))
            })
        });
        for (x, top) in rim.chain(edges) {
            let out = side * (x - body.cx);
            if top - half <= y && y <= top + body.t + half && out > reach.unwrap_or(0.0) {
                reach = Some(out);
            }
        }
    }
    reach
}

/// Prints the shares (`span` radians, x, y, angle of the middle) outside their slices. Labels on
/// the same side that would overprint are pushed apart vertically, then kept inside the frame.
fn place_labels(
    out: &mut Vec<Item>,
    pie: &PieData,
    f: Rect,
    labels: Vec<(f64, f64, f64, f64, (f64, f64))>,
    (body, wedges): (&Body, &[Wedge]),
    ell: (f64, f64, f64, f64),
) {
    // With every tick of the Labels tab off there is no label to place (T837).
    if !(pie.style.label_value || pie.style.label_percent || pie.style.label_category) {
        return;
    }
    let size = pie.label_font.size_pt;
    let gap = 1.15 * size;
    let mut ys: Vec<f64> = labels.iter().map(|l| l.2).collect();
    for right in [true, false] {
        let mut idx: Vec<usize> = (0..labels.len()).filter(|&i| (labels[i].3.sin() >= 0.0) == right).collect();
        idx.sort_by(|&a, &b| ys[a].total_cmp(&ys[b]));
        for w in 1..idx.len() {
            if ys[idx[w]] - ys[idx[w - 1]] < gap {
                ys[idx[w]] = ys[idx[w - 1]] + gap;
            }
        }
        let floor = f.y + f.h - 0.5 * size;
        for w in (0..idx.len()).rev() {
            let limit = if w + 1 < idx.len() { ys[idx[w + 1]] - gap } else { floor };
            if ys[idx[w]] > limit {
                ys[idx[w]] = limit;
            }
        }
    }
    for (i, (l, &y)) in labels.iter().zip(&ys).enumerate() {
        let (span, mut x, mid, shift) = (l.0, l.1, l.3, l.4);
        let moved = (y - l.2).abs() > 1e-6;
        if moved {
            // A label pushed along the side keeps clear of the ellipse: it moves out to the rim of its own slice,
            // which an exploded slice has moved by its offset.
            let t = ((y - (ell.1 + shift.1)) / ell.3).clamp(-1.0, 1.0);
            let off = ell.2 * (1.0 - t * t).sqrt() + 0.2 * size;
            x = ell.0 + shift.0 + if mid.sin() >= 0.0 { off } else { -off };
        }
        let anchor = if moved {
            if mid.sin() >= 0.0 { Anchor::Start } else { Anchor::End }
        } else if mid.sin() > 0.3 {
            Anchor::Start
        } else if mid.sin() < -0.3 {
            Anchor::End
        } else {
            Anchor::Middle
        };
        // No label over a slice that is pulled out beside it (its own slice counts only after a push).
        let skip = if moved { None } else { Some(i) };
        if anchor != Anchor::Middle
            && let Some(reach) = exploded_reach(body, wedges, skip, y, 0.6 * size, anchor == Anchor::Start)
        {
            let least = reach + 0.2 * size;
            x = if anchor == Anchor::Start { x.max(body.cx + least) } else { x.min(body.cx - least) };
        }
        if let Some(text) = slice_label(pie, i, span / TAU * 100.0) {
            out.push(Item::Text(TextItem {
                x,
                y: y + 0.35 * size,
                text,
                family: pie.label_font.family.clone(),
                size,
                bold: pie.label_font.bold,
                italic: pie.label_font.italic,
                color: pie.label_font.color,
                anchor,
                rotate_ccw: 0.0,
            }));
        }
    }
}

/// The legend: a square and the name of each slice from the top right corner down; `square` draws
/// the square of slice `i` in the rectangle it is given.
fn legend(out: &mut Vec<Item>, pie: &PieData, f: Rect, square: &mut dyn FnMut(&mut Vec<Item>, Rect, usize)) {
    let lb = legend_box(pie, f);
    let (fs, row) = (lb.fs, lb.row);
    let x0 = (f.x + f.w - lb.width - 0.5 * fs).max(f.x + 0.5 * fs);
    for (i, name) in pie.names.iter().enumerate() {
        let y = f.y + 0.5 * fs + i as f64 * row;
        square(out, Rect { x: x0, y, w: 2.0 * fs, h: fs }, i);
        // A name too long for the column is cut and ends in an ellipsis.
        let text = if name.chars().count() > lb.chars {
            let kept: String = name.chars().take(lb.chars.saturating_sub(1)).collect();
            format!("{kept}\u{2026}")
        } else {
            name.clone()
        };
        out.push(Item::Text(TextItem {
            x: x0 + 2.4 * fs,
            y: y + 0.8 * fs,
            text,
            family: pie.legend_font.family.clone(),
            size: fs,
            bold: pie.legend_font.bold,
            italic: pie.legend_font.italic,
            color: pie.legend_font.color,
            anchor: Anchor::Start,
            rotate_ccw: 0.0,
        }));
    }
}

/// The hatch patterns of the black and white pie, by slice, as Origin's PIEBW template draws them
/// (measured on ten slices): the angles of the line families (degrees, counter-clockwise from the
/// right) and their spacing in points. Slices past the tenth start the list again.
const PATTERNS: [(&[f64], f64); 10] = [
    (&[45.0], 3.9),
    (&[45.0], 5.6),
    (&[45.0], 8.3),
    (&[135.0], 3.9),
    (&[135.0], 5.6),
    (&[135.0], 8.3),
    (&[45.0, 135.0], 3.9),
    (&[45.0, 135.0], 5.6),
    (&[45.0, 135.0], 8.3),
    (&[0.0], 4.0),
];

/// Draws the hatch pattern of slice `i` inside `poly`.
pub(crate) fn pattern(out: &mut Vec<Item>, poly: &[(f64, f64)], i: usize) {
    let (angles, spacing) = PATTERNS[i % PATTERNS.len()];
    let mut d = String::new();
    for &a in angles {
        for (p, q) in hatch(poly, a.to_radians(), spacing) {
            move_to(&mut d, p.0, p.1);
            line_to(&mut d, q.0, q.1);
        }
    }
    if !d.is_empty() {
        out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(Color::BLACK, 0.5)) });
    }
}

/// Parallel lines `spacing` apart at `angle` (radians, counter-clockwise as seen on the page, so
/// 45 degrees runs from the lower left to the upper right) cut to the inside of the simple
/// polygon `poly`. The lines sit at multiples of `spacing` from the page origin, so that
/// neighbouring shapes continue each other's pattern.
pub(crate) fn hatch(poly: &[(f64, f64)], angle: f64, spacing: f64) -> Vec<((f64, f64), (f64, f64))> {
    let u = (angle.cos(), -angle.sin());
    let n = (-u.1, u.0);
    let along = |p: (f64, f64)| p.0 * u.0 + p.1 * u.1;
    let across = |p: (f64, f64)| p.0 * n.0 + p.1 * n.1;
    if poly.len() < 3 || spacing <= 0.0 {
        return Vec::new();
    }
    let lo = poly.iter().map(|p| across(*p)).fold(f64::INFINITY, f64::min);
    let hi = poly.iter().map(|p| across(*p)).fold(f64::NEG_INFINITY, f64::max);
    let mut out = Vec::new();
    let mut k = (lo / spacing).ceil();
    while k * spacing <= hi {
        let c = k * spacing;
        k += 1.0;
        let mut hits: Vec<f64> = Vec::new();
        for j in 0..poly.len() {
            let (p, q) = (poly[j], poly[(j + 1) % poly.len()]);
            let (sp, sq) = (across(p) - c, across(q) - c);
            if (sp < 0.0) != (sq < 0.0) {
                let t = sp / (sp - sq);
                hits.push(along(p) + t * (along(q) - along(p)));
            }
        }
        hits.sort_by(|a, b| a.total_cmp(b));
        for pair in hits.chunks(2).filter(|p| p.len() == 2) {
            if pair[1] - pair[0] > 1e-6 {
                let at = |s: f64| (s * u.0 + c * n.0, s * u.1 + c * n.1);
                out.push((at(pair[0]), at(pair[1])));
            }
        }
    }
    out
}
