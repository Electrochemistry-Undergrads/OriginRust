//! The windows of the Matrix menu that ask for something (T192 slice 3, matrices spec 7b): Set Matrix
//! Values..., Set Dimensions..., Expand... and Shrink.... OK applies the operation to the active sheet
//! as one undo step. The window stays open with the problem shown when the operation is refused.

use crate::buttons::PushButton as _;
use argos_core::analysis::Wavelet;
use argos_core::matrix::{FlipDirection, Rotation};
use argos_core::matrix_filter::{FilterKernel, FilterPadding, SpecialFilter};
use argos_core::matrix_image::{ImageOp, MathOp};
use argos_core::matrix_project::MatrixOp;
use argos_core::matrix_tools::{InterpolateMethod, InterpolateOptions, ReplaceCondition, ReplaceOptions};
use argos_core::{Document, WindowId};
use argos_io::export::Separator;
use argos_ops::tabular::{MatrixAsciiOptions, write_matrix_ascii};
use eframe::egui;

pub enum Outcome {
    Open,
    Closed,
    Done,
}

/// What running a form gave: done (with a line for the status bar, if any), or cancelled, as when
/// the save window of an export is closed (the window then stays open).
pub enum Run {
    Done(Option<String>),
    Cancelled,
}

/// The file types of File > Export > Matrix as ASCII (T835).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MatrixFileKind {
    Dat,
    Txt,
    Csv,
}

impl MatrixFileKind {
    fn label(self) -> &'static str {
        match self {
            MatrixFileKind::Dat => "Data (.dat)",
            MatrixFileKind::Txt => "Text (.txt)",
            MatrixFileKind::Csv => "CSV (.csv)",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            MatrixFileKind::Dat => "dat",
            MatrixFileKind::Txt => "txt",
            MatrixFileKind::Csv => "csv",
        }
    }
}

const CONDITIONS: [ReplaceCondition; 6] = [
    ReplaceCondition::Eq,
    ReplaceCondition::Lt,
    ReplaceCondition::Le,
    ReplaceCondition::Gt,
    ReplaceCondition::Ge,
    ReplaceCondition::Ne,
];

fn condition_label(c: ReplaceCondition) -> &'static str {
    match c {
        ReplaceCondition::Eq => "Equal (=)",
        ReplaceCondition::Lt => "Less than (<)",
        ReplaceCondition::Le => "Less or equal (<=)",
        ReplaceCondition::Gt => "Greater than (>)",
        ReplaceCondition::Ge => "Greater or equal (>=)",
        ReplaceCondition::Ne => "Not equal (<>)",
    }
}

const METHODS: [InterpolateMethod; 3] =
    [InterpolateMethod::Nearest, InterpolateMethod::Bilinear, InterpolateMethod::Spline];

fn method_label(m: InterpolateMethod) -> &'static str {
    match m {
        InterpolateMethod::Nearest => "Nearest",
        InterpolateMethod::Bilinear => "Bilinear",
        InterpolateMethod::Spline => "Spline",
    }
}

fn separator_label(s: Separator) -> &'static str {
    match s {
        Separator::Tab => "Tab",
        Separator::Comma => "Comma",
        Separator::Space => "Space",
        Separator::CommaTab => "Comma and tab",
        Separator::CommaSpace => "Comma and space",
        Separator::Semicolon => "Semicolon",
    }
}

/// A value typed in a matrix window: a number, or `--` for a missing value.
fn matrix_value(text: &str, what: &str) -> Result<f64, String> {
    let t = text.trim();
    if t == "--" {
        return Ok(f64::NAN);
    }
    match t.parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(format!("{what} must be a number or --, not '{t}'")),
    }
}

/// Writes a matrix for File > Export > Matrix as ASCII (T835). The file type sets the separator
/// and the text: a `.csv` file takes a comma or a semicolon, so any other separator becomes a comma.
pub fn write_ascii(
    project: &argos_core::Project,
    book: WindowId,
    sheet: usize,
    kind: MatrixFileKind,
    separator: Separator,
    xy: bool,
    path: &std::path::Path,
) -> Result<(), String> {
    let csv = kind == MatrixFileKind::Csv;
    let separator =
        if csv && !matches!(separator, Separator::Comma | Separator::Semicolon) { Separator::Comma } else { separator };
    let opts = MatrixAsciiOptions { separator, xy, csv };
    write_matrix_ascii(project, book, sheet, &opts, path).map_err(|e| e.to_string())
}

