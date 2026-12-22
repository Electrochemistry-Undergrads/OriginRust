//! Edit > Paste Format...: the modeless Apply Formats window (graphing spec 26.5 and 26.20).
//!
//! Measured in Origin: for an axis format the check boxes All (ticked, the others greyed meanwhile)
//! and one per group, the scope "Selection" with an axis selected and "Active Graph" otherwise, and
//! Apply To. OriginLab documents the scopes for every graph of the folder and of the project. For a
//! graph format the contents of Origin's window were not measured; Argos shows a box per group.

use super::{APPLY_UNDO, ClipKind, apply_to_all, held, kind, with_clipboard};
use crate::buttons::{PushButton as _, push};
use argos_core::format_clip::{self, AxisFormat, AxisPart, AxisTargets, FormatClip, Group};
use argos_core::{Document, Project, WindowId};
use argos_plot::scene::ObjectKind;
use eframe::egui;

/// The label of a group of a graph format.
fn group_label(g: Group) -> &'static str {
    match g {
        Group::Dimensions => "Dimensions",
        Group::Scales => "Scales",
        Group::Colors => "Colors",
        Group::Fonts => "Fonts",
        Group::Background => "Background",
        Group::Thickness => "Thickness",
        Group::SymbolLineFill => "Symbol/Line/Fill",
        Group::Text => "Text",
        Group::PageBackground => "Page Background",
        Group::LegendTranslation => "Legend Translation Mode",
    }
}

/// The groups of an axis format under All, in Origin's order.
const AXIS_PARTS: [(AxisPart, &str); 11] = [
    (AxisPart::Line, "Line"),
    (AxisPart::Colors, "Colors"),
    (AxisPart::Scales, "Scales"),
    (AxisPart::TickDirection, "Tick Direction"),
    (AxisPart::TickLabels, "Tick Labels"),
    (AxisPart::Thickness, "Thickness"),
    (AxisPart::TitleDimensions, "Title Dimensions"),
    (AxisPart::Ticks, "Ticks"),
    (AxisPart::TitleStyles, "Title Styles"),
    (AxisPart::Styles, "Styles"),
    (AxisPart::TitleText, "Title Text"),
];

/// Whether a copied axis format can paste `part`.
fn holds(f: &AxisFormat, part: AxisPart) -> bool {
    match part {
        AxisPart::All => f.styles || f.scales || f.title_dimensions,
        AxisPart::Scales => f.scales,
        AxisPart::TitleDimensions => f.title_dimensions,
        AxisPart::TitleText => f.styles && f.scales,
        _ => f.styles,
    }
}

/// The axis that is selected on a graph: its layer and whether it is the Y axis.
pub fn selected_axis(selected: Option<(usize, ObjectKind)>) -> Option<(usize, bool)> {
    match selected? {
        (layer, ObjectKind::XAxis) => Some((layer, false)),
        (layer, ObjectKind::YAxis) => Some((layer, true)),
        _ => None,
    }
}

/// What Apply reaches.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Scope {
    /// The selected axis (an axis format only).
    Selection,
    ActiveGraph,
    /// The graphs in the project folder of the active graph, without its subfolders.
    Folder,
    Project,
}

impl Scope {
    fn label(self) -> &'static str {
        match self {
            Scope::Selection => "Selection",
            Scope::ActiveGraph => "Active Graph",
            Scope::Folder => "All Graphs in this Folder",
            Scope::Project => "All Graphs in this Project",
        }
    }

    /// The graphs reached from the active graph.
    fn graphs(self, project: &Project, graph: WindowId) -> Vec<WindowId> {
        match self {
            Scope::Selection | Scope::ActiveGraph => vec![graph],
            Scope::Folder => {
                let folder = project.folder_of(graph);
                project.graphs().map(|g| g.id).filter(|&id| project.folder_of(id) == folder).collect()
            }
            Scope::Project => project.graphs().map(|g| g.id).collect(),
        }
    }
}

pub struct ApplyFormats {
    graph: WindowId,
    /// The groups of the graph format on the clipboard.
    checks: Vec<(Group, bool)>,
    /// All of an axis format; the boxes below count only while it is off.
    axis_all: bool,
    axis_checks: [bool; AXIS_PARTS.len()],
    /// `None` until one is chosen: then the window follows the selection, as Origin's opens.
    scope: Option<Scope>,
    targets: AxisTargets,
    applied: bool,
}

impl ApplyFormats {
    pub fn new(graph: WindowId) -> Self {
        let mut w = ApplyFormats {
            graph,
            checks: Vec::new(),
            axis_all: true,
            axis_checks: [false; AXIS_PARTS.len()],
            scope: None,
            targets: AxisTargets::Bottom,
            applied: false,
        };
        w.sync_checks();
        w
    }

    /// Takes the active window as the window's graph when it is one (the window is modeless), and
    /// returns the graph it works on.
    pub fn follow(&mut self, active: Option<WindowId>, project: &Project) -> WindowId {
        if let Some(id) = active.filter(|&id| project.graph(id).is_some()) {
            self.graph = id;
        }
        self.graph
    }

    /// Rebuilds the group check boxes when the clipboard holds another graph format than the one
    /// they were made for (the window is modeless: Copy Format may run while it is open).
    fn sync_checks(&mut self) {
        let groups: Vec<Group> = match held() {
            Some(FormatClip::Graph(f)) => f.groups().to_vec(),
            _ => Vec::new(),
        };
        if self.checks.iter().map(|(g, _)| *g).ne(groups.iter().copied()) {
            self.checks = groups.into_iter().map(|g| (g, true)).collect();
        }
    }

