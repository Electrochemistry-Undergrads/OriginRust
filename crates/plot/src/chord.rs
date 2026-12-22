//! Chord diagram (T402, Origin 2021's Chord Diagram, graphing spec 14.34; Argos's look, not measured): the flows
//! of the plot's source and target columns ([`SankeyStyle`]), weighted by its Y column or counted, laid out by
//! `argos_calc::chord`.
//!
//! - The circle is centred in the layer's frame; the ring of arcs is 0.03 of the frame's shorter side wide, its
//!   outer edge at 0.43 of that side from the centre, or less (down to 0.25) to leave room in the frame for the
//!   tick values and the widest name (T595). No axes, no legend.
//! - Each node's arc is filled in the layer palette's colour by node order, with a white 0.75 pt outline.
//! - Each flow is a ribbon inside the ring from its part of the source's arc to its part of the target's arc,
//!   its sides curving through the centre (cubic curves with both control points at the centre), filled in the
//!   source's colour at 65 % opacity without an outline. A directed diagram (`directed`, T600) ends each ribbon in
//!   an arrow tip at its target: its two sides stop short of the ring by 0.08 of the ring's inner radius (at most
//!   12 pt) and meet at the middle of its part of the target's arc.
//! - Ticks and values round the ring (T595): a 3 pt tick outward from the ring at every multiple of one step of
//!   flow along each arc (0 at the arc's start), the step the smallest of 1, 2 or 5 times a power of ten that keeps
//!   neighbouring ticks at least 24 pt apart on the ring; each tick is labelled with its value, 2 pt beyond it, in
//!   the X axis tick font at 0.6 of its size, except a tick within 12 pt of its arc's end. `chord_no_ticks` (T598)
//!   leaves them out, and the ring grows into their room.
//! - A node's name is written outside its arc at its middle, beyond the tick values, in the X axis tick font at 0.8
//!   of its size: on the right half starting there, on the left half ending there. With `chord_radial_names` (T599)
//!   it is written along the radius instead, its middle on the radius: reading outward on the right half, and on the
//!   left half reading inward so that it is never upside down, ending there.

use crate::LayerGeometry;
use crate::data::PlotData;
use crate::fonts::TextMeasurer;
use crate::scene::{Item, Stroke, line_to, move_to, push_num};
use crate::text::{self, ASCENT, DESCENT};
use argos_calc::chord::{Chord, layout};
use argos_core::graph::{Font, Layer, SankeyStyle};
use argos_core::{Color, Project};

const LABEL_SCALE: f64 = 0.8;
const INNER: f64 = 0.40;
const OUTER: f64 = 0.43;
const LABEL_GAP_PT: f64 = 4.0;
const TICK_PT: f64 = 3.0;
const TICK_GAP_PT: f64 = 2.0;
const TICK_SPACING_PT: f64 = 24.0;
const TICK_SCALE: f64 = 0.6;
const TICK_COLOR: Color = Color { r: 64, g: 64, b: 64, a: 255 };
const RIBBON_ALPHA: u8 = 166;
/// The longest step of an arc drawn as straight pieces (1 degree).
const ARC_STEP: f64 = std::f64::consts::PI / 180.0;

/// What a chord diagram draws, held by its plot.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChordData {
    pub chord: Chord,
    pub colors: Vec<Color>,
    pub font: Font,
    /// Ticks and values round the ring (T595), unless the plot turns them off (T598).
    pub ticks: bool,
    /// Names along the radius (T599).
    pub radial: bool,
    /// Ribbons end in an arrow tip at their target (T600).
    pub directed: bool,
}

