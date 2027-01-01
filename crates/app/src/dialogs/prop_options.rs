//! The input form of the one-sample and two-sample proportion tests (T26): Summarized (the counts typed in, the
//! window's old form), Raw (an outcome column, or two columns for two samples) or Indexed (a group column and an
//! outcome column), and the value that counts as a success. The success value is listed from the outcome column.

use argos_core::analysis::{PropInput, RowRange};
use argos_core::{ColumnId, Project, Worksheet};
use eframe::egui::{self, Ui};

use super::analysis::AnalysisKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropForm {
    Summarized,
    Raw,
    Indexed,
}

pub struct PropState {
    pub form: PropForm,
    /// Indices into the window's sheet columns: one or two outcome columns (Raw), or group then outcome (Indexed).
    pub columns: [usize; 2],
    pub success: String,
    /// The value the window filled in by itself (the first guess), which a change of the outcome column replaces.
    guess: Option<String>,
    /// The distinct outcome values, for the list of success values, with the key they were read for.
    levels: Option<((ColumnId, RowRange, u64), Vec<String>)>,
}

fn two_samples(kind: AnalysisKind) -> bool {
    kind == AnalysisKind::PropTestTwo
}

/// The value the window starts with: the first of these that the column holds, else the first value.
fn first_guess(values: &[String]) -> String {
    for guess in ["1", "yes", "true", "pass"] {
        if let Some(v) = values.iter().find(|v| v.eq_ignore_ascii_case(guess)) {
            return v.clone();
        }
    }
    values.first().cloned().unwrap_or_default()
}

impl PropState {
    /// The state of a window that opens on the columns `chosen`: typed counts, the chosen columns in the boxes.
    pub fn new(sheet: &Worksheet, chosen: &[ColumnId]) -> Self {
        let at: Vec<usize> = chosen.iter().filter_map(|id| sheet.column_index(*id)).collect();
        let last = sheet.columns.len().saturating_sub(1);
        let columns = [at.first().copied().unwrap_or(0), at.get(1).copied().unwrap_or(1).min(last)];
        PropState { form: PropForm::Summarized, columns, success: String::new(), guess: None, levels: None }
    }

    /// The columns of the Raw or Indexed form, in the order the test takes them (distinct).
    pub fn picked(&self, kind: AnalysisKind, sheet_columns: &[(ColumnId, String)]) -> Result<Vec<ColumnId>, String> {
        let n = if two_samples(kind) { 2 } else { 1 };
        let ids: Option<Vec<ColumnId>> = self.columns[..n].iter().map(|&i| sheet_columns.get(i).map(|c| c.0)).collect();
        let ids = ids.filter(|v| (0..v.len()).all(|i| !v[..i].contains(&v[i])));
        ids.ok_or_else(|| format!("choose {n} different column{}", if n == 2 { "s" } else { "" }))
    }

    /// The input the test takes (the counts are made from the columns by the core).
    pub fn input(&self) -> PropInput {
        // Kept as typed: the core matches the text of the cells, blanks included (a level "yes " is its own).
        let success = self.success.clone();
        match self.form {
            PropForm::Summarized => PropInput::Summarized,
            PropForm::Raw => PropInput::Raw { success },
            PropForm::Indexed => PropInput::Indexed { success },
        }
    }

    /// Reads the outcome values of the column that the success value is chosen from, once per change, and starts
    /// the success value at a likely one when none is typed.
    pub fn load_levels(
        &mut self,
        project: &Project,
        sheet_columns: &[(ColumnId, String)],
        rows: RowRange,
        revision: u64,
    ) {
        let pick = match self.form {
            PropForm::Summarized => None,
            PropForm::Raw => Some(self.columns[0]),
            PropForm::Indexed => Some(self.columns[1]),
        };
        let Some(column) = pick.and_then(|i| sheet_columns.get(i)).map(|c| c.0) else {
            self.levels = None;
            return;
        };
        let key = (column, rows, revision);
        if self.levels.as_ref().is_none_or(|(k, _)| *k != key) {
            let values = project.outcome_values(column, rows);
            // A new outcome column gets a new guess while the success value is empty or still the last guess; a value
            // the user typed stays.
            if self.success.trim().is_empty() || self.guess.as_deref() == Some(self.success.as_str()) {
                self.success = first_guess(&values);
                self.guess = Some(self.success.clone());
            }
            self.levels = Some((key, values));
        }
    }