/// Which window this is, with what it holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// Set Matrix Values: a formula in i (row), j (column), x and y.
    Values { formula: String },
    /// Set Dimensions: the size and the X and Y ranges.
    Dimensions { cols: usize, rows: usize, x: (f64, f64), y: (f64, f64) },
    /// Expand: each cell becomes `cols` x `rows` cells (bilinear).
    Expand { cols: usize, rows: usize },
    /// Shrink: each block of `cols` x `rows` cells becomes their mean.
    Shrink { cols: usize, rows: usize },
    /// An Image menu operation with one setting (T207).
    Image(ImageForm),
    /// Plot > Profile (T234): a horizontal cut at row `index` or a vertical one at column `index`
    /// (1-based).
    Profile { horizontal: bool, index: usize },
    /// Analysis > Mathematics > Special Filter (T755), into a new matrix book or, with `in_place`, over
    /// the sheet itself.
    SpecialFilter { filter: SpecialFilter, padding: FilterPadding, in_place: bool },
    /// Analysis > Mathematics > Custom Filter (T755). The kernel is typed in (`typed`, as `text`) or is the active
    /// sheet of `choices[pick]`, copied when OK is pressed. `divide` divides by the sum of the elements.
    CustomFilter {
        typed: bool,
        text: String,
        choices: Vec<(WindowId, String)>,
        pick: usize,
        divide: bool,
        padding: FilterPadding,
        in_place: bool,
    },
    /// Analysis > Signal Processing > Wavelet > 2D Decompose (`inverse` false) or 2D Reconstruction (T803, 19.9).
    Wavelet2d { wavelet: Wavelet, inverse: bool },
    /// Edit > Replace (T835). The values are as typed: `--` is a missing value.
    Replace {
        condition: ReplaceCondition,
        find: String,
        replace: String,
        tolerance: f64,
        absolute: bool,
        keep_sign: bool,
        else_missing: bool,
    },
    /// Analysis > Mathematics > 2D Interpolate/Extrapolate (T835), into a new matrix book.
    Interpolate { method: InterpolateMethod, cols: usize, rows: usize, x: (f64, f64), y: (f64, f64) },
    /// File > Export > Matrix as ASCII (T835): the file type, the separator and the coordinates.
    ExportAscii { kind: MatrixFileKind, separator: Separator, xy: bool },
}

/// The settings of an Image menu window (T207).
#[derive(Clone, Debug, PartialEq)]
pub enum ImageForm {
    Brightness(f64),
    Contrast(f64),
    Gamma(f64),
    Math(MathOp, f64),
    /// Low and high level of the band that turns to 1 (T278).
    ToBinary(f64, f64),
    Rotate(Rotation),
    Flip(FlipDirection),
    /// Median (T284): the window size.
    Median(usize),
    /// Edge Detection (T285): the filter and the threshold in levels of 0..255.
    Edge(argos_core::matrix_image::EdgeFilter, f64),
    /// Levels (T210): input low/high to output low/high.
    Levels {
        input: (f64, f64),
        output: (f64, f64),
    },
    /// Crop (T210): 1-based first and last row and column.
    Crop {
        rows: (usize, usize),
        cols: (usize, usize),
    },
    /// Resize (T210): the new size.
    Resize {
        rows: usize,
        cols: usize,
        /// Bilinear rather than Origin's default nearest neighbour (T282).
        bilinear: bool,
    },
    /// Subtract (T210): another matrix book (its active sheet), from `choices`.
    Subtract {
        choices: Vec<(WindowId, String)>,
        pick: usize,
    },
}

impl ImageForm {
    fn op(&self) -> ImageOp {
        match *self {
            ImageForm::Brightness(a) => ImageOp::Brightness(a),
            ImageForm::Contrast(k) => ImageOp::Contrast(k),
            ImageForm::Gamma(g) => ImageOp::Gamma(g),
            ImageForm::Math(op, k) => ImageOp::Math(op, k),
            ImageForm::ToBinary(low, high) => ImageOp::ToBinary { low, high },
            ImageForm::Rotate(r) => ImageOp::Rotate(r),
            ImageForm::Flip(d) => ImageOp::Flip(d),
            ImageForm::Median(d) => ImageOp::Median(d),
            ImageForm::Edge(filter, threshold) => ImageOp::EdgeDetection { filter, threshold },
            ImageForm::Levels { input, output } => ImageOp::Levels { input, output },
            ImageForm::Crop { rows, cols } => ImageOp::Crop {
                rows: (rows.0.saturating_sub(1), rows.1.saturating_sub(1)),
                cols: (cols.0.saturating_sub(1), cols.1.saturating_sub(1)),
            },
            ImageForm::Resize { rows, cols, bilinear } => ImageOp::Resize { rows, cols, bilinear },
            ImageForm::Subtract { .. } => unreachable!("Subtract runs through subtract_image"),
        }
    }
}

/// Image > Arithmetic Transform > Subtract (T210): the active sheet of `other` is taken from sheet
/// `sheet` of `book`, in place, as one undo step.
pub fn subtract_image(doc: &mut Document, book: WindowId, sheet: usize, other: WindowId) -> Result<(), String> {
    let o = doc.project().matrix_book(other).ok_or("the other matrix book is gone")?;
    let o = o.sheets.get(o.active_sheet).ok_or("the other matrix book has no sheet")?.clone();
    doc.edit("Image Subtract", |p| {
        let s = p.matrix_sheet_mut(book, sheet).map_err(|e| e.to_string())?;
        *s = argos_core::matrix_image::subtract(s, &o).map_err(|e| e.to_string())?;
        Ok(())
    })
}

