//! The histogram options of `argos plot` (`--hist-*`) and of MCP's style: Origin's Data and Distribution tabs
//! (graphing spec 14.37).

use anyhow::{Result, anyhow, bail};
use argos_calc::freq::BinSize;
use argos_calc::histogram::{MAX_BINS, bins};
use argos_core::distribution_look::{DistributionCurve, HistHeight, HistScale, share_histogram_scale};
use argos_core::graph::{HistogramStyle, Plot, PlotKind, StatPlot};
use argos_core::graph_style::RidgeBandwidth;
use argos_core::rowfilter::RowFilter;
use argos_core::{Project, WindowId};

use crate::plot::Style;

fn has_settings(s: &Style) -> bool {
    s.hist_height.is_some()
        || s.hist_bins.is_some()
        || s.hist_bin_size.is_some()
        || s.hist_begin.is_some()
        || s.hist_end.is_some()
        || s.hist_scale.is_some()
        || curve_settings(s)
}

fn curve_settings(s: &Style) -> bool {
    s.hist_curve.is_some()
        || !s.hist_params.is_empty()
        || s.hist_bandwidth.is_some()
        || s.hist_extend.is_some()
        || s.hist_fill
        || s.hist_table
        || s.hist_hide_bins
}

fn height(text: &str) -> Result<HistHeight> {
    Ok(match text.to_ascii_lowercase().as_str() {
        "count" => HistHeight::Count,
        "relative" => HistHeight::RelativeFrequency,
        "density" => HistHeight::Density,
        _ => bail!("--hist-height must be count, relative or density (got {text:?})"),
    })
}

fn scale(text: &str) -> Result<HistScale> {
    let wanted = text.to_ascii_lowercase();
    HistScale::ALL
        .into_iter()
        .find(|s| s.label().to_ascii_lowercase() == wanted)
        .ok_or_else(|| anyhow!("--hist-scale must be linear, log10, log2 or ln (got {text:?})"))
}

/// `None`: take the curve away.
fn curve_kind(text: &str) -> Result<Option<DistributionCurve>> {
    let wanted = text.to_ascii_lowercase();
    if wanted == "none" {
        return Ok(None);
    }
    DistributionCurve::ALL.into_iter().find(|c| c.name() == wanted).map(Some).ok_or_else(|| {
        let names: Vec<&str> = DistributionCurve::ALL.iter().map(|c| c.name()).collect();
        anyhow!("--hist-curve must be none, {} (got {text:?})", names.join(", "))
    })
}

fn bandwidth(text: &str) -> Result<RidgeBandwidth> {
    let usage = || anyhow!("--hist-bandwidth must be scott, silverman, sd:K or a number above zero (got {text:?})");
    let positive = |t: &str| t.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0).ok_or_else(usage);
    let lower = text.trim().to_ascii_lowercase();
    Ok(match lower.as_str() {
        "scott" => RidgeBandwidth::Scott,
        "silverman" => RidgeBandwidth::Silverman,
        t => match t.strip_prefix("sd:") {
            Some(k) => RidgeBandwidth::KSd(positive(k)?),
            None => RidgeBandwidth::Custom(positive(t)?),
        },
    })
}

fn is_histogram(p: &Plot) -> bool {
    p.kind == PlotKind::Histogram || p.stat == Some(StatPlot::HistogramCumulative)
}

