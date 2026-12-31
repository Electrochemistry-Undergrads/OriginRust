//! Wind roses (T113, graphing spec "Wind rose"): each speed band is a plot of wedges, one per direction
//! sector, piled on the bands plotted before it in the same layer. The layer is polar: X is the angle in
//! degrees, Y the radius (frequency; a count or a percent for Raw Data). Raw Data is binned here, from the
//! columns, so the graph follows the data.

use crate::data::PlotData;
use crate::fonts::TextMeasurer;
use crate::scene::{self, Anchor, Item, Stroke};
use crate::text::{self, ASCENT, DESCENT};
use crate::ticks::ResolvedAxis;
use crate::{LayerGeometry, plots::line_stroke, polar};
use argos_core::graph::{Font, Layer, ScaleKind};
use argos_core::windrose::{WindRoseSpec, bin_band, compass_names, records};
use argos_core::{Column, Project};

/// All the calms of a Raw Data wind rose.
#[derive(Clone, Copy)]
pub(crate) struct Calms {
    pub count: usize,
    /// The count, or with Percent Frequency the percent of all records.
    pub value: f64,
    pub percent: bool,
}

pub(crate) struct WindRoseData {
    /// The centre of each sector in degrees.
    pub angles: Vec<f64>,
    /// The band's value in each sector.
    pub values: Vec<f64>,
    /// The pile below the band in each sector (set by [`pile`]).
    pub base: Vec<f64>,
    /// The angular width of a wedge in degrees.
    pub width: f64,
    pub paddle: bool,
    /// Raw Data with calms apart.
    pub calms: Option<Calms>,
}

impl WindRoseData {
    pub(crate) fn new(project: &Project, pd: &PlotData, spec: WindRoseSpec) -> WindRoseData {
        let rows = pd.start..pd.end;
        let numbers = |c: &Column| c.numeric_unmasked().map(std::borrow::Cow::into_owned);
        let xcol = pd.plot.x.and_then(|id| project.column(id)).and_then(numbers).unwrap_or_default();
        let mut calms = None;
        // Binned Data: the directions that are numbers in the table, not the ones spread by Argos.
        let mut given = Vec::new();
        let (angles, values) = match spec.speed {
            Some(_) => {
                // Raw Data: the records of each sector and this band (Count is Origin 2016's default Quantity
                // to Compute, measured by T324).
                let (mut directions, mut speeds) = (Vec::new(), Vec::new());
                // Filtered and masked rows are not records.
                for r in pd.rows().filter(|r| !pd.mask.is_some_and(|m| m.contains(r))) {
                    if let (Some(&d), Some(&v)) = (xcol.get(r), pd.y.get(r)) {
                        directions.push(d);
                        speeds.push(v);
                    }
                }
                let band = bin_band(&directions, &speeds, &spec);
                if spec.calms {
                    let count =
                        records(&directions, &speeds, spec.sectors.max(1), false).filter(|r| r.1 == 0.0).count();
                    calms = Some(Calms { count, value: band.calms.iter().sum(), percent: spec.percent });
                }
                let n = band.values.len();
                ((0..n).map(|k| k as f64 * 360.0 / n as f64).collect(), band.values)
            }
            None => {
                // Binned Data: one sector per row; numeric directions as given, others spread evenly.
                let rows: Vec<usize> = rows.collect();
                let n = rows.len().max(1);
                let angles: Vec<f64> = rows
                    .iter()
                    .enumerate()
                    .map(|(k, &r)| match xcol.get(r).copied().filter(|d| d.is_finite()) {
                        Some(d) => {
                            given.push(d.rem_euclid(360.0));
                            d.rem_euclid(360.0)
                        }
                        None => k as f64 * 360.0 / n as f64,
                    })
                    .collect();
                let values: Vec<f64> =
                    rows.iter().map(|&r| pd.y.get(r).copied().filter(|v| v.is_finite()).unwrap_or(0.0)).collect();
                (angles, values)
            }
        };
        // A wedge is half as wide as the spacing of the sectors: measured in Origin 2016 on eight directions 45
        // degrees apart (22.5, T327), and so drawn in the pictures of OriginLab's pages for 16 sectors (11.25).
        let spacing = match spec.speed {
            Some(_) => 360.0 / angles.len().max(1) as f64,
            // A row without a direction (a total, the calms) does not narrow the wedges of the others.
            None => spacing(if given.is_empty() { &angles } else { &given }),
        };
        let width = spacing / 2.0;
        let base = vec![0.0; values.len()];
        WindRoseData { angles, values, base, width, paddle: spec.paddle, calms }
    }

