//! The options of Wind Rose - Raw Data (T807; graphing spec 36) of `argos plot` and the MCP plot tool.

use crate::plot::{PlotSpec, Style};
use anyhow::{Result, anyhow, bail};
use argos_core::template::Template;
use argos_core::windrose::{WindBins, WindRoseOptions};
use argos_core::{ColumnId, Project, WindowId};

/// Whether the request names any wind rose option.
fn has_settings(s: &Style) -> bool {
    s.wind_sectors.is_some()
        || s.wind_labels.is_some()
        || s.wind_spoke.is_some()
        || s.wind_min.is_some()
        || s.wind_max.is_some()
        || s.wind_increment.is_some()
        || s.wind_ends.is_some()
        || s.wind_calm_circle.is_some()
        || s.wind_to.is_some()
        || s.wind_percent.is_some()
        || s.wind_subtotal.is_some()
}

/// The options the request names, over Origin's defaults.
fn options(s: &Style) -> Result<WindRoseOptions> {
    let mut o = WindRoseOptions::default();
    o.sectors = s.wind_sectors.unwrap_or(o.sectors);
    o.labels = s.wind_labels.unwrap_or(o.labels);
    if let Some(spoke) = s.wind_spoke.as_deref().map(str::trim) {
        o.paddle = match spoke.to_ascii_lowercase().as_str() {
            "sector" => false,
            "paddle" => true,
            _ => bail!("--wind-spoke {spoke}: choose sector or paddle"),
        };
    }
    o.minimum = s.wind_min;
    o.maximum = s.wind_max;
    o.bins = match (&s.wind_ends, s.wind_increment) {
        (Some(_), Some(_)) => bail!("give --wind-increment or --wind-ends, not both"),
        (Some(text), None) => WindBins::Ends(
            text.split([' ', ',', ';'])
                .filter(|t| !t.is_empty())
                .map(|t| t.parse().map_err(|_| anyhow!("--wind-ends: {t} is not a number")))
                .collect::<Result<_>>()?,
        ),
        (None, step) => WindBins::Increment(step),
    };
    o.calm_circle = s.wind_calm_circle.unwrap_or(false);
    o.blowing_to = s.wind_to.unwrap_or(false);
    o.percent = s.wind_percent.unwrap_or(false);
    o.subtotal = s.wind_subtotal.unwrap_or(false);
    o.check().map_err(|e| anyhow!("wind rose: {e}"))?;
    Ok(o)
}

/// Refuses the `--wind-*` options where no new Raw Data wind rose takes them.
pub(crate) fn validate(a: &PlotSpec) -> Result<()> {
    if !has_settings(&a.style) {
        return Ok(());
    }
    let raw = a.template.as_deref().and_then(Template::from_name) == Some(Template::WindRoseRaw);
    if !raw || a.graph.is_some() || a.panels.is_some() || a.overlay || a.group.is_some() || !a.y2.is_empty() {
        bail!(
            "the --wind-* options are for a new graph with -t wind-rose-raw from one speed column with its X column of directions"
        );
    }
    options(&a.style).map(|_| ())
}

/// The wind rose of the one speed column.
pub(crate) fn graph(project: &mut Project, ys: &[ColumnId], style: &Style) -> Result<WindowId> {
    Ok(project.plot_wind_rose_raw(ys, &options(style)?)?)
}

/// `argos export` has no new graph to bin.
pub fn refuse_for_export(s: &Style) -> Result<()> {
    if has_settings(s) {
        bail!("the --wind-* options make a new graph: use argos plot with -t wind-rose-raw");
    }
    Ok(())
}
