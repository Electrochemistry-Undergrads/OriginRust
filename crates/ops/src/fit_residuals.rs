//! Residual analysis of a fit (`docs/spec/fitting-residuals.md`): the options of the command line and of the MCP server.

use anyhow::{Result, bail};
use argos_core::fitting::{ResidualColumn, ResidualOptions, ResidualOutcome, ResidualPlot, ResidualType};
use clap::{Args, ValueEnum};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A column beside the regular residuals.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum ResidualColumnKind {
    /// The residual divided by the standard deviation of the fit.
    Standardized,
    /// The residual divided by its own standard error (internally studentized).
    Studentized,
    /// Studentized with the fit made without the point (externally studentized).
    Deleted,
    /// The pull of the point on its own fitted value, from 0 to 1.
    Leverage,
    /// Cook's distance: how far the fitted values move without the point.
    Cook,
    /// Atkinson's T.
    Atkinson,
}

/// The residual that the plots show.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum ResidualKind {
    #[default]
    Regular,
    Standardized,
    Studentized,
    Deleted,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum ResidualPlotKind {
    /// Against the independent variable (each of them with --regress).
    Independent,
    Histogram,
    /// Against the fitted values.
    Predicted,
    /// Against the row number.
    Order,
    /// Each residual against the one before it.
    Lag,
    /// Normal probability plot.
    Normal,
    /// All six.
    All,
}

/// What to report beyond the regular residuals.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ResidualSpec {
    pub columns: Vec<ResidualColumnKind>,
    pub outliers: bool,
    pub lack_of_fit: bool,
    /// R value, Root-MSE and norm of residuals.
    pub statistics: bool,
    pub plot_type: ResidualKind,
    pub plots: Vec<ResidualPlotKind>,
    pub separate_graphs: bool,
}

impl ResidualSpec {
    /// The request of the core; each entry once, in the order of the dialog.
    pub fn options(&self) -> ResidualOptions {
        let has = |k| self.columns.contains(&k);
        let column = |c: &ResidualColumn| match c {
            ResidualColumn::Standardized => has(ResidualColumnKind::Standardized),
            ResidualColumn::Studentized => has(ResidualColumnKind::Studentized),
            ResidualColumn::Deleted => has(ResidualColumnKind::Deleted),
            ResidualColumn::Leverage => has(ResidualColumnKind::Leverage),
            ResidualColumn::Cook => has(ResidualColumnKind::Cook),
            ResidualColumn::Atkinson => has(ResidualColumnKind::Atkinson),
        };
        let draws = |k| self.plots.contains(&k) || self.plots.contains(&ResidualPlotKind::All);
        let plot = |p: &ResidualPlot| match p {
            ResidualPlot::Independent => draws(ResidualPlotKind::Independent),
            ResidualPlot::Histogram => draws(ResidualPlotKind::Histogram),
            ResidualPlot::Predicted => draws(ResidualPlotKind::Predicted),
            ResidualPlot::Order => draws(ResidualPlotKind::Order),
            ResidualPlot::Lag => draws(ResidualPlotKind::Lag),
            ResidualPlot::Normal => draws(ResidualPlotKind::Normal),
        };
        ResidualOptions {
            columns: ResidualColumn::ALL.into_iter().filter(column).collect(),
            outliers: self.outliers,
            lack_of_fit: self.lack_of_fit,
            r_value: self.statistics,
            root_mse: self.statistics,
            norm: self.statistics,
            plot_type: match self.plot_type {
                ResidualKind::Regular => ResidualType::Regular,
                ResidualKind::Standardized => ResidualType::Standardized,
                ResidualKind::Studentized => ResidualType::Studentized,
                ResidualKind::Deleted => ResidualType::Deleted,
            },
            plots: ResidualPlot::ALL.into_iter().filter(plot).collect(),
            separate_graphs: self.separate_graphs,
        }
    }

    /// Refuses options without an effect. `other` names what the fit does instead of fitting one curve.
    pub(crate) fn check(&self, other: Option<&str>) -> Result<()> {
        if self.plots.is_empty() && (self.plot_type != ResidualKind::Regular || self.separate_graphs) {
            bail!("--residual-type and --separate-residual-plots belong to --residual-plots; add it");
        }
        if let Some(name) = other
            && !self.options().is_empty()
        {
            bail!("the residual analysis belongs to one fit and does not work with {name}");
        }
        Ok(())
    }
}

