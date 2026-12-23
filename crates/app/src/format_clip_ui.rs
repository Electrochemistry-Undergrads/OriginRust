//! The format clipboard of the application and the Apply Formats window (brief T72, graphing spec
//! section 26). Copy Format puts a [`FormatClip`] here; Paste Format and Paste Format To apply it
//! to a graph, axis or legend as one undo step named "Apply Theme" (Origin's own word).
//!
//! The clipboard is inside the program: Origin does not use the system clipboard for formats.
//! A private profile file remembers it across a restart and shares subsequent copies (26.10).

use crate::buttons::{PushButton as _, push};
use argos_core::format_clip::{self, AllKind, AxisPart, FormatClip, GraphPart, Group, LegendPart};
use argos_core::{Document, Project, WindowId};
use argos_plot::scene::ObjectKind;
use eframe::egui;
use std::cell::RefCell;
use std::path::PathBuf;

mod refresh;
#[cfg(test)]
mod refresh_tests;
mod storage;

struct Clipboard {
    value: Option<FormatClip>,
    file: Option<PathBuf>,
    reported: bool,
    refresh: refresh::Refresh,
}

impl Clipboard {
    fn new(file: Option<PathBuf>) -> Self {
        let snapshot = file.as_deref().and_then(|path| storage::load(path, None));
        let mut refresh = refresh::Refresh::new();
        if let Some(snapshot) = &snapshot {
            refresh.initialized(snapshot);
        }
        Self { value: snapshot.and_then(|s| s.value), file, reported: false, refresh }
    }

    fn poll(&mut self, now: std::time::Instant) {
        if let Some(value) = self.file.as_deref().and_then(|path| self.refresh.poll(path, now)) {
            self.value = Some(value);
        }
    }

    fn remember(&mut self, value: FormatClip) {
        if let Some(result) = self.file.as_deref().map(|path| storage::save(path, &value)) {
            match result {
                Ok(fingerprint) => {
                    self.reported = false;
                    if let Some(path) = &self.file {
                        self.refresh.written(path, fingerprint);
                    }
                }
                Err(error) if !self.reported => {
                    eprintln!("Could not remember copied format: {error}");
                    self.reported = true;
                }
                Err(_) => {}
            }
        }
        self.value = Some(value);
    }
}

/// The undo step of every paste of a format (Origin's text, graphing spec 24).
pub const APPLY_UNDO: &str = "Apply Theme";

thread_local! {
    static CLIP: RefCell<Clipboard> =
        const { RefCell::new(Clipboard { value: None, file: None, reported: false, refresh: refresh::Refresh::new() }) };
}

/// The format clipboard in the existing profile folder, independent of recovery files.
pub fn default_path() -> Option<PathBuf> {
    argos_io::recovery::default_settings_path().map(|p| p.with_file_name(storage::FILE_NAME))
}

/// Loads at startup; subsequent queries refresh external copies. None remains memory-only.
pub fn initialize(file: Option<PathBuf>) {
    CLIP.with(|c| *c.borrow_mut() = Clipboard::new(file));
}

fn remember(value: FormatClip) {
    CLIP.with(|c| c.borrow_mut().remember(value));
}

fn with_clipboard<T>(read: impl FnOnce(&Clipboard) -> T) -> T {
    CLIP.with(|c| {
        let mut clipboard = c.borrow_mut();
        clipboard.poll(std::time::Instant::now());
        read(&clipboard)
    })
}

/// What the clipboard holds, which decides which paste items the menus offer.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ClipKind {
    Graph,
    Axis,
    Legend,
}

pub fn kind() -> Option<ClipKind> {
    with_clipboard(|c| {
        c.value.as_ref().map(|c| match c {
            FormatClip::Graph(_) => ClipKind::Graph,
            FormatClip::Axis(_) => ClipKind::Axis,
            FormatClip::LegendStyles(_) => ClipKind::Legend,
        })
    })
}

/// Whether the axis format can supply title offsets.
pub fn has_axis_title_dimensions() -> bool {
    with_clipboard(|c| matches!(c.value.as_ref(), Some(FormatClip::Axis(axis)) if axis.title_dimensions))
}

/// For a legend format: which Copy Format made it (Styles, Dimensions or All), which decides what
/// Paste Format To lists (graphing 26.20); `None` for another clipboard.
pub fn legend_copy() -> Option<LegendPart> {
    with_clipboard(|c| match c.value.as_ref() {
        Some(FormatClip::LegendStyles(l)) => Some(match (l.has_styles(), l.has_dimensions()) {
            (true, false) => LegendPart::Styles,
            (false, true) => LegendPart::Dimensions,
            _ => LegendPart::All,
        }),
        _ => None,
    })
}

