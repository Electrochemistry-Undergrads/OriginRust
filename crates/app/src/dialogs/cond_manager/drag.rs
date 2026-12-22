//! A format-row drag is bound to the document revision that supplied its source index.

use argos_core::WindowId;
use eframe::egui;

#[derive(Clone, Copy)]
pub(super) struct RowDrag {
    pub book: WindowId,
    pub sheet: usize,
    pub revision: u64,
    pub from: usize,
}

pub(super) fn source(ui: &mut egui::Ui, name: &str, payload: RowDrag, enabled: bool) -> egui::Response {
    let response = ui.add_enabled(enabled, egui::Button::new("↕").sense(egui::Sense::drag()));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_label(format!("Move {name}"));
    });
    response.dnd_set_drag_payload(payload);
    response.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Drag to change format priority")
}

pub(super) fn target(
    ui: &mut egui::Ui,
    handle: &egui::Response,
    rect: egui::Rect,
    context: RowDrag,
    count: usize,
    enabled: bool,
) -> Option<RowDrag> {
    if !enabled {
        return None;
    }
    let response = ui.interact(rect, handle.id.with("format_drop"), egui::Sense::hover());
    let valid = |from: &RowDrag| {
        from.book == context.book
            && from.sheet == context.sheet
            && from.revision == context.revision
            && from.from < count
            && context.from < count
            && from.from != context.from
    };
    if response.dnd_hover_payload::<RowDrag>().is_some_and(|from| valid(&from)) {
        ui.painter().rect_stroke(rect.shrink(0.5), 0.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
    }
    response.dnd_release_payload::<RowDrag>().filter(|from| valid(from)).map(|from| *from)
}
