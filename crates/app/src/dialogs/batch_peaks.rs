//! Analysis > Peaks and Baseline > Batch Peak Analysis Using Theme... (T169): pick a saved Peak Analyzer
//! theme and run it on many curves at once. The window only asks; the app runs the analysis. Rules:
//! `docs/spec/analysis-tools.md`, "Peak Analyzer themes and batch peak analysis".

use crate::buttons::{PushButton as _, push};
use argos_core::ColumnId;
use argos_core::analysis::{BaselineStat, ChainBaseline, FindMethod, PeakChainSpec, PeakShape};
use argos_core::format::format_general;
use argos_io::peak_themes::PeakTheme;
use eframe::egui::{self, RichText};

/// What a saved theme does, in short lines for the window (T352): the baseline, the peak search, the
/// regions (only when there are some), the integration and the fit. Words only, no numbers but those
/// of the settings; Argos's own wording.
pub fn theme_summary(spec: &PeakChainSpec) -> Vec<String> {
    let baseline = match &spec.chain.baseline {
        ChainBaseline::None => "none".to_string(),
        ChainBaseline::Constant(v) => format!("constant {}", format_general(*v, 6)),
        ChainBaseline::EndPoints => "line through the end points".to_string(),
        ChainBaseline::Anchors(points, _) => format!("{} picked anchor points", points.len()),
        ChainBaseline::AutoMinima(n) => format!("{n} lowest points"),
        ChainBaseline::ConstantStat(stat) => match stat {
            BaselineStat::Minimum => "minimum of the data".to_string(),
            BaselineStat::Maximum => "maximum of the data".to_string(),
            BaselineStat::Mean => "mean of the data".to_string(),
            BaselineStat::Median => "median of the data".to_string(),
        },
        ChainBaseline::SecondDerivative { points, .. } => {
            format!("up to {points} anchors by the 2nd derivative")
        }
        ChainBaseline::Als(_) => "asymmetric least squares".to_string(),
        ChainBaseline::EndPointsWeighted { .. } => "weighted end points".to_string(),
        ChainBaseline::Line { .. } => "straight line".to_string(),
        ChainBaseline::MinMax => "minimum or maximum".to_string(),
        ChainBaseline::Xps(_) => "XPS (Shirley or Tougaard)".to_string(),
    };
    let mut lines = vec![format!("Baseline: {baseline}")];
    let find = &spec.chain.find;
    let search = if !spec.centers.is_empty() {
        format!("{} given centres", spec.centers.len())
    } else {
        match find.method {
            FindMethod::LocalMax => "local maximum".to_string(),
            FindMethod::Window => "window search".to_string(),
            FindMethod::FirstDerivative => "first derivative".to_string(),
            FindMethod::SecondDerivative => "second derivative".to_string(),
        }
    };
    let deconvolved = match &find.fsd {
        Some(f) => format!(
            ", on the Fourier self-deconvolved curve (width {}, factor {})",
            format_general(f.fwhm, 6),
            format_general(f.enhancement, 6)
        ),
        None => String::new(),
    };
    lines.push(format!("Peaks: {search}{deconvolved}"));
    if !spec.regions.is_empty() {
        let regions: Vec<String> = spec
            .regions
            .iter()
            .map(|(a, b)| format!("{} to {}", format_general(*a, 6), format_general(*b, 6)))
            .collect();
        lines.push(format!("Regions: {}", regions.join("; ")));
    }
    lines.push(format!("Integration: {}", if spec.integrate { "yes" } else { "no" }));
    let fit = spec.fit.as_ref().map_or("none".to_string(), |f| fit_shapes(f.shape, &f.shapes));
    lines.push(format!("Fit: {fit}"));
    lines
}

/// The shape of the fitted peaks in words (T352): the one shape, or, when the window set a function
/// per peak that differs from it, those functions in the order found and the shape of the others.
fn fit_shapes(shape: PeakShape, shapes: &[PeakShape]) -> String {
    if shapes.iter().all(|s| *s == shape) {
        return shape.name().to_string();
    }
    let named: Vec<&str> = shapes.iter().map(|s| s.name()).collect();
    format!("{}; other peaks {}", named.join(", "), shape.name())
}

/// What the window asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchPeaksOutcome {
    Open,
    Closed,
    /// Run the theme of this name on the window's columns.
    Run(String),
}

/// The Batch Peak Analysis window.
pub struct BatchPeaksDialog {
    themes: Vec<PeakTheme>,
    theme: usize,
    /// The curves (Y columns) the analysis runs on, and how the window names them.
    pub columns: Vec<ColumnId>,
    names: String,
    /// What the theme file says when it holds a theme this version cannot read (T352).
    problem: Option<String>,
    error: Option<String>,
}