    /// The Input Data Form: Summarized, Raw and (two samples) Indexed, the boxes of the columns and the success value.
    pub fn input_form(&mut self, ui: &mut Ui, kind: AnalysisKind, sheet_columns: &[(ColumnId, String)]) {
        ui.horizontal(|ui| {
            ui.label("Input Data Form");
            ui.radio_value(&mut self.form, PropForm::Summarized, "Summarized");
            ui.radio_value(&mut self.form, PropForm::Raw, "Raw");
            if two_samples(kind) {
                ui.radio_value(&mut self.form, PropForm::Indexed, "Indexed");
            }
        });
        if self.form == PropForm::Summarized {
            return;
        }
        let labels: Vec<&str> = match (self.form, two_samples(kind)) {
            (PropForm::Indexed, _) => vec!["Group", "Data"],
            (_, true) => vec!["Sample 1", "Sample 2"],
            _ => vec!["Data"],
        };
        for (i, label) in labels.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(label);
                let current = sheet_columns.get(self.columns[i]).map_or("", |c| c.1.as_str());
                egui::ComboBox::from_id_salt(("prop_column", i)).selected_text(current).width(220.0).show_ui(
                    ui,
                    |ui| {
                        for (j, (_, text)) in sheet_columns.iter().enumerate() {
                            ui.selectable_value(&mut self.columns[i], j, text);
                        }
                    },
                );
            });
        }
        ui.horizontal(|ui| {
            ui.label("Success Value");
            ui.add(egui::TextEdit::singleline(&mut self.success).desired_width(160.0));
            if let Some((_, values)) = &self.levels {
                egui::ComboBox::from_id_salt("prop_success").selected_text("").width(24.0).show_ui(ui, |ui| {
                    for v in values {
                        ui.selectable_value(&mut self.success, v.clone(), v.as_str());
                    }
                });
            }
        });
        ui.weak("Cells equal to the success value (ignoring case) are successes; empty and masked cells are left out.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::column::{Column, ColumnData, Designation, default_short_name};
    use argos_core::{WindowId, Workbook, Worksheet};

    /// A project with one sheet: "n" (numbers 1 to 4) and "result" (yes, no, yes, no), as the window lists them.
    fn sheet_columns() -> (Project, WindowId, Vec<(ColumnId, String)>) {
        let mut sheet = Worksheet::new("s");
        let data = [
            ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0]),
            ColumnData::text(vec!["yes", "no", "yes", "no"].into_iter().map(str::to_string).collect()),
        ];
        for (k, (name, d)) in ["n", "result"].into_iter().zip(data).enumerate() {
            let mut c = Column::new(ColumnId(k as u64 + 1), default_short_name(k), Designation::Y, d);
            c.long_name = name.into();
            sheet.columns.push(c);
        }
        let mut book = Workbook::new(WindowId(0), "b");
        book.sheets = vec![sheet];
        let mut p = Project::new();
        let id = p.adopt_workbook(book);
        let cols = p.workbook(id).unwrap().sheets[0].columns.iter().map(|c| (c.id, c.long_name.clone())).collect();
        (p, id, cols)
    }

    #[test]
    fn the_guessed_success_value_follows_the_outcome_column_until_a_value_is_typed() {
        let (p, id, cols) = sheet_columns();
        let sheet = p.workbook(id).unwrap().sheets[0].clone();
        let mut st = PropState::new(&sheet, &[cols[0].0]);
        st.form = PropForm::Raw;
        // The numbers first: the guess is the first value, "1".
        st.load_levels(&p, &cols, RowRange::All, 1);
        assert_eq!(st.success, "1");
        // Choosing the other column replaces the guess by one of its values.
        st.columns[0] = 1;
        st.load_levels(&p, &cols, RowRange::All, 1);
        assert_eq!(st.success, "yes", "the guess follows the column");
        assert_eq!(st.input(), PropInput::Raw { success: "yes".into() });
        // A value typed by the user stays when the column changes again.
        st.success = "no".into();
        st.columns[0] = 0;
        st.load_levels(&p, &cols, RowRange::All, 1);
        assert_eq!(st.success, "no");
    }

    #[test]
    fn the_success_value_is_kept_as_typed_with_its_blanks() {
        let st = PropState { form: PropForm::Raw, columns: [0, 1], success: "yes ".into(), guess: None, levels: None };
        assert_eq!(st.input(), PropInput::Raw { success: "yes ".into() });
    }
}
