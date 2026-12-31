//! Plot Details of a histogram: Origin's Data tab (data height, binning) and Distribution tab (the curve over the
//! bars and its parameters); graphing spec 14.37.

use argos_calc::freq::BinSize;
use argos_calc::histogram::{MAX_BINS, bins};
use argos_core::Project;
use argos_core::distribution_look::{
    DistributionCurve, HistHeight, HistScale, HistogramCurve, share_histogram_axes, share_histogram_scale,
};
use argos_core::format::format_general;
use argos_core::graph::{Dash, Graph, HistogramStyle, Plot, StatPlot};
use argos_core::graph_style::RidgeBandwidth;
use eframe::egui::{self, DragValue};

use super::details_look::optional_color;
use super::graph_props::{dash_name, grid};

/// A combo box named by the label before it.
fn choice<T: Copy + PartialEq>(ui: &mut egui::Ui, title: &str, value: &mut T, all: &[T], name: impl Fn(T) -> String) {
    let label = ui.label(title);
    egui::ComboBox::from_id_salt(title)
        .selected_text(name(*value))
        .show_ui(ui, |ui| {
            for &v in all {
                ui.selectable_value(value, v, name(v));
            }
        })
        .response
        .labelled_by(label.id);
    ui.end_row();
}

/// The numbers a row takes.
#[derive(Copy, Clone)]
enum Kind {
    Any,
    Positive,
    Whole,
}

/// A number box that shows significant digits, so that a size of 1E-10 does not read as 0. egui reads the shown
/// text back when the box is left, so the digits must hold the value: 8 would turn 1000000.05 into 1000000.1.
fn number(value: &mut f64) -> DragValue<'_> {
    DragValue::new(value)
        .custom_formatter(|v, _| format_general(v, 15))
        .custom_parser(|s| s.trim().replace('\u{2212}', "-").parse().ok())
}

/// A row "Auto <name>" with the value: the estimate, greyed, while Auto is ticked. Unticking starts from it.
fn auto_row(ui: &mut egui::Ui, name: &str, value: &mut Option<f64>, estimate: Option<f64>, kind: Kind) {
    let estimate = estimate.filter(|v| v.is_finite());
    let mut auto = value.is_none();
    if ui.checkbox(&mut auto, format!("Auto {name}")).changed() {
        *value = (!auto).then(|| estimate.unwrap_or(1.0));
    }
    // Without an estimate there is no number to show: a box would take one for it and report it as typed.
    let Some(mut shown) = value.or(estimate) else {
        ui.weak("--");
        ui.end_row();
        return;
    };
    let speed = if shown != 0.0 { shown.abs() * 0.01 } else { 0.1 };
    let widget = number(&mut shown).speed(speed);
    let widget = match kind {
        Kind::Any => widget,
        Kind::Positive => widget.range(f64::MIN_POSITIVE..=f64::MAX),
        Kind::Whole => widget.speed(0.2).range(1..=1_000_000_000).max_decimals(0),
    };
    if ui.add_enabled(!auto, widget).changed() && !auto && shown.is_finite() {
        *value = Some(shown);
    }
    ui.end_row();
}

#[derive(Copy, Clone, PartialEq)]
enum Binning {
    Automatic,
    Size,
    Number,
}

