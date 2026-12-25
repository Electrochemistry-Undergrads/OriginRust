//! The histogram options of `argos plot` (`--hist-*`) and of MCP's style: Origin's Data and Distribution tabs
//! (graphing spec 14.37).

use anyhow::{Result, anyhow, bail};
use argos_calc::freq::BinSize;
use argos_calc::histogram::{MAX_BINS, bins};
use argos_core::distribution_look::{DistributionCurve, HistHeight, HistScale, HistogramCurve, share_histogram_axes};
use argos_core::graph::{HistogramStyle, Plot, PlotKind, StatPlot};
use argos_core::graph_style::RidgeBandwidth;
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
    if let Some(b) = h.scale.log_base() {
        for (name, v) in [("--hist-begin", s.hist_begin), ("--hist-end", s.hist_end)] {
            if v.is_some_and(|v| v <= 0.0) {
                bail!("{name} must be above zero for bins on a logarithmic scale (base {b:.4})");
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
        *look = curve_kind(name)?.map(|k| match look.take() {
            Some(c) if c.curve == k => c,
            Some(c) => HistogramCurve {
                color: c.color,
                width_pt: c.width_pt,
                fill_to_base: c.fill_to_base,
                show_table: c.show_table,
                ..k.into()
            },
            None => k.into(),
        });
    }
    let others = !s.hist_params.is_empty()
        || s.hist_bandwidth.is_some()
        || s.hist_extend.is_some()
        || s.hist_fill
        || s.hist_table;
    let Some(c) = look else {
        if others {
            bail!("--hist-params, --hist-bandwidth, --hist-extend, --hist-fill and --hist-table need a --hist-curve");
        }
        return Ok(());
    };
    if !s.hist_params.is_empty() {
        let Some(curve) = c.curve.parametric() else {
            bail!("--hist-params: Kernel Smooth has --hist-bandwidth and --hist-extend instead");
        };
        let names = curve.param_names();
        if s.hist_params.len() > names.len() {
            bail!("--hist-params: the {} curve has {}", c.curve.label(), names.join(" and "));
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
    Ok(())
}

/// Refuses bins and curves that the values do not allow, so that no plot silently stays empty.
fn check(project: &Project, plot: &Plot, s: &Style) -> Result<()> {
    let values: Vec<f64> = project.shown_values(plot.y).into_iter().filter(|v| v.is_finite()).collect();
    let h: HistogramStyle = plot.hist;
    let size = match (h.bins, h.bin_size) {
        (Some(n), _) => BinSize::Count(n as usize),
        (None, Some(w)) => BinSize::Width(w),
        (None, None) => BinSize::Auto,
    };
    let usable: Vec<f64> = values.iter().copied().filter(|v| h.scale.log_base().is_none() || *v > 0.0).collect();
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
    if let (Some(a), Some(b)) = (s.hist_begin, s.hist_end)
        && !(a.is_finite() && b > a && b.is_finite())
    {
        bail!("--hist-end must be above --hist-begin");
    }
    let asked_height = s.hist_height.as_deref().map(height).transpose()?;
    let asked_scale = s.hist_scale.as_deref().map(scale).transpose()?;
    let Some(g) = project.graph(graph) else { return Ok(()) };
    let mut layers = Vec::new();
    for (l, layer) in g.layers.iter().enumerate() {
        let Some(first) = layer.plots.iter().find(|p| is_histogram(p)) else { continue };
        let height = asked_height.unwrap_or(first.hist.height);
        let scale = asked_scale.unwrap_or(first.hist.scale);
        let mut changed = layer.clone();
        // A typed bin size is a size of one scale; it goes when the scale changes.
        if scale != first.hist.scale {
            changed.plots.iter_mut().filter(|p| is_histogram(p)).for_each(|p| p.hist.bin_size = None);
        }
        share_histogram_axes(&mut changed, height, scale);
        for plot in changed.plots.iter_mut().filter(|p| is_histogram(p)) {
            change(plot, s)?;
            check(project, plot, s)?;
        }
        layers.push((l, changed));
    }
    if layers.is_empty() {
        bail!("the --hist options need a graph with a histogram");
    }
    let g = project.graph_mut(graph).expect("it is there");
    for (l, layer) in layers {
        g.layers[l] = layer;
    }
    Ok(())
}
