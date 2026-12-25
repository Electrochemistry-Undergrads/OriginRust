//! Origin's "Import Menu Customization" window (T106), opened by Filter Manager's Customize Menu...
//! and by File > Import > Add/Remove File Types...: the file types on the left, the File > Import
//! menu on the right, => <= Up Down and Reset. The selection rules were measured in Origin and are in
//! `docs/spec/import-ascii.md`, "Import Filters Manager". Argos lists the file types its own menu has.

use crate::buttons::{PushButton as _, push};
use argos_io::import_menu::{ImportItem, ImportMenu};
use eframe::egui::{self, RichText};

pub const SEPARATOR: &str = "----- Separator -----";

/// The menu's name of a file type.
pub fn name(item: ImportItem) -> &'static str {
    match item {
        ImportItem::Wizard => "Import Wizard...",
        ImportItem::Ascii => "Single ASCII...",
        ImportItem::Multiple => "Multiple ASCII...",
        ImportItem::Csv => "Comma Delimited (CSV)...",
        ImportItem::Excel => "Excel (XLS, XLSX, XLSM)...",
        ImportItem::Pdf => "PDF Tables...",
        ImportItem::Image => "Image...",
        ImportItem::Binary2d => "Binary 2D Array...",
    }
}

fn extensions(item: ImportItem) -> String {
    let list = |e: &[&str]| e.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";");
    match item {
        ImportItem::Wizard => "*.*".into(),
        ImportItem::Ascii | ImportItem::Multiple => "*.txt;*.dat;*.asc;*.tsv;*.prn;*.*".into(),
        ImportItem::Csv => "*.csv".into(),
        ImportItem::Excel => list(&argos_io::excel::EXTENSIONS),
        ImportItem::Pdf => "*.pdf".into(),
        ImportItem::Image => list(&argos_io::image_import::EXTENSIONS),
        ImportItem::Binary2d => "*.img;*.b2d;*.*".into(),
    }
}

fn tooltip(item: ImportItem) -> &'static str {
    match item {
        ImportItem::Wizard => "Open Import Wizard dialog",
        ImportItem::Ascii | ImportItem::Multiple => "Import ASCII file/files",
        ImportItem::Csv => "Import csv file",
        ImportItem::Excel => "Import Excel files",
        ImportItem::Pdf => "Import the tables of a PDF file",
        ImportItem::Image => "Import image file into a new matrix book",
        ImportItem::Binary2d => "Import a binary 2D array",
    }
}

pub enum ImportMenuOutcome {
    Open,
    Cancel,
    Ok(ImportMenu),
}

pub struct ImportMenuDialog {
    pub draft: ImportMenu,
    /// Row of the left list (an index into [`ImportItem::ALL`]).
    pub available: usize,
    /// Row of the menu list; nothing is selected when the window opens.
    pub selected: Option<usize>,
    /// Bring the selected menu row into view after a button moved it.
    reveal: bool,
    /// The "Reminder Message" box is open.
    reminder: bool,
}

impl ImportMenuDialog {
    pub fn new(menu: ImportMenu) -> Self {
        Self { draft: menu, available: 0, selected: None, reveal: false, reminder: false }
    }

    /// =>: puts the left list's file type after the selected menu row, or at the end. A type that is
    /// already in the menu is not added again.
    pub fn add(&mut self) {
        let item = ImportItem::ALL[self.available];
        if self.draft.contains(item) {
            return;
        }
        let at = self.selected.map_or(self.draft.items.len(), |i| i + 1);
        self.draft.items.insert(at, Some(item));
        self.selected = Some(at);
        self.reveal = true;
    }

    /// <=: removes the selected row; the row that takes its place is selected.
    pub fn remove(&mut self) {
        let Some(i) = self.selected else { return };
        self.draft.items.remove(i);
        self.clamp();
    }

    pub fn up(&mut self) {
        if let Some(i) = self.selected.filter(|i| *i > 0) {
            self.draft.items.swap(i, i - 1);
            self.selected = Some(i - 1);
            self.reveal = true;
        }
    }