fn held() -> Option<FormatClip> {
    with_clipboard(|c| c.value.clone())
}

/// Copy Format of a whole graph.
pub fn copy_graph(doc: &Document, graph: WindowId, part: GraphPart) -> bool {
    let Some(g) = doc.project().graph(graph) else { return false };
    let clip = format_clip::copy_graph(g, part);
    remember(clip);
    true
}

/// Copy Format of one axis.
pub fn copy_axis(doc: &Document, graph: WindowId, layer: usize, y: bool, part: AxisPart) -> bool {
    let Some(clip) = doc.project().graph(graph).and_then(|g| format_clip::copy_axis(g, layer, y, part)) else {
        return false;
    };
    remember(clip);
    true
}

/// Copy Format > Dimensions or All of one legend (T179).
pub fn copy_legend(doc: &Document, graph: WindowId, layer: usize, part: LegendPart) -> bool {
    let Some(mut clip) = doc.project().graph(graph).and_then(|g| format_clip::copy_legend(g, layer, part)) else {
        return false;
    };
    if part != LegendPart::Styles
        && let Some((x, y)) = legend_top_left(doc.project(), graph, layer)
    {
        clip.set_legend_place(x, y);
    }
    remember(clip);
    true
}

/// The top-left corner of the drawn legend of `layer` in fractions of its frame; `None` when no legend
/// is drawn, and the copy then keeps the model's position.
pub(crate) fn legend_top_left(project: &Project, graph: WindowId, layer: usize) -> Option<(f64, f64)> {
    let frame = argos_plot::layout_geometry(project, graph).ok()?.get(layer)?.frame;
    let scene = argos_plot::graph_scene(project, graph).ok()?;
    let mut objects = scene.layers.iter().flat_map(|l| &l.objects);
    let b = objects.find(|o| o.kind == ObjectKind::Legend && o.layer == layer)?.bounds;
    (frame.w > 0.0 && frame.h > 0.0).then(|| ((b.x - frame.x) / frame.w, (b.y - frame.y) / frame.h))
}

/// Paste Format To onto one legend (T179).
pub fn paste_legend(doc: &mut Document, graph: WindowId, layer: usize, part: LegendPart) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| format_clip::paste_legend(g, layer, &clip, part))
}

/// Copy Format > Styles of one legend.
pub fn copy_legend_styles(doc: &Document, graph: WindowId, layer: usize) -> bool {
    let Some(clip) = doc.project().graph(graph).and_then(|g| format_clip::copy_legend_styles(g, layer)) else {
        return false;
    };
    remember(clip);
    true
}

/// Applies `change` to a copy of the graph first and records an undo step only when it changes
/// something.
fn apply(doc: &mut Document, graph: WindowId, change: impl Fn(&mut argos_core::Graph) -> bool) -> bool {
    let Some(mut probe) = doc.project().graph(graph).cloned() else { return false };
    let before = probe.clone();
    if !change(&mut probe) || probe == before {
        return false;
    }
    doc.apply(APPLY_UNDO, |p| {
        if let Some(g) = p.graph_mut(graph) {
            change(g);
        }
    });
    true
}

/// Paste Format of a graph format onto a graph. False when nothing changed (empty clipboard, an
/// axis format, or nothing the format holds differs).
pub fn paste_graph(doc: &mut Document, graph: WindowId, parts: &[Group]) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| format_clip::paste_graph(g, &clip, parts))
}

/// Paste Format To of an axis format onto one axis.
pub fn paste_axis(doc: &mut Document, graph: WindowId, layer: usize, y: bool, part: AxisPart) -> bool {
    paste_axis_parts(doc, graph, layer, y, &[part])
}

fn paste_axis_parts(doc: &mut Document, graph: WindowId, layer: usize, y: bool, parts: &[AxisPart]) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| {
        for &part in parts {
            format_clip::paste_axis(g, layer, y, &clip, part);
        }
        true
    })
}

/// The page's Paste Format To of an axis format onto several axes (T174).
pub fn paste_axes(
    doc: &mut Document,
    graph: WindowId,
    targets: format_clip::AxisTargets,
    part: format_clip::AxisPart,
) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| format_clip::paste_axes(g, targets, &clip, part))
}

