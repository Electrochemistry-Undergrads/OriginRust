//! The three fitting tools that are not NLFit: Analysis > Fitting > Multiple Linear Regression,
//! Compare Models and Rank Models. Each is a small window that picks columns (or functions) and
//! runs the tool on OK; a problem is shown in the window, which stays open.

use super::fit_residuals::{Allowed, ResidualControls};
use super::frame::{DialogButton, button_row};
use crate::buttons::PushButton as _;
use argos_core::analysis::RowRange;
use argos_core::fitting::{
    BestSubsetOutcome, BestSubsetRequest, CompareDatasetsOptions, CompareDatasetsOutcome, CompareOutcome, FitModel,
    FitRequest, FitRequestError, ImplicitOutcome, ImplicitRequest, MultiRegOutcome, MultiRegRequest, RankOutcome,
    builtin_functions,
};
use argos_core::{ColumnId, Designation, Document, Project, WindowId};
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitMoreKind {
    Multiple,
    Compare,
    Rank,
    /// Analysis > Fitting > Compare Datasets (T91).
    CompareDatasets,
    /// Analysis > Fitting > Nonlinear Implicit Curve Fit (T91).
    Implicit,
    /// Analysis > Fitting > Best Subset Selection (T347).
    BestSubset,
}

impl FitMoreKind {
    pub fn title(self) -> &'static str {
        match self {
            FitMoreKind::Multiple => "Multiple Linear Regression",
            FitMoreKind::Compare => "Compare Models",
            FitMoreKind::Rank => "Rank Models",
            FitMoreKind::CompareDatasets => "Compare Datasets",
            FitMoreKind::Implicit => "Nonlinear Implicit Curve Fit",
            FitMoreKind::BestSubset => "Best Subset Selection",
        }
    }

    /// The name used with `--show fit:NAME`.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "multiple" | "mr" | "regression" => FitMoreKind::Multiple,
            "compare" => FitMoreKind::Compare,
            "rank" => FitMoreKind::Rank,
            "compare-datasets" | "datasets" => FitMoreKind::CompareDatasets,
            "implicit" => FitMoreKind::Implicit,
            "best-subset" | "subsets" => FitMoreKind::BestSubset,
            _ => return None,
        })
    }
}

pub enum FitMoreOutcome {
    Open,
    Closed,
    Multiple(Box<MultiRegOutcome>),
    Compare(Box<CompareOutcome>),
    Rank(Box<RankOutcome>),
    CompareDatasets(Box<CompareDatasetsOutcome>),
    Implicit(Box<ImplicitOutcome>),
    BestSubset(Box<BestSubsetOutcome>),
}

/// A model that Compare Models offers: the closed-form fits and every built-in function.
fn model_choices() -> Vec<(String, FitModel)> {
    let mut out = vec![
        ("Linear".to_string(), FitModel::Linear),
        ("Polynomial (order 2)".to_string(), FitModel::Polynomial { order: 2 }),
        ("Polynomial (order 3)".to_string(), FitModel::Polynomial { order: 3 }),
    ];
    out.extend(builtin_functions().into_iter().map(|f| (f.name.clone(), FitModel::BuiltIn(f.name))));
    out
}

pub struct FitMoreDialog {
    book: WindowId,
    kind: FitMoreKind,
    y: ColumnId,
    /// The Y columns of the sheet (id, label).
    y_choices: Vec<(ColumnId, String)>,
    /// Multiple regression: every other numeric column of the sheet, and whether it is an
    /// independent variable.
    x_choices: Vec<(ColumnId, String, bool)>,
    fix_intercept: bool,
    /// Multiple regression: the residual analysis.
    residuals: ResidualControls,
    intercept: f64,
    /// Compare: the two models (indexes into `models`).
    models: Vec<(String, FitModel)>,
    model_a: usize,
    model_b: usize,
    /// Rank: the functions with their category, and which are chosen.
    functions: Vec<(String, String, bool)>,
    category: String,
    confidence: f64,
    problem: Option<String>,
    /// Compare Datasets: the second dataset's Y column, the names and the two output blocks (Origin's boxes).
    y2: ColumnId,
    names: [String; 2],
    parameters: bool,
    statistics: bool,
    /// Implicit fit: the X column of the points and the function (0 Circle, 1 Ellipse).
    implicit_x: ColumnId,
    implicit_function: usize,
    /// Best subset selection: the candidates that must be in every model, and the largest number of
    /// predictors (when `limit_size` is ticked).
    forced: Vec<ColumnId>,
    limit_size: bool,
    largest_size: usize,
}

