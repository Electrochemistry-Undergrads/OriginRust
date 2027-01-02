//! Worksheet > Append Worksheet (T846). Left: every sheet of the project. Right: the sheets to append, in
//! order, which start as the sheets of the workbook the window was opened from. OK makes the new sheet
//! (`Project::append_sheets`, one undo step) and shows it; a refusal of the core is shown in red and the
//! window stays open. Options that do not apply to the chosen layout are grey.

use super::frame::{DialogButton, button_row};
use crate::buttons::PushButton;
use argos_core::append_sheets::{AppendBy, AppendIdentifier, AppendSpec, parse_index};
use argos_core::{Document, Project, WindowId};
use eframe::egui;

const RED: egui::Color32 = egui::Color32::from_rgb(170, 30, 30);

/// One sheet of the right list. The name is kept with the position: each frame the window finds the sheet
/// again by its name (a sheet moved), or by its position when only the name changed, or drops it.
#[derive(Clone, Debug)]
struct Entry {
    book: WindowId,
    sheet: usize,
    name: String,
}

pub struct AppendSheetsDialog {
    /// The workbook the window was opened from.
    pub book: WindowId,
    /// The sheets to append, in order: the right list.
    chosen: Vec<Entry>,
    /// The sheet count of each workbook when the window last looked (tells a rename from a deletion).
    counts: Vec<(WindowId, usize)>,
    /// The sheet picked in the left list, and the position picked in the right list.
    left_pick: Option<Entry>,
    right_pick: Option<usize>,
    by: AppendBy,
    end_of_column: bool,
    match_names: bool,
    common_only: bool,
    identifier: AppendIdentifier,
    /// The start:increment text; read only for the Index identifier (tests set it directly).
    pub(crate) index: String,
    identifier_first: bool,
    /// The core's refusal of the last OK; kept until the next OK.
    refusal: Option<String>,
}

pub enum AppendOutcome {
    Open,
    Closed,
    /// The new sheet (in `book`, the workbook of the first sheet of the list) and the notes it gave.
    Done {
        book: WindowId,
        sheet: usize,
        notes: Vec<String>,
    },
}

/// The identifier choices, in the order of Origin's list.
const IDENTIFIERS: [(AppendIdentifier, &str); 6] = [
    (AppendIdentifier::None, "None"),
    (AppendIdentifier::Range, "Range"),
    (AppendIdentifier::Book, "Book Name"),
    (AppendIdentifier::Sheet, "Sheet Name"),
    (AppendIdentifier::Index, "Index"),
    (AppendIdentifier::Label, "Sheet Label"),
];

fn counts_of(project: &Project) -> Vec<(WindowId, usize)> {
    project.workbooks().map(|b| (b.id, b.sheets.len())).collect()
}

fn entry(project: &Project, (book, sheet): (WindowId, usize)) -> Option<Entry> {
    let name = project.workbook(book)?.sheets.get(sheet)?.name.clone();
    Some(Entry { book, sheet, name })
}

fn sheet_text(project: &Project, (book, sheet): (WindowId, usize)) -> String {
    match project.workbook(book).and_then(|b| b.sheets.get(sheet).map(|s| (b, s))) {
        Some((b, s)) => format!("{}: {}", b.name, s.name),
        None => String::new(),
    }
}

impl AppendSheetsDialog {
    /// Opens with every sheet of `book`, in order, as the sheets to append.
    pub fn new(doc: &Document, book: WindowId) -> Option<Self> {
        let project = doc.project();
        let b = project.workbook(book)?;
        let chosen = b.sheets.iter().enumerate().map(|(i, s)| Entry { book, sheet: i, name: s.name.clone() }).collect();
        Some(AppendSheetsDialog {
            book,
            chosen,
            counts: counts_of(project),
            left_pick: None,
            right_pick: None,
            by: AppendBy::Column,
            end_of_column: false,
            match_names: false,
            common_only: false,
            identifier: AppendIdentifier::Sheet,
            index: "1:1".into(),
            identifier_first: false,
            refusal: None,
        })
    }