/// Paste Format To of a legend format onto one axis.
pub fn paste_legend_onto_axis(doc: &mut Document, graph: WindowId, layer: usize, y: bool, kind: AllKind) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| format_clip::paste_legend_onto_axis(g, layer, y, &clip, kind))
}

/// A plot's Paste Format To.
pub fn paste_onto_plot(doc: &mut Document, graph: WindowId, layer: usize, plot: usize, kind: AllKind) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| format_clip::paste_onto_plot(g, layer, plot, &clip, kind))
}

/// The page's Paste Format To > All with a legend format.
pub fn paste_legend_onto_page(doc: &mut Document, graph: WindowId, kind: AllKind) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| format_clip::paste_legend_onto_page(g, &clip, kind))
}

/// The page's Paste Format To > All Legends.
pub fn paste_all_legends(doc: &mut Document, graph: WindowId, part: LegendPart) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| format_clip::paste_all_legends(g, &clip, part))
}

/// The label of a group in the Apply Formats window.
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

/// Edit > Paste Format...: the modeless Apply Formats window. It shows what the clipboard holds
/// with a check box per group, an Apply Scope and, for an axis format, which axis gets it.
/// Its Apply, Undo Apply and Close buttons follow Origin's; the contents of Origin's window for a
/// graph format were not measured (spec 24).
pub struct ApplyFormats {
    graph: WindowId,
    layer: usize,
    checks: Vec<(Group, bool)>,
    axis_scales: bool,
    axis_styles: bool,
    axis_title_dimensions: bool,
    y_axis: bool,
    applied: bool,
}

impl ApplyFormats {
    pub fn new(graph: WindowId, layer: usize) -> Self {
        let mut w = ApplyFormats {
            graph,
            layer,
            checks: Vec::new(),
            axis_scales: true,
            axis_styles: true,
            axis_title_dimensions: true,
            y_axis: false,
            applied: false,
        };
        w.sync_checks();
        w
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

    /// Draws the window. Returns `false` when it was closed.
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> bool {
        if CLIP.with(|c| c.borrow().file.is_some()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        self.sync_checks();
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
                        ui.label("Apply Scope: Active Graph");
                    }
                    Some(FormatClip::Axis(f)) => {
                        ui.label("Formats to Apply");
                        ui.add_enabled(f.scales, egui::Checkbox::new(&mut self.axis_scales, "Scales"));
                        ui.add_enabled(f.styles, egui::Checkbox::new(&mut self.axis_styles, "Styles"));
                        ui.add_enabled(
                            f.title_dimensions,
                            egui::Checkbox::new(&mut self.axis_title_dimensions, "Title Dimensions"),
                        );
                        ui.label("Apply Scope: Active Layer");
                        ui.horizontal(|ui| {
                            ui.label("Apply To");
                            ui.radio_value(&mut self.y_axis, false, "Bottom Axes");
                            ui.radio_value(&mut self.y_axis, true, "Left Axes");
                        });
                    }
                    Some(FormatClip::LegendStyles(_)) => {
                        ui.label("Use Paste Format To.");
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let can_undo = self.applied && doc.undo_label() == Some(APPLY_UNDO);
                    if ui.add_enabled(can_undo, push(egui::Button::new("Undo Apply"))).clicked() {
                        doc.undo();
                        self.applied = false;
                    }
                    let can_apply = matches!(kind(), Some(ClipKind::Graph | ClipKind::Axis));
                    if ui.add_enabled(can_apply, push(egui::Button::new("Apply"))).clicked() {
                        self.apply(doc);
                    }
                    if ui.push_button("Close").clicked() {
                        close = true;
                    }
                });
            },
        );
        open && !close
    }

    fn apply(&mut self, doc: &mut Document) {
        let changed = match kind() {
            Some(ClipKind::Graph) => {
                let parts: Vec<Group> = self.checks.iter().filter(|(_, on)| *on).map(|(g, _)| *g).collect();
                paste_graph(doc, self.graph, &parts)
            }
            Some(ClipKind::Axis) => {
                let parts: Vec<AxisPart> = [
                    (self.axis_scales, AxisPart::Scales),
                    (self.axis_styles, AxisPart::Styles),
                    (self.axis_title_dimensions, AxisPart::TitleDimensions),
                ]
                .into_iter()
                .filter_map(|(on, part)| on.then_some(part))
                .collect();
                paste_axis_parts(doc, self.graph, self.layer, self.y_axis, &parts)
            }
            Some(ClipKind::Legend) | None => false,
        };
        self.applied |= changed;
    }
}