impl FitMoreDialog {
    /// `y`: the column to fit; `None` takes the first numeric Y column of the active sheet.
    pub fn new(project: &Project, book: WindowId, y: Option<ColumnId>, kind: FitMoreKind) -> Option<Self> {
        let b = project.workbook(book)?;
        let sheet = match y {
            Some(id) => b.sheets.iter().find(|s| s.column(id).is_some())?,
            None => b.sheets.get(b.active_sheet.min(b.sheets.len().checked_sub(1)?))?,
        };
        let label = |c: &argos_core::Column| format!("{}: {}", c.short_name, c.axis_title());
        let y_choices: Vec<(ColumnId, String)> = sheet
            .columns
            .iter()
            .filter(|c| c.designation == Designation::Y && c.data.is_numeric() && !c.fit_result)
            .map(|c| (c.id, label(c)))
            .collect();
        let y = match y {
            Some(id) if y_choices.iter().any(|(c, _)| *c == id) => id,
            _ => y_choices.first()?.0,
        };
        let x_choices: Vec<(ColumnId, String, bool)> = sheet
            .columns
            .iter()
            .filter(|c| c.data.is_numeric() && c.id != y && matches!(c.designation, Designation::X | Designation::Y))
            .filter(|c| !c.fit_result)
            .map(|c| (c.id, label(c), false))
            .collect();
        let mut x_choices = x_choices;
        // Start with the sheet's X column (when there is one) as the first variable.
        if let Some(first) =
            x_choices.iter_mut().find(|c| sheet.column(c.0).is_some_and(|col| col.designation == Designation::X))
        {
            first.2 = true;
        } else if let Some(first) = x_choices.first_mut() {
            first.2 = true;
        }
        let y_second = y_choices.iter().map(|c| c.0).find(|c| *c != y).or(y_choices.first().map(|c| c.0))?;
        let implicit_x = x_choices.iter().find(|c| c.2).or(x_choices.first()).map_or(y, |c| c.0);
        let models = model_choices();
        let model_b = models.iter().position(|m| m.0 == "Polynomial (order 2)").unwrap_or(1);
        let functions: Vec<(String, String, bool)> =
            builtin_functions().into_iter().map(|f| (f.name, f.category, false)).collect();
        let category = functions.first().map(|f| f.1.clone()).unwrap_or_default();
        Some(FitMoreDialog {
            book,
            kind,
            y,
            y_choices,
            x_choices,
            fix_intercept: false,
            residuals: Default::default(),
            intercept: 0.0,
            models,
            model_a: 0,
            model_b,
            functions,
            category,
            confidence: 95.0,
            problem: None,
            y2: y_second,
            names: ["Data1".to_string(), "Data2".to_string()],
            parameters: true,
            statistics: true,
            implicit_x,
            implicit_function: 0,
            forced: Vec::new(),
            limit_size: false,
            largest_size: 2,
        })
    }

    fn categories(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for f in &self.functions {
            if !out.contains(&f.1) {
                out.push(f.1.clone());
            }
        }
        out
    }

    #[cfg(test)]
    pub(crate) fn choose_x_for_test(&mut self, ids: &[ColumnId]) {
        for c in &mut self.x_choices {
            c.2 = ids.contains(&c.0);
        }
    }

    #[cfg(test)]
    pub(crate) fn choose_models_for_test(&mut self, a: &str, b: &str) {
        self.model_a = self.models.iter().position(|m| m.0 == a).expect("model a");
        self.model_b = self.models.iter().position(|m| m.0 == b).expect("model b");
    }

    #[cfg(test)]
    pub(crate) fn choose_implicit_for_test(&mut self, name: &str) {
        self.implicit_function =
            argos_fit::implicit::NAMES.iter().position(|n| n.eq_ignore_ascii_case(name)).expect("implicit function");
    }

    #[cfg(test)]
    pub(crate) fn set_dataset_names_for_test(&mut self, a: &str, b: &str) {
        self.names = [a.to_string(), b.to_string()];
    }

    #[cfg(test)]
    pub(crate) fn choose_functions_for_test(&mut self, names: &[&str]) {
        for f in &mut self.functions {
            f.2 = names.contains(&f.0.as_str());
        }
    }

    #[cfg(test)]
    pub(crate) fn problem_for_test(&self) -> Option<String> {
        self.problem.clone()
    }

    fn base_request(&self) -> FitRequest {
        let mut r = FitRequest::new(self.y, FitModel::Linear);
        r.confidence_level = self.confidence / 100.0;
        r.rows = RowRange::All;
        r
    }

