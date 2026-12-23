//! Fill Color and Line Color on the selected graph object (graphing 7.13: the object kinds Origin 2016 lets
//! each button act on). Kept apart from `text_format` so shared font and worksheet dispatch stay untouched.
//! Text objects take no Fill here yet (a label or title has no background in Argos), and there is no layer selection.
//! The palettes are Argos's choice.

use argos_core::graph::{Plot, PlotKind};
use argos_core::{Color, Document, Project, WindowId};
use argos_plot::scene::ObjectKind;

/// The named basic colours offered by the Font, Fill and Line Color palettes.
pub const PALETTE: [(&str, Color); 8] = [
    ("Black", Color::rgb(0, 0, 0)),
    ("Red", Color::rgb(255, 0, 0)),
    ("Green", Color::rgb(0, 255, 0)),
    ("Blue", Color::rgb(0, 0, 255)),
    ("Cyan", Color::rgb(0, 255, 255)),
    ("Magenta", Color::rgb(255, 0, 255)),
    ("Yellow", Color::rgb(255, 255, 0)),
    ("White", Color::rgb(255, 255, 255)),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub graph: WindowId,
    pub layer: usize,
    pub object: ObjectKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Fill(Option<Color>),
    Line(Color),
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub target: Target,
    /// `Some` when Fill Color applies; the inner value is the current fill.
    pub fill: Option<Option<Color>>,
    /// `Some` when Line Color applies; the current line colour.
    pub line: Option<Color>,
    pub generation: u64,
    pub revision: u64,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub target: Target,
    pub generation: u64,
    pub revision: u64,
    pub change: Change,
}

impl Snapshot {
    /// `None` when neither button applies to the object.
    pub fn graph(doc: &Document, graph: WindowId, layer: usize, object: ObjectKind) -> Option<Self> {
        let target = Target { graph, layer, object };
        let project = doc.project();
        let fill = fill(project, target);
        let line = line(project, target);
        if fill.is_none() && line.is_none() {
            return None;
        }
        Some(Self { target, fill, line, generation: doc.generation(), revision: doc.revision() })
    }

    pub fn request(&self, change: Change) -> Request {
        Request { target: self.target, generation: self.generation, revision: self.revision, change }
    }
}

fn fill(project: &Project, target: Target) -> Option<Option<Color>> {
    let l = project.graph(target.graph)?.layers.get(target.layer)?;
    match target.object {
        ObjectKind::Shape(i) => {
            let s = l.shapes.get(i)?;
            (!s.kind.is_linear()).then_some(s.fill)
        }
        ObjectKind::Legend if l.legend.visible => Some(l.legend.background),
        _ => None,
    }
}

/// The plots whose line colour is a setting of their own: lines and symbols, outside a plot group (a group takes
/// its members' colours from the colour list).
fn recolorable(plot: &Plot) -> bool {
    matches!(plot.kind, PlotKind::Line | PlotKind::Scatter | PlotKind::LineSymbol) && plot.group.is_none()
}

fn line(project: &Project, target: Target) -> Option<Color> {
    let l = project.graph(target.graph)?.layers.get(target.layer)?;
    match target.object {
        ObjectKind::Shape(i) => Some(l.shapes.get(i)?.color),
        ObjectKind::StraightLine(i) => Some(l.straight_lines.get(i)?.color),
        // Origin colours the frame; without one the choice shows once a frame is drawn.
        ObjectKind::Legend if l.legend.visible => {
            Some(l.legend.frame_line.map_or(l.legend.font.color, |(color, _)| color))
        }
        ObjectKind::Plot(i) => {
            let plot = l.plots.get(i).filter(|p| recolorable(p))?;
            Some(if plot.kind == PlotKind::Scatter { plot.symbol.color } else { plot.line.color })
        }
        ObjectKind::XAxis => Some(l.x_axis.color),
        ObjectKind::YAxis => Some(l.y_axis.color),
        _ => None,
    }
}

/// Reject stale frames and no-ops before creating an undo step.
pub fn apply(doc: &mut Document, request: Request) -> bool {
    if doc.generation() != request.generation || doc.revision() != request.revision {
        return false;
    }
    let Target { graph, layer, object } = request.target;
    let project = doc.project();
    match request.change {
        Change::Fill(color) => {
            if fill(project, request.target).is_none_or(|old| old == color) {
                return false;
            }
            doc.apply("Format graph object", |p| {
                let l = &mut p.graph_mut(graph).expect("validated graph").layers[layer];
                match object {
                    ObjectKind::Shape(i) => l.shapes[i].fill = color,
                    ObjectKind::Legend => l.legend.background = color,
                    _ => unreachable!("validated fill target"),
                }
            });
        }
        Change::Line(color) => {
            if line(project, request.target).is_none_or(|old| old == color) {
                return false;
            }
            doc.apply("Format graph object", |p| {
                let l = &mut p.graph_mut(graph).expect("validated graph").layers[layer];
                match object {
                    ObjectKind::Shape(i) => l.shapes[i].color = color,
                    ObjectKind::StraightLine(i) => l.straight_lines[i].color = color,
                    ObjectKind::Legend => {
                        let width = l.legend.frame_line.map_or(0.75, |(_, width)| width);
                        l.legend.frame_line = Some((color, width));
                    }
                    ObjectKind::Plot(i) => {
                        let plot = &mut l.plots[i];
                        plot.line.color = color;
                        plot.symbol.color = color;
                        plot.auto_color = false;
                    }
                    // Origin turns the tick labels with the axis line.
                    ObjectKind::XAxis | ObjectKind::YAxis => {
                        let axis = if object == ObjectKind::XAxis { &mut l.x_axis } else { &mut l.y_axis };
                        axis.color = color;
                        axis.tick_font.color = color;
                    }
                    _ => unreachable!("validated line target"),
                }
            });
        }
    }
    true
}
