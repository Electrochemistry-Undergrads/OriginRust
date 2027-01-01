//! Format Cells: the window that sets the look of the selected data cells, or of a selected label
//! cell (T59). The text controls and Display/Digits follow Origin's window; Bold, Italic,
//! Underline, Horizontal, Strikeout, Vertical (Top or Middle, data cells only) and Clear Formats are Argos's own, as
//! imported Excel cells carry them. See docs/spec/gui-look.md (T59, T826).
//!
//! The window starts from the look of the first selected cell and applies only what the user
//! changed, so a mixed selection keeps what it had. OK and Apply are one undo step each; Cancel
//! and the close box change nothing. "Clear Formats" removes the formats of the selection.

pub(super) mod custom;
mod data_controls;

use super::frame::{DialogButton, ok_cancel_apply};
use super::graph_props::color_button;
use crate::buttons::PushButton as _;
use argos_core::cellformat::{
    CellFormat, Ellipsis, FormatTarget, HAlign, MAX_CELL_PT, MIN_CELL_PT, ResolvedStyle, VAlign,
};
use argos_core::color::Color;
use argos_core::format::NumberFormat;
use argos_core::{Document, WindowId};
use eframe::egui;

/// The font names offered when no installed font list is available (and the first ones of it).
const COMMON_FONTS: [&str; 8] =
    ["Arial", "Times New Roman", "Courier New", "Verdana", "Calibri", "Consolas", "Segoe UI", "Tahoma"];

/// What the controls hold. `None` colours are "automatic" (the sheet's own colours).
#[derive(Clone, Debug, PartialEq)]
struct Edit {
    /// Empty is the default font.
    font: String,
    /// 0 is the default size.
    size: f32,
    bold: bool,
    italic: bool,
    underline: bool,
    strikeout: bool,
    text: Option<Color>,
    fill: Option<Color>,
    align: HAlign,
    /// Vertical: the top of the cell (`false` is the middle, which is what an unset cell has).
    top: bool,
    rich_text: bool,
    float: bool,
    read_only: bool,
    ellipsis: Ellipsis,
    /// `None` is the column's number format.
    number: Option<NumberFormat>,
}

impl Edit {
    fn of(style: &ResolvedStyle<'_>) -> Edit {
        Edit {
            font: style.font.unwrap_or_default().to_string(),
            size: style.size_pt.unwrap_or(0.0),
            bold: style.bold,
            italic: style.italic,
            underline: style.underline,
            strikeout: style.strikeout,
            text: style.text_color,
            fill: style.fill,
            align: style.h_align.unwrap_or(HAlign::Auto),
            top: style.v_align == Some(VAlign::Top),
            rich_text: style.rich_text,
            float: style.float,
            read_only: style.read_only,
            ellipsis: style.ellipsis,
            number: style.number,
        }
    }

    /// The properties that differ from `from`, as a format to apply.
    fn changes_from(&self, from: &Edit) -> CellFormat {
        CellFormat {
            bold: (self.bold != from.bold).then_some(self.bold),
            italic: (self.italic != from.italic).then_some(self.italic),
            underline: (self.underline != from.underline).then_some(self.underline),
            font: (self.font != from.font).then(|| self.font.clone()),
            size_pt: (self.size != from.size).then_some(self.size),
            text_color: (self.text != from.text).then(|| self.text.unwrap_or(Color::TRANSPARENT)),
            fill: (self.fill != from.fill).then(|| self.fill.unwrap_or(Color::TRANSPARENT)),
            h_align: (self.align != from.align).then_some(self.align),
            rich_text: (self.rich_text != from.rich_text).then_some(self.rich_text),
            float: (self.float != from.float).then_some(self.float),
            wrap: None,
            read_only: (self.read_only != from.read_only).then_some(self.read_only),
            ellipsis: (self.ellipsis != from.ellipsis).then_some(self.ellipsis),
            number: self.number.filter(|_| self.number != from.number),
            strikeout: (self.strikeout != from.strikeout).then_some(self.strikeout),
            // Middle is what an unset cell looks like, so it also undoes Top.
            v_align: (self.top != from.top).then_some(if self.top { VAlign::Top } else { VAlign::Middle }),
        }
    }
}

