//! What a box chart draws, and the distribution curve over a histogram (T746; graphing spec, "Imported graphs").

use crate::color::Color;
use crate::graph::{Layer, PlotKind, ScaleKind, StatPlot, SymbolShape};
use crate::graph_style::RidgeBandwidth;
use serde::{Deserialize, Serialize};

/// The parts of the boxes of a box chart. The default is the plain box chart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoxLook {
    /// The box with its whiskers, median and outliers; without it only the points and the mean are drawn.
    pub show_box: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Color>,
    /// The data points over the box, spread over its width.
    pub show_points: bool,
    pub point_shape: SymbolShape,
    pub point_size_pt: f64,
    pub mean_shape: SymbolShape,
    pub mean_filled: bool,
    pub mean_size_pt: f64,
    /// `None`: the colour of the box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mean_color: Option<Color>,
    /// What the box and its whiskers stand for and their shape, the same for every box chart of the layer (T783).
    #[serde(skip_serializing_if = "crate::box_form::BoxForm::is_default")]
    pub form: crate::box_form::BoxForm,
}

impl BoxLook {
    /// The size of the mean symbol of a new box chart.
    pub const MEAN_PT: f64 = 5.0;
}

impl Default for BoxLook {
    fn default() -> BoxLook {
        BoxLook {
            show_box: true,
            fill: None,
            show_points: false,
            point_shape: SymbolShape::Diamond,
            point_size_pt: 5.0,
            mean_shape: SymbolShape::Square,
            mean_filled: false,
            mean_size_pt: BoxLook::MEAN_PT,
            mean_color: None,
            form: Default::default(),
        }
    }
}

impl BoxLook {
    pub fn is_default(&self) -> bool {
        *self == BoxLook::default()
    }
}

/// The curve of a distribution over the bars of a histogram.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistogramCurve {
    pub curve: DistributionCurve,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// `None`: the width of the outline of the bars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_pt: Option<f64>,
    /// The density is turned into counts with the automatic bin size of the range and not with the size of the bins:
    /// what Origin does when the number of bins was chosen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic_bin_size: bool,
    /// The first and second parameter typed in; `None` takes the estimate from the values
    /// (`argos_calc::histogram`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p2: Option<f64>,
    /// Kernel Smooth: the bandwidth, and how far the curve reaches past the values in percent of it.
    #[serde(default, skip_serializing_if = "is_scott")]
    pub bandwidth: RidgeBandwidth,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extend_pct: Option<f64>,
    /// The area under the curve is filled, in its colour, mostly transparent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fill_to_base: bool,
    /// The curve's parameters are written at the top left of the layer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_table: bool,
}

fn is_scott(b: &RidgeBandwidth) -> bool {
    *b == RidgeBandwidth::Scott
}

impl HistogramCurve {
    /// "Extend (% bandwidth)" of a new Kernel Smooth curve (Argos's choice: two bandwidths, as the violin).
    pub const EXTEND_PCT: f64 = 200.0;
}

impl From<DistributionCurve> for HistogramCurve {
    fn from(curve: DistributionCurve) -> HistogramCurve {
        HistogramCurve {
            curve,
            color: None,
            width_pt: None,
            automatic_bin_size: false,
            p1: None,
            p2: None,
            bandwidth: RidgeBandwidth::Scott,
            extend_pct: None,
            fill_to_base: false,
            show_table: false,
        }
    }
}

/// The curve of a distribution fitted to the values of a histogram, drawn over its bars.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DistributionCurve {
    Normal,
    Lognormal,
    Weibull,
    Exponential,
    Gamma,
    Laplace,
    Lorentz,
    KernelSmooth,
    Poisson,
    Binomial,
}

