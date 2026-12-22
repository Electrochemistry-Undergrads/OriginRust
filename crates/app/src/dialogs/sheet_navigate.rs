//! The sheet tab's Navigate... (T93): Origin 2016's "Navigate Worksheets - Book1" window lists the
//! workbook's sheets in a table (Index, Creation Index, Name, Columns, Size(KB), Comments, Type, Source),
//! the active one selected; OK goes to the selected sheet, Close closes. Argos shows the columns it can
//! fill: Index, Name, Long Name, Columns, Rows and Comments. Rules in `docs/spec/workbook-model.md` 13h.
//! The Actions menu and a row's right-click menu (T180) act on the selected sheets: Ctrl+click adds or
//! removes a sheet, Shift+click selects the run from the last click. Their items, greying and effects
//! follow Origin 2016's (T93, measured 2026-12-02); a right-click does not change the selection.

use crate::buttons::{PushButton as _, push};
use argos_core::sheet_tab::SheetMove;
use argos_core::{Project, WindowId, Workbook, Worksheet};
use eframe::egui::{self, RichText};
use std::collections::BTreeSet;

pub enum NavigateOutcome {
    Open,
    Closed,
    Go {
        book: WindowId,
        sheet: usize,
    },
    Reorder {
        book: WindowId,
        order: Vec<usize>,
    },
    /// An item of the Actions menu (T180) on these sheets (indices in the workbook, ascending).
    Act {
        book: WindowId,
        sheets: Vec<usize>,
        action: NavAction,
    },
}

/// The items of Origin's Actions menu (T180, T93). Set Current Order as Sheet Order is
/// [`NavigateOutcome::Reorder`]; Delete comes after its Yes in the dialog's warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavAction {
    Activate,
    Duplicate,
    DuplicateWithoutData,
    ClearData,
    Delete,
    Move(SheetMove),
    /// Move to New Book and Duplicate to New Book (T184): the sheets go, or are copied, to one new
    /// workbook.
    MoveToNewBook,
    DuplicateToNewBook,
    /// Move to Book > a workbook (T191, Argos's, after later Origins' Move to Selected Book): the sheets
    /// go to the end of that workbook.
    MoveToBook(WindowId),
    /// Exclude from Plotting dialogs (T184): set on every sheet, or cleared when all have it.
    ExcludeFromPlotting,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortColumn {
    Index,
    Name,
    LongName,
    Columns,
    Rows,
    Comments,
}

impl SortColumn {
    const HEADERS: [(Self, &'static str); 6] = [
        (Self::Index, "Index"),
        (Self::Name, "Name"),
        (Self::LongName, "Long Name"),
        (Self::Columns, "Columns"),
        (Self::Rows, "Rows"),
        (Self::Comments, "Comments"),
    ];

    fn order(self, sheets: &[Worksheet], descending: bool) -> Vec<usize> {
        let mut order: Vec<_> = (0..sheets.len()).collect();
        order.sort_by(|&a, &b| {
            let (first, second) = (&sheets[a], &sheets[b]);
            let compared = match self {
                Self::Index => a.cmp(&b),
                Self::Name => first.name.cmp(&second.name),
                Self::LongName => first.long_name.cmp(&second.long_name),
                Self::Columns => first.columns.len().cmp(&second.columns.len()),
                Self::Rows => first.row_count().cmp(&second.row_count()),
                Self::Comments => first.comments.cmp(&second.comments),
            };
            if descending { compared.reverse() } else { compared }
        });
        order
    }
}

pub struct SheetNavigateDialog {
    pub book: WindowId,
    /// The sheet clicked last (OK goes to it).
    pub selected: usize,
    /// The sheets the Actions work on (T180); only `selected` when it does not hold it.
    pub picked: BTreeSet<usize>,
    sort: Option<(SortColumn, bool)>,
    /// The project's other workbooks (id, name), for Move to Book (T191); refreshed each frame.
    other_books: Vec<(WindowId, String)>,
    /// Delete was chosen for these sheets: Origin's warning asks first (T93).
    confirm_delete: Option<Vec<usize>>,
}

impl SheetNavigateDialog {
    pub fn new(book: WindowId, active: usize) -> Self {
        SheetNavigateDialog {
            book,
            selected: active,
            picked: BTreeSet::from([active]),
            sort: None,
            other_books: Vec::new(),
            confirm_delete: None,
        }
    }

    pub fn reordered(&mut self, order: &[usize]) {
        if let Some(selected) = order.iter().position(|&index| index == self.selected) {
            self.selected = selected;
        }
        self.picked = self.picked.iter().filter_map(|p| order.iter().position(|i| i == p)).collect();
        self.sort = None;
    }

