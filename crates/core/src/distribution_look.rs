//! What a box chart draws, and the distribution curve over a histogram (T746; graphing spec, "Imported graphs").

use crate::color::Color;
use crate::graph::SymbolShape;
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
}

impl From<DistributionCurve> for HistogramCurve {
    fn from(curve: DistributionCurve) -> HistogramCurve {
        HistogramCurve { curve, color: None, width_pt: None, automatic_bin_size: false }
    }
}

/// The curve of a distribution fitted to the values of a histogram, drawn over its bars.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DistributionCurve {
    Normal,
    Lognormal,
}

impl DistributionCurve {
    pub const ALL: [DistributionCurve; 2] = [DistributionCurve::Normal, DistributionCurve::Lognormal];

    pub fn label(self) -> &'static str {
        match self {
            DistributionCurve::Normal => "Normal",
            DistributionCurve::Lognormal => "Lognormal",
        }
    }
}