/// The kernel of a Custom Filter window: the numbers typed in, or the active sheet of the matrix `choices[pick]`.
fn custom_kernel(
    doc: &Document,
    typed: bool,
    text: &str,
    choices: &[(WindowId, String)],
    pick: usize,
) -> Result<FilterKernel, String> {
    if typed {
        return FilterKernel::parse(text).map_err(|e| e.to_string());
    }
    let (other, _) = choices.get(pick).ok_or("there is no other matrix book to take the filter from")?;
    let o = doc.project().matrix_book(*other).ok_or("the other matrix book is gone")?;
    let s = o.sheets.get(o.active_sheet).ok_or("the other matrix book has no sheet")?;
    FilterKernel::from_sheet(s).map_err(|e| e.to_string())
}

impl Form {
    /// Special Filter with the settings it opens with.
    pub fn special_filter() -> Self {
        Form::SpecialFilter { filter: SpecialFilter::default(), padding: FilterPadding::default(), in_place: false }
    }

    /// Custom Filter with the 3 x 3 kernel 1 2 1 / 2 4 2 / 1 2 1 typed in, divided by its sum, and `choices` to take
    /// a kernel from instead.
    pub fn custom_filter(choices: Vec<(WindowId, String)>) -> Self {
        Form::CustomFilter {
            typed: true,
            text: "1 2 1\n2 4 2\n1 2 1".to_string(),
            choices,
            pick: 0,
            divide: true,
            padding: FilterPadding::default(),
            in_place: false,
        }
    }

    /// Replace with Origin's defaults: equal to 0.01 (the absolute error), nothing else set.
    pub fn replace() -> Self {
        Form::Replace {
            condition: ReplaceCondition::Eq,
            find: String::new(),
            replace: String::new(),
            tolerance: 0.01,
            absolute: false,
            keep_sign: false,
            else_missing: false,
        }
    }

    /// 2D Interpolate/Extrapolate, filled from the sheet by `MatrixOpDialog::new`.
    pub fn interpolate() -> Self {
        Form::Interpolate { method: InterpolateMethod::Spline, cols: 0, rows: 0, x: (0.0, 0.0), y: (0.0, 0.0) }
    }

    /// Export as ASCII: a .dat file, tab separated, without coordinates.
    pub fn export_ascii() -> Self {
        Form::ExportAscii { kind: MatrixFileKind::Dat, separator: Separator::Tab, xy: false }
    }