    /// After sheets were added or removed: the active sheet alone is selected, unsorted.
    pub fn reset(&mut self, active: usize) {
        self.selected = active;
        self.picked = BTreeSet::from([active]);
        self.sort = None;
    }

    /// The sheets the Actions work on, ascending.
    pub fn targets(&self) -> Vec<usize> {
        if self.picked.contains(&self.selected) { self.picked.iter().copied().collect() } else { vec![self.selected] }
    }

    /// The Actions items in Origin 2016's order and greying (T93): Activate for one sheet; Move Before
    /// lists the sheets ("1 Sheet1"), and it, Move to Begin and Move to End are greyed where they would
    /// change nothing; Delete stays enabled with every sheet selected (the workbook goes). Move to Book and
    /// Exclude from Plotting dialogs are Argos's, after later Origins. The chosen one ends in `outcome`.
    fn actions_menu(&self, ui: &mut egui::Ui, book: &Workbook, order: &[usize], outcome: &mut NavigateOutcome) {
        let sheets = book.sheets.len();
        let targets = self.targets();
        let mut chosen = None;
        let mut act = |ui: &mut egui::Ui, label: &str, enabled: bool, action: NavAction| {
            if ui.add_enabled(enabled, push(egui::Button::new(label))).clicked() {
                chosen = Some(action);
                ui.close();
            }
        };
        act(ui, "Activate", targets.len() == 1, NavAction::Activate);
        ui.separator();
        act(ui, "Duplicate", true, NavAction::Duplicate);
        act(ui, "Duplicate Without Data", true, NavAction::DuplicateWithoutData);
        ui.separator();
        act(ui, "Clear All Data", true, NavAction::ClearData);
        act(ui, "Delete", true, NavAction::Delete);
        ui.separator();
        ui.menu_button("Move Before", |ui| {
            for (i, sheet) in book.sheets.iter().enumerate() {
                let to = SheetMove::Before(i);
                act(
                    ui,
                    &format!("{} {}", i + 1, sheet.name),
                    book.move_changes_order(&targets, to),
                    NavAction::Move(to),
                );
            }
        });
        for (label, to) in [("Move to Begin", SheetMove::Begin), ("Move to End", SheetMove::End)] {
            act(ui, label, book.move_changes_order(&targets, to), NavAction::Move(to));
        }
        if ui.push_button("Set Current Order as Sheet Order").clicked() {
            *outcome = NavigateOutcome::Reorder { book: self.book, order: order.to_vec() };
            ui.close();
        }
        ui.separator();
        act(ui, "Move to New Book", targets.len() < sheets, NavAction::MoveToNewBook);
        act(ui, "Duplicate to New Book", true, NavAction::DuplicateToNewBook);
        if !self.other_books.is_empty() {
            ui.menu_button("Move to Book", |ui| {
                for (id, name) in &self.other_books {
                    act(ui, name, targets.len() < sheets, NavAction::MoveToBook(*id));
                }
            });
        }
        ui.separator();
        let excluded = targets.iter().all(|&i| book.sheets.get(i).is_some_and(|s| s.exclude_from_plotting));
        let label = if excluded { "\u{2713} Exclude from Plotting dialogs" } else { "Exclude from Plotting dialogs" };
        act(ui, label, true, NavAction::ExcludeFromPlotting);
        if let Some(action) = chosen {
            *outcome = NavigateOutcome::Act { book: self.book, sheets: targets, action };
        }
    }