    /// The span on the angle axis (`x`) or the radius axis.
    pub(crate) fn extent(&self, x: bool) -> (f64, f64) {
        if x {
            (0.0, 360.0)
        } else {
            let top = self.values.iter().zip(&self.base).map(|(v, b)| v + b).fold(0.0, f64::max);
            (0.0, top)
        }
    }
}

/// The smallest angle between two different directions of a frequency table (Argos's choice for uneven
/// ones); 45 degrees, which gives the measured 22.5 degree wedges, for a single direction.
fn spacing(angles: &[f64]) -> f64 {
    let mut sorted = angles.to_vec();
    sorted.sort_by(f64::total_cmp);
    let wrap = sorted.first().zip(sorted.last()).map(|(a, b)| a + 360.0 - b);
    let gaps = sorted.windows(2).map(|w| w[1] - w[0]).chain(wrap);
    // Equal directions, as 0 and 360, are no gap.
    let least = gaps.filter(|g| *g > 1e-6).fold(360.0, f64::min);
    if least > 360.0 - 1e-6 { 45.0 } else { least }
}

/// Piles the wind rose bands of a layer: each band starts, sector by sector, where the bands plotted
/// before it end.
pub(crate) fn pile(plots: &mut [PlotData]) {
    let mut acc: Vec<f64> = Vec::new();
    for pd in plots.iter_mut() {
        let Some(w) = pd.wind_rose.as_mut() else { continue };
        if acc.len() < w.values.len() {
            acc.resize(w.values.len(), 0.0);
        }
        for (k, v) in w.values.iter().enumerate() {
            w.base[k] = acc[k];
            acc[k] += v;
        }
    }
}

/// The wedges, or paddles, of one band.
pub(crate) fn draw(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let Some(w) = &pd.wind_rose else { return };
    let stroke = line_stroke(&pd.plot.line);
    for ((&c, &v), &b) in w.angles.iter().zip(&w.values).zip(&w.base) {
        if v.is_nan() || v <= 0.0 {
            continue;
        }
        let mut d = String::new();
        if let (true, Some(map)) = (w.paddle, &geom.polar) {
            // Origin's Paddle: every block is as wide as a sector's wedge at its start on the calm circle;
            // without a calm circle that is no width, and the paddles show as lines.
            let half = map.hole * map.radius * (w.width.min(180.0) / 2.0).to_radians().sin();
            let (sin, cos) = map.direction(c).sin_cos();
            let at = |r: f64, side: f64| {
                let r = geom.radius_unit(r) * map.radius;
                (map.cx + r * cos + side * half * sin, map.cy - r * sin + side * half * cos)
            };
            if half > 0.0 {
                for (k, (x, y)) in [at(b, -1.0), at(b + v, -1.0), at(b + v, 1.0), at(b, 1.0)].into_iter().enumerate() {
                    if k == 0 { scene::move_to(&mut d, x, y) } else { scene::line_to(&mut d, x, y) }
                }
                d.push('Z');
                out.push(Item::Path { d, fill: Some(pd.plot.symbol.color), stroke: Some(stroke.clone()) });
            } else {
                let ((x0, y0), (x1, y1)) = (at(b, 0.0), at(b + v, 0.0));
                scene::move_to(&mut d, x0, y0);
                scene::line_to(&mut d, x1, y1);
                out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(pd.plot.symbol.color, 2.0)) });
            }
            continue;
        }
        let (a0, a1) = (c - w.width / 2.0, c + w.width / 2.0);
        // The arcs, sampled every degree or so.
        let steps = (w.width.ceil() as usize).max(4);
        let at = |k: usize| a0 + (a1 - a0) * k as f64 / steps as f64;
        for k in 0..=steps {
            let (x, y) = geom.data_to_page(at(k), b + v);
            if k == 0 { scene::move_to(&mut d, x, y) } else { scene::line_to(&mut d, x, y) }
        }
        for k in (0..=steps).rev() {
            let (x, y) = geom.data_to_page(at(k), b);
            scene::line_to(&mut d, x, y);
        }
        d.push('Z');
        out.push(Item::Path { d, fill: Some(pd.plot.symbol.color), stroke: Some(stroke.clone()) });
    }
}

/// The compass names round a wind rose layer, or `None` for the angles in degrees.
pub(crate) fn compass(layer: &Layer) -> Option<Vec<String>> {
    let labels = layer.plots.iter().find_map(|p| p.decor.wind_rose)?.labels;
    (labels > 0).then(|| compass_names(labels))
}