    /// Keeps both lists in step with the project: a sheet that moved is followed by its name, a renamed
    /// one by its position; one that is gone is dropped. A sheet dropped from the right list clears both picks.
    fn follow(&mut self, project: &Project) {
        let before = |book: WindowId| self.counts.iter().find(|(b, _)| *b == book).map(|c| c.1);
        let found = |e: Entry| -> Option<Entry> {
            let b = project.workbook(e.book)?;
            let at_position = b.sheets.get(e.sheet);
            if at_position.is_some_and(|s| s.name == e.name) {
                return Some(e);
            }
            if let Some(i) = b.sheets.iter().position(|s| s.name == e.name) {
                return Some(Entry { sheet: i, ..e });
            }
            let renamed = at_position.filter(|_| before(e.book) == Some(b.sheets.len()))?;
            Some(Entry { name: renamed.name.clone(), ..e })
        };
        let count = self.chosen.len();
        let kept: Vec<Entry> = std::mem::take(&mut self.chosen).into_iter().filter_map(&found).collect();
        let left = self.left_pick.take().and_then(found);
        self.left_pick = left.filter(|_| kept.len() == count);
        if kept.len() < count {
            self.right_pick = None;
        }
        self.chosen = kept;
        self.counts = counts_of(project);
    }

    /// Sets By Row, as a click on Row does (the show item for a picture uses it).
    pub fn choose_row(&mut self) {
        self.by = AppendBy::Row;
    }

