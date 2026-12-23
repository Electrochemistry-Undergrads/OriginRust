//! Shared Format toolbar contract. Widgets describe a change; the selected target applies it.
//! Selected graph objects and worksheet ranges share controls and stale-request protection.

use argos_core::graph::Font;
use argos_core::{Color, Document, Project, WindowId};
use argos_plot::scene::ObjectKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    GraphText { graph: WindowId, layer: usize, object: ObjectKind },
    Worksheet { book: WindowId, sheet: usize, selection: argos_core::cellformat::FormatTarget },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Family(String),
    Size(f64),
    Bold(bool),
    Italic(bool),
    Underline(bool),
    Fill(Option<Color>),
    Color(Color),
    FollowPlotColor,
    /// Increase (`true`) or Decrease Font Size.
    StepSize(bool),
}

/// Origin's Increase and Decrease Font Size (graphing 7.13): the size is truncated to a whole number `n`; increase
/// gives `round(1.2 n)` and at least `n + 1`, decrease gives `n / 1.2` rounded with halves up.
pub fn step_size(size: f64, up: bool) -> f64 {
    let n = size.floor();
    if up { (n * 6.0 / 5.0).round().max(n + 1.0) } else { ((10.0 * n + 6.0) / 12.0).floor() }
}

#[derive(Clone, Debug, Default)]
pub struct Mixed {
    pub family: bool,
    pub size: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub fill: bool,
    pub color: bool,
}

/// Cell properties beyond the shared font. Graph objects use object_format.
#[derive(Clone, Copy, Debug)]
pub struct WorksheetStyle {
    pub underline: bool,
    pub fill: Option<Color>,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub target: Target,
    pub font: Font,
    /// The automatic color state of an ordinary legend.
    pub legend_color_follows_plot: Option<bool>,
    pub mixed: Mixed,
    pub worksheet: Option<WorksheetStyle>,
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
    pub fn graph(doc: &Document, graph: WindowId, layer: usize, object: ObjectKind) -> Option<Self> {
        let target = Target::GraphText { graph, layer, object };
        let font = font(doc.project(), target.clone())?.clone();
        let legend_color_follows_plot = legend_color_follows_plot(doc.project(), &target);
        Some(Self {
            target,
            font,
            legend_color_follows_plot,
            mixed: Mixed::default(),
            worksheet: None,
            generation: doc.generation(),
            revision: doc.revision(),
        })
    }

    pub fn scaling_enabled(&self) -> bool {
        matches!(self.target, Target::GraphText { .. })
    }

    pub fn size_text(&self) -> String {
        if self.mixed.size {
            return String::new();
        }
        match self.target {
            Target::Worksheet { .. } => (self.font.size_pt as f32).to_string(),
            Target::GraphText { .. } => self.font.size_pt.to_string(),
        }
    }

    pub fn size_help(&self) -> &'static str {
        match self.target {
            Target::Worksheet { .. } => "Font Size (4 to 96 pt; 0 restores default); Enter applies, Escape cancels",
            Target::GraphText { .. } => "Font Size (1 to 1000 pt); Enter applies, Escape cancels",
        }
    }

    pub fn request(&self, change: Change) -> Request {
        Request { target: self.target.clone(), generation: self.generation, revision: self.revision, change }
    }
}

fn font(project: &Project, target: Target) -> Option<&Font> {
    match target {
        Target::Worksheet { .. } => None,
        Target::GraphText { graph, layer, object } => {
            let l = project.graph(graph)?.layers.get(layer)?;
            match object {
                ObjectKind::XTitle => Some(&l.x_axis.title_font),
                ObjectKind::YTitle => Some(&l.y_axis.title_font),
                ObjectKind::Legend if l.legend.visible => Some(&l.legend.font),
                ObjectKind::Label(i) => Some(&l.labels.get(i)?.font),
                _ => None,
            }
        }
    }
}

fn legend_color_follows_plot(project: &Project, target: &Target) -> Option<bool> {
    let Target::GraphText { graph, layer, object: ObjectKind::Legend } = target else { return None };
    let layer = project.graph(*graph)?.layers.get(*layer)?;
    (layer.legend.visible && !layer.plots.iter().any(|plot| plot.kind.is_parallel()))
        .then_some(layer.legend.text_color_follows_plot)
}

