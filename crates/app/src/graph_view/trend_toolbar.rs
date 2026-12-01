//! The single-plot Add Trendline entry of T43's Mini Toolbar. Placement and lifetime are Sheaf
//! choices; the existing dialog retains all fitting, validation and history behavior.

use super::{Action, Document, Hit, ObjectKind, Rect, WindowId, egui};
use sheaf_core::graph::{PlotKind, Stack};
use sheaf_core::{ColumnId, Plot};

#[derive(Clone, Copy)]
pub(super) struct Target {
    layer: usize,
    plot: usize,
    source: (Option<ColumnId>, ColumnId),
    revision: u64,
    active_layer: usize,
}

pub(super) struct Event {
    pub rect: Rect,
    pub hit: Option<Hit>,
    pub selected: Option<(usize, ObjectKind)>,
    pub active_layer: usize,
    pub available: bool,
}

fn supported_plot(doc: &Document, graph: WindowId, layer: usize, plot: usize) -> Option<&Plot> {
    let layer = doc.project().graph(graph)?.layers.get(layer)?;
    if layer.display.hidden
        || !layer.display.show_data
        || layer.coords.polar().is_some()
        || layer.coords.ternary().is_some()
        || matches!(layer.stack, Stack::Waterfall { .. })
    {
        return None;
    }
    layer
        .plots
        .get(plot)
        .filter(|p| p.visible && matches!(p.kind, PlotKind::Line | PlotKind::Scatter | PlotKind::LineSymbol))
}

pub(super) fn show(
    ui: &mut egui::Ui,
    doc: &Document,
    graph: WindowId,
    target: &mut Option<Target>,
    event: Event,
    actions: &mut Vec<Action>,
) {
    if !event.available || !ui.is_enabled() || !ui.rect_contains_pointer(event.rect) || event.rect.width() < 210.0 {
        *target = None;
        return;
    }
    if let Some(hit) = event.hit {
        *target = match hit {
            Hit::Object { layer, kind: ObjectKind::Plot(plot) } => supported_plot(doc, graph, layer, plot).map(|p| {
                Target { layer, plot, source: (p.x, p.y), revision: doc.revision(), active_layer: event.active_layer }
            }),
            _ => None,
        };
    }
    let Some(t) = *target else { return };
    let current = supported_plot(doc, graph, t.layer, t.plot);
    if t.revision != doc.revision()
        || t.active_layer != event.active_layer
        || event.selected != Some((t.layer, ObjectKind::Plot(t.plot)))
        || !current.is_some_and(|p| (p.x, p.y) == t.source)
    {
        *target = None;
        return;
    }
    // A child in the graph's own layer keeps other windows above it and leaves page geometry intact.
    let rect =
        Rect::from_min_size(egui::pos2(event.rect.right() - 202.0, event.rect.top() + 8.0), egui::vec2(194.0, 32.0));
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("trendline_mini_toolbar", graph.0)).max_rect(rect));
    egui::Frame::popup(child.style()).show(&mut child, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Add Trendline...").clicked() {
                actions.push(Action::Trendline { graph, layer: t.layer, plot: t.plot, edit: false });
                *target = None;
            }
            if ui.small_button("\u{00d7}").on_hover_text("Hide trendline Mini Toolbar").clicked() {
                *target = None;
            }
        });
    });
}
