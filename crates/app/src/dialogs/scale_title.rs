//! The title of an existing colour or bubble scale. Drafts stay outside the document until OK.

use crate::buttons::PushButton as _;
use argos_core::{Document, WindowId};
use eframe::egui;

pub struct ScaleTitleDialog {
    graph: WindowId,
    layer: usize,
    scale: usize,
    revision: u64,
    automatic: bool,
    title: String,
    focus: bool,
}

impl ScaleTitleDialog {
    pub fn edit(doc: &Document, graph: WindowId, layer: usize, scale: usize) -> Option<Self> {
        let target = doc.project().graph(graph)?.layers.get(layer)?.scales.get(scale)?;
        Some(Self {
            graph,
            layer,
            scale,
            revision: doc.revision(),
            automatic: target.title.is_none(),
            title: target.title.clone().unwrap_or_default(),
            focus: true,
        })
    }

    /// Closes when the document changes: indices must never address a replacement scale or layer.
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> bool {
        if doc.revision() != self.revision || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return false;
        }
        let mut open = true;
        let mut accept = false;
        let mut cancel = false;
        egui::Window::new("Scale Title")
            .id(egui::Id::new("scale_title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.checkbox(&mut self.automatic, "Use mapped column name");
                let label = ui.label("Title");
                let response = ui
                    .add_enabled(
                        !self.automatic,
                        egui::TextEdit::multiline(&mut self.title).desired_width(260.0).desired_rows(2),
                    )
                    .labelled_by(label.id);
                if self.focus && !self.automatic {
                    response.request_focus();
                    self.focus = false;
                }
                ui.label("Leave a custom title empty to hide it.");
                ui.horizontal(|ui| {
                    accept = ui.push_button("OK").clicked();
                    cancel = ui.push_button("Cancel").clicked();
                });
            });
        if accept {
            let title = (!self.automatic).then(|| self.title.clone());
            // An unchanged draft must not invoke the document's edit-time recalculation or sync.
            if doc
                .project()
                .graph(self.graph)
                .and_then(|g| g.layers.get(self.layer))
                .and_then(|l| l.scales.get(self.scale))
                .is_none_or(|scale| scale.title == title)
            {
                return false;
            }
            doc.apply("Edit scale title", |p| {
                if let Some(scale) = p
                    .graph_mut(self.graph)
                    .and_then(|g| g.layers.get_mut(self.layer))
                    .and_then(|l| l.scales.get_mut(self.scale))
                {
                    // A typed title is shown even when Title > Show was unticked in Color Scale Control.
                    if scale.settings.show_title == Some(false) && title.as_deref().is_some_and(|t| !t.is_empty()) {
                        scale.settings.show_title = None;
                    }
                    scale.title = title;
                }
            });
        }
        open && !accept && !cancel
    }
}