/// The Data tab: what the bars' heights stand for and how the values are binned. The height and the scale of
/// the bins are one for all histograms of the layer; the bins are the plot's.
pub fn data_tab(ui: &mut egui::Ui, graph: &mut Graph, l: usize, p: usize, project: &Project) {
    let Some(plot) = graph.layers.get(l).and_then(|layer| layer.plots.get(p)) else { return };
    let values = project.plot_values_sliced(plot, graph.slicer_filter_in(project, l, p, plot.y));
    let mut style = plot.hist;
    let before = style;
    let log = style.scale.log_base();
    // The bins in use, to start a typed size, number or end from.
    let now = |style: &HistogramStyle| {
        let size = match (style.bins, style.bin_size) {
            (Some(n), _) => BinSize::Count(n as usize),
            (None, Some(w)) => BinSize::Width(w),
            (None, None) => BinSize::Auto,
        };
        bins(&values, style.scale.log_base(), size, style.begin, style.end)
    };
    let current = now(&style);
    grid(ui, "hist_data", |ui| {
        choice(ui, "Data Height", &mut style.height, &HistHeight::ALL, |h| h.label().to_string());
        choice(ui, "Binning Scale Type", &mut style.scale, &HistScale::ALL, |s| s.label().to_string());
        let mut binning = match (style.bins, style.bin_size) {
            (Some(_), _) => Binning::Number,
            (None, Some(_)) => Binning::Size,
            (None, None) => Binning::Automatic,
        };
        let was = binning;
        let name = |b| match b {
            Binning::Automatic => "Automatic",
            Binning::Size => "Bin Size",
            Binning::Number => "Number of Bins",
        };
        choice(ui, "Binning", &mut binning, &[Binning::Automatic, Binning::Size, Binning::Number], |b| {
            name(b).to_string()
        });
        if binning != was {
            let count = current.as_ref().map_or(10, |b| b.counts.len());
            style.bins = (binning == Binning::Number).then_some(count as u32);
            style.bin_size = (binning == Binning::Size).then(|| current.as_ref().map_or(1.0, |b| b.step));
        }
        if let Some(n) = &mut style.bins {
            ui.label("Bins");
            ui.add(DragValue::new(n).range(1..=MAX_BINS as u32));
            ui.end_row();
        } else if let Some(w) = &mut style.bin_size {
            // On a logarithmic scale the size is a step of the logarithm.
            ui.label(if log.is_some() { "Size (of the log)" } else { "Size" });
            let speed = *w * 0.01;
            ui.add(number(w).range(1e-300..=f64::MAX).speed(speed));
            ui.end_row();
        }
        let limit = if log.is_some() { Kind::Positive } else { Kind::Any };
        let first = current.as_ref().and_then(|b| b.edges.first().copied());
        auto_row(ui, "Begin", &mut style.begin, first, limit);
        let last = current.as_ref().and_then(|b| b.edges.last().copied());
        auto_row(ui, "End", &mut style.end, last, limit);
    });
    if log.is_some() && values.iter().any(|v| *v <= 0.0) {
        ui.weak("Values not above zero are left out of logarithmic bins.");
    }
    if current.is_none() {
        ui.colored_label(ui.visuals().warn_fg_color, "No bins: check the size, the range and the values.");
    }
    if style != before {
        // A limit that the other scale cannot place goes back to automatic.
        if style.scale.log_base().is_some() {
            style.begin = style.begin.filter(|v| *v > 0.0);
            style.end = style.end.filter(|v| *v > 0.0);
        }
        if style.scale != before.scale {
            style.bin_size = None;
        }
        let y = plot.y;
        let layer = &mut graph.layers[l];
        layer.plots[p].hist = HistogramStyle { scale: before.scale, ..style };
        share_histogram_scale(graph, l, style.height, style.scale);
        // The cumulative curve of Histogram + Probabilities counts in the same bins.
        for other in &mut graph.layers {
            let same = |q: &Plot| q.stat == Some(StatPlot::HistogramCumulative) && q.y == y;
            if let Some(i) = other.plots.iter().position(same) {
                let scale = other.plots[i].hist.scale;
                other.plots[i].hist = HistogramStyle { scale, gap_pct: other.plots[i].hist.gap_pct, ..style };
                share_histogram_axes(other, style.height, style.scale);
            }
        }
    }
}