    pub fn title(&self) -> &'static str {
        match self {
            Form::Values { .. } => "Set Matrix Values",
            Form::Dimensions { .. } => "Matrix Dimensions and Labels",
            Form::Expand { .. } => "Expand Matrix",
            Form::Shrink { .. } => "Shrink Matrix",
            Form::Profile { .. } => "Profile",
            Form::SpecialFilter { .. } => "Special Filter",
            Form::CustomFilter { .. } => "Custom Filter",
            Form::Wavelet2d { inverse: false, .. } => "2D Wavelet Decomposition",
            Form::Wavelet2d { inverse: true, .. } => "2D Wavelet Reconstruction",
            Form::Replace { .. } => "Replace",
            Form::Interpolate { .. } => "2D Interpolate/Extrapolate",
            Form::ExportAscii { .. } => "Export Matrix as ASCII",
            Form::Image(f) => match f {
                ImageForm::Brightness(_) => "Brightness",
                ImageForm::Contrast(_) => "Contrast",
                ImageForm::Gamma(_) => "Gamma",
                ImageForm::Math(..) => "Math",
                ImageForm::ToBinary(..) => "To Binary",
                ImageForm::Rotate(_) => "Rotate",
                ImageForm::Flip(_) => "Flip",
                ImageForm::Median(_) => "Median",
                ImageForm::Edge(..) => "Edge Detection",
                ImageForm::Levels { .. } => "Levels",
                ImageForm::Crop { .. } => "Crop",
                ImageForm::Resize { .. } => "Resize",
                ImageForm::Subtract { .. } => "Subtract",
            },
        }
    }

    /// The core operation this form asks for.
    pub fn op(&self) -> MatrixOp {
        match self {
            Form::Values { formula } => MatrixOp::SetValues(formula.clone()),
            Form::Dimensions { cols, rows, x, y } => {
                MatrixOp::SetDimensions { rows: *rows, cols: *cols, ranges: Some((x.0, x.1, y.0, y.1)) }
            }
            Form::Expand { cols, rows } => MatrixOp::Expand { cols: *cols, rows: *rows },
            Form::Shrink { cols, rows } => MatrixOp::Shrink { cols: *cols, rows: *rows },
            Form::SpecialFilter { filter, padding, .. } => {
                MatrixOp::SpecialFilter { filter: *filter, padding: *padding }
            }
            Form::Image(_) => unreachable!("an Image form runs through apply_image"),
            Form::CustomFilter { .. } => unreachable!("a custom filter runs through run"),
            Form::Wavelet2d { .. } => unreachable!("a 2D wavelet form runs through matrix_dwt2 or matrix_idwt2"),
            Form::Profile { .. } => unreachable!("a profile runs through matrix_profile"),
            Form::Replace { .. } | Form::Interpolate { .. } | Form::ExportAscii { .. } => {
                unreachable!("this form runs through run")
            }
        }
    }

    /// Runs the form's operation on sheet `sheet` of `book` as one undo step.
    fn run(&self, doc: &mut Document, book: WindowId, sheet: usize) -> Result<Run, String> {
        let done = |r: Result<(), String>| r.map(|()| Run::Done(None));
        match self {
            Form::Profile { horizontal, index } => done(
                doc.edit("Profile", |p| p.matrix_profile(book, sheet, *horizontal, index.saturating_sub(1)))
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
            ),
            Form::Image(ImageForm::Subtract { choices, pick }) => match choices.get(*pick) {
                Some((other, _)) => done(subtract_image(doc, book, sheet, *other)),
                None => Err("there is no other matrix book to subtract".to_string()),
            },
            Form::Image(f) => done(apply_image(doc, book, sheet, &f.op())),
            Form::Wavelet2d { wavelet, inverse: false } => done(
                doc.edit("2D Decompose", |p| p.matrix_dwt2(book, sheet, *wavelet))
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
            ),
            Form::Wavelet2d { wavelet, inverse: true } => done(
                doc.edit("2D Reconstruction", |p| p.matrix_idwt2(book, *wavelet))
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
            ),
            Form::SpecialFilter { filter, padding, in_place: false } => done(
                doc.edit("Special Filter", |p| p.matrix_special_filter(book, sheet, *filter, *padding))
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
            ),
            Form::CustomFilter { typed, text, choices, pick, divide, padding, in_place } => {
                let kernel = custom_kernel(doc, *typed, text, choices, *pick)?;
                if *in_place {
                    done(apply(
                        doc,
                        book,
                        sheet,
                        &MatrixOp::CustomFilter { kernel, padding: *padding, divide: *divide },
                    ))
                } else {
                    done(
                        doc.edit("Custom Filter", |p| p.matrix_custom_filter(book, sheet, &kernel, *padding, *divide))
                            .map(|_| ())
                            .map_err(|e| e.to_string()),
                    )
                }
            }
            Form::Replace { condition, find, replace, tolerance, absolute, keep_sign, else_missing } => {
                let o = ReplaceOptions {
                    condition: *condition,
                    find: matrix_value(find, "Find What")?,
                    replace: matrix_value(replace, "Replace With")?,
                    tolerance: *tolerance,
                    absolute: *absolute,
                    keep_sign: *keep_sign,
                    else_missing: *else_missing,
                };
                let found =
                    doc.edit("Replace Values", |p| p.matrix_replace(book, sheet, &o)).map_err(|e| e.to_string())?;
                Ok(Run::Done(Some(format!("Replace: {found} cells found"))))
            }
            Form::Interpolate { method, cols, rows, x, y } => {
                let opts = InterpolateOptions { method: *method, rows: *rows, cols: *cols, x_range: *x, y_range: *y };
                done(
                    doc.edit("2D Interpolate/Extrapolate", |p| p.matrix_interpolate(book, sheet, &opts))
                        .map(|_| ())
                        .map_err(|e| e.to_string()),
                )
            }
            Form::ExportAscii { kind, separator, xy } => {
                let (name, long) =
                    doc.project().matrix_book(book).map(|b| (b.name.clone(), b.long_name.clone())).unwrap_or_default();
                let stem = if long.is_empty() { name } else { long };
                let ext = kind.extension();
                // the chosen file type comes first, with its own extension first
                let (text_exts, csv_first): (&[&str], bool) = match kind {
                    MatrixFileKind::Txt => (&["txt", "dat"], false),
                    MatrixFileKind::Dat => (&["dat", "txt"], false),
                    MatrixFileKind::Csv => (&["dat", "txt"], true),
                };
                let mut chooser = crate::file_dialog::FileDialog::new().set_title("Export matrix");
                chooser = if csv_first {
                    chooser.add_filter("Comma-separated", &["csv"]).add_filter("Text", text_exts)
                } else {
                    chooser.add_filter("Text", text_exts).add_filter("Comma-separated", &["csv"])
                };
                let chooser = chooser.set_file_name(format!("{stem}.{ext}"));
                let Some(mut path) = chooser.save_file() else { return Ok(Run::Cancelled) };
                if path.extension().is_none() {
                    path.set_extension(ext);
                }
                write_ascii(doc.project(), book, sheet, *kind, *separator, *xy, &path)?;
                Ok(Run::Done(Some(format!("Exported the matrix to {}", path.display()))))
            }
            _ => done(apply(doc, book, sheet, &self.op())),
        }
    }
}