impl BatchPeaksDialog {
    pub fn new(themes: Vec<PeakTheme>, columns: Vec<ColumnId>, names: String, problem: Option<String>) -> Self {
        BatchPeaksDialog { themes, theme: 0, columns, names, problem, error: None }
    }

    pub fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }

    pub fn show(&mut self, ctx: &egui::Context) -> BatchPeaksOutcome {
        let mut outcome = BatchPeaksOutcome::Open;
        let mut open = true;
        egui::Window::new("Batch Peak Analysis")
            .id(egui::Id::new("batch_peak_analysis"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                if self.themes.is_empty() {
                    ui.weak(
                        "No Peak Analyzer theme is saved. Open the Peak Analyzer, set it up and use Save as Theme.",
                    );
                } else {
                    ui.horizontal(|ui| {
                        ui.label("Theme");
                        let current = self.themes.get(self.theme).map(|t| t.name.clone()).unwrap_or_default();
                        egui::ComboBox::from_id_salt("batch_peak_theme").selected_text(current).show_ui(ui, |ui| {
                            for (i, theme) in self.themes.iter().enumerate() {
                                ui.selectable_value(&mut self.theme, i, &theme.name);
                            }
                        });
                    });
                    if let Some(theme) = self.themes.get(self.theme) {
                        for line in theme_summary(&theme.spec) {
                            ui.weak(line);
                        }
                    }
                }
                if let Some(p) = &self.problem {
                    ui.weak(p);
                }
                ui.label(format!("Curves ({}): {}", self.columns.len(), self.names));
                ui.weak("Each curve is analysed with the theme's settings; the results go to one new sheet.");
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e).color(egui::Color32::from_rgb(190, 30, 30)));
                }
                ui.horizontal(|ui| {
                    let ready = !self.themes.is_empty() && !self.columns.is_empty();
                    if ui.add_enabled(ready, push(egui::Button::new("OK"))).clicked() {
                        outcome = BatchPeaksOutcome::Run(self.themes[self.theme].name.clone());
                    }
                    if ui.push_button("Cancel").clicked() {
                        outcome = BatchPeaksOutcome::Closed;
                    }
                });
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    outcome = BatchPeaksOutcome::Closed;
                }
            });
        if !open { BatchPeaksOutcome::Closed } else { outcome }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::analysis::{ChainOptions, FitBaseline, PeakFitSpec};

    fn plain() -> PeakChainSpec {
        PeakChainSpec {
            chain: ChainOptions::default(),
            integrate: false,
            fit: None,
            centers: Vec::new(),
            regions: Vec::new(),
            integral: Default::default(),
        }
    }

    #[test]
    fn the_summary_names_the_deconvolution_the_regions_and_no_fit() {
        let mut spec = plain();
        spec.chain.find.fsd = Some(Default::default());
        if let Some(f) = spec.chain.find.fsd.as_mut() {
            f.fwhm = 2.0;
            f.enhancement = 3.0;
        }
        spec.regions = vec![(1.0, 5.0), (6.0, 9.0)];
        let text = theme_summary(&spec).join("\n");
        assert!(text.contains("on the Fourier self-deconvolved curve (width 2, factor 3)"), "{text}");
        assert!(text.contains("Regions: 1 to 5; 6 to 9"), "{text}");
        assert!(text.contains("Fit: none") && text.contains("Integration: no"), "{text}");
    }

    #[test]
    fn the_summary_names_a_function_per_peak_that_differs_from_the_fit_shape() {
        let mut spec = plain();
        let fit = PeakFitSpec {
            shapes: vec![PeakShape::Lorentz],
            ..PeakFitSpec::of(PeakShape::Gauss, FitBaseline::Constant)
        };
        spec.fit = Some(fit);
        let text = theme_summary(&spec).join("\n");
        assert!(text.contains("Fit: Lorentz; other peaks Gauss"), "{text}");
        if let Some(f) = spec.fit.as_mut() {
            f.shapes = vec![PeakShape::Gauss];
        }
        assert!(theme_summary(&spec).contains(&"Fit: Gauss".to_string()), "the same shape everywhere is named once");
    }

    #[test]
    fn a_plain_theme_has_no_regions_line() {
        let text = theme_summary(&plain()).join("\n");
        assert!(text.contains("Baseline: none") && text.contains("Peaks: local maximum"), "{text}");
        assert!(!text.contains("Regions"), "{text}");
        assert!(!text.contains("self-deconvolved"), "{text}");
    }
}