/// The plot's bins and curve as the options ask.
fn change(plot: &mut Plot, s: &Style) -> Result<()> {
    let h = &mut plot.hist;
    if let Some(n) = s.hist_bins {
        (h.bins, h.bin_size) = (Some(n), None);
    }
    if let Some(w) = s.hist_bin_size {
        (h.bins, h.bin_size) = (None, Some(w));
    }
    h.begin = s.hist_begin.or(h.begin);
    h.end = s.hist_end.or(h.end);
    if h.scale.log_base().is_some() {
        for (name, v) in [("--hist-begin", s.hist_begin), ("--hist-end", s.hist_end)] {
            if v.is_some_and(|v| v <= 0.0) {
                bail!("{name} must be above zero for bins on a logarithmic scale ({})", h.scale.label());
            }
        }
        h.begin = h.begin.filter(|v| *v > 0.0);
        h.end = h.end.filter(|v| *v > 0.0);
    }
    if !curve_settings(s) || plot.kind != PlotKind::Histogram {
        return Ok(());
    }
    let look = &mut plot.decor.distribution_curve;
    if let Some(name) = &s.hist_curve {
        *look = curve_kind(name)?.map(|k| look.take().map_or_else(|| k.into(), |c| c.switched(k)));
    }
    let others = !s.hist_params.is_empty()
        || s.hist_bandwidth.is_some()
        || s.hist_extend.is_some()
        || s.hist_fill
        || s.hist_table
        || s.hist_hide_bins;
    let Some(c) = look else {
        if others {
            bail!(
                "--hist-params, --hist-bandwidth, --hist-extend, --hist-fill, --hist-table and --hist-hide-bins need a --hist-curve"
            );
        }
        return Ok(());
    };
    if !s.hist_params.is_empty() {
        let Some(curve) = c.curve.parametric() else {
            bail!("--hist-params: Kernel Smooth has --hist-bandwidth and --hist-extend instead");
        };
        let names = curve.param_names();
        if s.hist_params.len() > names.len() {
            bail!(
                "--hist-params: the {} curve takes at most {} value{} ({}), but {} were given",
                c.curve.label(),
                names.len(),
                if names.len() == 1 { "" } else { "s" },
                names.join(" and "),
                s.hist_params.len()
            );
        }
        for (i, &v) in s.hist_params.iter().enumerate() {
            if !curve.accepts(i, v) {
                bail!("--hist-params: {v} cannot be the {} of the {} curve", names[i], c.curve.label());
            }
        }
        (c.p1, c.p2) = (s.hist_params.first().copied(), s.hist_params.get(1).copied());
    }
    if (s.hist_bandwidth.is_some() || s.hist_extend.is_some()) && c.curve != DistributionCurve::KernelSmooth {
        bail!("--hist-bandwidth and --hist-extend are for --hist-curve kernel");
    }
    if let Some(text) = &s.hist_bandwidth {
        c.bandwidth = bandwidth(text)?;
    }
    if let Some(e) = s.hist_extend {
        if !(0.0..=10_000.0).contains(&e) {
            bail!("--hist-extend must be between 0 and 10000 percent of the bandwidth (got {e})");
        }
        c.extend_pct = Some(e);
    }
    c.fill_to_base |= s.hist_fill;
    c.show_table |= s.hist_table;
    c.hide_bins |= s.hist_hide_bins;
    Ok(())
}

/// Refuses bins and curves that the values do not allow, so that no plot silently stays empty.
/// `slicer` is the Graph Slicer's filter of the plot, which an existing graph can have.
fn check(project: &Project, plot: &Plot, slicer: Option<&RowFilter>, s: &Style) -> Result<()> {
    let values: Vec<f64> = project.plot_values_sliced(plot, slicer).into_iter().filter(|v| v.is_finite()).collect();
    let h: HistogramStyle = plot.hist;
    let size = match (h.bins, h.bin_size) {
        (Some(n), _) => BinSize::Count(n as usize),
        (None, Some(w)) => BinSize::Width(w),
        (None, None) => BinSize::Auto,
    };
    let usable: Vec<f64> = values.iter().copied().filter(|v| h.scale.log_base().is_none() || *v > 0.0).collect();
    if values.is_empty() {
        bail!("the histogram has no values it can bin: the plotted data has no numbers");
    }
    if usable.is_empty() {
        bail!("the histogram has no values it can bin (logarithmic bins need numbers above zero)");
    }
    if bins(&values, h.scale.log_base(), size, h.begin, h.end).is_none() {
        bail!("no histogram bins from these settings: check the size, the begin and the end (at most {MAX_BINS} bins)");
    }
    if curve_settings(s)
        && plot.kind == PlotKind::Histogram
        && let Some(c) = &plot.decor.distribution_curve
    {
        let drawn = match c.curve.parametric() {
            Some(curve) => curve.params(&usable, [c.p1, c.p2]).is_some(),
            None => argos_calc::kde::bandwidth(&usable, c.bandwidth.to_calc()).is_some(),
        };
        if !drawn {
            // A typed number of trials below the mean asks for a p above 1: the values are not at fault.
            if c.curve == DistributionCurve::Binomial
                && let (Some(n), None) = (c.p1, c.p2)
                && usable.iter().all(|v| *v >= 0.0)
            {
                let least = (usable.iter().sum::<f64>() / usable.len() as f64).ceil();
                if n < least {
                    bail!(
                        "--hist-params: {n} trials of the Binomial curve are fewer than the mean of the values, so p \
                         cannot be estimated (give at least {least} trials, or give p too)"
                    );
                }
            }
            bail!(
                "the {} curve cannot be estimated from these values (they need spread, and Lognormal, Weibull and \
                 Gamma need numbers above zero, Poisson and Binomial none below)",
                c.curve.label()
            );
        }
    }
    Ok(())
}

