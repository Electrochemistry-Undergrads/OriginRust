//! Origin's Color Scale Control (T80): the Properties window of a colour scale, with the pages, controls,
//! labels, order and defaults measured in graphing spec 27b. Controls Argos does not draw are greyed with
//! the value Origin shows. Edits stay in a draft until OK or Apply.

use crate::buttons::PushButton as _;
use argos_core::layer_scale::{
    ColorScaleSettings, LayerScaleKind, ScaleArrangement, ScaleBackground, ScaleTickStyle, ScaleTitlePosition,
};
use argos_core::{Color, Document, WindowId};
use eframe::egui::{self, DragValue};

use super::graph_props::color_button;

/// The title a new scale shows when it is switched on: Origin's substitution for the mapped column's name.
pub const AUTO_TITLE: &str = "%(?R,@LM)";

const THICKNESSES: [f64; 8] = [0.2, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0];
const TICK_LENGTHS: [f64; 5] = [3.0, 5.0, 8.0, 10.0, 15.0];
const ROTATIONS: [f64; 7] = [0.0, 45.0, 60.0, 90.0, 120.0, 180.0, 270.0];
const SIZES: [f64; 16] = [8., 9., 10., 11., 12., 14., 16., 18., 20., 22., 24., 26., 28., 36., 48., 72.];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Levels,
    Labels,
    Layout,
    Title,
    LineAndTicks,
    Right,
    Left,
}

#[derive(Clone, Debug, PartialEq)]
struct Draft {
    settings: ColorScaleSettings,
    show: bool,
    title: String,
}

impl Draft {
    /// The scale's `(title, settings)` this draft stands for.
    fn apply_to(&self) -> (Option<String>, ColorScaleSettings) {
        let title = (self.title != AUTO_TITLE).then(|| self.title.clone());
        let mut settings = self.settings.clone();
        settings.show_title = (self.show != title.is_some()).then_some(self.show);
        (title, settings)
    }
}

pub struct ColorScaleControl {
    graph: WindowId,
    layer: usize,
    scale: usize,
    revision: u64,
    page: Page,
    draft: Draft,
    applied: Draft,
    /// The layer's tick and title font sizes, shown when a size is automatic.
    label_size: f64,
    title_size: f64,
}

impl ColorScaleControl {
    pub fn edit(doc: &Document, graph: WindowId, layer: usize, scale: usize) -> Option<Self> {
        let l = doc.project().graph(graph)?.layers.get(layer)?;
        let target = l.scales.get(scale)?;
        if target.kind != LayerScaleKind::Color {
            return None;
        }
        let draft = Draft {
            settings: target.settings.clone(),
            show: target.shows_title(),
            title: target.title.clone().unwrap_or_else(|| AUTO_TITLE.to_string()),
        };
        Some(Self {
            graph,
            layer,
            scale,
            revision: doc.revision(),
            page: Page::Layout,
            applied: draft.clone(),
            draft,
            // Origin: 12 pt labels beside 18 pt tick labels.
            label_size: l.y_axis.tick_font.size_pt * 12.0 / 18.0,
            title_size: l.y_axis.title_font.size_pt,
        })
    }