    /// The scope in force: the chosen one, else the selected axis for an axis format, else the graph.
    fn scope(&self, axis: Option<(usize, bool)>) -> Scope {
        let axis_format = kind() == Some(ClipKind::Axis);
        match self.scope {
            Some(Scope::Selection) | None if axis_format && axis.is_some() => Scope::Selection,
            Some(Scope::Selection) | None => Scope::ActiveGraph,
            Some(scope) => scope,
        }
    }

    /// The parts of an axis format that Apply pastes.
    fn axis_parts(&self, f: &AxisFormat) -> Vec<AxisPart> {
        if self.axis_all {
            return vec![AxisPart::All];
        }
        let ticked = AXIS_PARTS.iter().zip(self.axis_checks).filter(|(_, on)| *on);
        ticked.map(|((part, _), _)| *part).filter(|&part| holds(f, part)).collect()
    }

    /// Whether Apply has something to paste: a format of a graph or an axis with a group ticked.
    fn can_apply(&self) -> bool {
        match held() {
            Some(FormatClip::Graph(_)) => self.checks.iter().any(|(_, on)| *on),
            Some(FormatClip::Axis(f)) => !self.axis_parts(&f).is_empty(),
            Some(FormatClip::LegendStyles(_)) | None => false,
        }
    }

    /// Draws the window; `selected` is what is selected on its graph. Returns `false` when it was closed.
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document, selected: Option<(usize, ObjectKind)>) -> bool {
        if with_clipboard(|c| c.file.is_some()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        self.sync_checks();
        let axis = selected_axis(selected);
        let mut open = true;
        let mut close = false;
        egui::Window::new("Apply Formats").id(egui::Id::new("apply_formats")).open(&mut open).resizable(false).show(
            ctx,
            |ui| {
                ui.horizontal(|ui| {
                    ui.label("Apply From");
                    ui.label("Clipboard");
                });
                ui.separator();
                match held() {
                    None => {
                        ui.label("The clipboard holds no format.");
                    }
                    Some(FormatClip::Graph(_)) => {
                        ui.label("Formats to Apply");
                        for (g, on) in &mut self.checks {
                            ui.checkbox(on, group_label(*g));
                        }
                        self.scope_ui(ui, axis);
                    }
                    Some(FormatClip::Axis(f)) => {
                        ui.label("Formats to Apply");
                        ui.checkbox(&mut self.axis_all, "All");
                        ui.indent("apply_formats_axis", |ui| {
                            for ((part, label), on) in AXIS_PARTS.iter().zip(&mut self.axis_checks) {
                                let enabled = !self.axis_all && holds(&f, *part);
                                ui.add_enabled(enabled, egui::Checkbox::new(on, *label));
                            }
                        });
                        self.scope_ui(ui, axis);
                        if self.scope(axis) != Scope::Selection {
                            ui.horizontal(|ui| {
                                ui.label("Apply To");
                                ui.radio_value(&mut self.targets, AxisTargets::Bottom, "Bottom Axes");
                                ui.radio_value(&mut self.targets, AxisTargets::Left, "Left Axes");
                            });
                        }
                    }
                    Some(FormatClip::LegendStyles(_)) => {
                        ui.label("Use Paste Format To on a legend.");
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let can_undo = self.applied && doc.undo_label() == Some(APPLY_UNDO);
                    if ui.add_enabled(can_undo, push(egui::Button::new("Undo Apply"))).clicked() {
                        doc.undo();
                        self.applied = false;
                    }
                    if ui.add_enabled(self.can_apply(), push(egui::Button::new("Apply"))).clicked() {
                        self.applied |= self.apply(doc, axis);
                    }
                    if ui.push_button("Close").clicked() {
                        close = true;
                    }
                });
            },
        );
        open && !close
    }

    fn scope_ui(&mut self, ui: &mut egui::Ui, axis: Option<(usize, bool)>) {
        let now = self.scope(axis);
        ui.horizontal(|ui| {
            ui.label("Apply Scope");
            egui::ComboBox::from_id_salt("apply_formats_scope")
                .selected_text(now.label())
                .width(190.0)
                .show_ui(ui, |ui| {
                    for scope in [Scope::Selection, Scope::ActiveGraph, Scope::Folder, Scope::Project] {
                        let offered = scope != Scope::Selection || (axis.is_some() && kind() == Some(ClipKind::Axis));
                        if offered && ui.selectable_label(scope == now, scope.label()).clicked() {
                            self.scope = Some(scope);
                        }
                    }
                })
                .response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Apply Scope"));
        });
    }

    /// Pastes the ticked groups onto everything the scope reaches as one undo step.
    fn apply(&self, doc: &mut Document, axis: Option<(usize, bool)>) -> bool {
        let Some(clip) = held() else { return false };
        let scope = self.scope(axis);
        let graphs = scope.graphs(doc.project(), self.graph);
        match &clip {
            FormatClip::Graph(_) => {
                let parts: Vec<Group> = self.checks.iter().filter(|(_, on)| *on).map(|(g, _)| *g).collect();
                apply_to_all(doc, &graphs, |g| format_clip::paste_graph(g, &clip, &parts))
            }
            FormatClip::Axis(f) => {
                let parts = self.axis_parts(f);
                apply_to_all(doc, &graphs, |g| {
                    for &part in &parts {
                        match (scope, axis) {
                            (Scope::Selection, Some((layer, y))) => format_clip::paste_axis(g, layer, y, &clip, part),
                            _ => format_clip::paste_axes(g, self.targets, &clip, part),
                        };
                    }
                    true
                })
            }
            FormatClip::LegendStyles(_) => false,
        }
    }
}
