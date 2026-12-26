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

/// The distinct values of `col` (in row order), stopping as soon as `cap` of them are seen: one pass at most.
fn distinct_upto(col: &Column, cap: usize) -> Vec<String> {
    let mut seen: Vec<String> = Vec::with_capacity(cap);
    for row in 0..col.data.len() {
        if let Some(t) = crate::indexed::level_text(col, row)
            && !seen.contains(&t)
        {
            seen.push(t);
            if seen.len() == cap {
                break;
            }
        }
    }
    seen
}

/// The two values of the column that splits a violin, in the order of the other grouped plots
/// ([`crate::indexed::levels`]); `None` when the column does not hold exactly two.
pub fn split_levels(col: &Column) -> Option<[String; 2]> {
    let mut seen = distinct_upto(col, 3);
    if seen.len() != 2 {
        return None;
    }
    crate::indexed::sort_levels(&mut seen);
    <[String; 2]>::try_from(seen).ok()
}

/// The number of values of `col` that a split would use, counted up to three: 3 means three or more.
pub fn level_count(col: &Column) -> usize {
    distinct_upto(col, 3).len()
}

/// The split column `split` when it is a column of the sheet of Y column `y`, else `None`: the rows of a violin's
/// own sheet are the ones its halves are read from.
pub fn split_in_sheet(project: &crate::Project, y: ColumnId, split: Option<ColumnId>) -> Option<ColumnId> {
    let (_, sheet, _) = project.locate(y)?;
    split.filter(|id| sheet.columns.iter().any(|c| c.id == *id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};
    use crate::ids::ColumnId;

    fn text(values: &[&str]) -> Column {
        Column::new(
            ColumnId(1),
            "side",
            Designation::Y,
            ColumnData::text(values.iter().map(|v| v.to_string()).collect()),
        )
    }

    #[test]
    fn a_split_column_has_exactly_two_levels_in_the_order_of_the_other_grouped_plots() {
        assert_eq!(
            split_levels(&text(&["right", "left", "right", ""])),
            Some(["left".to_string(), "right".to_string()])
        );
        assert_eq!(split_levels(&text(&["a", "b", "c", "a"])), None, "three levels");
        assert_eq!(split_levels(&text(&["only"])), None, "one level");
        assert_eq!(split_levels(&text(&[])), None, "no values");
        let many: Vec<String> = (0..20_000).map(|i| format!("v{i}")).collect();
        let col = Column::new(ColumnId(2), "many", Designation::Y, ColumnData::text(many));
        assert_eq!(split_levels(&col), None, "a column of many values is refused without a scan of all of it");
    }
}
