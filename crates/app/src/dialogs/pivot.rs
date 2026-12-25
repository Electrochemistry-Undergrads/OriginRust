//! Worksheet > Pivot Table: the window of Origin's `wpivot`. The sources start from the selected
//! columns (row source, column source, data, in that order) or the sheet's first columns; the
//! table goes to a new sheet of the workbook. Smaller values can be combined into "Others", extra
//! categories added, and the column labels put into a user parameter row.

use super::frame::{DialogButton, button_row};
use super::reshape::ReshapeOutcome;
use argos_core::pivot::{Combine, CombineMode, InfoPosition, Key, Method, Normalize, PivotOptions, Sort};
use argos_core::{ColumnId, Document, WindowId};
use eframe::egui;

pub struct PivotDialog {
    pub book: WindowId,
    sheet: usize,
    /// Row source columns (in sheet order when the table is built).
    rows: Vec<ColumnId>,
    column: Option<ColumnId>,
    data: Option<ColumnId>,
    method: Method,
    row_totals: bool,
    column_totals: bool,
    sort_rows: Sort,
    sort_columns: Sort,
    normalize: Normalize,
    zeros: bool,
    info: InfoPosition,
    /// The name of the parameter row: `L`, `G`, `C`, `U`, or `None` for one typed in `param_name`.
    param_from: Option<&'static str>,
    param_name: String,
    combine: Combine,
    mode: CombineMode,
    /// The percent or N as typed.
    threshold: String,
    reference: String,
    label: String,
    extra_rows: String,
    extra_columns: String,
    problem: Option<String>,
}

impl PivotDialog {
    pub fn new(doc: &Document, book: WindowId, selected: Vec<ColumnId>) -> Option<Self> {
        let b = doc.project().workbook(book)?;
        let sheet_index = b.active_sheet.min(b.sheets.len().checked_sub(1)?);
        let sheet = &b.sheets[sheet_index];
        let mut pick: Vec<ColumnId> = selected.into_iter().filter(|c| sheet.column(*c).is_some()).collect();
        for c in &sheet.columns {
            if pick.len() >= 3 {
                break;
            }
            if !pick.contains(&c.id) {
                pick.push(c.id);
            }
        }
        let defaults = PivotOptions::new(Vec::new(), ColumnId(0), None);
        Some(PivotDialog {
            book,
            sheet: sheet_index,
            rows: pick.first().copied().into_iter().collect(),
            column: pick.get(1).copied(),
            data: pick.get(2).copied().or(pick.get(1).copied()),
            method: defaults.method,
            row_totals: defaults.row_totals,
            column_totals: defaults.column_totals,
            sort_rows: defaults.sort_rows,
            sort_columns: defaults.sort_columns,
            normalize: defaults.normalize,
            zeros: defaults.zeros,
            info: defaults.info,
            param_from: Some("L"),
            param_name: String::new(),
            combine: defaults.combine,
            mode: defaults.mode,
            threshold: String::new(),
            reference: String::new(),
            label: "Others".to_string(),
            extra_rows: String::new(),
            extra_columns: String::new(),
            problem: None,
        })
    }

    fn options(&self) -> Result<PivotOptions, String> {
        if self.rows.is_empty() {
            return Err("Choose at least one row source column".into());
        }
        let column = self.column.ok_or("Choose the column source")?;
        // With Combine Direction None the box is not shown, so its text is not read.
        let threshold = match self.threshold.trim() {
            _ if self.combine == Combine::None => None,
            "" => None,
            t => Some(t.parse::<f64>().map_err(|_| format!("\"{t}\" is not a number"))?),
        };
        Ok(PivotOptions {
            method: self.method,
            row_totals: self.row_totals,
            column_totals: self.column_totals,
            sort_rows: self.sort_rows,
            sort_columns: self.sort_columns,
            normalize: self.normalize,
            zeros: self.zeros,
            info: self.info,
            param_from: self.param_from.map_or_else(|| self.param_name.clone(), str::to_string),
            combine: self.combine,
            mode: self.mode,
            threshold,
            reference: self.reference.clone(),
            others_label: self.label.clone(),
            extra_rows: self.extra_rows.clone(),
            extra_columns: self.extra_columns.clone(),
            ..PivotOptions::new(self.rows.clone(), column, self.data)
        })
    }

    fn parameter_rows(&mut self, ui: &mut egui::Ui) {
        let text = |f: Option<&str>| match f {
            Some("L") => "Long Name",
            Some("G") => "Short Name",
            Some("C") => "Comments",
            Some("U") => "Units",
            _ => "Custom",
        };
        ui.label("From Column");
        egui::ComboBox::from_id_salt("pivot_from").selected_text(text(self.param_from)).show_ui(ui, |ui| {
            for f in [Some("L"), Some("G"), Some("C"), Some("U"), None] {
                ui.selectable_value(&mut self.param_from, f, text(f));
            }
        });
        ui.end_row();
        if self.param_from.is_none() {
            text_row(ui, "Parameter Name", &mut self.param_name, "");
        }
    }

