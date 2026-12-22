//! Opaque fill/line drafts retain the object snapshot captured by the root palette.
use super::*;
use crate::custom_colors::hsl;
use argos_core::Color;

#[derive(Clone)]
pub(super) struct Picker {
    channels: [String; 3],
    html: String,
    html_input: bool,
    hsl_channels: [String; 3],
    // Rounded display coordinates cannot replace an unedited exact RGB/HTML seed.
    hsl_input: bool,
}

enum Choice {
    Apply(Color),
    Cancel,
}

impl Picker {
    fn new(color: Color) -> Self {
        Self {
            channels: [color.r.to_string(), color.g.to_string(), color.b.to_string()],
            html: format_html(color),
            html_input: false,
            hsl_channels: hsl::from_rgb(color).map(|value| value.to_string()),
            hsl_input: false,
        }
    }

    fn color(&self) -> Option<Color> {
        if self.hsl_input {
            Some(hsl::to_rgb([
                self.hsl_channels[0].trim().parse().ok()?,
                self.hsl_channels[1].trim().parse().ok()?,
                self.hsl_channels[2].trim().parse().ok()?,
            ]))
        } else if self.html_input {
            parse_html(&self.html)
        } else {
            self.rgb()
        }
    }

    fn rgb(&self) -> Option<Color> {
        Some(Color::rgb(
            self.channels[0].trim().parse().ok()?,
            self.channels[1].trim().parse().ok()?,
            self.channels[2].trim().parse().ok()?,
        ))
    }

    fn rgb_edited(&mut self) {
        self.html_input = false;
        self.hsl_input = false;
        self.html = self.rgb().map(format_html).unwrap_or_default();
        if let Some(color) = self.rgb() {
            self.hsl_channels = hsl::from_rgb(color).map(|value| value.to_string());
        }
    }

    fn html_edited(&mut self) {
        self.html_input = true;
        self.hsl_input = false;
        if let Some(color) = parse_html(&self.html) {
            self.channels = [color.r, color.g, color.b].map(|c| c.to_string());
            self.hsl_channels = hsl::from_rgb(color).map(|value| value.to_string());
        }
    }

    fn hsl_edited(&mut self) {
        self.hsl_input = true;
        self.html_input = false;
        if let Some(color) = self.color() {
            self.channels = [color.r, color.g, color.b].map(|value| value.to_string());
            self.html = format_html(color);
        }
    }