    /// A click on row `i` of the shown `order`: alone, Ctrl adds or removes it, Shift takes the run.
    fn click(&mut self, ui: &egui::Ui, i: usize, order: &[usize]) {
        let m = ui.input(|input| input.modifiers);
        if m.shift {
            let (a, b) = (order.iter().position(|&x| x == self.selected), order.iter().position(|&x| x == i));
            if let (Some(a), Some(b)) = (a, b) {
                self.picked = order[a.min(b)..=a.max(b)].iter().copied().collect();
            }
        } else if m.command || m.ctrl {
            // Ctrl+click on a selected sheet takes it out (the last one stays); the focus moves to
            // a sheet that is still selected.
            if self.picked.contains(&i) && self.picked.len() > 1 {
                self.picked.remove(&i);
                if self.selected == i {
                    self.selected = *self.picked.iter().next_back().expect("one is left");
                }
            } else {
                self.picked.insert(i);
                self.selected = i;
            }
        } else {
            self.picked = BTreeSet::from([i]);
            self.selected = i;
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, project: &Project, can_reorder: bool) -> NavigateOutcome {
        let Some(book) = project.workbook(self.book) else { return NavigateOutcome::Closed };
        self.other_books = project.workbooks().filter(|b| b.id != self.book).map(|b| (b.id, b.name.clone())).collect();
        let mut outcome = NavigateOutcome::Open;
        let mut open = true;
        egui::Window::new(format!("Navigate Worksheets - {}", book.name))
            .id(egui::Id::new("sheet_navigate"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                // Origin's Actions menu above the list (T180).
                let shown = self.sort.map_or_else(
                    || (0..book.sheets.len()).collect::<Vec<_>>(),
                    |(column, descending)| column.order(&book.sheets, descending),
                );
                ui.menu_button("Actions", |ui| self.actions_menu(ui, book, &shown, &mut outcome));
                let order = egui::ScrollArea::vertical()
                    .max_height(280.0)
                    .show(ui, |ui| self.table(ui, book, &mut outcome))
                    .inner;
                ui.horizontal(|ui| {
                    let has_reorder = order.iter().copied().ne(0..book.sheets.len());
                    let mut apply =
                        ui.add_enabled(has_reorder && can_reorder, push(egui::Button::new("Apply Reorder")));
                    if has_reorder && !can_reorder {
                        apply = apply.on_disabled_hover_text("Close the other dialog before reordering worksheets.");
                    }
                    if apply.clicked() {
                        outcome = NavigateOutcome::Reorder { book: self.book, order };
                    }
                    if ui.push_button("OK").clicked() {
                        outcome = NavigateOutcome::Go { book: self.book, sheet: self.selected };
                    }
                    if ui.push_button("Close").clicked() {
                        outcome = NavigateOutcome::Closed;
                    }
                });
                if self.confirm_delete.is_none() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    outcome = NavigateOutcome::Closed;
                }
            });
        // Delete asks first, as Origin 2016's warning (Yes deletes, No or Escape keeps the sheets).
        if let NavigateOutcome::Act { action: NavAction::Delete, sheets, .. } = &outcome {
            self.confirm_delete = Some(sheets.clone());
            outcome = NavigateOutcome::Open;
        } else if let Some(sheets) = self.confirm_delete.clone() {
            let mut answer = None;
            egui::Window::new("Warning")
                .id(egui::Id::new("sheet_navigate_delete"))
                .collapsible(false)
                .resizable(false)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    ui.label("Do you want to delete the selected worksheets?");
                    ui.horizontal(|ui| {
                        if ui.push_button("Yes").clicked() {
                            answer = Some(true);
                        }
                        if ui.push_button("No").clicked() {
                            answer = Some(false);
                        }
                    });
                });
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                answer = Some(false);
            }
            if let Some(yes) = answer {
                self.confirm_delete = None;
                if yes {
                    outcome = NavigateOutcome::Act { book: self.book, sheets, action: NavAction::Delete };
                }
            }
        }
        if !open { NavigateOutcome::Closed } else { outcome }
    }

    fn table(&mut self, ui: &mut egui::Ui, book: &Workbook, outcome: &mut NavigateOutcome) -> Vec<usize> {
        let sheets = &book.sheets;
        egui::Grid::new("sheet_navigate_grid")
            .striped(true)
            .num_columns(SortColumn::HEADERS.len())
            .show(ui, |ui| {
                for (column, title) in SortColumn::HEADERS {
                    let text = match self.sort {
                        Some((current, descending)) if column == current => {
                            format!("{title} {}", if descending { "↓" } else { "↑" })
                        }
                        _ => title.to_string(),
                    };
                    if ui.push_button(RichText::new(text).strong()).clicked() {
                        self.sort = Some((column, self.sort == Some((column, false))));
                    }
                }
                ui.end_row();

                let order = self.sort.map_or_else(
                    || (0..sheets.len()).collect(),
                    |(column, descending)| column.order(sheets, descending),
                );
                for &i in &order {
                    let sheet = &sheets[i];
                    let picked = self.targets().contains(&i);
                    let index = ui.selectable_label(picked, (i + 1).to_string());
                    let name = ui.selectable_label(picked, &sheet.name);
                    ui.label(&sheet.long_name);
                    ui.label(sheet.columns.len().to_string());
                    ui.label(sheet.row_count().to_string());
                    let first_line = sheet.comments.lines().next().unwrap_or_default();
                    let comment =
                        ui.add_sized([180.0, ui.spacing().interact_size.y], egui::Label::new(first_line).truncate());
                    if !sheet.comments.is_empty() {
                        comment.on_hover_text(&sheet.comments);
                    }
                    ui.end_row();
                    if index.clicked() || name.clicked() {
                        self.click(ui, i, &order);
                    }
                    // A right-click opens the Actions on the selection as it is: Origin 2016 does not move
                    // the selection to the clicked row (measured 2026-12-02).
                    for row in [&index, &name] {
                        row.context_menu(|ui| self.actions_menu(ui, book, &order, outcome));
                    }
                    if index.double_clicked() || name.double_clicked() {
                        *outcome = NavigateOutcome::Go { book: self.book, sheet: i };
                    }
                }
                order
            })
            .inner
    }
}
