//! The options of 2D kernel density plots (T782; graphing spec 38) of `argos plot` and the MCP plot tool.

use crate::plot::{PlotSpec, Style};
use anyhow::{Result, anyhow, bail};
use argos_core::graph::{FieldKind, PlotKind};
use argos_core::kde2d::{Kde2dDensity, Kde2dMethod, Kde2dStyle};
use argos_core::template::Template;
use argos_core::{ColumnId, Project, WindowId};

/// Whether the request changes how the density is calculated or drawn.
fn has_settings(s: &Style) -> bool {
    s.kde_method.is_some()
        || s.kde_density.is_some()
        || s.kde_grid.is_some()
        || s.kde_points.is_some()
        || s.kde_interpolate.is_some()
        || s.kde_type.is_some()
        || s.kde_x_min.is_some()
        || s.kde_x_max.is_some()
        || s.kde_y_min.is_some()
        || s.kde_y_max.is_some()
}

/// `base` with the settings the request names.
fn style_with(s: &Style, base: Kde2dStyle) -> Result<Kde2dStyle> {
    let mut k = base;
    if let Some(m) = s.kde_method.as_deref().map(str::trim) {
        k.method = match m.to_ascii_lowercase().as_str() {
            "bivariate" => Kde2dMethod::Bivariate,
            "thumb" => Kde2dMethod::RuleOfThumb,
            _ => bail!("--kde-method {m}: choose bivariate or thumb"),
        };
    }
    if let Some(d) = s.kde_density.as_deref().map(str::trim) {
        k.density = match d.to_ascii_lowercase().as_str() {
            "exact" => Kde2dDensity::Exact,
            "binned" => Kde2dDensity::Binned,
            _ => bail!("--kde-density {d}: choose exact or binned"),
        };
    }
    if let Some(p) = &s.kde_points {
        k.points = p.parse().map_err(|_| anyhow!("--kde-points {p}: give a whole number of points, or all"))?;
    }
    if let Some(t) = s.kde_type.as_deref().map(str::trim) {
        k.set_kind(match t.to_ascii_lowercase().as_str() {
            "contour" => FieldKind::Contour,
            "image" => FieldKind::Cells,
            _ => bail!("--kde-type {t}: choose contour or image"),
        });
    }
    for (option, v) in [
        ("--kde-x-min", s.kde_x_min),
        ("--kde-x-max", s.kde_x_max),
        ("--kde-y-min", s.kde_y_min),
        ("--kde-y-max", s.kde_y_max),
    ] {
        if v.is_some_and(|v| !v.is_finite()) {
            bail!("{option} must be a number");
        }
    }
    k.grid = s.kde_grid.unwrap_or(k.grid);
    k.interpolate = s.kde_interpolate.unwrap_or(k.interpolate);
    k.x_min = s.kde_x_min.or(k.x_min);
    k.x_max = s.kde_x_max.or(k.x_max);
    k.y_min = s.kde_y_min.or(k.y_min);
    k.y_max = s.kde_y_max.or(k.y_max);
    Ok(k)
}

/// Refuses options that do not belong together.
pub(crate) fn validate(a: &PlotSpec) -> Result<()> {
    if a.template.as_deref().and_then(Template::from_name) == Some(Template::Kde2d) {
        if !a.y2.is_empty() {
            bail!("a 2D kernel density cannot have a right Y axis; leave out --y2 or choose another template");
        }
        if a.panels.is_some() || a.overlay || a.group.is_some() {
            bail!(
                "a 2D kernel density takes one Y column with its X column; leave out --panels, --group and extra input files"
            );
        }
    } else if a.graph.is_none() && (has_settings(&a.style) || a.style.kde_matrix) {
        bail!("the --kde-* options need -t kde-2d, or --graph with a 2D kernel density");
    }
    Ok(())
}

/// The 2D kernel density of the one Y column.
pub(crate) fn graph(project: &mut Project, ys: &[ColumnId], style: &Style) -> Result<WindowId> {
    let style = style_with(style, Kde2dStyle::default())?;
    Ok(project.plot_kde2d_with(ys, style)?)
}

/// The places (layer, plot) of the 2D kernel densities of a graph.
fn densities(project: &Project, graph: WindowId) -> Vec<(usize, usize)> {
    let layers = project.graph(graph).map_or(&[][..], |g| &g.layers);
    let plots = |l: usize| (0..layers[l].plots.len()).map(move |p| (l, p));
    (0..layers.len()).flat_map(plots).filter(|&(l, p)| layers[l].plots[p].kind == PlotKind::Kde2d).collect()
}

/// `--graph` and `argos export`: changes the 2D kernel densities of an existing graph. Nothing is changed where one of
/// them would have no density to show.
pub(crate) fn restyle(project: &mut Project, graph: WindowId, s: &Style) -> Result<()> {
    if !has_settings(s) {
        return Ok(());
    }
    if densities(project, graph).is_empty() {
        bail!("the --kde-* options need a graph with a 2D kernel density");
    }
    let mut layers = project.graph(graph).expect("it has layers").layers.clone();
    for layer in &mut layers {
        // Settings for an old plot can take away the plot of its points, which comes after it.
        let mut p = 0;
        while p < layer.plots.len() {
            if layer.plots[p].kind == PlotKind::Kde2d {
                layer.give_kde2d_settings(p);
                let plot = &mut layer.plots[p];
                let style = style_with(s, plot.decor.kde2d.unwrap_or_default())?;
                if let Some(x) = plot.x {
                    project.check_kde2d(x, plot.y, &style)?;
                }
                plot.decor.kde2d = Some(style);
            }
            p += 1;
        }
    }
    project.graph_mut(graph).expect("it has layers").layers = layers;
    Ok(())
}

/// The options for a graph that is only exported: `--kde-matrix` has no project to go into.
pub fn restyle_for_export(project: &mut Project, graph: WindowId, s: &Style) -> Result<()> {
    if s.kde_matrix {
        bail!(
            "--kde-matrix adds a matrix book to a project, and an export saves none; use argos plot with --graph and --save"
        );
    }
    restyle(project, graph, s)
}

/// `--kde-matrix`: the density of each plot as a new matrix book.
pub(crate) fn matrices(project: &mut Project, graph: WindowId, s: &Style) -> Result<()> {
    if s.kde_matrix {
        let places = densities(project, graph);
        if places.is_empty() {
            bail!("--kde-matrix needs a graph with a 2D kernel density");
        }
        for (l, p) in places {
            argos_plot::kde2d_matrix(project, graph, l, p)?;
        }
    }
    Ok(())
}