impl ChordData {
    /// The flows of every row: names from the style's columns, values from the plot's Y (1 when not numeric).
    pub fn new(project: &Project, layer: &Layer, pd: &PlotData) -> Option<ChordData> {
        let SankeyStyle { source, target, .. } = &pd.plot.sankey;
        let (source, target) = (project.column((*source)?)?, project.column((*target)?)?);
        let weights = project.numeric(pd.plot.y);
        let n = source.len().max(target.len());
        let rows: Vec<(String, String, f64)> = (0..n)
            .filter(|r| weights.is_none() || !pd.mask.is_some_and(|m| m.contains(r)))
            .map(|r| {
                let w = weights.map_or(1.0, |w| w.get(r).copied().unwrap_or(f64::NAN));
                (source.cell_text(r), target.cell_text(r), w)
            })
            .collect();
        let chord = layout(&rows);
        if chord.names.is_empty() {
            return None;
        }
        let k = chord.names.len();
        let colors = (0..k).map(|i| layer.palette.color(i, k)).collect();
        let mut font = layer.x_axis.tick_font.clone();
        font.size_pt *= LABEL_SCALE;
        let style = &pd.plot.sankey;
        Some(ChordData {
            chord,
            colors,
            font,
            ticks: !style.chord_no_ticks,
            radial: style.chord_radial_names,
            directed: style.directed,
        })
    }
}

/// The point at `angle` (0 at the top, clockwise) and `radius` from `c`.
fn at(c: (f64, f64), radius: f64, angle: f64) -> (f64, f64) {
    (c.0 + radius * angle.sin(), c.1 - radius * angle.cos())
}

/// Adds straight pieces along the circle of `radius` from angle `a` to `b` (the start point is already in `d`).
fn arc_to(d: &mut String, c: (f64, f64), radius: f64, a: f64, b: f64) {
    let steps = (((b - a).abs() / ARC_STEP).ceil() as usize).max(1);
    for k in 1..=steps {
        let p = at(c, radius, a + (b - a) * k as f64 / steps as f64);
        line_to(d, p.0, p.1);
    }
}

/// Adds a cubic curve to `p` with both control points at the centre `c`.
fn curve_to(d: &mut String, c: (f64, f64), p: (f64, f64)) {
    d.push('C');
    for (k, v) in [c.0, c.1, c.0, c.1, p.0, p.1].into_iter().enumerate() {
        if k > 0 {
            d.push(' ');
        }
        push_num(d, v);
    }
}

/// A ribbon from its part of the source's arc to its part of the target's on the circle of `r0` round `c`, its
/// sides curving through the centre. With a `head` above 0 (T600) the target end is an arrow tip: the sides stop
/// `head` short of the circle and meet on it at the middle of the target part.
fn ribbon_path(c: (f64, f64), r0: f64, rb: &argos_calc::chord::Ribbon, head: f64) -> String {
    let mut d = String::new();
    let p = at(c, r0, rb.from.0);
    move_to(&mut d, p.0, p.1);
    arc_to(&mut d, c, r0, rb.from.0, rb.from.1);
    if head > 0.0 {
        curve_to(&mut d, c, at(c, r0 - head, rb.to.0));
        let tip = at(c, r0, (rb.to.0 + rb.to.1) / 2.0);
        line_to(&mut d, tip.0, tip.1);
        let q = at(c, r0 - head, rb.to.1);
        line_to(&mut d, q.0, q.1);
    } else {
        curve_to(&mut d, c, at(c, r0, rb.to.0));
        arc_to(&mut d, c, r0, rb.to.0, rb.to.1);
    }
    curve_to(&mut d, c, p);
    d.push('Z');
    d
}

/// The step between ring ticks (T595): the smallest 1, 2 or 5 times a power of ten whose arc length on a ring of
/// `radius` (`scale` radians per unit of flow) is at least `spacing`.
fn tick_step(scale: f64, radius: f64, spacing: f64) -> f64 {
    if !(scale > 0.0 && radius > 0.0) {
        return f64::INFINITY;
    }
    let least = spacing / (scale * radius);
    let mut power = 10f64.powf(least.log10().floor());
    loop {
        for m in [1.0, 2.0, 5.0] {
            if m * power >= least * (1.0 - 1e-9) {
                return m * power;
            }
        }
        power *= 10.0;
    }
}

/// A tick value written with no more decimals than the step needs.
fn tick_label(v: f64, step: f64) -> String {
    let decimals = if step >= 1.0 { 0 } else { (-step.log10().floor()) as usize };
    format!("{v:.decimals$}")
}

