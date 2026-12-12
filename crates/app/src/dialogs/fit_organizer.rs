//! Tools > Fitting Function Organizer (F9, T105): browse fit functions and create new definitions.
//! Origin 2016 shows its library (measured 2026-11-16: a tree of categories and functions; for
//! a function Function Name, File Name, Brief Description, References, Function Type Built-in, Function
//! Model Explicit, Independent Variables x, Dependent Variables y, Parameter Names, Function Form
//! Expression, Function, Peak Function; Equation, Sample Curve and Hints tabs). Rules in
//! `docs/spec/fitting.md`, "Fitting Function Organizer".

use super::fit::{Series, draw_xy};
use super::fit_builder::FitBuilder;
use eframe::egui::{self, RichText};
use sheaf_core::fitting::FunctionInfo;
use sheaf_fit::fdf::{FdfFunction, parse_fdf};
use sheaf_fit::{library, simulate};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct FitOrganizer {
    functions: Vec<FunctionInfo>,
    user_functions: Vec<UserFunction>,
    selected: Option<Selection>,
    show_sample: bool,
    sample: Option<SampleCurve>,
    user_folder: Option<PathBuf>,
    draft: Option<FitBuilder>,
}

struct UserFunction {
    path: PathBuf,
    definition: FdfFunction,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Selection {
    BuiltIn(usize),
    User(usize),
}

struct SampleCurve {
    function: String,
    points: Option<Vec<(f64, f64)>>,
}

impl FitOrganizer {
    pub fn new(user_folder: Option<&Path>) -> Self {
        FitOrganizer {
            functions: sheaf_core::fitting::builtin_functions(),
            user_functions: user_folder.map(user_functions).unwrap_or_default(),
            selected: None,
            show_sample: false,
            sample: None,
            user_folder: user_folder.map(Path::to_path_buf),
            draft: None,
        }
    }
    /// The categories in library order, each once.
    pub fn categories(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for f in &self.functions {
            if !out.contains(&f.category) {
                out.push(f.category.clone());
            }
        }
        out
    }

