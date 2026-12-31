//! Worksheet > Conditional Formatting > Conditional Format Manager: the conditional formats of the
//! active worksheet, top rule first (the upper rule wins where ranges overlap). A format can be
//! renamed, moved up or down, or removed. Double-click the range to type a replacement or to select it
//! on the worksheet.
//! Edit Rule opens the window that made the rule. Each change is one undo step.

mod drag;
mod range;

use super::cond_format::{date_format, range_text, rule_text};
use crate::buttons::{PushButton as _, push};
use argos_core::condformat::CondRange;
use argos_core::{Document, WindowId};
use eframe::egui;

/// What the window asks of the application after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManagerOutcome {
    Open,
    Closed,
    /// Open the rule window of the format at `index` of sheet `sheet`.
    EditRule {
        sheet: usize,
        index: usize,
    },
}

pub struct CondManagerDialog {
    pub book: WindowId,
    sheet: usize,
    selected: Option<usize>,
    /// The format being renamed, the name typed so far, and whether its box has had the focus.
    renaming: Option<(usize, String, bool)>,
    range_edit: Option<RangeEdit>,
}

struct RangeEdit {
    index: usize,
    revision: u64,
    text: String,
    focus: bool,
    invalid: bool,
}

impl CondManagerDialog {
    pub fn new(doc: &Document, book: WindowId) -> Option<Self> {
        let b = doc.project().workbook(book)?;
        let sheet = b.active_sheet.min(b.sheets.len().checked_sub(1)?);
        let selected = (!b.sheets[sheet].cond_formats.is_empty()).then_some(0);
        Some(CondManagerDialog { book, sheet, selected, renaming: None, range_edit: None })
    }

    /// The sheet whose range is being edited, while one is.
    pub fn picking(&self) -> Option<usize> {
        self.range_edit.as_ref().map(|_| self.sheet)
    }

    /// Gives the range editor the keyboard again after a click elsewhere took it.
    pub fn focus_range(&mut self) {
        if let Some(edit) = &mut self.range_edit {
            edit.focus = true;
        }
    }

    /// Puts a range selected on the worksheet into the open range editor; Enter applies it as if typed.
    pub fn pick_range(&mut self, sheet: &argos_core::Worksheet, picked: &CondRange) {
        if let Some(edit) = &mut self.range_edit {
            edit.text = range::format(sheet, picked);
            edit.invalid = false;
            edit.focus = true;
        }
    }