pub struct MatrixOpDialog {
    pub book: WindowId,
    pub sheet: usize,
    pub form: Form,
    problem: Option<String>,
    /// A line for the status bar, set when the operation is done (the app shows it on Done).
    pub message: Option<String>,
}

/// Applies an Image menu operation to sheet `sheet` of `book`, in place, as one undo step (T207).
pub fn apply_image(doc: &mut Document, book: WindowId, sheet: usize, op: &ImageOp) -> Result<(), String> {
    doc.edit(op.label(), |p| {
        let s = p.matrix_sheet_mut(book, sheet).map_err(|e| e.to_string())?;
        *s = op.apply(s).map_err(|e| e.to_string())?;
        Ok(())
    })
}

/// Applies `op` to sheet `sheet` of `book` as one undo step named after the operation.
pub fn apply(doc: &mut Document, book: WindowId, sheet: usize, op: &MatrixOp) -> Result<(), String> {
    doc.edit(op.label(), |p| p.apply_matrix_op(book, sheet, op).map_err(|e| e.to_string()))
}

impl MatrixOpDialog {
    /// Whether OK makes a new matrix window (2D Decompose and 2D Reconstruction, T803), which then becomes the active one.
    pub fn makes_window(&self) -> bool {
        matches!(self.form, Form::Wavelet2d { .. })
    }