    /// Shows the window; false when it was closed.
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        let mut open = true;
        let mut close = false;
        egui::Window::new("Fitting Function Organizer")
            .id(egui::Id::new("fit_organizer"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.user_folder.is_some() && self.draft.is_none(),
                            egui::Button::new("New Function"),
                        )
                        .on_disabled_hover_text(if self.draft.is_some() {
                            "Save or cancel the current new function first."
                        } else {
                            "No fitting-function folder is available."
                        })
                        .clicked()
                    {
                        self.draft = Some(FitBuilder::default());
                    }
                    if ui
                        .add_enabled(
                            self.draft.is_none() && matches!(self.selected, Some(Selection::BuiltIn(_))),
                            egui::Button::selectable(self.show_sample, "Sample Curve"),
                        )
                        .clicked()
                    {
                        self.show_sample = !self.show_sample;
                    }
                });
                let details = ui.horizontal_top(|ui| {
                    ui.add_enabled_ui(self.draft.is_none(), |ui| self.show_catalogs(ui));
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_min_width(360.0);
                        if self.draft.is_some() {
                            self.show_new(ui);
                        } else {
                            self.show_definition(ui);
                        }
                    });
                });
                if self.draft.is_none()
                    && self.show_sample
                    && let Some(Selection::BuiltIn(index)) = self.selected
                {
                    let function = &self.functions[index].name;
                    if self.sample.as_ref().is_none_or(|sample| sample.function != *function) {
                        self.sample = Some(SampleCurve { function: function.clone(), points: sample_points(function) });
                    }
                    if let Some(points) = self.sample.as_ref().and_then(|sample| sample.points.as_deref()) {
                        let color = ui.visuals().selection.stroke.color;
                        let series: Vec<_> = points
                            .split(|(_, y)| !y.is_finite())
                            .filter(|segment| !segment.is_empty())
                            .map(|segment| {
                                let kind = if segment.len() == 1 { Series::Dots } else { Series::Line };
                                (segment, kind, color)
                            })
                            .collect();
                        draw_xy(ui, egui::vec2(details.response.rect.width().min(640.0), 120.0), &series, false);
                    } else {
                        ui.label("No sample curve is available for this function.");
                    }
                }
                if ui.button("Close").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
            });
        open && !close
    }

    fn show_catalogs(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.set_width(220.0);
            let height = if self.user_functions.is_empty() { 380.0 } else { 265.0 };
            egui::ScrollArea::vertical().id_salt("fit_org_tree").max_height(height).show(ui, |ui| {
                for category in self.categories() {
                    egui::CollapsingHeader::new(&category).show(ui, |ui| {
                        for (index, function) in
                            self.functions.iter().enumerate().filter(|(_, f)| f.category == category)
                        {
                            let selection = Selection::BuiltIn(index);
                            if ui.selectable_label(self.selected == Some(selection), &function.name).clicked() {
                                self.selected = Some(selection);
                            }
                        }
                    });
                }
            });
            if !self.user_functions.is_empty() {
                egui::CollapsingHeader::new("User Defined").show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("fit_org_user_functions").max_height(94.0).show(ui, |ui| {
                        for (index, entry) in self.user_functions.iter().enumerate() {
                            let selection = Selection::User(index);
                            if ui
                                .selectable_label(self.selected == Some(selection), &entry.definition.name)
                                .on_hover_text(entry.path.display().to_string())
                                .clicked()
                            {
                                self.selected = Some(selection);
                            }
                        }
                    });
                });
            }
        });
    }

    fn show_new(&mut self, ui: &mut egui::Ui) {
        let Some(draft) = &mut self.draft else { return };
        draft.fields(ui);
        let mut save = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            save = ui.button("Save").clicked();
            cancel = ui.button("Cancel").clicked();
        });
        if cancel {
            self.draft = None;
        } else if save {
            self.save_draft();
        }
    }

    fn save_draft(&mut self) {
        let Some(draft) = &self.draft else { return };
        let result = self
            .user_folder
            .as_deref()
            .ok_or_else(|| "No fitting-function folder is available.".to_string())
            .and_then(|folder| save_new_function(folder, draft));
        match result {
            Ok(path) => {
                self.user_functions = self.user_folder.as_deref().map(user_functions).unwrap_or_default();
                self.selected = self.user_functions.iter().position(|entry| entry.path == path).map(Selection::User);
                self.draft = None;
                self.show_sample = false;
                self.sample = None;
            }
            Err(problem) => {
                if let Some(draft) = &mut self.draft {
                    draft.problem = Some(problem);
                }
            }
        }
    }

    fn show_definition(&self, ui: &mut egui::Ui) {
        let Some(selection) = self.selected else {
            ui.weak("Pick a function to see its definition.");
            return;
        };
        egui::Grid::new("fit_org_fields").num_columns(2).max_col_width(360.0).show(ui, |ui| {
            let mut row = |key: &str, value: String| {
                ui.label(RichText::new(key).strong());
                ui.add(egui::Label::new(value).wrap());
                ui.end_row();
            };
            let derived = match selection {
                Selection::BuiltIn(index) => {
                    let f = &self.functions[index];
                    row("Function Name", f.name.clone());
                    row("Category", f.category.clone());
                    row("Function Type", "Built-in".into());
                    row("Function Model", "Explicit".into());
                    row("Independent Variables", "x".into());
                    row("Dependent Variables", "y".into());
                    row("Parameter Names", f.params.join(","));
                    row("Function Form", "Expression".into());
                    row(
                        "Function",
                        f.formula.as_ref().map_or("(computed by Sheaf, no formula)".into(), |e| format!("y = {e}")),
                    );
                    row("Peak Function", if f.category == "Peak Functions" { "Yes" } else { "No" }.into());
                    &f.derived
                }
                Selection::User(index) => {
                    let entry = &self.user_functions[index];
                    let f = &entry.definition;
                    row("Function Name", f.name.clone());
                    row("File Name (.FDF)", entry.path.display().to_string());
                    row("Brief Description", f.description.clone().unwrap_or_else(|| "-".into()));
                    row("Function Type", "User-defined".into());
                    row("Independent Variables", f.independent.join(","));
                    row("Dependent Variables", f.dependent.join(","));
                    row("Parameter Names", f.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(","));
                    let function = f.formula.as_ref().map_or_else(
                        || f.formula_note.as_deref().unwrap_or("No expression in this file.").to_string(),
                        |formula| format!("{} = {formula}", f.dependent.first().map_or("y", String::as_str)),
                    );
                    row("Function", function);
                    &f.derived
                }
            };
            let derived = derived.iter().map(|(n, e)| format!("{n} = {e}")).collect::<Vec<_>>();
            row("Derived Parameters", if derived.is_empty() { "-".into() } else { derived.join("\n") });
        });
    }

    #[cfg(test)]
    pub(crate) fn preview_for_test(&self) -> Option<(&str, usize)> {
        let sample = self.sample.as_ref()?;
        Some((&sample.function, sample.points.as_ref()?.len()))
    }

    #[cfg(test)]
    pub(crate) fn new_function_for_test(&mut self) -> Option<&mut FitBuilder> {
        self.draft.as_mut()
    }
}