    fn combine_rows(&mut self, ui: &mut egui::Ui, doc: &Document) {
        let direction = |c: Combine| match c {
            Combine::None => "None",
            Combine::Column => "Column",
            Combine::Row => "Row",
        };
        ui.label("Combine Direction");
        egui::ComboBox::from_id_salt("pivot_combine").selected_text(direction(self.combine)).show_ui(ui, |ui| {
            for c in [Combine::None, Combine::Column, Combine::Row] {
                if ui.selectable_value(&mut self.combine, c, direction(c)).clicked() {
                    // The reference is of the other side.
                    self.reference.clear();
                }
            }
        });
        ui.end_row();
        if self.combine == Combine::None {
            return;
        }
        ui.label("Mode");
        egui::ComboBox::from_id_salt("pivot_mode").selected_text(self.mode.label()).show_ui(ui, |ui| {
            for m in CombineMode::ALL {
                ui.selectable_value(&mut self.mode, m, m.label());
            }
        });
        ui.end_row();
        let by_column = self.combine == Combine::Column;
        if self.mode.uses_reference() {
            ui.label(if by_column { "Reference Row" } else { "Reference Column" });
            let shown = if self.reference.is_empty() { "(choose)" } else { self.reference.as_str() };
            egui::ComboBox::from_id_salt("pivot_ref").selected_text(shown.to_string()).show_ui(ui, |ui| {
                // Only worked out while the list is open.
                for label in self.categories(doc, !by_column) {
                    ui.selectable_value(&mut self.reference, label.clone(), label);
                }
            });
            ui.end_row();
        }
        text_row(ui, if self.mode.is_top() { "Top N" } else { "Percent" }, &mut self.threshold, "");
        text_row(ui, if by_column { "Column Label" } else { "Row Label" }, &mut self.label, "");
    }

