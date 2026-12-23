//! The power curves of Statistics > Power and Sample Size (T770, Origin's Power Curve box): the power against the
//! alternative value, one line per sample size, with the computed alternatives marked. What is on the axes follows
//! OriginLab's published pages: the alternative proportion or rate, the second group's proportion or rate, the ratio of
//! the variances, the difference of the means. How far the curve goes is Argos's own rule, close to the published
//! pictures: from the null value until the smallest sample has a power of 0.995.

use super::dist::{GraphPlot, Look, XyGraph};
use super::power::{Method, PowerKind, PowerSide, PowerSpec, num};
use crate::color::Color;
use crate::column::{ColumnData, Designation};
use crate::graph::{Dash, Font, Frame, LegendPosition, LineStyle, PlotKind, ScaleKind, SymbolShape, TextLabel};
use crate::ids::{ColumnId, WindowId};
use crate::project::Project;
use crate::worksheet::Worksheet;

/// The power curves of one method.
#[derive(Debug, Clone, PartialEq)]
pub struct PowerCurve {
    /// "Levene's" or "F Test" for two variances.
    pub method: Option<&'static str>,
    /// What stands on the horizontal axis.
    pub x_name: &'static str,
    pub x: Vec<f64>,
    /// The sample size of each line, rising, and its powers.
    pub sizes: Vec<f64>,
    pub powers: Vec<Vec<f64>>,
    /// The alternatives of the table and their powers.
    pub marks: (Vec<f64>, Vec<f64>),
}

/// Steps from the null value to an end of the curve.
const STEPS: usize = 100;
/// The power at which a curve ends.
const END_POWER: f64 = 0.995;
/// The most lines in one graph.
const MAX_LINES: usize = 24;

/// The horizontal axis of a kind of test.
struct Axis {
    name: &'static str,
    /// The value without an effect.
    null: f64,
    /// The values lie strictly between these.
    limits: (f64, f64),
}

fn axis(spec: &PowerSpec) -> Axis {
    let above_zero = (0.0, f64::INFINITY);
    let (name, null, limits) = match spec.kind {
        PowerKind::OneProportion => ("Alternative Proportion", spec.mean2, (0.0, 1.0)),
        PowerKind::TwoProportions => ("2nd Group Proportion", spec.mean1, (0.0, 1.0)),
        PowerKind::OnePoissonRate => ("Alternative Rate", spec.mean2, above_zero),
        PowerKind::TwoPoissonRates => ("2nd Group Rate", spec.mean1, above_zero),
        PowerKind::OneVariance => ("Variance / Null Variance", 1.0, above_zero),
        PowerKind::TwoVariances => ("Variance 1 / Variance 2", 1.0, above_zero),
        _ => ("Difference", 0.0, (f64::NEG_INFINITY, f64::INFINITY)),
    };
    Axis { name, null, limits }
}

/// The compared values `a` and `b` where the axis shows `x`.
fn values(spec: &PowerSpec, x: f64) -> (f64, f64) {
    match spec.kind {
        PowerKind::OneProportion | PowerKind::OnePoissonRate => (x, spec.mean2),
        PowerKind::TwoProportions | PowerKind::TwoPoissonRates => (spec.mean1, x),
        PowerKind::OneVariance | PowerKind::TwoVariances => (x, 1.0),
        _ => (x, 0.0),
    }
}

/// Where the axis shows the compared values `a` and `b`.
fn place(kind: PowerKind, (a, b): (f64, f64)) -> f64 {
    match kind {
        PowerKind::OneProportion | PowerKind::OnePoissonRate => a,
        PowerKind::TwoProportions | PowerKind::TwoPoissonRates => b,
        PowerKind::OneVariance | PowerKind::TwoVariances => a / b,
        _ => a - b,
    }
}

