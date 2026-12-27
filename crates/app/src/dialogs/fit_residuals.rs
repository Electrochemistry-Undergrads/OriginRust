//! The residual controls of the Fit window and of Multiple Linear Regression (T799, `docs/spec/fitting-residuals.md`):
//! further statistics, residuals and influence measures as columns, and the residual plots.

use argos_core::fitting::{ResidualColumn, ResidualOptions, ResidualOutcome, ResidualPlot, ResidualType};
use eframe::egui;

/// What the kind of fit allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Allowed {
    Everything,
    /// A global fit: no lack-of-fit test.
    NoLackOfFit,
    /// A straight line with X errors or an orthogonal distance regression: the regular residuals only.
    RegularOnly,
    /// A concatenated fit (T836): the summary statistics, and the lack-of-fit test where `lack_of_fit` is set
    /// (not for a joined fit with X errors). No columns, outliers or residual plots: they need the rows of each column.
    SummaryOnly {
        lack_of_fit: bool,
    },
    /// A surface fit.
    Nothing,
}

impl Allowed {
    fn others(self) -> bool {
        matches!(self, Allowed::Everything | Allowed::NoLackOfFit)
    }

    /// Whether the lack-of-fit test is allowed.
    fn lack_of_fit(self) -> bool {
        matches!(self, Allowed::Everything | Allowed::SummaryOnly { lack_of_fit: true })
    }

    /// Whether the residual plots are allowed: the regular residuals of a fit with X errors are plotted, a
    /// concatenated fit has no plots.
    fn plots(self) -> bool {
        !matches!(self, Allowed::Nothing | Allowed::SummaryOnly { .. })
    }

    fn why_not(self) -> &'static str {
        match self {
            Allowed::NoLackOfFit => "Not available for a global fit.",
            Allowed::SummaryOnly { .. } => "Not available for a concatenated fit.",
            Allowed::Nothing => "Not available for a surface fit.",
            _ => "Not available for a fit with errors of X.",
        }
    }
}

/// The options as the controls hold them. What the kind of fit does not allow stays ticked and is greyed.
#[derive(Debug, Clone, Default)]
pub(super) struct ResidualControls(ResidualOptions);

impl ResidualControls {
    /// The options that the fit gets.
    pub fn options(&self, allowed: Allowed) -> ResidualOptions {
        let mut o = self.0.clone();
        if allowed == Allowed::Nothing {
            return ResidualOptions::default();
        }
        o.lack_of_fit &= allowed.lack_of_fit();
        if !allowed.others() {
            o.columns.clear();
            o.outliers = false;
            o.plot_type = ResidualType::Regular;
        }
        if !allowed.plots() {
            o.plots.clear();
        }
        o.columns.sort_by_key(|c| ResidualColumn::ALL.iter().position(|a| a == c));
        o.plots.sort_by_key(|p| ResidualPlot::ALL.iter().position(|a| a == p));
        o
    }

    /// Test hook: the residual plots that are ticked (as the boxes of the Residual Plots page would leave them).
    #[cfg(test)]
    pub fn set_plots_for_test(&mut self, plots: Vec<ResidualPlot>) {
        self.0.plots = plots;
    }

    /// The statistics and tests of Origin's Quantities group.
    pub fn quantities_ui(&mut self, ui: &mut egui::Ui, allowed: Allowed) {
        let any = allowed != Allowed::Nothing;
        let o = &mut self.0;
        tick(ui, any, allowed, &mut o.r_value, "R Value", "The square root of R-square.");
        tick(ui, any, allowed, &mut o.root_mse, "Root-MSE (SD)", "The square root of the reduced chi-square.");
        tick(ui, any, allowed, &mut o.norm, "Norm of Residuals", "The square root of the residual sum of squares.");
        tick(
            ui,
            allowed.lack_of_fit(),
            allowed,
            &mut o.lack_of_fit,
            "Lack of Fit Test",
            "Compares the scatter about the curve with the scatter of points that share an X value. It needs repeated X \
             values.",
        );
        tick(
            ui,
            allowed.others(),
            allowed,
            &mut o.outliers,
            "Outliers",
            "Lists the points whose studentized residual is beyond 2. They stay in the fit.",
        );
    }