    /// Runs the tool; `None` (with the problem set) when it cannot be run.
    fn run(&mut self, doc: &mut Document) -> Option<FitMoreOutcome> {
        let outcome = match self.kind {
            FitMoreKind::Multiple => {
                let xs: Vec<ColumnId> = self.x_choices.iter().filter(|c| c.2).map(|c| c.0).collect();
                let mut req = MultiRegRequest::new(self.y, xs);
                req.fix_intercept = self.fix_intercept.then_some(self.intercept);
                req.confidence_level = self.confidence / 100.0;
                req.residuals = self.residuals.options(Allowed::Everything);
                doc.edit("Multiple Linear Regression", |p| p.fit_multiple_regression(&req))
                    .map(|o| FitMoreOutcome::Multiple(Box::new(o)))
            }
            FitMoreKind::BestSubset => {
                let x: Vec<ColumnId> = self.x_choices.iter().filter(|c| c.2 && c.0 != self.y).map(|c| c.0).collect();
                // A candidate that is not ticked any more is not forced either.
                let forced: Vec<ColumnId> = self.forced.iter().copied().filter(|f| x.contains(f)).collect();
                let max_size = self.limit_size.then_some(self.largest_size);
                let req = BestSubsetRequest { y: self.y, x, forced, max_size, rows: RowRange::All };
                doc.edit("Best Subset Selection", |p| p.best_subsets(&req))
                    .map(|o| FitMoreOutcome::BestSubset(Box::new(o)))
            }
            FitMoreKind::Compare => {
                let (mut a, mut b) = (self.base_request(), self.base_request());
                a.model = self.models[self.model_a].1.clone();
                b.model = self.models[self.model_b].1.clone();
                doc.edit("Compare Models", |p| p.compare_models(&a, &b)).map(|o| FitMoreOutcome::Compare(Box::new(o)))
            }
            FitMoreKind::CompareDatasets => {
                let mut a = self.base_request();
                a.model = self.models[self.model_a].1.clone();
                let mut b = a.clone();
                b.y = self.y2;
                let options = CompareDatasetsOptions {
                    parameters: self.parameters,
                    statistics: self.statistics,
                    names: self.names.clone(),
                };
                doc.edit("Compare Datasets", |p| p.compare_datasets(&a, &b, &options))
                    .map(|o| FitMoreOutcome::CompareDatasets(Box::new(o)))
            }
            FitMoreKind::Implicit => {
                let name = argos_fit::implicit::NAMES[self.implicit_function];
                let mut r = ImplicitRequest::new(self.implicit_x, self.y, name);
                r.confidence_level = self.confidence / 100.0;
                doc.edit("Nonlinear Implicit Curve Fit", |p| p.fit_implicit(&r))
                    .map(|o| FitMoreOutcome::Implicit(Box::new(o)))
            }
            FitMoreKind::Rank => {
                let names: Vec<String> = self.functions.iter().filter(|f| f.2).map(|f| f.0.clone()).collect();
                let req = self.base_request();
                doc.edit("Rank Models", |p| p.rank_models(&req, &names, None))
                    .map(|o| FitMoreOutcome::Rank(Box::new(o)))
            }
        };
        match outcome {
            Ok(o) => Some(o),
            Err(e) => {
                let e: FitRequestError = e;
                self.problem = Some(e.to_string());
                None
            }
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> FitMoreOutcome {
        if doc.project().column(self.y).is_none() || doc.project().workbook(self.book).is_none() {
            return FitMoreOutcome::Closed;
        }
        let mut open = true;
        let mut pressed = None;
        egui::Window::new(self.kind.title())
            .id(egui::Id::new("fit_more_dialog"))
            .open(&mut open)
            .collapsible(false)
            .default_width(380.0)
            .show(ctx, |ui| {
                egui::Grid::new("fit_more_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(match self.kind {
                        FitMoreKind::Multiple | FitMoreKind::BestSubset => "Dependent (Y)",
                        FitMoreKind::CompareDatasets => "1st dataset (Y)",
                        FitMoreKind::Implicit => "Y of the points",
                        _ => "Y data",
                    });
                    let shown = self.y_choices.iter().find(|c| c.0 == self.y).map(|c| c.1.clone()).unwrap_or_default();
                    egui::ComboBox::from_id_salt("fit_more_y").selected_text(shown).show_ui(ui, |ui| {
                        for (id, text) in &self.y_choices {
                            ui.selectable_value(&mut self.y, *id, text);
                        }
                    });
                    ui.end_row();
                    if self.kind == FitMoreKind::Implicit {
                        ui.label("X of the points");
                        let shown = self
                            .x_choices
                            .iter()
                            .find(|c| c.0 == self.implicit_x)
                            .map(|c| c.1.clone())
                            .unwrap_or_default();
                        egui::ComboBox::from_id_salt("fit_more_implicit_x").selected_text(shown).show_ui(ui, |ui| {
                            for (id, text, _) in &self.x_choices {
                                ui.selectable_value(&mut self.implicit_x, *id, text);
                            }
                        });
                        ui.end_row();
                    }
                    if self.kind == FitMoreKind::CompareDatasets {
                        ui.label("2nd dataset (Y)");
                        let shown =
                            self.y_choices.iter().find(|c| c.0 == self.y2).map(|c| c.1.clone()).unwrap_or_default();
                        egui::ComboBox::from_id_salt("fit_more_y2").selected_text(shown).show_ui(ui, |ui| {
                            for (id, text) in &self.y_choices {
                                ui.selectable_value(&mut self.y2, *id, text);
                            }
                        });
                        ui.end_row();
                    }
                    ui.label("Confidence level (%)");
                    ui.add(egui::DragValue::new(&mut self.confidence).range(0.1..=99.99).speed(0.1));
                    ui.end_row();
                });
                ui.separator();
                match self.kind {
                    FitMoreKind::BestSubset => {
                        ui.label("Candidate predictors (X), at most 15");
                        egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                            for (id, text, on) in self.x_choices.iter_mut() {
                                if *id != self.y {
                                    ui.horizontal(|ui| {
                                        ui.checkbox(on, text.as_str());
                                        let mut forced = self.forced.contains(&*id);
                                        if ui.add_enabled(*on, egui::Checkbox::new(&mut forced, "In every model")).changed() {
                                            if forced {
                                                self.forced.push(*id);
                                            } else {
                                                self.forced.retain(|f| *f != *id);
                                            }
                                        }
                                    });
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.limit_size, "Largest number of predictors");
                            ui.add_enabled(
                                self.limit_size,
                                egui::DragValue::new(&mut self.largest_size).range(1..=15).speed(0.1),
                            );
                        });
                        ui.weak(
                            "Every subset is fitted with an intercept and scored by R-square, adjusted \
                             R-square, Mallows Cp, AIC and BIC (table in a new sheet).",
                        );
                    }
                    FitMoreKind::Multiple => {
                        ui.label("Independent variables (X)");
                        egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                            for (id, text, on) in self.x_choices.iter_mut() {
                                if *id != self.y {
                                    ui.checkbox(on, text.as_str());
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.fix_intercept, "Fix intercept at");
                            ui.add_enabled(self.fix_intercept, egui::DragValue::new(&mut self.intercept).speed(0.1));
                        });
                        ui.collapsing("Quantities", |ui| self.residuals.quantities_ui(ui, Allowed::Everything));
                        ui.collapsing("Residual Analysis", |ui| self.residuals.columns_ui(ui, Allowed::Everything));
                        ui.collapsing("Residual Plots", |ui| self.residuals.plots_ui(ui, Allowed::Everything));
                    }
                    FitMoreKind::Compare => {
                        egui::Grid::new("fit_more_models").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                            for (i, label) in ["Model 1", "Model 2"].into_iter().enumerate() {
                                ui.label(label);
                                let slot = if i == 0 { &mut self.model_a } else { &mut self.model_b };
                                egui::ComboBox::from_id_salt(("fit_more_model", i))
                                    .selected_text(self.models[*slot].0.clone())
                                    .show_ui(ui, |ui| {
                                        for (k, m) in self.models.iter().enumerate() {
                                            ui.selectable_value(slot, k, &m.0);
                                        }
                                    });
                                ui.end_row();
                            }
                        });
                        ui.weak("Both models are fitted with their default settings and no weights.");
                    }
                    FitMoreKind::CompareDatasets => {
                        egui::Grid::new("fit_more_datasets").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                            ui.label("Function");
                            egui::ComboBox::from_id_salt("fit_more_dataset_model")
                                .selected_text(self.models[self.model_a].0.clone())
                                .show_ui(ui, |ui| {
                                    for (k, m) in self.models.iter().enumerate() {
                                        ui.selectable_value(&mut self.model_a, k, &m.0);
                                    }
                                });
                            ui.end_row();
                            ui.label("1st Dataset Name");
                            ui.text_edit_singleline(&mut self.names[0]);
                            ui.end_row();
                            ui.label("2nd Dataset Name");
                            ui.text_edit_singleline(&mut self.names[1]);
                            ui.end_row();
                        });
                        ui.checkbox(&mut self.parameters, "Fit Parameters");
                        ui.checkbox(&mut self.statistics, "Fit Statistics");
                        ui.weak(
                            "Both datasets are fitted with one function; the F-test of one parameter set for both is Argos's own (Origin's report is not measured).",
                        );
                    }
                    FitMoreKind::Implicit => {
                        ui.horizontal(|ui| {
                            ui.label("Category");
                            let mut category = "Implicit".to_string();
                            ui.add_enabled(false, egui::TextEdit::singleline(&mut category).desired_width(90.0));
                            ui.label("Function");
                            egui::ComboBox::from_id_salt("fit_more_implicit_function")
                                .selected_text(argos_fit::implicit::NAMES[self.implicit_function])
                                .show_ui(ui, |ui| {
                                    for (k, n) in argos_fit::implicit::NAMES.iter().enumerate() {
                                        ui.selectable_value(&mut self.implicit_function, k, *n);
                                    }
                                });
                        });
                        let name = argos_fit::implicit::NAMES[self.implicit_function];
                        if let Some(f) = argos_fit::implicit::ImplicitFunction::by_name(name) {
                            ui.add(egui::Label::new(egui::RichText::new(f.equation()).monospace()).wrap());
                        }
                        ui.weak("Orthogonal distance regression: the sum of squared distances from the points to the curve is minimised. Starting values are estimated from the data.");
                    }
                    FitMoreKind::Rank => {
                        let categories = self.categories();
                        ui.horizontal(|ui| {
                            ui.label("Category");
                            egui::ComboBox::from_id_salt("fit_more_category")
                                .selected_text(self.category.clone())
                                .show_ui(ui, |ui| {
                                    for c in &categories {
                                        ui.selectable_value(&mut self.category, c.clone(), c);
                                    }
                                });
                            let category = self.category.clone();
                            if ui.small_push_button("Select all").clicked() {
                                self.functions.iter_mut().filter(|f| f.1 == category).for_each(|f| f.2 = true);
                            }
                            if ui.small_push_button("Clear").clicked() {
                                self.functions.iter_mut().for_each(|f| f.2 = false);
                            }
                        });
                        egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                            for f in self.functions.iter_mut().filter(|f| f.1 == self.category) {
                                ui.checkbox(&mut f.2, f.0.as_str());
                            }
                        });
                        let n = self.functions.iter().filter(|f| f.2).count();
                        ui.weak(format!("{n} function(s) chosen (in all categories). Ranked by BIC."));
                    }
                }
                if let Some(p) = &self.problem {
                    ui.add_space(4.0);
                    ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p);
                }
                ui.add_space(6.0);
                pressed = button_row(ui, false);
            });
        match pressed {
            Some(DialogButton::Ok) => {
                self.problem = None;
                if let Some(o) = self.run(doc) {
                    return o;
                }
                FitMoreOutcome::Open
            }
            Some(DialogButton::Cancel) => FitMoreOutcome::Closed,
            _ if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) => FitMoreOutcome::Closed,
            _ => FitMoreOutcome::Open,
        }
    }
}

#[cfg(test)]
mod default_tests {
    use super::*;
    use argos_core::ColumnData;

    fn book(designations: &[Designation]) -> (Project, WindowId, Vec<ColumnId>) {
        let mut p = Project::default();
        let b = p.add_workbook("B");
        let ids = designations
            .iter()
            .map(|d| p.add_column(b, 0, *d, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap())
            .collect();
        (p, b, ids)
    }

    #[test]
    fn second_dataset_differs_from_the_first_even_when_y2_is_selected() {
        let (p, b, ids) = book(&[Designation::X, Designation::Y, Designation::Y]);
        let d = FitMoreDialog::new(&p, b, Some(ids[2]), FitMoreKind::CompareDatasets).unwrap();
        assert_eq!(d.y, ids[2]);
        assert_eq!(d.y2, ids[1]);
    }

    #[test]
    fn implicit_x_defaults_to_the_x_designated_column() {
        let (p, b, ids) = book(&[Designation::Y, Designation::X, Designation::Y]);
        let d = FitMoreDialog::new(&p, b, Some(ids[0]), FitMoreKind::Implicit).unwrap();
        assert_eq!(d.implicit_x, ids[1]);
    }
}