    fn show(&mut self, ui: &mut Ui, prefix: &str) -> Option<Choice> {
        let ids = ["red", "green", "blue", "html", "hue", "saturation", "luminance"]
            .map(|name| ui.make_persistent_id(("object_rgb", prefix, name)));
        let enter = ui.ctx().memory(|m| ids.iter().any(|id| m.has_focus(*id)))
            && ui.input(|i| i.modifiers == egui::Modifiers::NONE && i.key_pressed(egui::Key::Enter));
        ui.label(prefix);
        ui.label("RGB and HSL: 0–255");
        egui::Grid::new(("object_rgb_fields", prefix)).num_columns(4).show(ui, |ui| {
            for (index, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
                ui.label(name);
                let response =
                    ui.add(egui::TextEdit::singleline(&mut self.channels[index]).id(ids[index]).desired_width(70.0));
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("{prefix}: {name}"))
                });
                if response.changed() {
                    self.rgb_edited();
                }
                let name = ["Hue", "Saturation", "Luminance"][index];
                ui.label(name);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.hsl_channels[index]).id(ids[index + 4]).desired_width(70.0),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("{prefix}: {name}"))
                });
                if response.changed() {
                    self.hsl_edited();
                }
                ui.end_row();
            }
            ui.label("HTML");
            let response =
                ui.add(egui::TextEdit::singleline(&mut self.html).id(ids[3]).desired_width(100.0).char_limit(32));
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("{prefix}: HTML")));
            if response.changed() {
                self.html_edited();
            }
            ui.end_row();
        });
        let color = self.color();
        if let Some(color) = color {
            ui.horizontal(|ui| {
                ui.label("Preview");
                let (rect, _) = ui.allocate_exact_size(egui::vec2(80.0, 24.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(color.r, color.g, color.b));
            });
        } else {
            ui.label(if self.html_input {
                "Enter six hexadecimal digits, for example #1F4DB4."
            } else {
                "Enter whole numbers from 0 to 255."
            });
        }
        crate::custom_colors::add_button(ui, color, prefix);
        let accept = ui.add_enabled(color.is_some(), egui::Button::new(format!("Apply {prefix}"))).clicked();
        if ui.button(format!("Cancel {prefix}")).clicked() {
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

fn format_html(color: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

fn parse_html(text: &str) -> Option<Color> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(Color::rgb(
        u8::from_str_radix(&digits[0..2], 16).ok()?,
        u8::from_str_radix(&digits[2..4], 16).ok()?,
        u8::from_str_radix(&digits[4..6], 16).ok()?,
    ))
}

pub(super) fn show(ui: &mut Ui, captured: &ObjectSnapshot, fill: bool, id: egui::Id, actions: &mut Vec<Action>) {
    let prefix = if fill { "Object fill color" } else { "Object line color" };
    let color =
        if fill { captured.fill.flatten().unwrap_or(Color::WHITE) } else { captured.line.unwrap_or(Color::BLACK) };
    let mut picker = ui.data_mut(|d| d.get_temp::<Picker>(id)).unwrap_or_else(|| Picker::new(color));
    let label = if fill { "Fill Color: Custom RGB..." } else { "Line Color: Custom RGB..." };
    let mut chosen = None;
    ui.separator();
    let response = egui::containers::menu::SubMenuButton::new(label)
        .config(egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside))
        .ui(ui, |ui| {
            if let Some(choice) = picker.show(ui, prefix) {
                chosen = Some(choice);
                ui.close();
            }
        })
        .0;
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    ui.data_mut(|d| d.insert_temp(id, picker));
    if let Some(choice) = chosen {
        if let Choice::Apply(color) = choice {
            let change =
                if fill { object_format::Change::Fill(Some(color)) } else { object_format::Change::Line(color) };
            actions.push(Action::FormatObject(captured.request(change)));
        }
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_accepts_only_bounded_opaque_ascii_rgb() {
        for (text, color) in
            [("#000000", Color::BLACK), ("FFFFFF", Color::WHITE), (" \t#1f4Db4\n", Color::rgb(31, 77, 180))]
        {
            assert_eq!(parse_html(text), Some(color));
        }
        for text in ["", "#F00", "#12345678", "##123456", "0x123456", "#12GG56", "12 456", "é1234", "１２３４５６"]
        {
            assert_eq!(parse_html(text), None, "{text}");
        }
    }

    #[test]
    fn invalid_html_cannot_reuse_valid_channels_and_rgb_recovers() {
        let mut picker = Picker::new(Color::rgb(17, 34, 51));
        picker.html = "#12GG56".into();
        picker.html_edited();
        assert_eq!(picker.color(), None);
        assert_eq!(picker.channels, ["17", "34", "51"]);
        picker.channels[1] = "128".into();
        picker.rgb_edited();
        assert_eq!(picker.color(), Some(Color::rgb(17, 128, 51)));
        assert_eq!(picker.html, "#118033");
    }

    #[test]
    fn invalid_rgb_clears_html_and_valid_html_restores_both_forms() {
        let mut picker = Picker::new(Color::RED);
        picker.channels[0] = "256".into();
        picker.rgb_edited();
        assert_eq!(picker.color(), None);
        assert_eq!(picker.html, "");
        picker.html = "#01AbEf".into();
        picker.html_edited();
        assert_eq!(picker.color(), Some(Color::rgb(1, 171, 239)));
        assert_eq!(picker.channels, ["1", "171", "239"]);
    }
}
