//! Opaque RGB/HTML/HSL drafts for a captured graph-font request.
mod html;

use crate::custom_colors::hsl;
use argos_core::Color;
use eframe::egui;

#[derive(Clone)]
pub(super) struct Picker {
    draft: html::Draft,
    hsl_channels: [String; 3],
    // Displaying rounded HSL coordinates must not quantize an unedited RGB/HTML value.
    hsl_active: bool,
}

pub(super) enum Choice {
    Apply(Color),
    Cancel,
}

impl Picker {
    pub fn new(color: Color) -> Self {
        Self {
            draft: html::Draft::new(color),
            hsl_channels: hsl::from_rgb(color).map(|v| v.to_string()),
            hsl_active: false,
        }
    }

    fn color(&self) -> Option<Color> {
        if self.hsl_active {
            Some(hsl::to_rgb([
                self.hsl_channels[0].trim().parse().ok()?,
                self.hsl_channels[1].trim().parse().ok()?,
                self.hsl_channels[2].trim().parse().ok()?,
            ]))
        } else {
            self.draft.color()
        }
    }

    fn sync_hsl(&mut self) {
        if let Some(color) = self.draft.color() {
            self.hsl_channels = hsl::from_rgb(color).map(|v| v.to_string());
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Choice> {
        let ids = ["red", "green", "blue", "html", "hue", "saturation", "luminance"]
            .map(|name| ui.make_persistent_id(("graph_font_rgb", name)));
        let enter = ui.ctx().memory(|m| ids.iter().any(|id| m.has_focus(*id)))
            && ui.input(|i| i.modifiers == egui::Modifiers::NONE && i.key_pressed(egui::Key::Enter));
        ui.label("Font color");
        ui.label("RGB and HSL: 0–255");
        egui::Grid::new("graph_font_rgb_fields").num_columns(4).show(ui, |ui| {
            for (index, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
                ui.label(name);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.draft.channels[index]).id(ids[index]).desired_width(70.0),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("Graph font color: {name}"))
                });
                if response.changed() {
                    self.hsl_active = false;
                    self.draft.rgb_edited();
                    self.sync_hsl();
                }
                let name = ["Hue", "Saturation", "Luminance"][index];
                ui.label(name);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.hsl_channels[index]).id(ids[index + 4]).desired_width(70.0),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("Graph font color: {name}"))
                });
                if response.changed() {
                    self.hsl_active = true;
                    if let Some(color) = self.color() {
                        self.draft = html::Draft::new(color);
                    }
                }
                ui.end_row();
            }
            ui.label("HTML");
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.draft.html).id(ids[3]).desired_width(90.0).hint_text("#RRGGBB"),
            );
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Graph font color: HTML"));
            if response.changed() {
                self.hsl_active = false;
                self.draft.html_edited();
                self.sync_hsl();
            }
            ui.end_row();
        });
        let color = self.color();
        if let Some(color) = color {
            ui.horizontal(|ui| {
                ui.label("Preview");
                let (rect, _) = ui.allocate_exact_size(egui::vec2(80.0, 24.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 0.0, egui::Color32::from_rgb(color.r, color.g, color.b));
            });
        } else {
            ui.label(if self.hsl_active { "Enter whole numbers from 0 to 255." } else { self.draft.error_message() });
        }
        crate::custom_colors::add_button(ui, color, "Graph font color");
        let accept = ui.add_enabled(color.is_some(), egui::Button::new("Apply font color")).clicked();
        if ui.button("Cancel font color").clicked() {
            return Some(Choice::Cancel);
        }
        if (accept || enter)
            && let Some(color) = color
        {
            return Some(Choice::Apply(color));
        }
        None
    }
}
