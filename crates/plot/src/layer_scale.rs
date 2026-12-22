//! Colour scales and bubble scales of a layer (T80, graphing spec 27): the objects behind Graph > New
//! Color Scale and the legend's Add Color Scale / Add Bubble Scale.
//!
//! A colour scale is the bar the hexbin, sunburst and waterfall plots draw (`hexbin::draw_color_bar`) over
//! the smallest to the largest Z of the layer's colour mapped plot. A bubble scale is Origin's measured
//! size legend: four circles, the smallest Z and three equal steps up to the largest, labelled with two
//! decimals, titled with the Z column. Where Origin puts them by default, and their other options, were
//! not measured: Argos stacks them right of the frame until they are moved.

use crate::LayerGeometry;
use crate::data::PlotData;
use crate::fonts::TextMeasurer;
use crate::hexbin::{BAR_GAP_PT, LABEL_GAP_PT, scale_reserve};
use crate::hit;
use crate::plots::{BUBBLE_MAX_PT, BUBBLE_MIN_PT, symbol_item, symbol_path, z_fraction, z_range};
use crate::scene::{Anchor, Item, ItemList, ObjectKind, SceneObject};
use crate::text::{self, ASCENT, DESCENT};
use argos_core::Project;
use argos_core::graph::Layer;
use argos_core::layer_scale::{LayerScale, LayerScaleKind};

/// Circles of a bubble scale.
const BUBBLES: usize = 4;
/// Gap between two circles of a bubble scale.
const BUBBLE_GAP_PT: f64 = 4.0;

/// The room one scale takes right of the frame, for a tick font of `size` pt.
fn slot_width(kind: LayerScaleKind, size: f64) -> f64 {
    match kind {
        LayerScaleKind::Color => scale_reserve(size),
        LayerScaleKind::Bubble => BAR_GAP_PT + BUBBLE_MAX_PT + LABEL_GAP_PT + 0.6 * size * 5.0 + 6.0,
    }
}

/// The side slots still reserve room after a scale is moved, keeping the plot frame in place.
pub(crate) fn reserve(layer: &Layer, pds: &[PlotData]) -> f64 {
    let size = layer.y_axis.tick_font.size_pt;
    layer.scales.iter().filter(|s| drawable(layer, s.kind, pds).is_some()).map(|s| slot_width(s.kind, size)).sum()
}

/// The plot data a scale of `kind` describes and its Z range, when the scale can be drawn: the plot's Z
/// column resolves and has a finite value. `reserve` and `draw` share this test.
fn drawable<'a, 'b>(
    layer: &Layer,
    kind: LayerScaleKind,
    pds: &'b [PlotData<'a>],
) -> Option<(&'b PlotData<'a>, (f64, f64))> {
    let plot = LayerScale::plot_of(layer, kind)?;
    let pd = pds.iter().find(|pd| std::ptr::eq(pd.plot, plot))?;
    let z = match kind {
        LayerScaleKind::Color => pd.color_z,
        LayerScaleKind::Bubble => pd.size_z,
    }?;
    let (lo, hi) = z_range(z, pd);
    (lo.is_finite() && hi.is_finite()).then_some((pd, (lo, hi)))
}

/// The title: the scale's own, or the name of the Z column of the plot for a bubble scale. A colour scale has none
/// unless one is given: Origin 2016's New Color Scale shows no title (measured T80).
fn title_of(project: &Project, layer: &Layer, s: &LayerScale) -> Option<String> {
    if let Some(t) = &s.title {
        return Some(t.clone());
    }
    if s.kind == LayerScaleKind::Color {
        return None;
    }
    let plot = LayerScale::plot_of(layer, s.kind)?;
    let id = match s.kind {
        LayerScaleKind::Color => plot.color_from?,
        LayerScaleKind::Bubble => plot.size_from?,
    };
    Some(project.column(id).map(|c| c.display_name().to_string()).unwrap_or_default())
}