/// Reject stale frames, invalid input and no-ops before creating an undo step.
/// The app also checks that the target is still selected and no dialog is editing it.
pub fn apply(doc: &mut Document, request: Request, ctx: &eframe::egui::Context) -> bool {
    if doc.generation() != request.generation || doc.revision() != request.revision {
        return false;
    }
    if let Target::Worksheet { book, sheet, selection } = &request.target {
        return crate::worksheet_format::apply(doc, *book, *sheet, selection.clone(), request.change, ctx);
    }
    let Some(before) = font(doc.project(), request.target.clone()) else { return false };
    let mut after = before.clone();
    let clear_title_follow = matches!(&request.change, Change::Color(_))
        && match &request.target {
            Target::GraphText { graph, layer, object } => {
                let layer = &doc.project().graph(*graph).expect("validated graph").layers[*layer];
                match object {
                    ObjectKind::XTitle => layer.x_axis.title_color_follows_plot,
                    ObjectKind::YTitle => layer.y_axis.title_color_follows_plot,
                    _ => false,
                }
            }
            Target::Worksheet { .. } => false,
        };
    let previous_follow = legend_color_follows_plot(doc.project(), &request.target);
    let mut follows_plot = previous_follow;
    match request.change {
        Change::Family(name) => {
            let name = name.trim();
            if name.is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
                return false;
            }
            after.family = name.to_string();
        }
        Change::Size(size) => after.size_pt = size,
        Change::Bold(value) => after.bold = value,
        Change::Italic(value) => after.italic = value,
        Change::Underline(value) => after.underline = value,
        Change::Fill(_) => return false,
        Change::Color(color) => {
            after.color = color;
            follows_plot = previous_follow.map(|_| false);
        }
        Change::FollowPlotColor if previous_follow.is_some() => follows_plot = Some(true),
        Change::FollowPlotColor => return false,
        Change::StepSize(up) => after.size_pt = step_size(after.size_pt, up),
    }
    if !after.size_pt.is_finite()
        || !(1.0..=1000.0).contains(&after.size_pt)
        || (after == *before && follows_plot == previous_follow && !clear_title_follow)
    {
        return false;
    }
    doc.apply("Format graph text", |project| match request.target {
        Target::Worksheet { .. } => unreachable!("worksheet request handled above"),
        Target::GraphText { graph, layer, object } => {
            let l = &mut project.graph_mut(graph).expect("validated graph").layers[layer];
            let font = match object {
                ObjectKind::XTitle => {
                    if clear_title_follow {
                        l.x_axis.title_color_follows_plot = false;
                    }
                    &mut l.x_axis.title_font
                }
                ObjectKind::YTitle => {
                    if clear_title_follow {
                        l.y_axis.title_color_follows_plot = false;
                    }
                    &mut l.y_axis.title_font
                }
                ObjectKind::Legend => {
                    if let Some(follows_plot) = follows_plot {
                        l.legend.text_color_follows_plot = follows_plot;
                    }
                    &mut l.legend.font
                }
                ObjectKind::Label(i) => &mut l.labels[i].font,
                _ => unreachable!("validated text target"),
            };
            *font = after;
        }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::step_size;

    /// Every size measured in Origin 2016 (graphing 7.13): (size, after increase, after decrease).
    #[test]
    fn font_size_steps_as_measured_in_origin() {
        let measured: &[(f64, f64, f64)] = &[
            (1.0, 2.0, 1.0),
            (2.0, 3.0, 2.0),
            (3.0, 4.0, 3.0),
            (4.0, 5.0, 3.0),
            (5.0, 6.0, 4.0),
            (6.0, 7.0, 5.0),
            (7.0, 8.0, 6.0),
            (8.0, 10.0, 7.0),
            (9.0, 11.0, 8.0),
            (10.0, 12.0, 8.0),
            (11.0, 13.0, 9.0),
            (12.0, 14.0, 10.0),
            (13.0, 16.0, 11.0),
            (14.0, 17.0, 12.0),
            (15.0, 18.0, 13.0),
            (16.0, 19.0, 13.0),
            (17.0, 20.0, 14.0),
            (18.0, 22.0, 15.0),
            (19.0, 23.0, 16.0),
            (20.0, 24.0, 17.0),
            (21.0, 25.0, 18.0),
            (22.0, 26.0, 18.0),
            (23.0, 28.0, 19.0),
            (24.0, 29.0, 20.0),
            (25.0, 30.0, 21.0),
            (27.0, 32.0, 23.0),
            (28.0, 34.0, 23.0),
            (30.0, 36.0, 25.0),
            (33.0, 40.0, 28.0),
            (35.0, 42.0, 29.0),
            (36.0, 43.0, 30.0),
            (39.0, 47.0, 33.0),
            (40.0, 48.0, 33.0),
            (45.0, 54.0, 38.0),
            (48.0, 58.0, 40.0),
            (50.0, 60.0, 42.0),
            (51.0, 61.0, 43.0),
            (57.0, 68.0, 48.0),
            (60.0, 72.0, 50.0),
            (63.0, 76.0, 53.0),
            (69.0, 83.0, 58.0),
            (72.0, 86.0, 60.0),
            (75.0, 90.0, 63.0),
            (81.0, 97.0, 68.0),
            (87.0, 104.0, 73.0),
            (90.0, 108.0, 75.0),
            (93.0, 112.0, 78.0),
            (100.0, 120.0, 83.0),
            (105.0, 126.0, 88.0),
            (111.0, 133.0, 93.0),
            (123.0, 148.0, 103.0),
            (150.0, 180.0, 125.0),
            (200.0, 240.0, 167.0),
            (500.0, 600.0, 417.0),
            (999.0, 1199.0, 833.0),
            (1000.0, 1200.0, 833.0),
            // Fractions are cut off first.
            (1.5, 2.0, 1.0),
            (2.5, 3.0, 2.0),
            (1.9, 2.0, 1.0),
            (2.7, 3.0, 2.0),
            (3.9, 4.0, 3.0),
            (4.5, 5.0, 3.0),
            (7.5, 8.0, 6.0),
            (8.5, 10.0, 7.0),
            (9.9, 11.0, 8.0),
            (10.5, 12.0, 8.0),
            (12.25, 14.0, 10.0),
            (12.5, 14.0, 10.0),
            (12.75, 14.0, 10.0),
            (15.9, 18.0, 13.0),
            (17.5, 20.0, 14.0),
            (22.5, 26.0, 18.0),
            (23.7, 28.0, 19.0),
            (29.9, 35.0, 24.0),
            (39.5, 47.0, 33.0),
        ];
        for &(size, up, down) in measured {
            assert_eq!((step_size(size, true), step_size(size, false)), (up, down), "size {size}");
        }
    }
}