    pub fn down(&mut self) {
        if let Some(i) = self.selected.filter(|i| i + 1 < self.draft.items.len()) {
            self.draft.items.swap(i, i + 1);
            self.selected = Some(i + 1);
            self.reveal = true;
        }
    }

    /// Reset: the factory list; the selected row number stays.
    pub fn reset(&mut self) {
        self.draft.items = ImportMenu::default().items;
        self.clamp();
    }

    fn clamp(&mut self) {
        self.selected = match self.selected {
            Some(i) if !self.draft.items.is_empty() => Some(i.min(self.draft.items.len() - 1)),
            _ => None,
        };
        self.reveal = true;
    }

    pub fn show(&mut self, ctx: &egui::Context) -> ImportMenuOutcome {
        self.show_reminder(ctx);
        let blocked = self.reminder;
        let mut open = true;
        let (mut ok, mut cancel) = (false, false);
        egui::Window::new("Import Menu Customization")
            .id(egui::Id::new("import_menu_customization"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                if blocked {
                    ui.disable();
                }
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        egui::ComboBox::from_id_salt("import_menu_kind").selected_text("File Types").show_ui(
                            ui,
                            |ui| {
                                let _ = ui.selectable_label(true, "File Types");
                                for other in ["User Themes", "All"] {
                                    ui.add_enabled(false, egui::Button::new(other))
                                        .on_disabled_hover_text("Argos cannot put a saved theme in the menu yet.");
                                }
                            },
                        );
                        self.available_list(ui);
                    });
                    ui.vertical(|ui| {
                        ui.add_space(90.0);
                        if arrow(ui, "➡", "Add Menu", true) {
                            self.add();
                        }
                        if arrow(ui, "⬅", "Remove Menu", self.selected.is_some()) {
                            self.remove();
                        }
                    });
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("File:Import:menu");
                            ui.add_space(120.0);
                            if ui.push_button("Reset").clicked() {
                                self.reset();
                            }
                            if arrow(ui, "⬆", "Move Up", self.selected.is_some_and(|i| i > 0)) {
                                self.up();
                            }
                            let below = self.selected.is_some_and(|i| i + 1 < self.draft.items.len());
                            if arrow(ui, "⬇", "Move Down", below) {
                                self.down();
                            }
                        });
                        self.menu_list(ui);
                        let show = ui.checkbox(&mut self.draft.add_remove, "Show \"Add/Remove File Types...\" menu");
                        if show.changed() && !self.draft.add_remove && !self.draft.hide_reminder {
                            self.reminder = true;
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ok = ui.push_button("OK").clicked();
                    cancel = ui.push_button("Cancel").clicked();
                });
                if !blocked && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                    cancel = true;
                }
            });
        if ok {
            ImportMenuOutcome::Ok(self.draft.clone())
        } else if cancel || !open {
            ImportMenuOutcome::Cancel
        } else {
            ImportMenuOutcome::Open
        }
    }

    /// Shown when the "Add/Remove File Types..." item is turned off.
    fn show_reminder(&mut self, ctx: &egui::Context) {
        if !self.reminder {
            return;
        }
        let mut close = false;
        egui::Window::new("Reminder Message")
            .id(egui::Id::new("import_menu_reminder"))
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.label("You can open the dialog from \"Tools:Import Filter Manager\" menu item.");
                ui.checkbox(&mut self.draft.hide_reminder, "Do not show this message in the future");
                close = ui.push_button("OK").clicked();
                for key in [egui::Key::Enter, egui::Key::Escape] {
                    close |= ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
                }
            });
        self.reminder = !close;
    }

    fn available_list(&mut self, ui: &mut egui::Ui) {
        list(ui, "import_menu_available", ["Name", "Extension"], |ui| {
            for (row, item) in ImportItem::ALL.into_iter().enumerate() {
                // What the menu already has is grey, but can still be selected.
                let shade = |text: String| {
                    if self.draft.contains(item) { RichText::new(text).weak() } else { RichText::new(text) }
                };
                let on = self.available == row;
                if select(ui, on, shade(name(item).into()), format!("File type {}", name(item))).clicked() {
                    self.available = row;
                }
                ui.label(shade(extensions(item)));
                ui.end_row();
            }
        });
    }

    fn menu_list(&mut self, ui: &mut egui::Ui) {
        let reveal = std::mem::take(&mut self.reveal);
        let mut pick = None;
        list(ui, "import_menu_items", ["Name", "Tooltips"], |ui| {
            for (row, item) in self.draft.items.iter().enumerate() {
                let text = item.map_or(SEPARATOR, name);
                let on = self.selected == Some(row);
                let response = select(ui, on, RichText::new(text), format!("Menu row {}: {text}", row + 1));
                if response.clicked() {
                    pick = Some(row);
                }
                if on && reveal {
                    response.scroll_to_me(None);
                }
                ui.label(item.map_or("", tooltip));
                ui.end_row();
            }
        });
        if pick.is_some() {
            self.selected = pick;
        }
    }
}

