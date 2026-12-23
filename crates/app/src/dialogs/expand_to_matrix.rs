//! Worksheet > Convert to Matrix > Expand (T818, matrices spec 7n): how many worksheet rows or columns make one
//! matrix row or column. OK makes a new matrix book as one undo step; the window stays open with the problem shown
//! when the conversion is refused.

use crate::buttons::PushButton as _;
use argos_core::matrix_expand::{ExpandOptions, ExpandOrder, ExpandReport, expand_shape, parse_factor};
use argos_core::{ColumnId, Document, WindowId, Worksheet};
use eframe::egui;

pub enum Outcome {
    Open,
    Closed,
    /// The matrix was made.
    Done(ExpandReport),
}

pub struct ExpandToMatrixDialog {
    book: WindowId,
    sheet: usize,
    /// The columns to convert, in the order of the sheet (empty: every column).
    columns: Vec<ColumnId>,
    /// The number as typed.
    factor: String,
    order: ExpandOrder,
    problem: Option<String>,
}

/// At most this many column names are listed; more are counted.
const NAMES_SHOWN: usize = 8;

impl ExpandToMatrixDialog {
    /// The window for the active sheet of `book`, with the settings Origin documents as its defaults.
    pub fn new(doc: &Document, book: WindowId, selected: &[ColumnId]) -> Option<Self> {
        let b = doc.project().workbook(book)?;
        let sheet = b.active_sheet.min(b.sheets.len().checked_sub(1)?);
        // The columns are joined as they stand in the sheet, whatever the order they were clicked in.
        let columns = b.sheets[sheet].columns.iter().map(|c| c.id).filter(|id| selected.contains(id)).collect();
        Some(ExpandToMatrixDialog {
            book,
            sheet,
            columns,
            factor: "1".into(),
            order: ExpandOrder::default(),
            problem: None,
        })
    }

    /// What is converted, and its number of rows and columns.
    fn input(&self, ws: &Worksheet) -> (String, usize, usize) {
        let all = self.columns.is_empty();
        let cols: Vec<_> = ws.columns.iter().filter(|c| all || self.columns.contains(&c.id)).collect();
        let text = match cols.len() {
            n if all => format!("the whole sheet, {n} columns"),
            n if n > NAMES_SHOWN => format!("{n} selected columns"),
            1 => format!("column {}", cols[0].short_name),
            _ => format!("columns {}", cols.iter().map(|c| c.short_name.as_str()).collect::<Vec<_>>().join(", ")),
        };
        (text, cols.iter().map(|c| c.len()).max().unwrap_or(0), cols.len())
    }

    /// The size the present settings give, or why they give none.
    fn preview(&self, rows: usize, cols: usize) -> Result<String, String> {
        let factor = parse_factor(&self.factor).map_err(|e| e.to_string())?;
        let shape = expand_shape(rows, cols, factor, self.order).map_err(|e| e.to_string())?;
        let unit = match self.order {
            ExpandOrder::Rows => "row",
            ExpandOrder::Columns => "column",
        };
        let last = if shape.last_group < factor {
            format!("; the last {unit} gets {} of {factor} worksheet {unit}s", shape.last_group)
        } else {
            String::new()
        };
        Ok(format!("{} rows x {} columns{last}", shape.rows, shape.cols))
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> Outcome {
        let book = doc.project().workbook(self.book);
        let Some((book_name, ws)) = book.and_then(|b| Some((b.name.clone(), b.sheets.get(self.sheet)?))) else {
            return Outcome::Closed;
        };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return Outcome::Closed;
        }
        let (input, rows, cols) = self.input(ws);
        let input = format!("{book_name}, {}: {input}", ws.name);
        let (mut open, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("Convert to Matrix: Expand")
            .id(egui::Id::new("expand_to_matrix_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(440.0);
                egui::Grid::new("expand_to_matrix_grid").num_columns(2).show(ui, |ui| {
                    ui.label("Input");
                    ui.label(input);
                    ui.end_row();
                    let label = ui.label("Expand for Every Row/Col");
                    let edit = ui.add(egui::TextEdit::singleline(&mut self.factor).desired_width(80.0));
                    let mut changed = edit.labelled_by(label.id).changed();
                    ui.end_row();
                    ui.label("Orientation");
                    ui.horizontal(|ui| {
                        for order in ExpandOrder::ALL {
                            changed |= ui.radio_value(&mut self.order, order, order.label()).changed();
                        }
                    });
                    ui.end_row();
                    if changed {
                        self.problem = None;
                    }
                    ui.label("Result");
                    let preview = self.preview(rows, cols);
                    let line = match (&self.problem, &preview) {
                        (Some(e), _) | (None, Err(e)) => egui::RichText::new(e).color(egui::Color32::DARK_RED),
                        (None, Ok(size)) => egui::RichText::new(size),
                    };
                    ui.add(egui::Label::new(line).wrap());
                    ui.end_row();
                });
                ui.weak(match self.order {
                    ExpandOrder::Rows => "Every matrix row is made of this many worksheet rows, end to end.",
                    ExpandOrder::Columns => {
                        "Every matrix column is made of this many worksheet columns, one under the other."
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.push_button("OK").clicked();
                    cancel = ui.push_button("Cancel").clicked();
                });
            });
        if !open || cancel {
            return Outcome::Closed;
        }
        if ok {
            match self.run(doc) {
                Ok(report) => return Outcome::Done(report),
                Err(e) => self.problem = Some(e),
            }
        }
        Outcome::Open
    }

    fn run(&self, doc: &mut Document) -> Result<ExpandReport, String> {
        let factor = parse_factor(&self.factor).map_err(|e| e.to_string())?;
        let opts = ExpandOptions { factor, order: self.order, ..Default::default() };
        let columns = (!self.columns.is_empty()).then_some(self.columns.as_slice());
        doc.edit("Convert to Matrix", |p| p.worksheet_expand_to_matrix(self.book, self.sheet, columns, &opts))
            .map(|(_, report)| report)
            .map_err(|e| e.to_string())
    }
}
