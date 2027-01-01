//! Straight lines at an axis value (T67, graphing spec "Straight lines"): a vertical line at an X
//! value or a horizontal one at a Y value, drawn in data coordinates through the layer's axes, with
//! a label that shows the value.
//!
//! Measured in Origin 2016's Add Straight Line: the label's centre sits 5 % of the axis span away
//! from the line (vertical Top: above the frame, Bottom: below it, Left and Right: beside the line
//! half-way up; horizontal Top and Bottom: above and below the line at the middle of the X range,
//! Left and Right: outside the frame's left and right edges at the line's Y). Labels are not
//! clipped to the frame. A value outside the axis range draws nothing.

use crate::LayerGeometry;
use crate::fonts::TextMeasurer;
use crate::hit;
use crate::plots::line_stroke;
use crate::scene::{Anchor, Item, ItemList, ObjectKind, SceneObject, line_to, move_to};
use crate::ticks::{ResolvedAxis, decimal, linear_labels};
use argos_core::Project;
use argos_core::graph::{Axis, Font, Layer, LineStyle, ScaleKind, TickFormat};
use argos_core::straight_line::{LabelNumber, StraightLine, StraightLineLabel};

/// Distance from the line to the label's centre, as a fraction of the frame's width or height.
const LABEL_GAP: f64 = 0.05;

/// The label's text (T398): the line's number, as the rule of Label Number gives it, and with the Label Name in
/// front (`EC50 = 0.1`). The rule is kept with the line, so a dragged line keeps its label right.
pub(crate) fn value_text(line: &StraightLine, axis: &Axis, resolved: &ResolvedAxis) -> String {
    let number = match line.label_number {
        LabelNumber::Value => number_text(line, axis, resolved),
        rule => {
            // The axis' divisor, dates and scientific display belong to the axis, not to this number.
            let n = rule.of(line.value);
            match line.fixed_decimals() {
                Some(d) => decimal(n, d),
                None => automatic_number(n, false),
            }
        }
    };
    if line.label_name.is_empty() { number } else { format!("{} = {number}", line.label_name) }
}

/// The line's value as the axis shows it. The line's explicit format takes precedence over the axis display type.
fn number_text(line: &StraightLine, axis: &Axis, resolved: &ResolvedAxis) -> String {
    let value = line.value;
    if let Some(d) = line.fixed_decimals() {
        return decimal(value, d);
    }
    let logarithmic = matches!(resolved.scale, ScaleKind::Log10 | ScaleKind::Ln | ScaleKind::Log2);
    if !logarithmic && crate::ticks::on_dates(axis) {
        let step = resolved.step.abs();
        let step = if step.is_finite() && step > 0.0 { step } else { 1.0 };
        return linear_labels(axis, &[value], step).into_iter().next().unwrap_or_default();
    }
    let divisor = axis.tick_label_divisor;
    let display_value = if !logarithmic && divisor.is_finite() && divisor != 0.0 { value / divisor } else { value };
    automatic_number(display_value, matches!(axis.tick_format, TickFormat::Scientific(_) | TickFormat::ScientificAuto))
}

/// Origin 2016 uses five decimal places in the ordinary decimal range, regardless of tick
/// precision. The scientific display types use six significant digits.
fn automatic_number(value: f64, powers: bool) -> String {
    if !value.is_finite() {
        return "NaN".into();
    }
    if value == 0.0 {
        return "0".into();
    }
    let magnitude = value.abs();
    if !powers && (0.001..=1e6).contains(&magnitude) {
        let rounded = (value * 100_000.0).round() / 100_000.0;
        return decimal(rounded, 5).trim_end_matches('0').trim_end_matches('.').replace('-', "\u{2212}");
    }

    let notation = format!("{magnitude:.5E}");
    let (mantissa, exponent) = notation.split_once('E').expect("finite exponential notation has an exponent");
    let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
    let sign = if value.is_sign_negative() { "−" } else { "" };
    if powers {
        let coefficient = if mantissa == "1" && format!("1E{exponent}").parse::<f64>() == Ok(magnitude) {
            String::new()
        } else {
            format!("{mantissa}×")
        };
        let exponent = exponent.replace('-', "−");
        format!("{sign}{coefficient}10\\+({exponent})")
    } else {
        format!("{sign}{mantissa}E{exponent}")
    }
}