    /// The window for `form` on the active sheet of `book`, filled from that sheet. `None` when
    /// `book` is not a matrix book.
    pub fn new(doc: &Document, book: WindowId, form: Form) -> Option<Self> {
        let b = doc.project().matrix_book(book)?;
        let sheet = b.active_sheet.min(b.sheets.len().saturating_sub(1));
        let s = b.sheets.get(sheet)?;
        let form = match form {
            Form::Dimensions { .. } => {
                Form::Dimensions { cols: s.cols, rows: s.rows, x: (s.x_from, s.x_to), y: (s.y_from, s.y_to) }
            }
            Form::Interpolate { method, .. } => {
                Form::Interpolate { method, cols: s.cols, rows: s.rows, x: (s.x_from, s.x_to), y: (s.y_from, s.y_to) }
            }
            other => other,
        };
        Some(MatrixOpDialog { book, sheet, form, problem: None, message: None })
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> Outcome {
        // Escape closes an open list first, then the window.
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ctx);
        if doc.project().matrix_sheet(self.book, self.sheet).is_err() || escape {
            return Outcome::Closed;
        }
        let input = doc.project().matrix_book(self.book).and_then(|b| {
            let s = b.sheets.get(self.sheet)?;
            Some(format!("[{}]{}", b.name, s.name))
        });
        let mut open = true;
        let mut result = Outcome::Open;
        let mut ok = false;
        egui::Window::new(self.form.title())
            .id(egui::Id::new("matrix_op_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("matrix_op_grid").num_columns(2).show(ui, |ui| match &mut self.form {
                    Form::Values { formula } => {
                        ui.label("Cell(i,j) =");
                        ui.add(egui::TextEdit::singleline(formula).desired_width(260.0));
                        ui.end_row();
                    }
                    Form::Dimensions { cols, rows, x, y } => {
                        ui.label("Columns");
                        ui.add(egui::DragValue::new(cols).range(1..=100_000));
                        ui.end_row();
                        ui.label("Rows");
                        ui.add(egui::DragValue::new(rows).range(1..=100_000));
                        ui.end_row();
                        ui.label("X from / to");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut x.0).speed(0.1));
                            ui.add(egui::DragValue::new(&mut x.1).speed(0.1));
                        });
                        ui.end_row();
                        ui.label("Y from / to");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut y.0).speed(0.1));
                            ui.add(egui::DragValue::new(&mut y.1).speed(0.1));
                        });
                        ui.end_row();
                    }
                    Form::Replace { condition, find, replace, tolerance, absolute, keep_sign, else_missing } => {
                        ui.label("Condition");
                        egui::ComboBox::from_id_salt("matrix_replace_condition")
                            .selected_text(condition_label(*condition))
                            .show_ui(ui, |ui| {
                                for c in CONDITIONS {
                                    ui.selectable_value(condition, c, condition_label(c));
                                }
                            });
                        ui.end_row();
                        ui.label("Find What (-- for Missing Value)");
                        ui.add(egui::TextEdit::singleline(find).desired_width(160.0));
                        ui.end_row();
                        ui.label("Replace With");
                        ui.add(egui::TextEdit::singleline(replace).desired_width(160.0));
                        ui.end_row();
                        ui.label("Absolute Error");
                        ui.add(egui::DragValue::new(tolerance).speed(0.001).range(0.0..=f64::MAX));
                        ui.end_row();
                        ui.label("Options");
                        ui.vertical(|ui| {
                            ui.checkbox(absolute, "Use Absolute Value in Condition");
                            ui.checkbox(keep_sign, "Keep Sign if Condition True");
                            ui.checkbox(else_missing, "Set as Missing if Condition False");
                        });
                        ui.end_row();
                    }
                    Form::Interpolate { method, cols, rows, x, y } => {
                        ui.label("Method");
                        egui::ComboBox::from_id_salt("matrix_interpolate_method")
                            .selected_text(method_label(*method))
                            .show_ui(ui, |ui| {
                                for m in METHODS {
                                    ui.selectable_value(method, m, method_label(m));
                                }
                            });
                        ui.end_row();
                        ui.label("Number of Columns");
                        ui.add(egui::DragValue::new(cols).range(1..=100_000));
                        ui.end_row();
                        ui.label("Number of Rows");
                        ui.add(egui::DragValue::new(rows).range(1..=100_000));
                        ui.end_row();
                        ui.label("First / Last X");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut x.0).speed(0.1));
                            ui.add(egui::DragValue::new(&mut x.1).speed(0.1));
                        });
                        ui.end_row();
                        ui.label("First / Last Y");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut y.0).speed(0.1));
                            ui.add(egui::DragValue::new(&mut y.1).speed(0.1));
                        });
                        ui.end_row();
                    }
                    Form::ExportAscii { kind, separator, xy } => {
                        ui.label("File type");
                        egui::ComboBox::from_id_salt("matrix_export_kind").selected_text(kind.label()).show_ui(
                            ui,
                            |ui| {
                                for k in [MatrixFileKind::Dat, MatrixFileKind::Txt, MatrixFileKind::Csv] {
                                    ui.selectable_value(kind, k, k.label());
                                }
                            },
                        );
                        ui.end_row();
                        ui.label("Separator");
                        let seps: &[Separator] = if *kind == MatrixFileKind::Csv {
                            &[Separator::Comma, Separator::Semicolon]
                        } else {
                            &[
                                Separator::Tab,
                                Separator::Comma,
                                Separator::Space,
                                Separator::CommaTab,
                                Separator::CommaSpace,
                            ]
                        };
                        if !seps.contains(&*separator) {
                            *separator = seps[0];
                        }
                        egui::ComboBox::from_id_salt("matrix_export_separator")
                            .selected_text(separator_label(*separator))
                            .show_ui(ui, |ui| {
                                for &sep in seps {
                                    ui.selectable_value(separator, sep, separator_label(sep));
                                }
                            });
                        ui.end_row();
                        ui.label("Coordinates");
                        ui.checkbox(xy, "Export XY Coordinates");
                        ui.end_row();
                    }
                    Form::Image(f) => image_controls(ui, f),
                    Form::Profile { horizontal, index } => {
                        ui.label("Cut");
                        ui.horizontal(|ui| {
                            ui.radio_value(horizontal, true, "Horizontal (a row)");
                            ui.radio_value(horizontal, false, "Vertical (a column)");
                        });
                        ui.end_row();
                        ui.label(if *horizontal { "Row" } else { "Column" });
                        ui.add(egui::DragValue::new(index).range(1..=1_000_000));
                        ui.end_row();
                    }
                    Form::SpecialFilter { filter, padding, in_place } => {
                        // The window keeps the sheet it was opened for, whatever is activated afterwards.
                        ui.label("Input");
                        ui.label(input.unwrap_or_default());
                        ui.end_row();
                        ui.label("Special filter");
                        egui::ComboBox::from_id_salt("special_filter").selected_text(filter.label()).show_ui(
                            ui,
                            |ui| {
                                for f in SpecialFilter::ALL {
                                    ui.selectable_value(filter, f, f.label());
                                }
                            },
                        );
                        ui.end_row();
                        ui.label("Padding option");
                        egui::ComboBox::from_id_salt("special_filter_padding").selected_text(padding.label()).show_ui(
                            ui,
                            |ui| {
                                for p in FilterPadding::ALL {
                                    ui.selectable_value(padding, p, p.label());
                                }
                            },
                        );
                        ui.end_row();
                        ui.label("Output matrix");
                        ui.horizontal(|ui| {
                            ui.radio_value(in_place, false, "New matrix book");
                            ui.radio_value(in_place, true, "Input matrix");
                        });
                        ui.end_row();
                    }
                    Form::CustomFilter { typed, text, choices, pick, divide, padding, in_place } => {
                        ui.label("Input");
                        ui.label(input.clone().unwrap_or_default());
                        ui.end_row();
                        ui.label("Kernel");
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.radio_value(typed, true, "Typed");
                                if ui
                                    .add_enabled(!choices.is_empty(), egui::RadioButton::new(!*typed, "Matrix"))
                                    .clicked()
                                {
                                    *typed = false;
                                }
                            });
                            ui.add_enabled(
                                *typed,
                                egui::TextEdit::multiline(text).desired_rows(3).desired_width(260.0),
                            );
                            let shown = choices.get(*pick).map_or("(no other matrix)", |c| c.1.as_str()).to_string();
                            ui.add_enabled_ui(!*typed && !choices.is_empty(), |ui| {
                                egui::ComboBox::from_id_salt("custom_filter_pick").selected_text(shown).show_ui(
                                    ui,
                                    |ui| {
                                        for (k, (_, name)) in choices.iter().enumerate() {
                                            ui.selectable_value(pick, k, name);
                                        }
                                    },
                                );
                            });
                        });
                        ui.end_row();
                        ui.label("Divide");
                        ui.checkbox(divide, "Divide by the sum of the filter");
                        ui.end_row();
                        ui.label("Padding option");
                        egui::ComboBox::from_id_salt("custom_filter_padding").selected_text(padding.label()).show_ui(
                            ui,
                            |ui| {
                                for p in FilterPadding::ALL {
                                    ui.selectable_value(padding, p, p.label());
                                }
                            },
                        );
                        ui.end_row();
                        ui.label("Output matrix");
                        ui.horizontal(|ui| {
                            ui.radio_value(in_place, false, "New matrix book");
                            ui.radio_value(in_place, true, "Input matrix");
                        });
                        ui.end_row();
                    }
                    Form::Wavelet2d { wavelet, .. } => {
                        ui.label("Wavelet Type");
                        egui::ComboBox::from_id_salt("wavelet2d_type").selected_text(wavelet.name()).show_ui(
                            ui,
                            |ui| {
                                for w in Wavelet::all() {
                                    ui.selectable_value(wavelet, w, w.name());
                                }
                            },
                        );
                        ui.end_row();
                        ui.label("Extension");
                        ui.label("Periodic (one level)");
                        ui.end_row();
                    }
                    Form::Expand { cols, rows } | Form::Shrink { cols, rows } => {
                        ui.label("Column factor");
                        ui.add(egui::DragValue::new(cols).range(1..=1000));
                        ui.end_row();
                        ui.label("Row factor");
                        ui.add(egui::DragValue::new(rows).range(1..=1000));
                        ui.end_row();
                    }
                });
                if let Some(p) = &self.problem {
                    ui.colored_label(egui::Color32::DARK_RED, p);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.push_button("OK").clicked();
                    if ui.push_button("Cancel").clicked() {
                        result = Outcome::Closed;
                    }
                });
            });
        if !open {
            return Outcome::Closed;
        }
        if ok {
            match self.form.run(doc, self.book, self.sheet) {
                Ok(Run::Done(message)) => {
                    self.message = message;
                    return Outcome::Done;
                }
                Ok(Run::Cancelled) => {}
                Err(e) => self.problem = Some(e),
            }
        }
        result
    }
}

