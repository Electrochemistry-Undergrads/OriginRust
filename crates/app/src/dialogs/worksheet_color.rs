//! An opaque RGB/HTML/HSL chooser for a captured worksheet Format-toolbar target.

use crate::buttons::{PushButton as _, push};
use crate::custom_colors::hsl;
mod html;

use crate::text_format::{Change, Request, Snapshot};
use argos_core::Color;
use eframe::egui;

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Text,
    Fill,
}

#[derive(Clone, Debug)]
pub struct WorksheetColorDialog {
    snapshot: Snapshot,
    kind: Kind,
    draft: html::Draft,
    hsl_channels: [String; 3],
    // Rounded display coordinates cannot replace an unedited exact RGB/HTML seed.
    hsl_active: bool,
    focus_first: bool,
}

impl WorksheetColorDialog {
    pub fn new(snapshot: Snapshot, kind: Kind) -> Option<Self> {
        let worksheet = snapshot.worksheet?;
        let color = match kind {
            Kind::Text => snapshot.font.color,
            Kind::Fill => worksheet.fill.unwrap_or(Color::rgb(255, 255, 255)),
        };
        Some(Self {
            snapshot,
            kind,
            draft: html::Draft::new(color),
            hsl_channels: hsl::from_rgb(color).map(|value| value.to_string()),
            hsl_active: false,
            focus_first: true,
        })
    }

    pub fn matches(&self, current: &Snapshot) -> bool {
        current.worksheet.is_some()
            && current.target == self.snapshot.target
            && current.generation == self.snapshot.generation
            && current.revision == self.snapshot.revision
    }

    fn color(&self) -> Option<Color> {
        if self.hsl_active {
            let [h, s, l] = &self.hsl_channels;
            Some(hsl::to_rgb([h.trim().parse().ok()?, s.trim().parse().ok()?, l.trim().parse().ok()?]))
        } else {
            self.draft.color()
        }
    }

    fn sync_hsl(&mut self) {
        if let Some(color) = self.draft.color() {
            self.hsl_channels = hsl::from_rgb(color).map(|value| value.to_string());
        }
    }

    fn set_color(&mut self, color: Color) {
        self.draft = html::Draft::new(color);
        self.sync_hsl();
        self.hsl_active = false;
    }

    /// A request is returned only on OK; the caller closes this dialog before dispatching it.
    pub fn show(&mut self, ctx: &egui::Context) -> (bool, Option<Request>) {
        let ids = [
            "worksheet_color_red",
            "worksheet_color_green",
            "worksheet_color_blue",
            "worksheet_color_html",
            "worksheet_color_hue",
            "worksheet_color_saturation",
            "worksheet_color_luminance",
        ]
        .map(egui::Id::new);
        let owns_keys = ctx.memory(|m| ids.iter().any(|id| m.has_focus(*id)));
        let enter = owns_keys && ctx.input(|i| i.modifiers == egui::Modifiers::NONE && i.key_pressed(egui::Key::Enter));
        let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut accept = false;
        let mut open = true;
        let title = match self.kind {
            Kind::Text => "Worksheet Text Color",
            Kind::Fill => "Worksheet Fill Color",
        };
        egui::Window::new(title)
            .id(egui::Id::new("worksheet_custom_color"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .auto_sized()
            .min_width(220.0)
            .show(ctx, |ui| {
                if let Some(color) = crate::custom_colors::menu(ui, "Worksheet color") {
                    self.set_color(color);
                }
                ui.label("RGB and HSL: 0–255");
                egui::Grid::new("worksheet_rgb_fields").num_columns(4).show(ui, |ui| {
                    for (index, label) in ["Red", "Green", "Blue"].into_iter().enumerate() {
                        ui.label(label);
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut self.draft.channels[index])
                                .id(ids[index])
                                .desired_width(70.0),
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::TextEdit,
                                true,
                                format!("Worksheet color: {label}"),
                            )
                        });
                        if self.focus_first && index == 0 {
                            response.request_focus();
                        }
                        if response.changed() {
                            let over = hsl::limit_typed(ui.ctx(), ids[index], &mut self.draft.channels[index]);
                            self.hsl_active = false;
                            self.draft.rgb_edited(index, over);
                            self.sync_hsl();
                        }
                        let label = ["Hue", "Saturation", "Luminance"][index];
                        let response = channel(ui, ids[index + 4], label, &mut self.hsl_channels[index]);
                        if response.changed() {
                            hsl::limit_typed(ui.ctx(), ids[index + 4], &mut self.hsl_channels[index]);
                            self.hsl_active = true;
                            if let Some(color) = self.color() {
                                self.draft = html::Draft::new(color);
                            }
                        }
                        ui.end_row();
                    }
                    ui.label("HTML");
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.draft.html)
                            .id(ids[3])
                            .desired_width(90.0)
                            .hint_text("#RRGGBB"),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Worksheet color: HTML")
                    });
                    if response.changed() {
                        self.hsl_active = false;
                        self.draft.html_edited();
                        self.sync_hsl();
                    }
                    ui.end_row();
                });
                let chosen = self.color();
                if let Some(color) = chosen {
                    ui.horizontal(|ui| {
                        ui.label("Preview");
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(90.0, 24.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 0.0, egui::Color32::from_rgb(color.r, color.g, color.b));
                    });
                } else {
                    ui.label(if self.hsl_active {
                        "Enter whole numbers from 0 to 255."
                    } else {
                        self.draft.error_message()
                    });
                }
                crate::custom_colors::add_button(ui, chosen, "Worksheet color");
                ui.horizontal(|ui| {
                    accept = ui.add_enabled(chosen.is_some(), push(egui::Button::new("OK"))).clicked();
                    cancel |= ui.push_button("Cancel").clicked();
                });
            });
        self.focus_first = false;
        if !open || cancel {
            return (false, None);
        }
        if (accept || enter)
            && let Some(color) = self.color()
        {
            let change = match self.kind {
                Kind::Text => Change::Color(color),
                Kind::Fill => Change::Fill(Some(color)),
            };
            return (false, Some(self.snapshot.request(change)));
        }
        (true, None)
    }
}

fn channel(ui: &mut egui::Ui, id: egui::Id, label: &str, value: &mut String) -> egui::Response {
    ui.label(label);
    let response = ui.add(egui::TextEdit::singleline(value).id(id).desired_width(70.0));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("Worksheet color: {label}"))
    });
    response
}