    fn commit(&mut self, doc: &mut Document) {
        if self.draft == self.applied {
            return;
        }
        let (title, settings) = self.draft.apply_to();
        let (graph, layer, scale) = (self.graph, self.layer, self.scale);
        doc.apply("Color scale properties", |p| {
            if let Some(s) =
                p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)).and_then(|l| l.scales.get_mut(scale))
            {
                s.title = title;
                s.settings = settings;
            }
        });
        self.applied = self.draft.clone();
        self.revision = doc.revision();
    }

    /// Closes when the document changes under it: indices must never address a replacement scale or layer.
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> bool {
        if doc.revision() != self.revision || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return false;
        }
        let mut open = true;
        let (mut ok, mut cancel, mut apply) = (false, false, false);
        let changed = self.draft != self.applied;
        egui::Window::new(format!("Color Scale Control - Layer {}", self.layer + 1))
            .id(egui::Id::new("color_scale_control"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(130.0);
                        self.pages(ui);
                    });
                    ui.add_space(12.0);
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(400.0);
                            ui.set_min_height(420.0);
                            match self.page {
                                Page::Levels => self.levels(ui),
                                Page::Labels => self.labels(ui),
                                Page::Layout => self.layout(ui),
                                Page::Title => self.title_page(ui),
                                Page::LineAndTicks => self.line_and_ticks(ui),
                                Page::Right => self.side(ui, true),
                                Page::Left => self.side(ui, false),
                            }
                        });
                    });
                });
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    apply = ui.add_enabled_ui(changed, |ui| ui.push_button("Apply")).inner.clicked();
                    cancel = ui.push_button("Cancel").clicked();
                    ok = ui.push_button("OK").clicked();
                });
            });
        if ok || apply {
            self.commit(doc);
        }
        open && !ok && !cancel
    }

    fn pages(&mut self, ui: &mut egui::Ui) {
        for (page, label) in [
            (Page::Levels, "Levels"),
            (Page::Labels, "Labels"),
            (Page::Layout, "Layout"),
            (Page::Title, "Title"),
            (Page::LineAndTicks, "Line and Ticks"),
        ] {
            ui.selectable_value(&mut self.page, page, label);
        }
        ui.indent("color_scale_sides", |ui| {
            ui.selectable_value(&mut self.page, Page::Right, "Right");
            let left = self.draft.settings.ticks_left && !self.draft.settings.separated;
            ui.add_enabled_ui(left, |ui| ui.selectable_value(&mut self.page, Page::Left, "Left"));
        });
    }

    fn levels(&mut self, ui: &mut egui::Ui) {
        rows(ui, "cs_levels", |ui| {
            ui.label("");
            ui.checkbox(&mut self.draft.settings.hide_head_tail, "Hide Head and Tail Levels");
            ui.end_row();
            greyed(ui, "Show on", "Partial Total Levels");
            greyed(ui, "One Major Tick Per Levels", "1");
        });
        ui.colored_label(
            egui::Color32::from_rgb(0, 0, 200),
            "Levels based on Level column of Plot Details Colormap tab.",
        );
        ui.strong("Minor Ticks");
        rows(ui, "cs_minor", |ui| {
            greyed(ui, "Type", "By Counts");
            greyed(ui, "Count", "0");
        });
    }

    fn labels(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.draft.settings;
        let form = if s.separated { "Range" } else { "Value" };
        rows(ui, "cs_label_form", |ui| greyed(ui, "Label Form", form));
        ui.strong("Display");
        rows(ui, "cs_display", |ui| {
            greyed_check(ui, "Auto", true);
            greyed(ui, "Type", "Numeric");
            greyed(ui, "Display", "Custom");
            ui.label("Custom Format");
            let mut format = s.label_format.clone().unwrap_or_else(|| "*4".to_string());
            if ui.text_edit_singleline(&mut format).changed() {
                s.label_format = (format != "*4").then_some(format);
            }
            ui.end_row();
            greyed(ui, "Divide by Factor", "");
            ui.label("Prefix");
            ui.text_edit_singleline(&mut s.label_prefix);
            ui.end_row();
            ui.label("Suffix");
            ui.text_edit_singleline(&mut s.label_suffix);
            ui.end_row();
        });
        ui.strong("Format");
        rows(ui, "cs_format", |ui| {
            ui.label("Color");
            optional_color(ui, &mut s.label_color);
            ui.end_row();
            ui.label("Rotate (deg.)");
            rotation(ui, "cs_label_rotation", &mut s.label_rotation, "0");
            ui.end_row();
            greyed_check(ui, "Wrap Text", false);
            greyed(ui, "Alignment", "Center");
        });
        ui.strong("Font");
        rows(ui, "cs_label_font", |ui| {
            greyed(ui, "Font", "Auto");
            ui.label("Size");
            font_size(ui, "cs_label_size", &mut s.label_size, self.label_size);
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut s.label_bold, "Bold");
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut s.label_italic, "Italic");
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut s.label_underline, "Underline");
            ui.end_row();
        });
    }

    fn layout(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.draft.settings;
        rows(ui, "cs_layout", |ui| {
            ui.label("Background");
            egui::ComboBox::from_id_salt("cs_background").selected_text(s.background.label()).show_ui(ui, |ui| {
                for b in ScaleBackground::ALL {
                    // Origin's marble texture is not reproduced.
                    let on = b != ScaleBackground::DarkMarble;
                    ui.add_enabled_ui(on, |ui| ui.selectable_value(&mut s.background, b, b.label()));
                }
            });
            ui.end_row();
            ui.label("Layout");
            egui::ComboBox::from_id_salt("cs_layout_style")
                .selected_text(if s.separated { "Separated" } else { "Joined" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.separated, false, "Joined");
                    ui.selectable_value(&mut s.separated, true, "Separated");
                });
            ui.end_row();
            ui.label("Arrangement");
            ui.vertical(|ui| {
                ui.radio_value(&mut s.arrangement, ScaleArrangement::Auto, "Auto");
                ui.radio_value(&mut s.arrangement, ScaleArrangement::Vertical, "Vertical");
                ui.radio_value(&mut s.arrangement, ScaleArrangement::Horizontal, "Horizontal");
            });
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut s.reverse, "Reverse Order");
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut s.labels_opposite, "Show Labels on Opposite Side");
            ui.end_row();
            greyed_check(ui, "Follow Graph's Standard Font Size Setting", true);
            if s.separated {
                ui.label("Gap between Symbols");
                ui.add(DragValue::new(&mut s.gap_percent).range(0.0..=1000.0));
                ui.end_row();
            }
        });
        ui.strong("Size and Label Offset (in % of font height)");
        rows(ui, "cs_sizes", |ui| {
            ui.label("Color Bar Thickness");
            ui.add(DragValue::new(&mut s.thickness_percent).range(10.0..=2000.0));
            ui.end_row();
            ui.label("Label Offset from Bar Edge");
            ui.add(DragValue::new(&mut s.label_offset_percent).range(-500.0..=1000.0));
            ui.end_row();
            ui.label("Label Side Offset from Center");
            ui.add(DragValue::new(&mut s.label_side_percent).range(-1000.0..=1000.0));
            ui.end_row();
        });
    }

    fn title_page(&mut self, ui: &mut egui::Ui) {
        rows(ui, "cs_title_show", |ui| {
            ui.label("");
            ui.checkbox(&mut self.draft.show, "Show");
            ui.end_row();
        });
        let on = self.draft.show;
        let title_size = self.title_size;
        ui.add_enabled_ui(on, |ui| {
            let d = &mut self.draft;
            let s = &mut d.settings;
            rows(ui, "cs_title", |ui| {
                let label = ui.label("Title");
                ui.text_edit_singleline(&mut d.title).labelled_by(label.id);
                ui.end_row();
                ui.label("Position");
                egui::ComboBox::from_id_salt("cs_title_position")
                    .selected_text(match s.title_position {
                        ScaleTitlePosition::Top => "Top",
                        ScaleTitlePosition::Bottom => "Bottom",
                        ScaleTitlePosition::Left => "Left",
                        ScaleTitlePosition::Right => "Right",
                    })
                    .show_ui(ui, |ui| {
                        for (p, n) in [
                            (ScaleTitlePosition::Top, "Top"),
                            (ScaleTitlePosition::Bottom, "Bottom"),
                            (ScaleTitlePosition::Left, "Left"),
                            (ScaleTitlePosition::Right, "Right"),
                        ] {
                            ui.selectable_value(&mut s.title_position, p, n);
                        }
                    });
                ui.end_row();
                ui.label("Rotate (deg.)");
                rotation(ui, "cs_title_rotation", &mut s.title_rotation, "<auto>");
                ui.end_row();
                ui.label("Color");
                optional_color(ui, &mut s.title_color);
                ui.end_row();
            });
            ui.strong("Font");
            rows(ui, "cs_title_font", |ui| {
                greyed(ui, "Font", "Auto");
                ui.label("Size");
                font_size(ui, "cs_title_size", &mut s.title_size, title_size);
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut s.title_bold, "Bold");
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut s.title_italic, "Italic");
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut s.title_underline, "Underline");
                ui.end_row();
            });
        });
    }

    fn line_and_ticks(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.draft.settings;
        rows(ui, "cs_lines", |ui| {
            greyed_check(ui, "Use Same Options for Right and Left", false);
            // Separated: Origin greys and unticks both boxes. The stored choices come back with Joined.
            if s.separated {
                greyed_check(ui, "Show Line and Ticks on Right", false);
                greyed_check(ui, "Show Line and Ticks on Left", false);
            } else {
                ui.label("");
                ui.checkbox(&mut s.ticks_right, "Show Line and Ticks on Right");
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut s.ticks_left, "Show Line and Ticks on Left");
                ui.end_row();
            }
            ui.label("");
            ui.checkbox(&mut s.show_border, "Show Border");
            ui.end_row();
            ui.label("Border Color");
            color_button(ui, &mut s.border_color);
            ui.end_row();
            ui.label("Border Thickness");
            number_list(ui, "cs_border_width", &mut s.border_width_pt, &THICKNESSES);
            ui.end_row();
        });
    }

    /// The Right or Left page. Argos keeps one set of line and tick settings, edited on the Right page.
    fn side(&mut self, ui: &mut egui::Ui, editable: bool) {
        let s = &mut self.draft.settings;
        ui.add_enabled_ui(editable, |ui| {
            ui.strong("Line");
            rows(ui, "cs_line", |ui| {
                ui.label("Color");
                color_button(ui, &mut s.line_color);
                ui.end_row();
                ui.label("Thickness");
                number_list(ui, "cs_line_width", &mut s.line_width_pt, &THICKNESSES);
                ui.end_row();
            });
            ui.strong("Major Ticks");
            rows(ui, "cs_major", |ui| {
                ui.label("Style");
                let name = |t| match t {
                    ScaleTickStyle::InOut => "In & Out",
                    ScaleTickStyle::In => "In",
                    ScaleTickStyle::Out => "Out",
                    ScaleTickStyle::None => "None",
                };
                egui::ComboBox::from_id_salt("cs_tick_style").selected_text(name(s.tick_style)).show_ui(ui, |ui| {
                    for t in [ScaleTickStyle::InOut, ScaleTickStyle::In, ScaleTickStyle::Out, ScaleTickStyle::None] {
                        ui.selectable_value(&mut s.tick_style, t, name(t));
                    }
                });
                ui.end_row();
                ui.label("Length");
                number_list(ui, "cs_tick_length", &mut s.tick_length, &TICK_LENGTHS);
                ui.end_row();
            });
            ui.strong("Minor Ticks");
            rows(ui, "cs_minor_ticks", |ui| {
                greyed(ui, "Style", "In");
                greyed(ui, "Length", "<auto>");
            });
        });
    }
}