pub(crate) fn restyle(project: &mut Project, graph: WindowId, s: &Style) -> Result<()> {
    if !has_settings(s) {
        return Ok(());
    }
    if s.hist_bins.is_some() && s.hist_bin_size.is_some() {
        bail!("give --hist-bins or --hist-bin-size, not both");
    }
    if let Some(n) = s.hist_bins
        && !(1..=MAX_BINS as u32).contains(&n)
    {
        bail!("--hist-bins must be between 1 and {MAX_BINS} (got {n})");
    }
    if let Some(w) = s.hist_bin_size
        && !(w > 0.0 && w.is_finite())
    {
        bail!("--hist-bin-size must be above zero (got {w})");
    }
    for (name, v) in [("--hist-begin", s.hist_begin), ("--hist-end", s.hist_end)] {
        if let Some(v) = v.filter(|v| !v.is_finite()) {
            bail!("{name} must be a finite number (got {v})");
        }
    }
    if let (Some(a), Some(b)) = (s.hist_begin, s.hist_end)
        && b <= a
    {
        bail!("--hist-end must be above --hist-begin");
    }
    let asked_height = s.hist_height.as_deref().map(height).transpose()?;
    let asked_scale = s.hist_scale.as_deref().map(scale).transpose()?;
    let Some(g) = project.graph(graph) else { return Ok(()) };
    let mut changed = g.clone();
    let binned: Vec<usize> =
        (0..changed.layers.len()).filter(|&l| changed.layers[l].plots.iter().any(is_histogram)).collect();
    if binned.is_empty() {
        bail!("the --hist options need a graph with a histogram");
    }
    for &l in &binned {
        let first = changed.layers[l].plots.iter().find(|p| is_histogram(p)).expect("it has one").hist;
        share_histogram_scale(
            &mut changed,
            l,
            asked_height.unwrap_or(first.height),
            asked_scale.unwrap_or(first.scale),
        );
    }
    for &l in &binned {
        for (p, plot) in changed.layers[l].plots.iter_mut().enumerate().filter(|(_, p)| is_histogram(p)) {
            change(plot, s)?;
            check(project, plot, g.slicer_filter_in(project, l, p, plot.y), s)?;
        }
    }
    *project.graph_mut(graph).expect("it is there") = changed;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::column::{ColumnData, Designation};
    use argos_core::template::Template;

    #[test]
    fn the_checks_of_a_saved_graph_read_the_rows_its_slicer_shows() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let groups = ["a", "b", "a", "c", "b"].map(String::from).to_vec();
        let group = p.add_column(book, 0, Designation::X, ColumnData::text(groups)).unwrap();
        // The rows of a and c (1, 3, 4) suit a Lognormal curve; the row of b with -5 does not.
        let values = ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, -5.0]);
        let y = p.add_column(book, 0, Designation::Y, values).unwrap();
        let graph = p.plot_columns(Template::Histogram, &[y]).unwrap();
        let style = Style { hist_curve: Some("lognormal".into()), ..Style::default() };
        assert!(restyle(&mut p, graph, &style).is_err(), "all rows without a slicer");
        p.set_graph_slicer(graph, group, vec!["a".into(), "c".into()]).unwrap();
        restyle(&mut p, graph, &style).unwrap();
        // One value has no spread for a curve, whatever the hidden rows hold.
        p.set_graph_slicer(graph, group, vec!["c".into()]).unwrap();
        assert!(restyle(&mut p, graph, &style).is_err());
    }
}