/// The curve of `method` for the sizes of its table (`sizes`, one block per pair of compared values), or why there is
/// none.
pub(super) fn curve(
    spec: &PowerSpec,
    name: Option<&'static str>,
    method: Method,
    pairs: &[(f64, f64)],
    sizes: &[f64],
) -> Result<PowerCurve, String> {
    if spec.kind == PowerKind::Anova {
        return Err("The one-way ANOVA has no power curve.".into());
    }
    let mut marks = (Vec::new(), Vec::new());
    let per_pair = sizes.len() / pairs.len().max(1);
    for (pair, block) in pairs.iter().zip(sizes.chunks(per_pair.max(1))) {
        for &n in block {
            let p = method.power(spec, n, pair.0, pair.1);
            if p.is_finite() {
                marks.0.push(place(spec.kind, *pair));
                marks.1.push(p);
            }
        }
    }
    let mut lines: Vec<f64> = pairs
        .iter()
        .zip(sizes.chunks(per_pair.max(1)))
        .flat_map(|(pair, block)| block.iter().filter(|&&n| method.power(spec, n, pair.0, pair.1).is_finite()))
        .copied()
        .collect();
    lines.sort_by(f64::total_cmp);
    lines.dedup();
    if lines.is_empty() {
        return Err("There is no sample size to draw a power curve for.".into());
    }
    if lines.len() > MAX_LINES {
        return Err(format!("A power curve is drawn for up to {MAX_LINES} sample sizes; there are {}.", lines.len()));
    }
    let axis = axis(spec);
    let power = |n: f64, x: f64| {
        let (a, b) = values(spec, x);
        method.power(spec, n, a, b)
    };
    // The sides the test looks at, and those of the marked alternatives.
    let marked = |left: bool| marks.0.iter().any(|&x| if left { x < axis.null } else { x > axis.null });
    let (looks_left, looks_right) = match (spec.two_sided, spec.side) {
        (true, _) => (true, true),
        (false, None) if marked(true) || marked(false) => (marked(true), marked(false)),
        (false, None) => (false, true),
        // "Greater" is a first value above the second; the axis shows the second one for two proportions or rates.
        (false, Some(side)) => {
            let second = matches!(spec.kind, PowerKind::TwoProportions | PowerKind::TwoPoissonRates);
            let right = (side == PowerSide::Greater) != second;
            (!right, right)
        }
    };
    let (small, large) = (lines[0], lines[lines.len() - 1]);
    let end = |direction: f64, looks: bool| -> f64 {
        let edge = if direction < 0.0 { axis.null - axis.limits.0 } else { axis.limits.1 - axis.null };
        // Not onto the edge itself, where the test has no power.
        let edge = if edge.is_finite() { edge * 0.999 } else { f64::INFINITY };
        let far = marks.0.iter().map(|&x| (x - axis.null) * direction).filter(|d| *d > 0.0).fold(0.0, f64::max);
        let scale = if far > 0.0 { far } else { marks.0.iter().map(|x| (x - axis.null).abs()).fold(0.0, f64::max) };
        let scale = if scale > 0.0 { scale } else { default_scale(spec, axis.null) };
        let mut distance = far * 1.1;
        if looks {
            let reach = |n: f64| end_of(&|d| power(n, axis.null + direction * d), scale, edge);
            distance = distance.max(match (reach(small), reach(large)) {
                (Some(s), Some(l)) => s.min(3.0 * l),
                (None, Some(l)) => 3.0 * l,
                _ => 4.0 * scale,
            });
        }
        distance.min(edge)
    };
    let (left, right) = (end(-1.0, looks_left), end(1.0, looks_right));
    let step = |d: f64, i: usize| d * i as f64 / STEPS as f64;
    let mut x = Vec::with_capacity(2 * STEPS + 1);
    if left > 0.0 {
        x.extend((1..=STEPS).rev().map(|i| axis.null - step(left, i)));
    }
    x.push(axis.null);
    if right > 0.0 {
        x.extend((1..=STEPS).map(|i| axis.null + step(right, i)));
    }
    let powers = lines.iter().map(|&n| x.iter().map(|&x| power(n, x)).collect()).collect();
    Ok(PowerCurve { method: name, x_name: axis.name, x, sizes: lines, powers, marks })
}

/// A distance to start from where no alternative gives one: a standard deviation or a tenth of the null value.
fn default_scale(spec: &PowerSpec, null: f64) -> f64 {
    if spec.kind.rate_test().is_none() { spec.sd } else { null * 0.1 }
}

