//! The prediction ellipse of a plot (T114, the scatter matrix's Confidence Ellipse): the outline of
//! `argos_calc::ellipse::prediction_ellipse` over the plotted points, drawn through the layer transform like
//! the trendlines. No label, no legend entry and no hit object: the outline belongs to the plot it is set on.

use crate::LayerGeometry;
use crate::data::PlotData;
use crate::plots::line_stroke;
use crate::scene::{Item, line_to, move_to};
use argos_calc::ellipse::prediction_ellipse;
use argos_core::graph::LineStyle;

/// Number of places around the outline.
const SEGMENTS: usize = 200;

/// Draws the outline of every plot of `drawn` that has an ellipse, over the points as drawn: filtered and not
/// finite ones left out, and the rows masked in the Y or the X column, so that a pair of columns gives the same ellipse
/// either way round. Nothing is drawn in polar or ternary layers, or for a plot that
/// does not draw its columns as pairs (a box, a pie, a column scatter, ...: see `trend::plots_data_pairs`), or with
/// fewer than three points or without spread (see `prediction_ellipse`). The outline is closed only when every place
/// of it is on the page: a part outside the frame leaves the line open there.
pub(crate) fn draw(out: &mut Vec<Item>, drawn: &[PlotData], geom: &LayerGeometry) {
    if geom.polar.is_some() || geom.ternary.is_some() {
        return;
    }
    for pd in drawn {
        let Some(line) = pd.plot.decor.ellipse else { continue };
        if !crate::trend::plots_data_pairs(pd) {
            continue;
        }
        let (xs, ys) = crate::trend::points_but(pd, pd.x_mask);
        let Some(e) = prediction_ellipse(&xs, &ys, line.level) else { continue };
        if line.width_pt <= 0.0 {
            continue;
        }
        let mut d = String::new();
        let mut pen_down = false;
        let mut whole = true;
        for k in 0..SEGMENTS {
            let t = k as f64 * std::f64::consts::TAU / SEGMENTS as f64;
            let (x, y) = e.point(t);
            match geom.checked_data_to_page(x, y) {
                Some((px, py)) => {
                    if pen_down {
                        line_to(&mut d, px, py);
                    } else {
                        move_to(&mut d, px, py);
                        pen_down = true;
                    }
                }
                None => {
                    whole = false;
                    pen_down = false;
                }
            }
        }
        if whole && !d.is_empty() {
            d.push('Z');
        }
        if d.is_empty() {
            continue;
        }
        let style = LineStyle { dash: line.dash, ..LineStyle::solid(line.color, line.width_pt) };
        out.push(Item::Path { d, fill: None, stroke: Some(line_stroke(&style)) });
    }
}