    /// The columns beside the data (Origin's Residual Analysis).
    pub fn columns_ui(&mut self, ui: &mut egui::Ui, allowed: Allowed) {
        for column in ResidualColumn::ALL {
            let hover = match column {
                ResidualColumn::Standardized => "The residual divided by the standard deviation of the fit.",
                ResidualColumn::Studentized => "The residual divided by its own standard error.",
                ResidualColumn::Deleted => {
                    "Studentized, with the standard deviation of the fit made without the point."
                }
                ResidualColumn::Leverage => "How strongly a point pulls its own fitted value, from 0 to 1.",
                ResidualColumn::Cook => "How far the fitted values move without the point.",
                ResidualColumn::Atkinson => "A form of Cook's distance made from the studentized deleted residual.",
            };
            tick_in_list(ui, allowed.others(), allowed, &mut self.0.columns, column, column.label(), hover);
        }
        ui.weak("Each is a column beside the regular residuals, which every fit writes.");
    }

    /// The Residual Plots page.
    pub fn plots_ui(&mut self, ui: &mut egui::Ui, allowed: Allowed) {
        if allowed == Allowed::Nothing {
            ui.weak("Residual plots are not offered for a surface fit.");
            return;
        }
        let mut shown = if allowed.others() { self.0.plot_type } else { ResidualType::Regular };
        ui.add_enabled_ui(allowed.others(), |ui| {
            ui.horizontal(|ui| {
                ui.label("Residual Type");
                egui::ComboBox::from_id_salt("residual_type").selected_text(shown.label()).show_ui(ui, |ui| {
                    for t in ResidualType::ALL {
                        if ui.selectable_value(&mut shown, t, t.label()).clicked() {
                            self.0.plot_type = t;
                        }
                    }
                });
            });
        });
        for plot in ResidualPlot::ALL {
            let hover = match plot {
                ResidualPlot::Independent => "A pattern shows that the function does not follow the data.",
                ResidualPlot::Histogram => "Whether the residuals are spread like a bell.",
                ResidualPlot::Predicted => "Shows whether the scatter grows with the fitted value.",
                ResidualPlot::Order => "Against the worksheet row: shows a drift during the experiment.",
                ResidualPlot::Lag => "Each residual against the one before it: shows whether they are independent.",
                ResidualPlot::Normal => "Normally distributed residuals follow the line.",
            };
            tick_in_list(ui, allowed.plots(), allowed, &mut self.0.plots, plot, plot.label(), hover);
        }
        let mut together = !self.0.separate_graphs;
        if ui
            .add_enabled(
                self.0.plots.len() > 1,
                egui::Checkbox::new(&mut together, "Arrange Residual Plots in One Graph"),
            )
            .changed()
        {
            self.0.separate_graphs = !together;
        }
        ui.weak("The plotted values go to a FitResidual sheet.");
    }
}

fn tick(ui: &mut egui::Ui, enabled: bool, allowed: Allowed, on: &mut bool, label: &str, hover: &str) {
    let mut shown = *on && enabled;
    if ui
        .add_enabled(enabled, egui::Checkbox::new(&mut shown, label))
        .on_hover_text(hover)
        .on_disabled_hover_text(allowed.why_not())
        .changed()
    {
        *on = shown;
    }
}

fn tick_in_list<T: PartialEq>(
    ui: &mut egui::Ui,
    enabled: bool,
    allowed: Allowed,
    list: &mut Vec<T>,
    item: T,
    label: &str,
    hover: &str,
) {
    let was = list.contains(&item);
    let mut on = was;
    tick(ui, enabled, allowed, &mut on, label, hover);
    if on && !was {
        list.push(item);
    } else if was && !on {
        list.retain(|i| *i != item);
    }
}

/// The residual analysis in the Results Log.
pub fn result_lines(o: Option<&ResidualOutcome>) -> Vec<String> {
    let Some(o) = o else {
        return Vec::new();
    };
    let n = |v: f64| argos_core::format::format_general(v, 6);
    let mut lines: Vec<String> = o.statistics.iter().map(|(name, v)| format!("  {name} = {}", n(*v))).collect();
    if let Some(l) = &o.lack_of_fit {
        lines.push(format!(
            "  Lack of fit: F({}, {}) = {}, Prob>F = {}",
            l.lack_df,
            l.pure_df,
            n(l.f_value),
            n(l.prob_f)
        ));
    }
    if let Some(found) = &o.outliers {
        lines.push(
            "  Outliers (studentized residual beyond 2): ".to_string() + if found.is_empty() { "none" } else { "" },
        );
        lines.extend(found.iter().map(|p| format!("    row {}: {}", p.row, n(p.studentized))));
    }
    lines
}