/// New Function creates a file exclusively; existing definitions are never replaced here.
fn save_new_function(folder: &Path, draft: &FitBuilder) -> Result<PathBuf, String> {
    let text = draft.build()?;
    let name = draft.name.trim();
    std::fs::create_dir_all(folder).map_err(|error| format!("Cannot open the fitting-function folder: {error}"))?;
    let path = folder.join(format!("{name}.FDF"));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("A function named {name} already exists. Choose another name.")
        } else {
            format!("Cannot save {name}: {error}")
        }
    })?;
    let result = file.write_all(text.as_bytes()).and_then(|_| file.sync_all());
    drop(file);
    if let Err(error) = result {
        let _ = std::fs::remove_file(&path);
        return Err(format!("Cannot save {name}: {error}"));
    }
    Ok(path)
}

fn user_functions(folder: &Path) -> Vec<UserFunction> {
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("fdf")))
        .filter(|path| path.is_file())
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let definition = parse_fdf(&text).ok()?;
            Some(UserFunction { path, definition })
        })
        .collect();
    files.sort_by_cached_key(|entry| (entry.definition.name.to_ascii_lowercase(), entry.path.clone()));
    files
}

fn sample_points(name: &str) -> Option<Vec<(f64, f64)>> {
    let function = library::get(name)?;
    let (from, to, count) = simulate::default_range(&function);
    let xs = simulate::x_values(from, to, count, simulate::Spacing::Linear).ok()?;
    let ys = simulate::simulate(&function, &simulate::initial_params(&function), &xs).ok()?;
    Some(xs.into_iter().zip(ys).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_is_listed_by_category_with_gauss_among_the_peaks() {
        let o = FitOrganizer::new(None);
        let cats = o.categories();
        assert!(cats.iter().any(|c| c == "Peak Functions"), "{cats:?}");
        let gauss = o.functions.iter().find(|f| f.name == "Gauss").expect("Gauss is built in");
        assert_eq!(gauss.category, "Peak Functions");
        assert_eq!(gauss.params, ["y0", "xc", "w", "A"], "Origin's Parameter Names y0,xc,w,A");
    }

    #[test]
    fn sample_curves_evaluate_the_builtin_defaults() {
        let points = sample_points("Gauss").unwrap();
        assert_eq!(points.first().unwrap().0, -1.0);
        assert_eq!(points.last().unwrap().0, 5.0);
        let (x, y) = points.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        assert!((x - 2.0).abs() < 0.02);
        assert!((y - 3.66).abs() < 0.01);
        assert!(sample_points("missing function").is_none());
    }
}