fn rows(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).min_col_width(170.0).show(ui, add);
}

/// A setting Argos does not have, shown greyed with Origin's value.
fn greyed(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.add_enabled(false, egui::Label::new(label));
    ui.add_enabled_ui(false, |ui| {
        let mut text = value.to_string();
        ui.text_edit_singleline(&mut text);
    });
    ui.end_row();
}

fn greyed_check(ui: &mut egui::Ui, label: &str, ticked: bool) {
    ui.label("");
    let mut on = ticked;
    ui.add_enabled(false, egui::Checkbox::new(&mut on, label));
    ui.end_row();
}

fn optional_color(ui: &mut egui::Ui, value: &mut Option<Color>) {
    let mut c = value.unwrap_or(Color::BLACK);
    let before = c;
    color_button(ui, &mut c);
    if c != before {
        *value = (c != Color::BLACK).then_some(c);
    }
}

fn number_list(ui: &mut egui::Ui, id: &str, value: &mut f64, items: &[f64]) {
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt(id).selected_text(format!("{value}")).show_ui(ui, |ui| {
            for &v in items {
                ui.selectable_value(value, v, format!("{v}"));
            }
        });
        ui.add(DragValue::new(value).range(0.0..=100.0).speed(0.1));
    });
}

fn rotation(ui: &mut egui::Ui, id: &str, value: &mut Option<f64>, auto: &str) {
    let text = value.map_or_else(|| auto.to_string(), |v| format!("{v}"));
    egui::ComboBox::from_id_salt(id).selected_text(text).show_ui(ui, |ui| {
        ui.selectable_value(value, None, auto);
        for v in ROTATIONS {
            // For the labels `0` is the automatic entry itself.
            if auto != "0" || v != 0.0 {
                ui.selectable_value(value, Some(v), format!("{v}"));
            }
        }
    });
}

fn font_size(ui: &mut egui::Ui, id: &str, value: &mut Option<f64>, default: f64) {
    let shown = value.unwrap_or(default);
    egui::ComboBox::from_id_salt(id).selected_text(format!("{shown}")).show_ui(ui, |ui| {
        for v in SIZES {
            if ui.selectable_label(shown == v, format!("{v}")).clicked() {
                *value = Some(v);
            }
        }
    });
}