/// The options of `argos fit`.
#[derive(Args, Debug)]
pub struct ResidualArgs {
    /// Residuals and influence measures to add as columns beside the data, comma-separated: standardized,
    /// studentized, deleted (studentized with the fit made without the point), leverage, cook, atkinson.
    #[arg(long, value_enum, value_delimiter = ',', value_name = "KINDS")]
    pub residuals: Vec<ResidualColumnKind>,
    /// List the points whose studentized residual is beyond 2, in the output and in a FitOutliers sheet.
    /// They stay in the fit (--rout leaves outliers out).
    #[arg(long)]
    pub outliers: bool,
    /// Lack-of-fit test: compares the scatter about the curve with the scatter of points that share an X
    /// value. It needs repeated X values.
    #[arg(long)]
    pub lack_of_fit: bool,
    /// Add the R value, Root-MSE (SD) and norm of residuals to the statistics.
    #[arg(long)]
    pub more_statistics: bool,
    /// Residual plots in a new graph, comma-separated: independent, histogram, predicted, order, lag, normal,
    /// or all. Their data goes to a FitResidual sheet.
    #[arg(long, value_enum, value_delimiter = ',', value_name = "PLOTS")]
    pub residual_plots: Vec<ResidualPlotKind>,
    /// The residual that --residual-plots shows.
    #[arg(long, value_enum, default_value_t = ResidualKind::Regular, value_name = "KIND")]
    pub residual_type: ResidualKind,
    /// A graph of its own for every residual plot, instead of one graph with panels.
    #[arg(long)]
    pub separate_residual_plots: bool,
    /// Write the graph with the residual plots as a figure (formats as for --plot; --dpi applies). With
    /// several columns, only the first one is drawn.
    #[arg(long, value_name = "FIGURE", requires = "residual_plots", conflicts_with = "separate_residual_plots")]
    pub residual_figure: Option<PathBuf>,
}

impl ResidualArgs {
    pub fn spec(&self) -> ResidualSpec {
        ResidualSpec {
            columns: self.residuals.clone(),
            outliers: self.outliers,
            lack_of_fit: self.lack_of_fit,
            statistics: self.more_statistics,
            plot_type: self.residual_type,
            plots: self.residual_plots.clone(),
            separate_graphs: self.separate_residual_plots,
        }
    }
}

/// The outliers as a table: headings and rows, with the names of the independent variables `x` and of `y`.
pub fn outlier_table(o: &ResidualOutcome, x: &[String], y: &str) -> Option<(Vec<String>, Vec<Vec<f64>>)> {
    let found = o.outliers.as_ref()?;
    let head = std::iter::once("Row")
        .chain(x.iter().map(String::as_str))
        .chain([y, "Fitted", "Regular Residual", "Standardized Residual", "Studentized Residual"])
        .map(String::from)
        .collect();
    let row = |o: &argos_core::fitting::residuals::Outlier| {
        std::iter::once(o.row as f64)
            .chain(o.x.iter().copied())
            .chain([o.y, o.fitted, o.regular, o.standardized, o.studentized])
            .collect()
    };
    Some((head, found.iter().map(row).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_ordered_and_all_means_all() {
        let s = ResidualSpec {
            columns: vec![ResidualColumnKind::Cook, ResidualColumnKind::Standardized, ResidualColumnKind::Cook],
            plots: vec![ResidualPlotKind::Lag, ResidualPlotKind::All],
            ..Default::default()
        };
        let o = s.options();
        assert_eq!(o.columns, [ResidualColumn::Standardized, ResidualColumn::Cook]);
        assert_eq!(o.plots, ResidualPlot::ALL);
        assert!(!o.outliers && !o.r_value && !o.separate_graphs);
        assert!(ResidualSpec::default().options().is_empty());
    }

    #[test]
    fn options_without_an_effect_are_refused() {
        let s = ResidualSpec { plot_type: ResidualKind::Deleted, ..Default::default() };
        assert!(s.check(None).unwrap_err().to_string().contains("--residual-plots"));
        let s = ResidualSpec { outliers: true, ..Default::default() };
        assert!(s.check(None).is_ok());
        assert!(s.check(Some("--rank")).unwrap_err().to_string().contains("--rank"));
        assert!(ResidualSpec::default().check(Some("--rank")).is_ok());
    }
}