/// Draws the scales of a layer into its overlay and records each as a pickable object.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    out: &mut Vec<Item>,
    objects: &mut Vec<SceneObject>,
    project: &Project,
    layer: &Layer,
    index: usize,
    pds: &[PlotData],
    geom: &LayerGeometry,
    m: &dyn TextMeasurer,
) {
    if geom.polar.is_some() || geom.ternary.is_some() {
        return;
    }
    let size = layer.y_axis.tick_font.size_pt;
    let mut offset = 0.0;
    let mut measured = Vec::new();
    for (k, s) in layer.scales.iter().enumerate() {
        let Some((pd, (lo, hi))) = drawable(layer, s.kind, pds) else { continue };
        let title = title_of(project, layer, s).unwrap_or_default();
        let draw_at = |items: &mut Vec<Item>, shift| match s.kind {
            LayerScaleKind::Color => crate::hexbin::draw_level_bar(items, layer, geom, m, &title, (lo, hi), shift),
            LayerScaleKind::Bubble => draw_bubbles(items, layer, pd, geom, m, &title, (lo, hi), shift),
        };
        let shift = if let Some((x, y)) = s.position.filter(|(x, y)| x.is_finite() && y.is_finite()) {
            measured.clear();
            draw_at(&mut measured, (0.0, 0.0));
            let Some(b) = measured.iter().filter_map(|item| hit::item_bounds(item, m)).reduce(hit::union) else {
                continue;
            };
            let f = geom.frame;
            (f.x + x * f.w - b.x, f.y + y * f.h - b.y)
        } else {
            (offset, 0.0)
        };
        let start = out.len();
        draw_at(out, shift);
        offset += slot_width(s.kind, size);
        hit::record(objects, out, start, ObjectKind::Scale(k), index, ItemList::Overlay, &[], m);
    }
}

/// The values of a bubble scale's circles, smallest first. Origin labels them `lo + k * step`, where the step is
/// `(hi - lo) / 3` truncated to two decimals (measured on Z 1..9: 1.00, 3.66, 6.32, 8.98; graphing spec 14.16).
/// When that truncation gives zero, the exact step is used. All values equal: one circle at `lo`.
pub(crate) fn bubble_levels(lo: f64, hi: f64) -> Vec<f64> {
    if hi <= lo {
        return vec![lo];
    }
    let exact = (hi - lo) / (BUBBLES - 1) as f64;
    let truncated = (exact * 100.0).trunc() / 100.0;
    let step = if truncated > 0.0 { truncated } else { exact };
    (0..BUBBLES).map(|k| lo + step * k as f64).collect()
}

#[allow(clippy::too_many_arguments)]
fn draw_bubbles(
    out: &mut Vec<Item>,
    layer: &Layer,
    pd: &PlotData,
    geom: &LayerGeometry,
    m: &dyn TextMeasurer,
    title: &str,
    (lo, hi): (f64, f64),
    shift: (f64, f64),
) {
    let f = geom.frame;
    let ya = &layer.y_axis;
    let (size, title_size) = (ya.tick_font.size_pt, ya.title_font.size_pt);
    let x0 = f.x + f.w + shift.0 + BAR_GAP_PT;
    let top = f.y + shift.1;
    text::place(out, m, title, &ya.title_font, title_size, (x0, top + ASCENT * title_size), Anchor::Start, 0.0);
    let mut y = top + (ASCENT + DESCENT) * title_size + 0.4 * title_size;
    // Sized from the label values themselves; all values equal gives one circle.
    for v in bubble_levels(lo, hi) {
        let mut style = pd.plot.symbol.clone();
        style.size_pt = BUBBLE_MIN_PT + (BUBBLE_MAX_PT - BUBBLE_MIN_PT) * z_fraction((lo, hi), v);
        // A row is as tall as its circle or its label, so that small circles do not crowd the labels.
        let row = style.size_pt.max((ASCENT + DESCENT) * size);
        let cy = y + row / 2.0;
        let cx = x0 + BUBBLE_MAX_PT / 2.0;
        let mut d = String::new();
        symbol_path(&mut d, style.shape, cx, cy, style.size_pt);
        out.push(symbol_item(d, &style));
        text::place(
            out,
            m,
            &format!("{v:.2}"),
            &ya.tick_font,
            size,
            (x0 + BUBBLE_MAX_PT + LABEL_GAP_PT, cy + (ASCENT - DESCENT) / 2.0 * size),
            Anchor::Start,
            0.0,
        );
        y += row + BUBBLE_GAP_PT;
    }
}