/// Draws the straight lines of a layer into its overlay and records each as a pickable object.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    out: &mut Vec<Item>,
    objects: &mut Vec<SceneObject>,
    _project: &Project,
    layer: &Layer,
    index: usize,
    geom: &LayerGeometry,
    m: &dyn TextMeasurer,
) {
    if geom.polar.is_some() || geom.ternary.is_some() {
        return;
    }
    let f = geom.frame;
    for (k, s) in layer.straight_lines.iter().enumerate() {
        let (along, across, axis, other) = if s.vertical {
            (&geom.x, &geom.y, &layer.x_axis, &layer.y_axis)
        } else {
            (&geom.y, &geom.x, &layer.y_axis, &layer.x_axis)
        };
        let _ = other;
        let u = along.to_unit(s.value);
        if !s.value.is_finite() || !u.is_finite() || !(-1e-9..=1.0 + 1e-9).contains(&u) {
            continue;
        }
        // Page position across the line's own axis, and the ends along the other one.
        let (lo, hi) = if s.vertical { (f.y, f.y + f.h) } else { (f.x, f.x + f.w) };
        let at_unit = |ua: f64| {
            if s.vertical { lo + (1.0 - ua) * (hi - lo) } else { lo + ua * (hi - lo) }
        };
        let (mut e0, mut e1) = (lo, hi);
        if let Some((a, b)) = s.span {
            let (ua, ub) = (across.to_unit(a), across.to_unit(b));
            if ua.is_finite() && ub.is_finite() {
                let (pa, pb) = (at_unit(ua).clamp(lo, hi), at_unit(ub).clamp(lo, hi));
                (e0, e1) = (pa.min(pb), pa.max(pb));
            }
        }
        let pos = if s.vertical { f.x + u * f.w } else { f.y + (1.0 - u) * f.h };
        let start = out.len();
        let width = s.width_pt.max(0.0);
        if width > 0.0 && e1 > e0 {
            let mut d = String::new();
            if s.vertical {
                move_to(&mut d, pos, e0);
                line_to(&mut d, pos, e1);
            } else {
                move_to(&mut d, e0, pos);
                line_to(&mut d, e1, pos);
            }
            let style = LineStyle { dash: s.dash, ..LineStyle::solid(s.color, width) };
            out.push(Item::Path { d, fill: None, stroke: Some(line_stroke(&style)) });
        }
        if s.show_label {
            let (gx, gy) = (LABEL_GAP * f.w, LABEL_GAP * f.h);
            let (cx, cy) = match (s.vertical, s.location) {
                (true, StraightLineLabel::Top) => (pos, f.y - gy),
                (true, StraightLineLabel::Bottom) => (pos, f.y + f.h + gy),
                (true, StraightLineLabel::Left) => (pos - gx, f.y + f.h / 2.0),
                (true, StraightLineLabel::Right) => (pos + gx, f.y + f.h / 2.0),
                (false, StraightLineLabel::Top) => (f.x + f.w / 2.0, pos - gy),
                (false, StraightLineLabel::Bottom) => (f.x + f.w / 2.0, pos + gy),
                (false, StraightLineLabel::Left) => (f.x - gx, pos),
                (false, StraightLineLabel::Right) => (f.x + f.w + gx, pos),
            };
            let font = s.font.clone().unwrap_or_else(|| Font { color: s.color, ..layer.new_label_font() });
            let size = font.size_pt;
            // The centre of the text is the anchor: drop the baseline by about a third of the size.
            crate::text::place(
                out,
                m,
                &value_text(s, axis, along),
                &font,
                size,
                (cx, cy + 0.35 * size),
                Anchor::Middle,
                0.0,
            );
        }
        // A line that is not Selectable is no object for a click: the click goes to what lies under it.
        if s.selectable {
            hit::record(objects, out, start, ObjectKind::StraightLine(k), index, ItemList::Overlay, &[], m);
        }
    }
}
