//! Numeric RGB/HSL drafts are local to one Format Cells window.
use crate::custom_colors::hsl;
use eframe::egui;
use sheaf_core::Color;

pub(in crate::dialogs) struct Picker {
    channels: [String; 3],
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
            channels: [color.r, color.g, color.b].map(|v| v.to_string()),
            hsl_channels: hsl::from_rgb(color).map(|v| v.to_string()),
            hsl_active: false,
            opacity: color.a,
        }
    }

    fn rgb(&self) -> Option<Color> {
        Some(Color::rgba(
            self.channels[0].trim().parse().ok()?,
            self.channels[1].trim().parse().ok()?,
            self.channels[2].trim().parse().ok()?,
            self.opacity,
        ))
    }

    fn color(&self) -> Option<Color> {
        if self.hsl_active {
            let color = hsl::to_rgb([
                self.hsl_channels[0].trim().parse().ok()?,
                self.hsl_channels[1].trim().parse().ok()?,
                self.hsl_channels[2].trim().parse().ok()?,
            ]);
            Some(Color::rgba(color.r, color.g, color.b, self.opacity))
        } else {
            self.rgb()
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, prefix: &str) -> Option<Choice> {
        let ids = ["red", "green", "blue", "hue", "saturation", "luminance"]
            .map(|name| ui.make_persistent_id(("cell_format_custom", prefix, name)));
        let enter = ui.ctx().memory(|m| ids.iter().any(|id| m.has_focus(*id)))
            && ui.input(|i| i.modifiers == egui::Modifiers::NONE && i.key_pressed(egui::Key::Enter));
        ui.label("RGB and HSL: 0–255");
        egui::Grid::new(("cell_format_custom_fields", prefix)).num_columns(4).show(ui, |ui| {
            for (index, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
                ui.label(name);
                let response =
                    ui.add(egui::TextEdit::singleline(&mut self.channels[index]).id(ids[index]).desired_width(65.0));
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("{prefix}: {name}"))
                });
                if response.changed() {
                    self.hsl_active = false;
                    if let Some(color) = self.rgb() {
                        self.hsl_channels = hsl::from_rgb(color).map(|v| v.to_string());
                    }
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
                    self.hsl_active = true;
                    if let Some(color) = self.color() {
                        self.channels = [color.r, color.g, color.b].map(|v| v.to_string());
                    }
                }
                ui.end_row();
            }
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
            ui.label("Enter whole numbers from 0 to 255.");
        }
        crate::custom_colors::add_button(ui, color, &format!("{prefix} draft"));
        let accept = ui.add_enabled(color.is_some(), egui::Button::new(format!("Use {prefix}"))).clicked();
        if ui.button(format!("Cancel {prefix} draft")).clicked() {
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
