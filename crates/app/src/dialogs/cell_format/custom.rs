//! RGB/HTML/HSL drafts stay local to one Format Cells or Properties window.
mod html;

use crate::buttons::{PushButton as _, push};
use crate::custom_colors::hsl;
use argos_core::Color;
use eframe::egui;

pub(in crate::dialogs) struct Picker {
    draft: html::Draft,
    hsl_channels: [String; 3],
    hsl_active: bool,
    opacity: u8,
}

enum Choice {
    Use(Color),
    Cancel,
}

impl Picker {
    fn new(color: Color) -> Self {
        Self {
            draft: html::Draft::new(color),
            hsl_channels: hsl::from_rgb(color).map(|v| v.to_string()),
            hsl_active: false,
            opacity: color.a,
        }
    }

    fn color(&self) -> Option<Color> {
        let color = if self.hsl_active {
            hsl::to_rgb([
                self.hsl_channels[0].trim().parse().ok()?,
                self.hsl_channels[1].trim().parse().ok()?,
                self.hsl_channels[2].trim().parse().ok()?,
            ])
        } else {
            self.draft.color()?
        };
        Some(Color::rgba(color.r, color.g, color.b, self.opacity))
    }

    fn sync_hsl(&mut self) {
        if let Some(color) = self.draft.color() {
            self.hsl_channels = hsl::from_rgb(color).map(|v| v.to_string());
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, prefix: &str) -> Option<Choice> {
        let ids = ["red", "green", "blue", "hue", "saturation", "luminance", "html"]
            .map(|name| ui.make_persistent_id(("cell_format_custom", prefix, name)));
        let enter = ui.ctx().memory(|m| ids.iter().any(|id| m.has_focus(*id)))
            && ui.input(|i| i.modifiers == egui::Modifiers::NONE && i.key_pressed(egui::Key::Enter));
        ui.label("RGB and HSL: 0–255");
        egui::Grid::new(("cell_format_custom_fields", prefix)).num_columns(4).show(ui, |ui| {
            for (index, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
                ui.label(name);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.draft.channels[index]).id(ids[index]).desired_width(65.0),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("{prefix}: {name}"))
                });
                if response.changed() {
                    let over = hsl::limit_typed(ui.ctx(), ids[index], &mut self.draft.channels[index]);
                    self.hsl_active = false;
                    self.draft.rgb_edited(index, over);
                    self.sync_hsl();
                }
                let name = ["Hue", "Saturation", "Luminance"][index];
                ui.label(name);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.hsl_channels[index]).id(ids[index + 3]).desired_width(65.0),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("{prefix}: {name}"))
                });
                if response.changed() {
                    hsl::limit_typed(ui.ctx(), ids[index + 3], &mut self.hsl_channels[index]);
                    self.hsl_active = true;
                    if let Some(color) = self.color() {
                        self.draft = html::Draft::new(color);
                    }
                }
                ui.end_row();
            }
            ui.label("HTML");
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.draft.html).id(ids[6]).desired_width(90.0).hint_text("#RRGGBB"),
            );
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("{prefix}: HTML")));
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
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a),
                );
            });
        } else {
            ui.label(if self.hsl_active { "Enter whole numbers from 0 to 255." } else { self.draft.error_message() });
        }
        crate::custom_colors::add_button(ui, color, &format!("{prefix} draft"));
        let accept = ui.add_enabled(color.is_some(), push(egui::Button::new(format!("Use {prefix}")))).clicked();
        if ui.push_button(format!("Cancel {prefix} draft")).clicked() {
            return Some(Choice::Cancel);
        }
        if (accept || enter)
            && let Some(color) = color
        {
            return Some(Choice::Use(color));
        }
        None
    }
}

pub(in crate::dialogs) fn optional_color(
    ui: &mut egui::Ui,
    value: &mut Option<Color>,
    state: &mut Option<Picker>,
    label: &str,
    default: Color,
    prefix: &str,
) {
    ui.vertical(|ui| {
        super::optional_color(ui, value, label, default, prefix);
        let mut draft = state.take().unwrap_or_else(|| Picker::new((*value).unwrap_or(default)));
        let mut choice = None;
        let (_, shown) = egui::containers::menu::MenuButton::new(format!("{prefix}: RGB / HSL..."))
            .config(
                egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
            )
            .ui(ui, |ui| {
                choice = draft.show(ui, prefix);
                if choice.is_some() {
                    ui.close();
                }
            });
        let keep = shown.is_some() && choice.is_none();
        if let Some(Choice::Use(color)) = choice {
            *value = Some(color);
        }
        *state = keep.then_some(draft);
    });
}