/// Draws the ribbons, then the arcs over them, then the ticks and their values, then the names.
pub(crate) fn draw_chord(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry, m: &dyn TextMeasurer) {
    let Some(cd) = pd.chord.as_deref() else { return };
    let f = geom.frame;
    let side = f.w.min(f.h);
    let c = (f.x + f.w / 2.0, f.y + f.h / 2.0);
    let chord = &cd.chord;
    // The tick values and the names go outside the ring, so the ring shrinks to leave them room in the frame
    // (T595), down to 0.25 of the side.
    let mut tick_font = cd.font.clone();
    tick_font.size_pt *= TICK_SCALE / LABEL_SCALE;
    let tsize = tick_font.size_pt;
    let size = cd.font.size_pt;
    // Without ticks (T598) the scale is 0: the step is then infinite, so no ticks are drawn and they take no room.
    let scale = chord
        .arcs
        .first()
        .zip(chord.totals.first())
        .filter(|_| cd.ticks)
        .map_or(0.0, |(&(a, b), &t)| if t > 0.0 { (b - a) / t } else { 0.0 });
    let room = |step: f64| -> f64 {
        if !step.is_finite() {
            return 0.0;
        }
        let widest = chord
            .totals
            .iter()
            .map(|t| m.width(&tick_label((t / step).floor() * step, step), &tick_font, tsize))
            .fold(0.0, f64::max);
        TICK_PT + TICK_GAP_PT + widest.max(tsize)
    };
    let widest_name = chord.names.iter().map(|n| m.width(n, &cd.font, size)).fold(0.0, f64::max);
    let first = tick_step(scale, OUTER * side, TICK_SPACING_PT);
    let r1 = (side / 2.0 - room(first) - LABEL_GAP_PT - widest_name - 2.0).clamp(0.25 * side, OUTER * side);
    let r0 = r1 - (OUTER - INNER) * side;
    let step = tick_step(scale, r1, TICK_SPACING_PT);
    let values_room = room(step);
    let head = if cd.directed { (0.08 * r0).min(12.0) } else { 0.0 };
    for rb in &chord.ribbons {
        let d = ribbon_path(c, r0, rb, head);
        let base = cd.colors[rb.source];
        out.push(Item::Path { d, fill: Some(Color { a: RIBBON_ALPHA, ..base }), stroke: None });
    }
    for (i, &(a, b)) in chord.arcs.iter().enumerate() {
        let mut d = String::new();
        let p = at(c, r0, a);
        move_to(&mut d, p.0, p.1);
        arc_to(&mut d, c, r0, a, b);
        let q = at(c, r1, b);
        line_to(&mut d, q.0, q.1);
        arc_to(&mut d, c, r1, b, a);
        d.push('Z');
        out.push(Item::Path { d, fill: Some(cd.colors[i]), stroke: Some(Stroke::solid(Color::WHITE, 0.75)) });
    }
    // Ticks and their values (T595); a tick within half a spacing of its arc's end is not labelled, so that its
    // value does not run into the next arc's 0 across the gap.
    if step.is_finite() {
        for (i, &(a, b)) in chord.arcs.iter().enumerate() {
            let total = chord.totals[i];
            let mut k = 0.0;
            while k * step <= total * (1.0 + 1e-9) {
                let v = k * step;
                let angle = a + v * scale;
                let (p, q) = (at(c, r1, angle), at(c, r1 + TICK_PT, angle));
                let mut d = String::new();
                move_to(&mut d, p.0, p.1);
                line_to(&mut d, q.0, q.1);
                out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(TICK_COLOR, 0.5)) });
                if (b - angle) * r1 < TICK_SPACING_PT / 2.0 && k > 0.0 {
                    k += 1.0;
                    continue;
                }
                let label = tick_label(v, step);
                let (x, y) = at(c, r1 + TICK_PT + TICK_GAP_PT, angle);
                let width = m.width(&label, &tick_font, tsize);
                let x = if angle.sin() >= -1e-9 { x } else { x - width };
                let y = y + (ASCENT - DESCENT) / 2.0 * tsize - angle.cos() * tsize / 2.0;
                text::place_label(out, m, &label, &tick_font, (x, y), 0.0, &|_| None);
                k += 1.0;
            }
        }
    }
    for (i, &(a, b)) in chord.arcs.iter().enumerate() {
        let mid = (a + b) / 2.0;
        let (x, y) = at(c, r1 + values_room + LABEL_GAP_PT, mid);
        let name = &chord.names[i];
        let width = m.width(name, &cd.font, size);
        if cd.radial {
            // T599: along the radius; on the left half turned half round to read inward, so it starts further out.
            let right = mid.sin() >= -1e-9;
            let outward = 90.0 - mid.to_degrees();
            let (rotate, (x, y)) = if right {
                (outward, (x, y))
            } else {
                (outward + 180.0, at(c, r1 + values_room + LABEL_GAP_PT + width, mid))
            };
            // The text's middle on the radius: its baseline half its cap height below, across the text.
            let (sin, cos) = rotate.to_radians().sin_cos();
            let shift = (ASCENT - DESCENT) / 2.0 * size;
            text::place_label(out, m, name, &cd.font, (x + sin * shift, y + cos * shift), rotate, &|_| None);
            continue;
        }
        // Right half: the name starts at the point; left half: it ends there. Names near the top and the
        // bottom are moved off the ring by half their height.
        let x = if mid.sin() >= -1e-9 { x } else { x - width };
        let y = y + (ASCENT - DESCENT) / 2.0 * size - mid.cos() * size / 2.0;
        text::place_label(out, m, name, &cd.font, (x, y), 0.0, &|_| None);
    }
}