/// The controls of an Image menu window (T207).
fn image_controls(ui: &mut egui::Ui, f: &mut ImageForm) {
    match f {
        ImageForm::Brightness(a) => {
            ui.label("Brightness (% of the range)");
            ui.add(egui::DragValue::new(a).speed(1.0).range(-100.0..=100.0));
        }
        ImageForm::Contrast(k) => {
            ui.label("Contrast factor");
            ui.add(egui::DragValue::new(k).speed(0.05).range(0.0..=100.0));
        }
        ImageForm::Gamma(g) => {
            ui.label("Gamma");
            ui.add(egui::DragValue::new(g).speed(0.05).range(0.01..=100.0));
        }
        ImageForm::Math(op, k) => {
            ui.label("Operator");
            ui.horizontal(|ui| {
                for (o, name) in
                    [(MathOp::Add, "+"), (MathOp::Subtract, "-"), (MathOp::Multiply, "*"), (MathOp::Divide, "/")]
                {
                    ui.radio_value(op, o, name);
                }
            });
            ui.end_row();
            ui.label("Operand");
            ui.add(egui::DragValue::new(k).speed(0.1));
        }
        ImageForm::ToBinary(low, high) => {
            ui.label("Low");
            ui.add(egui::DragValue::new(low).speed(1.0));
            ui.end_row();
            ui.label("High");
            ui.add(egui::DragValue::new(high).speed(1.0));
        }
        ImageForm::Rotate(r) => {
            ui.label("Angle");
            ui.horizontal(|ui| {
                ui.radio_value(r, Rotation::Ccw90, "90 CCW");
                ui.radio_value(r, Rotation::Cw90, "90 CW");
                ui.radio_value(r, Rotation::Half, "180");
            });
        }
        ImageForm::Levels { input, output } => {
            ui.label("Input low / high");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut input.0).speed(1.0));
                ui.add(egui::DragValue::new(&mut input.1).speed(1.0));
            });
            ui.end_row();
            ui.label("Output low / high");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut output.0).speed(1.0));
                ui.add(egui::DragValue::new(&mut output.1).speed(1.0));
            });
        }
        ImageForm::Crop { rows, cols } => {
            ui.label("Rows from / to");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut rows.0).range(1..=1_000_000));
                ui.add(egui::DragValue::new(&mut rows.1).range(1..=1_000_000));
            });
            ui.end_row();
            ui.label("Columns from / to");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut cols.0).range(1..=1_000_000));
                ui.add(egui::DragValue::new(&mut cols.1).range(1..=1_000_000));
            });
        }
        ImageForm::Resize { rows, cols, bilinear } => {
            ui.label("Columns");
            ui.add(egui::DragValue::new(cols).range(1..=100_000));
            ui.end_row();
            ui.label("Rows");
            ui.add(egui::DragValue::new(rows).range(1..=100_000));
            ui.end_row();
            ui.label("Interpolation");
            ui.horizontal(|ui| {
                ui.radio_value(bilinear, false, "Nearest");
                ui.radio_value(bilinear, true, "Bilinear");
            });
        }
        ImageForm::Subtract { choices, pick } => {
            ui.label("Subtract");
            let shown = choices.get(*pick).map_or("(no other matrix)", |c| c.1.as_str()).to_string();
            egui::ComboBox::from_id_salt("image_subtract_pick").selected_text(shown).show_ui(ui, |ui| {
                for (k, (_, name)) in choices.iter().enumerate() {
                    ui.selectable_value(pick, k, name);
                }
            });
        }
        ImageForm::Edge(filter, threshold) => {
            ui.label("Edge Filter");
            egui::ComboBox::from_id_salt("image_edge_filter").selected_text(filter.label()).show_ui(ui, |ui| {
                for f in argos_core::matrix_image::EdgeFilter::ALL {
                    ui.selectable_value(filter, f, f.label());
                }
            });
            ui.end_row();
            ui.label("Threshold (0-255)");
            ui.add(egui::DragValue::new(threshold).speed(1.0).range(0.0..=255.0));
        }
        ImageForm::Median(d) => {
            ui.label("Window size");
            ui.add(egui::DragValue::new(d).range(1..=argos_core::matrix_image::MAX_MEDIAN));
        }
        ImageForm::Flip(d) => {
            ui.label("Direction");
            ui.horizontal(|ui| {
                ui.radio_value(d, FlipDirection::Horizontal, "Horizontal");
                ui.radio_value(d, FlipDirection::Vertical, "Vertical");
            });
        }
    }
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::matrix::MatrixSheet;

    /// A project with one matrix book of 2 x 2 numbers, 1.5 2 / 3 NaN (a missing value at the end).
    fn project() -> (argos_core::Project, WindowId) {
        let mut p = argos_core::Project::new();
        let id = p.add_matrix_book("");
        let old = p.matrix_sheet(id, 0).unwrap().clone();
        let s = MatrixSheet::from_values(
            old.name,
            old.data_id,
            2,
            2,
            vec![1.5, 2.0, 3.0, f64::NAN],
            (0.0, 1.0),
            (0.0, 1.0),
        )
        .unwrap();
        *p.matrix_sheet_mut(id, 0).unwrap() = s;
        (p, id)
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("argos-matrix-ascii-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn a_typed_value_must_be_a_finite_number_or_dashes() {
        assert!(matrix_value("inf", "Find What").is_err());
        assert!(matrix_value("NaN", "Replace With").is_err());
        assert_eq!(matrix_value(" 2.5 ", "Find What"), Ok(2.5));
        assert!(matrix_value("--", "Find What").unwrap().is_nan());
    }

    #[test]
    fn a_dat_file_is_tab_separated_and_a_missing_value_at_the_end_is_dashes() {
        let (p, id) = project();
        let path = temp("tab.dat");
        write_ascii(&p, id, 0, MatrixFileKind::Dat, Separator::Tab, false, &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "1.5\t2\r\n3\t--\r\n");
    }

    #[test]
    fn a_csv_file_never_takes_a_tab_and_uses_a_comma() {
        let (p, id) = project();
        let path = temp("comma.csv");
        write_ascii(&p, id, 0, MatrixFileKind::Csv, Separator::Tab, false, &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "1.5,2\r\n3,--\r\n");
        write_ascii(&p, id, 0, MatrixFileKind::Csv, Separator::Semicolon, false, &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "1,5;2\r\n3;--\r\n");
    }

    #[test]
    fn a_text_file_takes_the_chosen_separator_and_the_coordinates() {
        let (p, id) = project();
        let path = temp("space.txt");
        write_ascii(&p, id, 0, MatrixFileKind::Txt, Separator::Space, true, &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "-- 0 1\r\n0 1.5 2\r\n1 3 --\r\n");
    }
}