pub struct CellFormatDialog {
    pub book: WindowId,
    sheet: usize,
    target: FormatTarget,
    generation: u64,
    revision: u64,
    shown: Edit,
    /// What the sheet had when the window opened or Apply was last pressed.
    base: Edit,
    fonts: Vec<String>,
    number_picked: data_controls::Picked,
    text_custom: Option<custom::Picker>,
    fill_custom: Option<custom::Picker>,
}

/// The installed font families, sorted, or a short list when none can be read.
fn installed_fonts() -> Vec<String> {
    let db = argos_plot::SystemFonts::shared().database();
    let mut names: Vec<String> = db.faces().filter_map(|f| f.families.first().map(|(n, _)| n.clone())).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    if names.is_empty() {
        names = COMMON_FONTS.iter().map(|s| s.to_string()).collect();
    }
    names
}

impl CellFormatDialog {
    /// The window for `target`, starting from the look of the first cell of it.
    pub fn new(doc: &Document, book: WindowId, target: FormatTarget) -> Option<Self> {
        let b = doc.project().workbook(book)?;
        let sheet = b.active_sheet.min(b.sheets.len().checked_sub(1)?);
        let ws = &b.sheets[sheet];
        let first = *target.columns().first()?;
        let ix = ws.format_index();
        let style = match &target {
            FormatTarget::Cells { rows, .. } => ix.resolve(ws, first, rows.map_or(0, |r| r.0)),
            FormatTarget::LabelRows { rows, .. } => ix.resolve_label(ws, first, rows.first()?),
        };
        let shown = Edit::of(&style);
        Some(CellFormatDialog {
            book,
            sheet,
            target,
            generation: doc.generation(),
            revision: doc.revision(),
            base: shown.clone(),
            shown,
            fonts: installed_fonts(),
            number_picked: None,
            text_custom: None,
            fill_custom: None,
        })
    }