#[cfg(test)]
mod tests {
    use argos_core::template::Template;
    use argos_core::{ColumnData, Designation, Project};

    #[test]
    fn the_svg_has_a_ribbon_per_flow_an_arc_per_name_and_the_names() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
        let s = p.add_column(b, 0, Designation::Y, text(&["Ann", "Bob", "Ann", "Cy"])).unwrap();
        let t = p.add_column(b, 0, Designation::Y, text(&["Bob", "Ann", "Bob", "Dee"])).unwrap();
        // Two text columns and no weight: counted flows.
        let g = p.plot_columns(Template::Chord, &[s, t]).unwrap();
        let svg = crate::render_svg(&p, g).unwrap();
        for name in ["Ann", "Bob", "Cy", "Dee"] {
            assert!(svg.contains(&format!(">{name}<")), "{name}");
        }
        let graph = p.graph(g).unwrap();
        let data = crate::data::collect(&p, &graph.layers[0]);
        let cd = data.plots[0].chord.as_deref().unwrap();
        assert_eq!(cd.chord.ribbons.len(), 3, "Ann to Bob twice is one flow, Bob to Ann another");
        assert_eq!(cd.chord.ribbons[0].value, 2.0);
        assert_eq!(svg.matches("fill-opacity=\"0.651\"").count(), 3, "a translucent ribbon per flow");
        assert!(!svg.contains(">0<"), "no axes");
    }

    #[test]
    fn ticks_step_by_nice_values_and_label_the_ring() {
        // T595: the step is the smallest 1, 2 or 5 x 10^k at least 18 pt apart on the ring.
        assert_eq!(super::tick_step(0.01, 100.0, 18.0), 20.0, "18 pt is 18 units: 20");
        assert_eq!(super::tick_step(0.01, 100.0, 24.0), 50.0);
        assert_eq!(super::tick_step(1.0, 100.0, 18.0), 0.2);
        assert_eq!(super::tick_step(0.001, 100.0, 18.0), 200.0);
        assert_eq!(super::tick_label(0.4, 0.2), "0.4");
        assert_eq!(super::tick_label(40.0, 20.0), "40");
        let mut p = Project::new();
        let b = p.add_workbook("");
        let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
        let s = p.add_column(b, 0, Designation::Y, text(&["A", "B"])).unwrap();
        let t = p.add_column(b, 0, Designation::Y, text(&["B", "A"])).unwrap();
        let w = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![30.0, 10.0])).unwrap();
        let g = p.plot_chord(s, t, Some(w)).unwrap();
        let svg = crate::render_svg(&p, g).unwrap();
        // Each arc's total is 40: ticks at 0 and onwards, labelled; 0 appears once per arc.
        assert!(svg.matches(">0<").count() >= 2, "a 0 tick at the start of each arc");
        assert!(svg.contains(">A<") && svg.contains(">B<"));
    }

    #[test]
    fn ticks_can_be_turned_off_and_the_ring_grows_into_their_room() {
        // T598: no tick paths and no values; the names stay, further in.
        let mut p = Project::new();
        let b = p.add_workbook("");
        let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
        let s = p.add_column(b, 0, Designation::Y, text(&["A", "B"])).unwrap();
        let t = p.add_column(b, 0, Designation::Y, text(&["B", "A"])).unwrap();
        let w = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![30.0, 10.0])).unwrap();
        let g = p.plot_chord(s, t, Some(w)).unwrap();
        let with = crate::render_svg(&p, g).unwrap();
        p.graph_mut(g).unwrap().layers[0].plots[0].sankey.chord_no_ticks = true;
        let without = crate::render_svg(&p, g).unwrap();
        assert!(with.matches(">0<").count() >= 2);
        assert_eq!(without.matches(">0<").count(), 0, "no tick values");
        let tick = format!("stroke=\"{}\"", super::TICK_COLOR.hex_rgb());
        assert!(with.contains(&tick) && !without.contains(&tick), "no tick strokes");
        assert!(without.contains(">A<") && without.contains(">B<"));
        assert!(without.len() < with.len());
    }

    #[test]
    fn radial_names_are_rotated_along_the_radius() {
        // T599: each name is rotated; level names are not.
        let mut p = Project::new();
        let b = p.add_workbook("");
        let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
        let s = p.add_column(b, 0, Designation::Y, text(&["East", "West", "North"])).unwrap();
        let t = p.add_column(b, 0, Designation::Y, text(&["West", "North", "East"])).unwrap();
        let w = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.0, 10.0, 10.0])).unwrap();
        let g = p.plot_chord(s, t, Some(w)).unwrap();
        let level = crate::render_svg(&p, g).unwrap();
        p.graph_mut(g).unwrap().layers[0].plots[0].sankey.chord_radial_names = true;
        let radial = crate::render_svg(&p, g).unwrap();
        let rotations = |svg: &str| svg.matches("rotate(").count();
        assert!(rotations(&radial) >= rotations(&level) + 3, "every name rotated");
        assert!(radial.contains(">East<") && radial.contains(">West<") && radial.contains(">North<"));
    }

    #[test]
    fn a_directed_ribbon_ends_in_a_tip_at_the_middle_of_its_target_part() {
        // T600: the tip is on the circle at the middle of the target part; the sides stop short of it.
        use std::f64::consts::PI;
        let rb =
            argos_calc::chord::Ribbon { source: 0, target: 1, value: 1.0, from: (PI, 1.5 * PI), to: (0.0, PI / 2.0) };
        let point = |x: f64, y: f64| {
            let mut s = String::new();
            crate::scene::push_num(&mut s, x);
            s.push(' ');
            crate::scene::push_num(&mut s, y);
            s
        };
        let tip = super::at((0.0, 0.0), 100.0, PI / 4.0);
        let short = super::at((0.0, 0.0), 90.0, 0.0);
        let directed = super::ribbon_path((0.0, 0.0), 100.0, &rb, 10.0);
        let plain = super::ribbon_path((0.0, 0.0), 100.0, &rb, 0.0);
        assert!(directed.contains(&point(tip.0, tip.1)), "{directed}");
        assert!(directed.contains(&point(short.0, short.1)), "{directed}");
        assert!(!plain.contains(&point(tip.0, tip.1)) || plain.len() > directed.len());
        // The whole diagram: directed changes every ribbon.
        let mut p = Project::new();
        let b = p.add_workbook("");
        let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
        let s = p.add_column(b, 0, Designation::Y, text(&["A", "B"])).unwrap();
        let t = p.add_column(b, 0, Designation::Y, text(&["B", "A"])).unwrap();
        let g = p.plot_chord(s, t, None).unwrap();
        let before = crate::render_svg(&p, g).unwrap();
        p.graph_mut(g).unwrap().layers[0].plots[0].sankey.directed = true;
        let after = crate::render_svg(&p, g).unwrap();
        assert_ne!(before, after);
    }
}
