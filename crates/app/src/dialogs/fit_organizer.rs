//! Tools > Fitting Function Organizer (F9, T105): the built-in fit functions by category, read-only, as
//! Origin 2016's organizer shows its library (measured 2026-11-16: a tree of categories and functions; for
//! a function Function Name, File Name, Brief Description, References, Function Type Built-in, Function
//! Model Explicit, Independent Variables x, Dependent Variables y, Parameter Names, Function Form
//! Expression, Function, Peak Function; Equation, Sample Curve and Hints tabs). Rules in
//! `docs/spec/fitting.md`, "Fitting Function Organizer".

use super::fit::{Series, draw_xy};
use eframe::egui::{self, RichText};
use sheaf_core::fitting::FunctionInfo;
use sheaf_fit::{library, simulate};

pub struct FitOrganizer {
    functions: Vec<FunctionInfo>,
    pub selected: Option<String>,
    show_sample: bool,
    sample: Option<SampleCurve>,
}

struct SampleCurve {
    function: String,
    points: Option<Vec<(f64, f64)>>,
}

impl Default for FitOrganizer {
    fn default() -> Self {
        FitOrganizer {
            functions: sheaf_core::fitting::builtin_functions(),
            selected: None,
            show_sample: false,
            sample: None,
        }
    }
}

impl FitOrganizer {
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
                            self.selected.is_some(),
                            egui::Button::selectable(self.show_sample, "Sample Curve"),
                        )
                        .clicked()
                    {
                        self.show_sample = !self.show_sample;
                    }
                });
                let details = ui.horizontal_top(|ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("fit_org_tree")
                        .max_height(380.0)
                        .max_width(220.0)
                        .min_scrolled_width(220.0)
                        .show(ui, |ui| {
                            for cat in self.categories() {
                                egui::CollapsingHeader::new(&cat).default_open(false).show(ui, |ui| {
                                    for f in self.functions.iter().filter(|f| f.category == cat) {
                                        let on = self.selected.as_deref() == Some(f.name.as_str());
                                        if ui.selectable_label(on, &f.name).clicked() {
                                            self.selected = Some(f.name.clone());
                                        }
                                    }
                                });
                            }
                        });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_min_width(360.0);
                        match self.selected.as_ref().and_then(|n| self.functions.iter().find(|f| &f.name == n)) {
                            None => {
                                ui.weak("Pick a function to see its definition.");
                            }
                            Some(f) => {
                                egui::Grid::new("fit_org_fields").num_columns(2).max_col_width(360.0).show(ui, |ui| {
                                    let mut row = |k: &str, v: String| {
                                        ui.label(RichText::new(k).strong());
                                        ui.add(egui::Label::new(v).wrap());
                                        ui.end_row();
                                    };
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
                                        f.formula
                                            .as_ref()
                                            .map_or("(computed by Sheaf, no formula)".into(), |e| format!("y = {e}")),
                                    );
                                    row(
                                        "Peak Function",
                                        if f.category == "Peak Functions" { "Yes" } else { "No" }.into(),
                                    );
                                    let derived =
                                        f.derived.iter().map(|(n, e)| format!("{n} = {e}")).collect::<Vec<_>>();
                                    row(
                                        "Derived Parameters",
                                        if derived.is_empty() { "-".into() } else { derived.join("\n") },
                                    );
                                });
                            }
                        }
                    });
                });
                if self.show_sample
                    && let Some(function) = &self.selected
                {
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

    #[cfg(test)]
    pub(crate) fn preview_for_test(&self) -> Option<(&str, usize)> {
        let sample = self.sample.as_ref()?;
        Some((&sample.function, sample.points.as_ref()?.len()))
    }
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
        let o = FitOrganizer::default();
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