    fn apply(&mut self, doc: &mut Document, ctx: &egui::Context) {
        let change = self.shown.changes_from(&self.base);
        if change.is_empty() {
            return;
        }
        let (book, sheet, target) = (self.book, self.sheet, self.target.clone());
        doc.apply("Format cells", |p| {
            if let Some(s) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet)) {
                crate::worksheet_format::apply_cell_format(s, target, change, ctx);
            }
        });
        self.base = self.shown.clone();
        self.revision = doc.revision();
    }

    fn clear(&self, doc: &mut Document) {
        let (book, sheet, target) = (self.book, self.sheet, self.target.clone());
        let has =
            doc.project().workbook(book).and_then(|b| b.sheets.get(sheet)).is_some_and(|s| !s.cell_formats.is_empty());
        if has {
            doc.apply("Clear formats", |p| {
                if let Some(s) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet)) {
                    s.clear_cell_formats(&target);
                }
            });
        }
    }

    /// Draws the window; false when it closed.
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> bool {
        if self.generation != doc.generation()
            || self.revision != doc.revision()
            || doc.project().workbook(self.book).and_then(|b| b.sheets.get(self.sheet)).is_none()
        {
            return false;
        }
        let mut open = true;
        let mut pressed = None;
        let mut clear = false;
        // Label cells have no numeric format and none of the data-only controls; whole columns
        // keep their numeric format in Column Properties, as in Origin.
        let data = matches!(self.target, FormatTarget::Cells { .. });
        let numbers = matches!(self.target, FormatTarget::Cells { rows: Some(_), .. });
        egui::Window::new("Format Cells")
            .id(egui::Id::new("cell_format"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("cell_format_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    if numbers {
                        ui.label("");
                        ui.label(
                            "\"Format\" Option will take effect only when column format is numeric or text&numeric.",
                        );
                        ui.end_row();
                    }
                    data_controls::text_controls(
                        ui,
                        data,
                        &mut self.shown.rich_text,
                        &mut self.shown.float,
                        &mut self.shown.read_only,
                        &mut self.shown.ellipsis,
                    );
                    if numbers {
                        data_controls::number_controls(ui, &mut self.shown.number, &mut self.number_picked);
                    }
                    ui.label("Font");
                    let shown = if self.shown.font.is_empty() { "Default" } else { self.shown.font.as_str() };
                    egui::ComboBox::from_id_salt("cell_format_font").selected_text(shown).width(180.0).show_ui(
                        ui,
                        |ui| {
                            ui.selectable_value(&mut self.shown.font, String::new(), "Default");
                            for name in &self.fonts {
                                ui.selectable_value(&mut self.shown.font, name.clone(), name);
                            }
                        },
                    );
                    ui.end_row();
                    ui.label("Size");
                    ui.add(
                        egui::DragValue::new(&mut self.shown.size)
                            .range(0.0..=f64::from(MAX_CELL_PT))
                            .speed(0.25)
                            .custom_formatter(|v, _| if v < 0.05 { "Default".into() } else { format!("{v:.1} pt") })
                            // A size out of range is not taken: the field keeps what it had.
                            .custom_parser(|s| {
                                let t = s.trim();
                                if t.eq_ignore_ascii_case("default") {
                                    Some(0.0)
                                } else {
                                    t.trim_end_matches("pt")
                                        .trim()
                                        .parse::<f64>()
                                        .ok()
                                        .filter(|v| (f64::from(MIN_CELL_PT)..=f64::from(MAX_CELL_PT)).contains(v))
                                }
                            }),
                    );
                    ui.end_row();
                    ui.label("Style");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.shown.bold, "Bold");
                        ui.checkbox(&mut self.shown.italic, "Italic");
                        ui.checkbox(&mut self.shown.underline, "Underline");
                        ui.checkbox(&mut self.shown.strikeout, "Strikeout");
                    });
                    ui.end_row();
                    ui.label("Text Color");
                    custom::optional_color(
                        ui,
                        &mut self.shown.text,
                        &mut self.text_custom,
                        "Use color",
                        Color::BLACK,
                        "Cell text color",
                    );
                    ui.end_row();
                    ui.label("Fill Color");
                    custom::optional_color(
                        ui,
                        &mut self.shown.fill,
                        &mut self.fill_custom,
                        "Use fill",
                        Color::rgb(255, 255, 153),
                        "Cell fill color",
                    );
                    ui.end_row();
                    ui.label("Horizontal");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.shown.align, HAlign::Auto, "Default");
                        ui.radio_value(&mut self.shown.align, HAlign::Left, "Left");
                        ui.radio_value(&mut self.shown.align, HAlign::Center, "Center");
                        ui.radio_value(&mut self.shown.align, HAlign::Right, "Right");
                    });
                    ui.end_row();
                    if data {
                        ui.label("Vertical");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut self.shown.top, true, "Top");
                            ui.radio_value(&mut self.shown.top, false, "Middle");
                        });
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    clear = ui.push_button("Clear Formats").clicked();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        pressed = ok_cancel_apply(ui, self.shown != self.base);
                    });
                });
            });
        if clear {
            self.clear(doc);
            return false;
        }
        match pressed {
            Some(DialogButton::Ok) => {
                self.apply(doc, ctx);
                false
            }
            Some(DialogButton::Apply) => {
                self.apply(doc, ctx);
                open
            }
            Some(DialogButton::Cancel) => false,
            None => open,
        }
    }
}

/// A checkbox that switches a colour on (with the colour button) or off (automatic).
pub(super) fn optional_color(ui: &mut egui::Ui, value: &mut Option<Color>, label: &str, default: Color, prefix: &str) {
    ui.horizontal(|ui| {
        let mut on = value.is_some();
        if ui.checkbox(&mut on, label).changed() {
            *value = on.then_some(default);
        }
        if let Some(c) = value {
            color_button(ui, c);
        }
        if let Some(color) = crate::custom_colors::menu(ui, prefix) {
            *value = Some(color);
        }
        crate::custom_colors::add_button(ui, *value, prefix);
    });
}