impl DistributionCurve {
    /// In the order of Origin's Curve Type list.
    pub const ALL: [DistributionCurve; 10] = [
        DistributionCurve::Normal,
        DistributionCurve::Lognormal,
        DistributionCurve::Weibull,
        DistributionCurve::Exponential,
        DistributionCurve::Gamma,
        DistributionCurve::Laplace,
        DistributionCurve::Lorentz,
        DistributionCurve::KernelSmooth,
        DistributionCurve::Poisson,
        DistributionCurve::Binomial,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DistributionCurve::Normal => "Normal",
            DistributionCurve::Lognormal => "Lognormal",
            DistributionCurve::Weibull => "Weibull",
            DistributionCurve::Exponential => "Exponential",
            DistributionCurve::Gamma => "Gamma",
            DistributionCurve::Laplace => "Laplace",
            DistributionCurve::Lorentz => "Lorentz",
            DistributionCurve::KernelSmooth => "Kernel Smooth",
            DistributionCurve::Poisson => "Poisson",
            DistributionCurve::Binomial => "Binomial",
        }
    }

    /// The name on the command line, such as `kernel`.
    pub fn name(self) -> &'static str {
        match self {
            DistributionCurve::KernelSmooth => "kernel",
            DistributionCurve::Normal => "normal",
            DistributionCurve::Lognormal => "lognormal",
            DistributionCurve::Weibull => "weibull",
            DistributionCurve::Exponential => "exponential",
            DistributionCurve::Gamma => "gamma",
            DistributionCurve::Laplace => "laplace",
            DistributionCurve::Lorentz => "lorentz",
            DistributionCurve::Poisson => "poisson",
            DistributionCurve::Binomial => "binomial",
        }
    }

    /// The distribution with parameters; `None` for the kernel density.
    pub fn parametric(self) -> Option<argos_calc::histogram::Curve> {
        use argos_calc::histogram::Curve;
        Some(match self {
            DistributionCurve::Normal => Curve::Normal,
            DistributionCurve::Lognormal => Curve::Lognormal,
            DistributionCurve::Weibull => Curve::Weibull,
            DistributionCurve::Exponential => Curve::Exponential,
            DistributionCurve::Gamma => Curve::Gamma,
            DistributionCurve::Laplace => Curve::Laplace,
            DistributionCurve::Lorentz => Curve::Lorentz,
            DistributionCurve::Poisson => Curve::Poisson,
            DistributionCurve::Binomial => Curve::Binomial,
            DistributionCurve::KernelSmooth => return None,
        })
    }
}

/// What the height of a histogram's bar stands for (Origin's Data Height).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HistHeight {
    #[default]
    Count,
    /// The count divided by the number of values.
    RelativeFrequency,
    /// The relative frequency divided by the width of the bin.
    Density,
}

impl HistHeight {
    pub const ALL: [HistHeight; 3] = [HistHeight::Count, HistHeight::RelativeFrequency, HistHeight::Density];

    pub fn is_default(&self) -> bool {
        *self == HistHeight::Count
    }

    /// Also the title of the Y axis.
    pub fn label(self) -> &'static str {
        match self {
            HistHeight::Count => "Count",
            HistHeight::RelativeFrequency => "Relative Frequency",
            HistHeight::Density => "Density",
        }
    }
}

/// The scale a histogram's bins are equal on (Origin's Binning Scale Type).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HistScale {
    #[default]
    Linear,
    Log10,
    Log2,
    Ln,
}

impl HistScale {
    pub const ALL: [HistScale; 4] = [HistScale::Linear, HistScale::Log10, HistScale::Log2, HistScale::Ln];

    pub fn is_default(&self) -> bool {
        *self == HistScale::Linear
    }

    pub fn label(self) -> &'static str {
        match self {
            HistScale::Linear => "Linear",
            HistScale::Log10 => "Log10",
            HistScale::Log2 => "Log2",
            HistScale::Ln => "Ln",
        }
    }

    pub fn log_base(self) -> Option<f64> {
        match self {
            HistScale::Linear => None,
            HistScale::Log10 => Some(10.0),
            HistScale::Log2 => Some(2.0),
            HistScale::Ln => Some(std::f64::consts::E),
        }
    }

    /// The scale of the X axis of a histogram binned this way.
    pub fn axis_scale(self) -> ScaleKind {
        match self {
            HistScale::Linear => ScaleKind::Linear,
            HistScale::Log10 => ScaleKind::Log10,
            HistScale::Log2 => ScaleKind::Log2,
            HistScale::Ln => ScaleKind::Ln,
        }
    }
}

/// Puts what a layer's histograms share on all of them: the height of the bars and the scale of the bins of
/// `style`. When the scale changes, the X axis takes it, with automatic limits.
pub fn share_histogram_axes(layer: &mut Layer, height: HistHeight, scale: HistScale) {
    let mut scale_changed = false;
    for plot in &mut layer.plots {
        if plot.kind == PlotKind::Histogram || plot.stat == Some(StatPlot::HistogramCumulative) {
            plot.hist.height = height;
            scale_changed |= plot.hist.scale != scale;
            plot.hist.scale = scale;
        }
    }
    if scale_changed {
        let x = &mut layer.x_axis;
        x.scale = scale.axis_scale();
        (x.min, x.max, x.major_step) = (None, None, None);
    }
}
