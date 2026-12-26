//! The violin settings of Origin's Plot Details Distribution tab (T805, graphing spec 14.22).

use crate::color::Color;
use crate::column::Column;
use crate::graph_style::RidgeBandwidth;
use crate::ids::ColumnId;
use serde::{Deserialize, Serialize};

/// How the widths of the violins of a layer compare (Origin's "Scale").
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolinScale {
    /// Every violin equally wide at its widest.
    #[default]
    Width,
    /// Every violin with the same area.
    Area,
    /// The widest part in proportion to the number of values.
    Count,
}

impl ViolinScale {
    pub const ALL: [ViolinScale; 3] = [ViolinScale::Count, ViolinScale::Width, ViolinScale::Area];

    /// Origin's name of the choice.
    pub fn label(self) -> &'static str {
        match self {
            ViolinScale::Width => "Width",
            ViolinScale::Area => "Area",
            ViolinScale::Count => "Count",
        }
    }
}

/// The settings of the violins of a layer. The defaults draw what a violin without them drew before.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViolinStyle {
    /// The bandwidth rule of the Kernel Smooth curve.
    pub bandwidth: RidgeBandwidth,
    /// "Extend (% bandwidth)": how far the curve reaches past the smallest and largest value.
    pub extend_pct: f64,
    pub scale: ViolinScale,
    /// "Scale to Maximum (%)": the amplitude of the curves; 100 makes the widest as wide as a box.
    pub scale_max_pct: f64,
    /// "Inner Split by (2 Levels Only)": the column whose two values give the left and the right half.
    pub split_by: Option<ColumnId>,
    /// "Scale within Plot/Panel": the two halves of a split violin are scaled between themselves,
    /// not across all violins of the layer.
    pub scale_within_plot: bool,
    /// The colours of the two halves of a split violin, first level left.
    pub split_colors: [Color; 2],
}

/// The largest "Extend (% bandwidth)" and "Scale to Maximum (%)" that are used.
pub const MAX_EXTEND_PCT: f64 = 10_000.0;
pub const MAX_SCALE_PCT: f64 = 1_000.0;

impl Default for ViolinStyle {
    fn default() -> ViolinStyle {
        ViolinStyle {
            bandwidth: RidgeBandwidth::Scott,
            extend_pct: 200.0,
            scale: ViolinScale::Width,
            scale_max_pct: 100.0,
            split_by: None,
            scale_within_plot: false,
            split_colors: [Color::RED, Color::BLUE],
        }
    }
}

impl ViolinStyle {
    pub fn is_default(&self) -> bool {
        *self == ViolinStyle::default()
    }
}

/// The two values of the column that splits a violin, in the order of the other grouped plots
/// ([`crate::indexed::levels`]); `None` when the column does not hold exactly two.
pub fn split_levels(col: &Column) -> Option<[String; 2]> {
    <[String; 2]>::try_from(crate::indexed::levels(col)).ok()
}