/// The range of a wind rose's radius axis when its step is `step`: whole steps around the data, unless the user
/// set a limit (then the limits stay as they are). Used for the labels and for the spacing test of [`radius_step`].
pub(crate) fn radius_range(layer: &Layer, y: &ResolvedAxis, step: f64) -> (f64, f64) {
    if layer.y_axis.min.is_none() && layer.y_axis.max.is_none() {
        ((y.min / step + 1e-9).floor() * step, (y.max / step - 1e-9).ceil() * step)
    } else {
        (y.min, y.max)
    }
}

/// The step of a wind rose's radius axis that has none of its own, when the automatic one would print its labels
/// over each other: the next 1-2-5 step, repeated while two labels of one half stand closer on the page than a
/// label is high (Argos's choice, graphing spec 36). The spacing is the one of `LayerGeometry::radius_unit` (linear
/// axis of a zero-centred polar graph) over the range the axis will have with that step. Growing stops before the
/// step reaches the axis maximum. `radius` is the circle's radius on the page. `None` keeps the step. The steps
/// measured in Origin 2016 (piles of 4 and 6) leave their labels apart and keep theirs.
pub(crate) fn radius_step(layer: &Layer, radius: f64, y: &ResolvedAxis) -> Option<f64> {
    // A wind rose is never a radar graph, so its polar map is zero-centred (polar.rs), as radius_unit requires.
    let p = layer.coords.polar().filter(|p| !p.radar)?;
    if !layer.plots.iter().any(|q| q.decor.wind_rose.is_some())
        || layer.y_axis.major_step.is_some()
        || y.scale != ScaleKind::Linear
        || !(radius.is_finite() && radius > 0.0 && y.max.is_finite() && y.max > 0.0 && y.step > 0.0)
    {
        return None;
    }
    // One step on the page, as radius_unit spreads the range: (1 - hole) * radius * step / max.
    let hole = p.hole.clamp(0.0, 0.9);
    let spacing = |step: f64| {
        let (_, hi) = radius_range(layer, y, step);
        radius * (1.0 - hole) * step / hi
    };
    let height = layer.y_axis.tick_font.size_pt * (ASCENT + DESCENT);
    let mut step = y.step;
    for _ in 0..12 {
        if spacing(step) >= height {
            break;
        }
        let next = crate::ticks::nice_step(step * (1.0 + 1e-6));
        if next >= y.max {
            break;
        }
        step = next;
    }
    (step > y.step).then_some(step)
}

/// How far left of the circle the radius axis stands, in radii: further out than a polar graph's where 16
/// compass names would lie on it (WNW and WSW; Argos's choice).
pub(crate) fn axis_offset(layer: &Layer) -> f64 {
    if compass(layer).is_some_and(|c| c.len() > 8) { 0.32 } else { polar::RADIUS_AXIS_OFFSET }
}

/// A count as it is, a percent with up to two decimals.
fn quantity(v: f64, percent: bool) -> String {
    if percent {
        let s = format!("{v:.2}");
        format!("{}%", s.trim_end_matches('0').trim_end_matches('.'))
    } else {
        format!("{v}")
    }
}

/// The calms of a Raw Data wind rose: the calm circle with their number (or percent), and below the graph at
/// the left "Calms: n", the count, and the direction column's name (Origin's page, measured; the pictures of
/// OriginLab's pages write no percent sign there).
pub(crate) fn draw_calms(
    out: &mut Vec<Item>,
    project: &Project,
    layer: &Layer,
    pds: &[PlotData],
    geom: &LayerGeometry,
    font: &Font,
    m: &dyn TextMeasurer,
) {
    let Some(map) = geom.polar else { return };
    let calms = pds.iter().find_map(|pd| Some((pd.wind_rose.as_ref()?.calms?, pd.plot.x)));
    let hole = map.hole * map.radius;
    if hole > 0.0 && pds.iter().any(|pd| pd.wind_rose.is_some()) {
        let mut d = String::new();
        polar::circle(&mut d, map.cx, map.cy, hole);
        out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(font.color, layer.x_axis.line_width_pt)) });
    }
    let Some((calms, x)) = calms else { return };
    let line = (ASCENT + DESCENT) * font.size_pt;
    if hole > 0.0 {
        // Small enough to stand inside the circle.
        let size = font.size_pt.min(hole * 0.42);
        for (text, dy) in [("Calms:".to_string(), -0.15), (quantity(calms.value, calms.percent), 0.95)] {
            text::place(out, m, &text, font, size, (map.cx, map.cy + dy * size), Anchor::Middle, 0.0);
        }
    }
    let at = (map.cx - 1.55 * map.radius, map.cy + map.radius + 1.6 * line);
    text::place_literal(out, m, &format!("Calms: {}", calms.count), font, at);
    if let Some(name) = x.and_then(|id| project.column(id)).map(Column::display_name) {
        text::place_literal(out, m, name, font, (at.0, at.1 + line));
    }
}