    /// Draws the window.
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> ManagerOutcome {
        let Some(sheet) = doc.project().workbook(self.book).and_then(|b| b.sheets.get(self.sheet)) else {
            return ManagerOutcome::Closed;
        };
        // What the list shows, read again every frame so undo and other edits show at once.
        let rows: Vec<(String, String, String)> = sheet
            .cond_formats
            .iter()
            .map(|r| (r.name.clone(), range_text(sheet, &r.range), rule_text(&r.rule, date_format(sheet, &r.range))))
            .collect();
        let count = rows.len();
        self.selected = self.selected.filter(|i| *i < count).or((count > 0).then_some(0));
        if self.renaming.as_ref().is_some_and(|(i, _, _)| *i >= count) {
            self.renaming = None;
        }
        let revision = doc.revision();
        if self.range_edit.as_ref().is_some_and(|edit| edit.revision != revision || edit.index >= count) {
            self.range_edit = None;
        }
        let book = self.book;
        let sheet_index = self.sheet;
        let mut open = true;
        let mut outcome = ManagerOutcome::Open;
        let mut rename: Option<(usize, String)> = None;
        let mut set_range: Option<(usize, CondRange)> = None;
        let mut swap: Option<(usize, usize)> = None;
        let mut move_row: Option<(drag::RowDrag, usize)> = None;
        let mut remove: Option<usize> = None;
        egui::Window::new("Conditional Format Manager")
            .id(egui::Id::new("cond_manager"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                if count == 0 {
                    ui.label("This worksheet has no conditional formats.");
                }
                egui::Grid::new("cond_manager_list").striped(true).num_columns(4).show(ui, |ui| {
                    ui.label("");
                    ui.strong("Name");
                    ui.strong("Range");
                    ui.strong("Rule");
                    ui.end_row();
                    for (i, (name, range, rule)) in rows.iter().enumerate() {
                        let drag_enabled = count > 1 && self.renaming.is_none() && self.range_edit.is_none();
                        let context = drag::RowDrag { book, sheet: sheet_index, revision, from: i };
                        let handle = drag::source(ui, name, context, drag_enabled);
                        if handle.drag_started() {
                            self.selected = Some(i);
                        }
                        let mut row_rect = handle.rect;
                        match &mut self.renaming {
                            Some((r, text, focused)) if *r == i => {
                                let edit = ui.add(egui::TextEdit::singleline(text).desired_width(140.0));
                                row_rect = row_rect.union(edit.rect);
                                // Focus once: asking every frame would keep it through Enter.
                                if !*focused {
                                    edit.request_focus();
                                    *focused = true;
                                }
                                if edit.lost_focus() {
                                    let typed = text.trim().to_string();
                                    if !ui.input(|inp| inp.key_pressed(egui::Key::Escape))
                                        && !typed.is_empty()
                                        && typed != *name
                                    {
                                        rename = Some((i, typed));
                                    }
                                    self.renaming = None;
                                }
                            }
                            _ => {
                                let row = ui.selectable_label(self.selected == Some(i), name);
                                row_rect = row_rect.union(row.rect);
                                if row.clicked() {
                                    self.selected = Some(i);
                                }
                                if row.double_clicked() {
                                    self.selected = Some(i);
                                    self.range_edit = None;
                                    self.renaming = Some((i, name.clone(), false));
                                }
                            }
                        }
                        if let Some(edit) = self.range_edit.as_mut().filter(|edit| edit.index == i) {
                            let input = ui.add(egui::TextEdit::singleline(&mut edit.text).desired_width(170.0));
                            row_rect = row_rect.union(input.rect);
                            ui.ctx().accesskit_node_builder(input.id, |node| {
                                node.set_label("Conditional format range");
                            });
                            if edit.focus {
                                input.request_focus();
                                edit.focus = false;
                            }
                            if input.changed() {
                                edit.invalid = false;
                            }
                            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                                self.range_edit = None;
                            } else if (input.has_focus() || input.lost_focus())
                                && ui.input(|input| input.key_pressed(egui::Key::Enter))
                            {
                                let current = &sheet.cond_formats[i].range;
                                if edit.text.trim() == range::format(sheet, current) {
                                    self.range_edit = None;
                                } else if let Some(parsed) = range::parse(sheet, &edit.text) {
                                    if &parsed != current {
                                        set_range = Some((i, parsed));
                                    }
                                    self.range_edit = None;
                                } else {
                                    edit.invalid = true;
                                    input.request_focus();
                                }
                            }
                        } else {
                            let cell = ui.add(egui::Label::new(range).sense(egui::Sense::click()));
                            row_rect = row_rect.union(cell.rect);
                            if cell.clicked() {
                                self.selected = Some(i);
                            }
                            if cell.double_clicked() {
                                self.renaming = None;
                                self.range_edit = Some(RangeEdit {
                                    index: i,
                                    revision,
                                    text: range::format(sheet, &sheet.cond_formats[i].range),
                                    focus: true,
                                    invalid: false,
                                });
                            }
                        }
                        row_rect = row_rect.union(ui.label(rule).rect);
                        if let Some(from) = drag::target(ui, &handle, row_rect, context, count, drag_enabled) {
                            move_row = Some((from, i));
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let sel = self.selected;
                    if ui.add_enabled(sel.is_some(), push(egui::Button::new("Edit Rule"))).clicked()
                        && let Some(i) = sel
                    {
                        outcome = ManagerOutcome::EditRule { sheet: sheet_index, index: i };
                    }
                    if ui.add_enabled(sel.is_some_and(|i| i > 0), push(egui::Button::new("Move Up"))).clicked()
                        && let Some(i) = sel
                    {
                        swap = Some((i, i - 1));
                    }
                    if ui.add_enabled(sel.is_some_and(|i| i + 1 < count), push(egui::Button::new("Move Down"))).clicked()
                        && let Some(i) = sel
                    {
                        swap = Some((i, i + 1));
                    }
                    if ui.add_enabled(sel.is_some(), push(egui::Button::new("Remove"))).clicked() {
                        remove = sel;
                    }
                    ui.add_space(12.0);
                    if ui.push_button("Close").clicked() {
                        outcome = ManagerOutcome::Closed;
                    }
                });
                if let Some(edit) = &self.range_edit {
                    if edit.invalid {
                        ui.colored_label(ui.visuals().error_fg_color, "Enter a valid range on this worksheet.");
                    }
                    ui.weak("Select the range on the worksheet, or type A[2]:C[5] for cells or A:C for whole columns. Press Enter to apply.");
                } else {
                    ui.weak("The upper format wins. Drag a left-hand grip to reorder; double-click a name or range to edit it.");
                }
            });
        if let Some((i, name)) = rename {
            doc.apply("Rename conditional format", |p| {
                if let Some(r) = formats_of(p, book, sheet_index).and_then(|f| f.get_mut(i)) {
                    r.name = name;
                }
            });
        }
        if let Some((i, range)) = set_range {
            doc.apply("Change conditional format range", |p| {
                if let Some(r) = formats_of(p, book, sheet_index).and_then(|f| f.get_mut(i)) {
                    r.range = range;
                }
            });
        }
        if let Some((a, b)) = swap {
            let label = if b < a { "Move conditional format up" } else { "Move conditional format down" };
            doc.apply(label, |p| {
                if let Some(f) = formats_of(p, book, sheet_index)
                    && a.max(b) < f.len()
                {
                    f.swap(a, b);
                }
            });
            self.selected = Some(b);
        }
        if let Some((from, to)) = move_row
            && doc.revision() == from.revision
        {
            doc.apply("Move conditional format", |p| {
                if let Some(formats) = formats_of(p, book, sheet_index)
                    && from.from < formats.len()
                    && to < formats.len()
                {
                    let format = formats.remove(from.from);
                    formats.insert(to, format);
                }
            });
            self.selected = Some(to);
        }
        if let Some(i) = remove {
            doc.apply("Remove conditional format", |p| {
                if let Some(f) = formats_of(p, book, sheet_index)
                    && i < f.len()
                {
                    f.remove(i);
                }
            });
            self.selected = (i + 1 < count).then_some(i).or(i.checked_sub(1));
        }
        if !open { ManagerOutcome::Closed } else { outcome }
    }
}

/// The rule list of one sheet of a workbook.
fn formats_of(
    p: &mut argos_core::Project,
    book: WindowId,
    sheet: usize,
) -> Option<&mut Vec<argos_core::condformat::CondFormat>> {
    p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet)).map(|s| &mut s.cond_formats)
}