/// The Distribution tab: the curve, its parameters and its line.
pub fn distribution_tab(ui: &mut egui::Ui, graph: &mut Graph, l: usize, p: usize, project: &Project) {
    let Some(plot) = graph.layers.get(l).and_then(|layer| layer.plots.get(p)) else { return };
    let mut values = project.plot_values_sliced(plot, graph.slicer_filter_in(project, l, p, plot.y));
    let plot = &mut graph.layers[l].plots[p];
    values.retain(|v| v.is_finite() && (plot.hist.scale.log_base().is_none() || *v > 0.0));
    let before = plot.decor.distribution_curve.as_ref().map(|c| c.curve);
    let mut kind = before;
    let all: Vec<Option<DistributionCurve>> = std::iter::once(None).chain(DistributionCurve::ALL.map(Some)).collect();
    grid(ui, "hist_curve_type", |ui| {
        choice(ui, "Curve Type", &mut kind, &all, |k| k.map_or("None", DistributionCurve::label).to_string());
    });
    if kind != before {
        plot.decor.distribution_curve =
            kind.map(|k| plot.decor.distribution_curve.take().map_or_else(|| k.into(), |c| c.switched(k)));
    }
    let (color, width) = (plot.line.color, plot.line.width_pt);
    let Some(c) = &mut plot.decor.distribution_curve else { return };
    grid(ui, "hist_curve_params", |ui| {
        if let Some(curve) = c.curve.parametric() {
            let now = curve.params(&values, [c.p1, c.p2]);
            let auto = curve.params(&values, [None, None]);
            for (i, name) in curve.param_names().iter().enumerate() {
                let estimate = now.as_ref().or(auto.as_ref()).and_then(|v| v.get(i).copied());
                let value = if i == 0 { &mut c.p1 } else { &mut c.p2 };
                let whole = c.curve == DistributionCurve::Binomial && i == 0;
                auto_row(ui, name, value, estimate, if whole { Kind::Whole } else { Kind::Any });
                if value.is_some_and(|v| !curve.accepts(i, v)) {
                    ui.colored_label(ui.visuals().warn_fg_color, format!("{name} is not usable"));
                    ui.end_row();
                }
            }
        } else {
            kernel_rows(ui, c);
        }
    });
    let drawn = match c.curve.parametric() {
        Some(curve) => curve.params(&values, [c.p1, c.p2]).is_some(),
        None => argos_calc::kde::bandwidth(&values, c.bandwidth.to_calc()).is_some(),
    };
    if !drawn {
        ui.colored_label(ui.visuals().warn_fg_color, "No curve: the distribution does not suit these values.");
    }
    ui.checkbox(&mut c.show_table, "Show Parameter Table");
    ui.checkbox(&mut c.fill_to_base, "Fill to Base");
    ui.checkbox(&mut c.hide_bins, "Hide Bins");
    optional_color(ui, &mut c.color, "Own Color", color);
    ui.horizontal(|ui| {
        ui.label("Curve Width");
        let mut w = c.width_pt.unwrap_or(width);
        if ui.add(DragValue::new(&mut w).range(0.1..=20.0).speed(0.05).suffix(" pt")).changed() {
            c.width_pt = Some(w);
        }
    });
    grid(ui, "hist_curve_line", |ui| {
        choice(ui, "Curve Dash", &mut c.dash, &Dash::ALL, |d| dash_name(d).to_string());
    });
}

fn kernel_rows(ui: &mut egui::Ui, c: &mut HistogramCurve) {
    let name = |k: u8| ["Scott", "Silverman", "k x SD", "Custom"][usize::from(k)].to_string();
    let was: u8 = match c.bandwidth {
        RidgeBandwidth::Scott => 0,
        RidgeBandwidth::Silverman => 1,
        RidgeBandwidth::KSd(_) => 2,
        RidgeBandwidth::Custom(_) => 3,
    };
    let mut pick = was;
    choice(ui, "Bandwidth", &mut pick, &[0, 1, 2, 3], name);
    if pick != was {
        c.bandwidth = match pick {
            0 => RidgeBandwidth::Scott,
            1 => RidgeBandwidth::Silverman,
            2 => RidgeBandwidth::KSd(0.5),
            _ => RidgeBandwidth::Custom(1.0),
        };
    }
    match &mut c.bandwidth {
        RidgeBandwidth::KSd(k) => {
            ui.label("k");
            ui.add(number(k).range(1e-6..=1e6).speed(0.01));
            ui.end_row();
        }
        RidgeBandwidth::Custom(h) => {
            ui.label("Value");
            let speed = *h * 0.01;
            ui.add(number(h).range(1e-300..=f64::MAX).speed(speed));
            ui.end_row();
        }
        _ => {}
    }
    ui.label("Extend (% bandwidth)");
    let mut extend = c.extend_pct.unwrap_or(HistogramCurve::EXTEND_PCT);
    if ui.add(number(&mut extend).range(0.0..=10_000.0)).changed() {
        c.extend_pct = Some(extend);
    }
    ui.end_row();
}