/// The distance from the null value at which `power` reaches [`END_POWER`]; `None` when it does not before `edge` (or
/// far beyond `scale`), as Levene's test of very small samples.
fn end_of(power: &dyn Fn(f64) -> f64, scale: f64, edge: f64) -> Option<f64> {
    let mut hi = scale.min(edge);
    let mut lo = 0.0;
    for _ in 0..40 {
        if power(hi) >= END_POWER {
            break;
        }
        if hi >= edge {
            return Some(edge);
        }
        lo = hi;
        hi = (hi * 2.0).min(edge);
    }
    if power(hi).is_nan() || power(hi) < END_POWER {
        return None;
    }
    for _ in 0..30 {
        let mid = 0.5 * (lo + hi);
        if power(mid) >= END_POWER {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(hi)
}

impl Project {
    /// Writes the points of a curve to a new sheet of `book` (its position is `sheet`) and draws them in a new graph.
    pub(super) fn power_curve_graph(
        &mut self,
        book: WindowId,
        sheet: usize,
        kind: PowerKind,
        curve: &PowerCurve,
    ) -> WindowId {
        let title = curve.method.map_or("Power Curve".to_string(), |m| format!("{m} Power Curve"));
        if let Some(b) = self.workbook_mut(book) {
            b.sheets.push(Worksheet::new(&title));
        }
        let mut ids: Vec<ColumnId> = Vec::new();
        let mut add = |p: &mut Project, designation: Designation, name: String, comments: &str, data: Vec<f64>| {
            let id = p.add_column(book, sheet, designation, ColumnData::numeric(data)).expect("the sheet was added");
            if let Some(c) = p.column_mut(id) {
                c.long_name = name;
                c.comments = comments.to_string();
            }
            ids.push(id);
        };
        add(self, Designation::X, curve.x_name.to_string(), "", curve.x.clone());
        let mut plots = Vec::new();
        for (i, (n, p)) in curve.sizes.iter().zip(&curve.powers).enumerate() {
            add(self, Designation::Y, "Power".into(), &format!("Sample size {}", num(*n)), p.clone());
            plots.push(GraphPlot { x: 0, y: i + 1, kind: PlotKind::Line, label: num(*n), line_of: None });
        }
        let at = curve.sizes.len() + 1;
        add(self, Designation::X, curve.x_name.to_string(), "Computed alternatives", curve.marks.0.clone());
        add(self, Designation::Y, "Power".into(), "Computed alternatives", curve.marks.1.clone());
        let mark = plots.len();
        plots.push(GraphPlot { x: at, y: at + 1, kind: PlotKind::Scatter, label: "Computed".into(), line_of: None });
        // The curves fill the frame, with a small margin on both sides.
        let (first, last) = (curve.x[0], curve.x[curve.x.len() - 1]);
        let margin = 0.02 * (last - first);
        let name =
            format!("Power Curve: {}{}", kind.label(), curve.method.map_or(String::new(), |m| format!(" ({m})")));
        let plan = XyGraph {
            plots,
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Linear,
            x_title: curve.x_name.to_string(),
            y_title: "Power".into(),
            look: Look {
                x_range: Some((first - margin, last + margin)),
                y_range: Some((0.0, 1.0)),
                y_step: Some(0.2),
                box_frame: true,
                symbols: vec![(mark, SymbolShape::Circle, 7.0, Some(Color::RED))],
                title: Some(name.clone()),
                ..Look::default()
            },
        };
        let graph = self.xy_graph(&ids, &plan);
        if let Some(l) = self.graph_mut(graph).and_then(|g| g.layers.first_mut()) {
            for axis in [&mut l.x_axis, &mut l.y_axis] {
                axis.major_grid =
                    Some(LineStyle { dash: Dash::Dot, ..LineStyle::solid(Color::rgb(160, 160, 160), 0.5) });
            }
            // The sizes under a heading, without the marks, as in the published pictures.
            let entries: Vec<String> = (1..=mark).map(|i| format!("\\l({i}) %({i})")).collect();
            l.legend.text = Some(format!("Sample Size:\n{}", entries.join("\n")));
            l.legend.title_row = true;
            // Beside the frame, where it hides no curve; the title above it.
            l.legend.font.size_pt = 14.0;
            l.legend.position = LegendPosition::ManualTopLeft { x: 1.02, y: 0.0 };
            l.frame = Frame { left: 0.12, top: 0.13, width: 0.68, height: 0.69 };
            l.labels.push(TextLabel::new(name, 0.0, -0.12, Font::new("Arial", 18.0)));
        }
        graph
    }
}
