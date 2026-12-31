//! The format clipboard of the application and the Apply Formats window (brief T72, graphing spec
//! section 26). Copy Format puts a [`FormatClip`] here; Paste Format and Paste Format To apply it
//! to a graph, axis or legend as one undo step named "Apply Theme" (Origin's own word).
//!
//! The clipboard is inside the program: Origin does not use the system clipboard for formats.
//! A private profile file remembers it across a restart and shares subsequent copies (26.10).

use argos_core::format_clip::{self, AllKind, AxisPart, FormatClip, GraphPart, Group, LegendPart, PlotPart};
use argos_core::{Document, Project, WindowId};
use argos_plot::scene::ObjectKind;
use std::cell::RefCell;
use std::path::PathBuf;

mod apply_window;
mod refresh;
#[cfg(test)]
mod refresh_tests;
mod storage;

pub use apply_window::{ApplyFormats, selected_axis};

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
    Plot,
}

pub fn kind() -> Option<ClipKind> {
    with_clipboard(|c| {
        c.value.as_ref().map(|c| match c {
            FormatClip::Graph(_) => ClipKind::Graph,
            FormatClip::Axis(_) => ClipKind::Axis,
            FormatClip::LegendStyles(_) => ClipKind::Legend,
            FormatClip::Plot(_) => ClipKind::Plot,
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
    (frame.w > 0.0 && frame.h > 0.0).then_some(((b.x - frame.x) / frame.w, (b.y - frame.y) / frame.h))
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
    apply_to_all(doc, &[graph], change)
}

/// [`apply`] to several graphs as one undo step, which holds only the graphs that change.
fn apply_to_all(doc: &mut Document, graphs: &[WindowId], change: impl Fn(&mut argos_core::Graph) -> bool) -> bool {
    let changed: Vec<argos_core::Graph> = graphs
        .iter()
        .filter_map(|&id| {
            let before = doc.project().graph(id)?;
            let mut after = before.clone();
            (change(&mut after) && after != *before).then_some(after)
        })
        .collect();
    if changed.is_empty() {
        return false;
    }
    doc.apply(APPLY_UNDO, |p| {
        for after in changed {
            if let Some(g) = p.graph_mut(after.id) {
                *g = after;
            }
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
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| format_clip::paste_axis(g, layer, y, &clip, part))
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

/// Paste Format To of a legend or a plot format onto one axis.
pub fn paste_legend_onto_axis(doc: &mut Document, graph: WindowId, layer: usize, y: bool, kind: AllKind) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| {
        format_clip::paste_legend_onto_axis(g, layer, y, &clip, kind)
            || format_clip::paste_plot_onto_axis(g, layer, y, &clip, kind)
    })
}

/// A plot's Paste Format To.
pub fn paste_onto_plot(doc: &mut Document, graph: WindowId, layer: usize, plot: usize, kind: AllKind) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| format_clip::paste_onto_plot(g, layer, plot, &clip, kind))
}

/// Copy Format of one plot.
pub fn copy_plot(doc: &Document, graph: WindowId, layer: usize, plot: usize) -> bool {
    let Some(clip) = doc.project().graph(graph).and_then(|g| format_clip::copy_plot(g, layer, plot)) else {
        return false;
    };
    remember(clip);
    true
}

/// A plot's Paste Format To with a plot format; without a plot, the page's All Line Symbol Group Plots.
pub fn paste_plot(doc: &mut Document, graph: WindowId, at: Option<(usize, usize)>, part: PlotPart) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| match at {
        Some((layer, plot)) => format_clip::paste_plot(g, layer, plot, &clip, part),
        None => format_clip::paste_line_symbol_plots(g, &clip, part),
    })
}

/// The page's Paste Format To > All with a legend or a plot format.
pub fn paste_legend_onto_page(doc: &mut Document, graph: WindowId, kind: AllKind) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| {
        format_clip::paste_legend_onto_page(g, &clip, kind) || format_clip::paste_plot_onto_page(g, &clip, kind)
    })
}

/// The page's Paste Format To > All Legends.
pub fn paste_all_legends(doc: &mut Document, graph: WindowId, part: LegendPart) -> bool {
    let Some(clip) = held() else { return false };
    apply(doc, graph, |g| format_clip::paste_all_legends(g, &clip, part))
}