fn list(ui: &mut egui::Ui, id: &str, heads: [&str; 2], rows: impl FnOnce(&mut egui::Ui)) {
    ui.group(|ui| {
        ui.set_min_width(330.0);
        egui::ScrollArea::vertical().id_salt(id).min_scrolled_height(220.0).max_height(220.0).show(ui, |ui| {
            egui::Grid::new(id).striped(true).num_columns(2).show(ui, |ui| {
                for head in heads {
                    ui.label(RichText::new(head).strong());
                }
                ui.end_row();
                rows(ui);
            });
        });
    });
}

fn select(ui: &mut egui::Ui, on: bool, text: RichText, label: String) -> egui::Response {
    let response = ui.selectable_label(on, text);
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, label.clone()));
    response
}

fn arrow(ui: &mut egui::Ui, glyph: &str, label: &str, enabled: bool) -> bool {
    let response = ui.add_enabled(enabled, push(egui::Button::new(glyph))).on_hover_text(label);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ImportItem::{Ascii, Excel, Image, Wizard};

    fn row(item: ImportItem) -> usize {
        ImportItem::ALL.iter().position(|i| *i == item).unwrap()
    }

    #[test]
    fn a_type_goes_after_the_selected_row_or_to_the_end() {
        let mut d = ImportMenuDialog::new(ImportMenu {
            items: vec![Some(Wizard), None, Some(Ascii)],
            add_remove: true,
            ..Default::default()
        });
        d.available = row(Image);
        d.add();
        assert_eq!(d.draft.items, [Some(Wizard), None, Some(Ascii), Some(Image)]);
        assert_eq!(d.selected, Some(3));
        d.selected = Some(0);
        d.available = row(Excel);
        d.add();
        assert_eq!(d.draft.items[..2], [Some(Wizard), Some(Excel)]);
        assert_eq!(d.selected, Some(1));
        d.add();
        assert_eq!(d.draft.items.len(), 5, "a type in the menu is not added twice");
    }

    #[test]
    fn remove_and_reset_keep_the_row_number_and_moves_stop_at_the_ends() {
        let mut d = ImportMenuDialog::new(ImportMenu {
            items: vec![Some(Wizard), None, Some(Ascii)],
            add_remove: true,
            ..Default::default()
        });
        d.remove();
        d.up();
        assert_eq!(d.draft.items.len(), 3, "nothing is selected at first");
        d.selected = Some(1);
        d.remove();
        assert_eq!((d.draft.items.clone(), d.selected), (vec![Some(Wizard), Some(Ascii)], Some(1)));
        d.down();
        assert_eq!(d.selected, Some(1));
        d.up();
        assert_eq!((d.draft.items.clone(), d.selected), (vec![Some(Ascii), Some(Wizard)], Some(0)));
        d.up();
        assert_eq!(d.selected, Some(0));
        d.selected = Some(1);
        d.remove();
        assert_eq!(d.selected, Some(0), "the last row was removed");
        d.reset();
        assert_eq!((d.draft.items.clone(), d.selected), (ImportMenu::default().items, Some(0)));
    }
}