    /// The message for a bad index, when the identifier is Index; none otherwise.
    fn index_problem(&self) -> Option<String> {
        if self.identifier != AppendIdentifier::Index {
            return None;
        }
        parse_index(&self.index).err().map(|e| e.to_string())
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> AppendOutcome {
        self.follow(doc.project());
        // Owned texts first: the lists are drawn from them, and the project is changed below.
        let (all, chosen_text, hidden) = {
            let project = doc.project();
            let all: Vec<((WindowId, usize), String)> = project
                .workbooks()
                .flat_map(|b| {
                    b.sheets.iter().enumerate().map(move |(i, _)| ((b.id, i), sheet_text(project, (b.id, i))))
                })
                .collect();
            let chosen_text: Vec<String> = self.chosen.iter().map(|c| sheet_text(project, (c.book, c.sheet))).collect();
            // A row a filter hides is one that is switched on and failed its condition.
            let hidden = self.chosen.iter().any(|c| {
                project.workbook(c.book).and_then(|w| w.sheets.get(c.sheet)).is_some_and(|s| {
                    s.filter.as_ref().is_some_and(|f| f.enabled && f.keep.iter().take(s.row_count()).any(|k| !k))
                })
            });
            (all, chosen_text, hidden)
        };
        let by_row = self.by == AppendBy::Row;
        let mut open = true;
        let mut pressed = None;
        egui::Window::new("Append Worksheet")
            .id(egui::Id::new("append_sheets_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.label("Sheets in the project");
                        egui::ScrollArea::vertical().id_salt("append_all").max_height(170.0).show(ui, |ui| {
                            for (key, text) in &all {
                                let picked = self.left_pick.as_ref().is_some_and(|e| (e.book, e.sheet) == *key);
                                if ui.selectable_label(picked, text).clicked() {
                                    self.left_pick = entry(doc.project(), *key);
                                }
                            }
                        });
                    });
                    ui.vertical(|ui| {
                        ui.add_space(24.0);
                        let can_add = self.left_pick.is_some();
                        if ui.add_enabled_ui(can_add, |ui| ui.push_button("Add")).inner.clicked()
                            && let Some(picked) = self.left_pick.clone()
                        {
                            self.chosen.push(picked);
                            self.right_pick = Some(self.chosen.len() - 1);
                        }
                        let can_remove = self.right_pick.is_some();
                        if ui.add_enabled_ui(can_remove, |ui| ui.push_button("Remove")).inner.clicked()
                            && let Some(at) = self.right_pick
                        {
                            self.chosen.remove(at);
                            self.right_pick = None;
                        }
                        let can_up = self.right_pick.is_some_and(|at| at > 0);
                        if ui.add_enabled_ui(can_up, |ui| ui.push_button("Move Up")).inner.clicked()
                            && let Some(at) = self.right_pick
                        {
                            self.chosen.swap(at, at - 1);
                            self.right_pick = Some(at - 1);
                        }
                        let can_down = self.right_pick.is_some_and(|at| at + 1 < self.chosen.len());
                        if ui.add_enabled_ui(can_down, |ui| ui.push_button("Move Down")).inner.clicked()
                            && let Some(at) = self.right_pick
                        {
                            self.chosen.swap(at, at + 1);
                            self.right_pick = Some(at + 1);
                        }
                    });
                    ui.vertical(|ui| {
                        ui.label("Append in this order");
                        egui::ScrollArea::vertical().id_salt("append_chosen").max_height(170.0).show(ui, |ui| {
                            for (at, text) in chosen_text.iter().enumerate() {
                                let picked = self.right_pick == Some(at);
                                if ui.selectable_label(picked, format!("{}. {}", at + 1, text)).clicked() {
                                    self.right_pick = Some(at);
                                }
                            }
                        });
                    });
                });
                ui.add_space(6.0);
                egui::Grid::new("append_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Append by");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.by, AppendBy::Column, "Column");
                        ui.radio_value(&mut self.by, AppendBy::Row, "Row");
                    });
                    ui.end_row();
                    ui.label("");
                    ui.add_enabled(by_row, egui::Checkbox::new(&mut self.match_names, "Match columns by name"));
                    ui.end_row();
                    let no_eoc = !self.end_of_column;
                    ui.label("");
                    ui.add_enabled(no_eoc, egui::Checkbox::new(&mut self.common_only, "Common columns only"));
                    ui.end_row();
                    ui.label("Identifier");
                    ui.add_enabled_ui(no_eoc, |ui| {
                        let shown = IDENTIFIERS.iter().find(|(id, _)| *id == self.identifier).map_or("", |(_, t)| t);
                        egui::ComboBox::from_id_salt("append_identifier").selected_text(shown).show_ui(ui, |ui| {
                            for (id, text) in IDENTIFIERS {
                                ui.selectable_value(&mut self.identifier, id, text);
                            }
                        });
                    });
                    ui.end_row();
                    ui.label("Index (start:increment)");
                    ui.add_enabled(
                        self.identifier == AppendIdentifier::Index && no_eoc,
                        egui::TextEdit::singleline(&mut self.index).desired_width(90.0),
                    );
                    ui.end_row();
                    ui.label("");
                    let first_ok = by_row && no_eoc && self.identifier != AppendIdentifier::None;
                    ui.add_enabled(first_ok, egui::Checkbox::new(&mut self.identifier_first, "Identifier before data"));
                    ui.end_row();
                    // Last, under the other boxes. Switching it on takes the options that exclude it off.
                    let eoc = ui
                        .add_enabled(by_row, egui::Checkbox::new(&mut self.end_of_column, "End of each column"))
                        .changed();
                    ui.end_row();
                    if eoc && self.end_of_column {
                        self.identifier = AppendIdentifier::None;
                        self.common_only = false;
                        self.identifier_first = false;
                    }
                });
                if self.by == AppendBy::Column {
                    self.end_of_column = false;
                    self.identifier_first = false;
                }
                ui.weak("The result goes to a new sheet of the first sheet's workbook; the sources stay as they are.");
                if hidden {
                    ui.weak("Rows hidden by a filter are taken too.");
                }
                // The index is read only for the Index identifier: other identifiers ignore the text.
                let index_problem = self.index_problem();
                if let Some(p) = index_problem.or_else(|| self.refusal.clone()) {
                    ui.colored_label(RED, p);
                }
                ui.add_space(6.0);
                pressed = button_row(ui, false);
            });
        match pressed {
            Some(DialogButton::Ok) => {
                self.refusal = None;
                if self.index_problem().is_some() {
                    return AppendOutcome::Open;
                }
                let index = match self.identifier {
                    AppendIdentifier::Index => parse_index(&self.index).unwrap_or((1.0, 1.0)),
                    _ => (1.0, 1.0),
                };
                let spec = AppendSpec {
                    sheets: self.chosen.iter().map(|c| (c.book, c.sheet)).collect(),
                    by: self.by,
                    end_of_column: self.end_of_column,
                    // By column the columns are never merged by name (Common columns only still goes by name).
                    match_names: self.match_names && self.by == AppendBy::Row,
                    common_only: self.common_only,
                    identifier: self.identifier,
                    index,
                    identifier_first: self.identifier_first,
                };
                // The result goes into the workbook of the first sheet; with no sheet the core refuses.
                let first = self.chosen.first().map_or(self.book, |c| c.book);
                match doc.edit("Append Worksheet", |p| p.append_sheets(&spec)) {
                    Ok((sheet, notes)) => return AppendOutcome::Done { book: first, sheet, notes },
                    Err(e) => self.refusal = Some(e.to_string()),
                }
            }
            Some(DialogButton::Cancel) => return AppendOutcome::Closed,
            _ => {}
        }
        if open { AppendOutcome::Open } else { AppendOutcome::Closed }
    }
}
