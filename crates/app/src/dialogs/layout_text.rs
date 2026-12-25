//! Layout > Add Text... and a double-click on layout text (T237 slice 8): the text (several lines)
//! and its size. After OK a click on the page places the new text (at once when the window was
//! opened from the page's right-click menu); for a clicked item OK changes it (its box takes the
//! new text's size, its top left corner stays), as one undo step.

use crate::buttons::PushButton as _;
use argos_core::layout_page::LayoutContent;
use argos_core::{Document, WindowId};
use eframe::egui;

pub enum Outcome {
    Open,
    Closed,
    Done,
    /// OK on a new text: it waits for its place on the page.
    Place(LayoutContent),
}

pub struct LayoutText {
    pub layout: WindowId,
    /// The item being edited; `None` adds a new one.
    pub index: Option<usize>,
    /// Where the right-click menu was opened (page fractions): the new text goes there at once.
    pub at: Option<(f64, f64)>,
    pub text: String,
    pub size: u16,
}

/// The default size of new text, as Origin's (22 pt, measured 2026-12-23).
pub const DEFAULT_SIZE: u16 = 22;

/// Puts `text` in item `index` of `layout`, or adds it at `at` (page fractions), as one undo step.
pub fn set_text(
    doc: &mut Document,
    layout: WindowId,
    index: Option<usize>,
    at: (f64, f64),
    text: &str,
    size: u16,
) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("type some text".into());
    }
    let size = size.clamp(4, 200);
    let content = LayoutContent::Text { text: text.to_string(), size };
    let label = if index.is_some() { "Edit layout text" } else { "Add text to layout" };
    doc.edit(label, |p| {
        // The box has the size of the text as it is shown, with the values of the cells it names (T823).
        let shown = argos_plot::layout_shown_text(p, &content).map_or(text.to_string(), |t| t.into_owned());
        let l = p.layout_mut(layout).ok_or("the layout page is gone")?;
        match index {
            None => {
                let rect = crate::layout_view::text_rect(l, &shown, size, at);
                l.add_at(content, rect);
            }
            Some(k) => {
                let (_, box_pt) = argos_plot::layout_text_svg(&shown, size);
                let (pw, ph) = (l.width_pt, l.height_pt);
                let it = l.items.get_mut(k).ok_or("the text is gone")?;
                it.content = content;
                (it.w, it.h) = ((box_pt.0 / pw).min(1.0), (box_pt.1 / ph).min(1.0));
            }
        }
        Ok::<_, String>(())
    })
}

impl LayoutText {
    /// A new text for `layout`.
    pub fn new(layout: WindowId) -> Self {
        LayoutText { layout, index: None, at: None, text: String::new(), size: DEFAULT_SIZE }
    }

    /// Editing item `index` of `layout`; `None` when it is not text.
    pub fn edit(doc: &Document, layout: WindowId, index: usize) -> Option<Self> {
        match &doc.project().layout(layout)?.items.get(index)?.content {
            LayoutContent::Text { text, size } => {
                Some(LayoutText { layout, index: Some(index), at: None, text: text.clone(), size: *size })
            }
            _ => None,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> Outcome {
        if doc.project().layout(self.layout).is_none() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return Outcome::Closed;
        }
        let mut open = true;
        let (mut ok, mut cancel) = (false, false);
        egui::Window::new(if self.index.is_some() { "Edit Text" } else { "Add Text" })
            .id(egui::Id::new("layout_text"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add(egui::TextEdit::multiline(&mut self.text).desired_rows(3).desired_width(280.0));
                ui.horizontal(|ui| {
                    ui.label("Size");
                    ui.add(egui::DragValue::new(&mut self.size).range(4..=200));
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.push_button("OK").clicked();
                    cancel = ui.push_button("Cancel").clicked();
                });
            });
        if !open || cancel {
            return Outcome::Closed;
        }
        if ok {
            if self.index.is_none() && self.at.is_none() {
                return if self.text.trim().is_empty() {
                    Outcome::Open
                } else {
                    Outcome::Place(LayoutContent::Text { text: self.text.clone(), size: self.size })
                };
            }
            let at = self.at.unwrap_or_default();
            return match set_text(doc, self.layout, self.index, at, &self.text, self.size) {
                Ok(()) => Outcome::Done,
                Err(_) => Outcome::Open,
            };
        }
        Outcome::Open
    }
}