    /// The labels of the rows (or columns) of the table without Combine or extra values.
    fn categories(&self, doc: &Document, rows: bool) -> Vec<String> {
        let plain = |mut o: PivotOptions| {
            o.combine = Combine::None;
            o.extra_rows.clear();
            o.extra_columns.clear();
            o.threshold = None;
            (o.sort_rows, o.sort_columns) = (Sort::LabelsAscending, Sort::LabelsAscending);
            let sheet = doc.project().workbook(self.book)?.sheets.get(self.sheet)?;
            // Row sources in sheet order, as OK builds the table.
            o.rows.sort_by_key(|id| sheet.column_index(*id));
            let table = argos_core::pivot::build(&argos_core::pivot::records(sheet, &o).ok()?, &o).ok()?;
            Some(if rows {
                table.rows.iter().map(|k| k.iter().map(Key::label).collect::<Vec<_>>().join("_")).collect()
            } else {
                table.columns.iter().map(Key::label).collect()
            })
        };
        let mut o = self.options().or_else(|_| {
            // A half-typed number does not matter here.
            let column = self.column.ok_or(String::new())?;
            Ok::<_, String>(PivotOptions::new(self.rows.clone(), column, self.data))
        });
        if let Ok(o) = &mut o {
            o.method = self.method;
        }
        o.ok().and_then(plain).unwrap_or_default()
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> ReshapeOutcome {
        let Some(sheet) = doc.project().workbook(self.book).and_then(|b| b.sheets.get(self.sheet)) else {
            return ReshapeOutcome::Closed;
        };
        let names: Vec<(ColumnId, String)> = sheet
            .columns
            .iter()
            .map(|c| {
                let n = if c.long_name.is_empty() {
                    c.short_name.clone()
                } else {
                    format!("{} ({})", c.short_name, c.long_name)
                };
                (c.id, n)
            })
            .collect();
        let name_of = |id: Option<ColumnId>| {
            id.and_then(|id| names.iter().find(|(c, _)| *c == id)).map_or("(none)".to_string(), |(_, n)| n.clone())
        };
        self.rows.retain(|r| names.iter().any(|(c, _)| c == r));
        let mut open = true;
        let mut pressed = None;
        egui::Window::new("Pivot Table")
            .id(egui::Id::new("pivot_table"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("pivot_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Row Source");
                    ui.vertical(|ui| {
                        for (id, n) in &names {
                            let mut on = self.rows.contains(id);
                            if ui.checkbox(&mut on, n).changed() {
                                if on {
                                    self.rows.push(*id);
                                } else {
                                    self.rows.retain(|r| r != id);
                                }
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("Column Source");
                    egui::ComboBox::from_id_salt("pivot_col").selected_text(name_of(self.column)).show_ui(ui, |ui| {
                        for (id, n) in &names {
                            ui.selectable_value(&mut self.column, Some(*id), n);
                        }
                    });
                    ui.end_row();
                    ui.label("Summarize by");
                    egui::ComboBox::from_id_salt("pivot_method").selected_text(self.method.label()).show_ui(ui, |ui| {
                        for m in Method::ALL {
                            ui.selectable_value(&mut self.method, m, m.label());
                        }
                    });
                    ui.end_row();
                    ui.label("Data Source");
                    ui.add_enabled_ui(self.method != Method::Count, |ui| {
                        egui::ComboBox::from_id_salt("pivot_data").selected_text(name_of(self.data)).show_ui(
                            ui,
                            |ui| {
                                for (id, n) in &names {
                                    ui.selectable_value(&mut self.data, Some(*id), n);
                                }
                            },
                        );
                    });
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut self.row_totals, "Row Totals");
                    ui.end_row();
                    ui.label("Sort Rows");
                    egui::ComboBox::from_id_salt("pivot_sort_rows").selected_text(self.sort_rows.label(true)).show_ui(
                        ui,
                        |ui| {
                            for s in Sort::ROWS {
                                ui.selectable_value(&mut self.sort_rows, s, s.label(true));
                            }
                        },
                    );
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut self.column_totals, "Column Totals");
                    ui.end_row();
                    ui.label("Sort Columns");
                    egui::ComboBox::from_id_salt("pivot_sort_cols")
                        .selected_text(self.sort_columns.label(false))
                        .show_ui(ui, |ui| {
                            for s in Sort::COLUMNS {
                                ui.selectable_value(&mut self.sort_columns, s, s.label(false));
                            }
                        });
                    ui.end_row();
                    ui.label("Normalize");
                    let norm = |n: Normalize| match n {
                        Normalize::None => "None",
                        Normalize::Fraction => "Fraction",
                        Normalize::Percent => "Percent",
                    };
                    egui::ComboBox::from_id_salt("pivot_norm").selected_text(norm(self.normalize)).show_ui(ui, |ui| {
                        for n in [Normalize::None, Normalize::Fraction, Normalize::Percent] {
                            ui.selectable_value(&mut self.normalize, n, norm(n));
                        }
                    });
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut self.zeros, "Show Missing as 0");
                    ui.end_row();
                    ui.label("Column Info Position");
                    let pos = |p: InfoPosition| match p {
                        InfoPosition::LongName => "Long Name",
                        InfoPosition::Comments => "Comments",
                        InfoPosition::AppendToLongName => "Append to Long Name",
                        InfoPosition::Parameter => "User Defined Parameters",
                    };
                    egui::ComboBox::from_id_salt("pivot_pos").selected_text(pos(self.info)).show_ui(ui, |ui| {
                        for p in [
                            InfoPosition::LongName,
                            InfoPosition::Comments,
                            InfoPosition::AppendToLongName,
                            InfoPosition::Parameter,
                        ] {
                            ui.selectable_value(&mut self.info, p, pos(p));
                        }
                    });
                    ui.end_row();
                    if self.info == InfoPosition::Parameter {
                        self.parameter_rows(ui);
                    }
                    self.combine_rows(ui, doc);
                    let hint = "Categories the table must have, separated by |, for example A|B|C";
                    text_row(ui, "Row Source Extra Values", &mut self.extra_rows, hint);
                    text_row(ui, "Column Source Extra Values", &mut self.extra_columns, hint);
                });
                ui.weak("The table goes to a new sheet of this workbook; the data stays as it is.");
                if let Some(p) = &self.problem {
                    ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p);
                }
                ui.add_space(6.0);
                pressed = button_row(ui, false);
            });
        match pressed {
            Some(DialogButton::Ok) => {
                // Row sources in sheet order.
                let order: Vec<ColumnId> = names.iter().map(|(c, _)| *c).filter(|c| self.rows.contains(c)).collect();
                self.rows = order;
                match self.options() {
                    Err(e) => self.problem = Some(e),
                    Ok(o) => {
                        let (book, sheet) = (self.book, self.sheet);
                        match doc.edit("Pivot table", move |p| p.pivot_table(book, sheet, &o)) {
                            Ok(index) => return ReshapeOutcome::Done(index),
                            Err(e) => self.problem = Some(e.to_string()),
                        }
                    }
                }
            }
            Some(DialogButton::Cancel) => return ReshapeOutcome::Closed,
            _ => {}
        }
        if open { ReshapeOutcome::Open } else { ReshapeOutcome::Closed }
    }
}

/// A labelled text box in the window's grid.
fn text_row(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    let name = ui.label(label).id;
    let r = ui.add(egui::TextEdit::singleline(value)).labelled_by(name);
    if !hint.is_empty() {
        r.on_hover_text(hint);
    }
    ui.end_row();
}
