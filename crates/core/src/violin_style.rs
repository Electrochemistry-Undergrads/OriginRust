//! The violin settings of Origin's Plot Details Distribution tab (T805, graphing spec 14.22).

use crate::Project;
use crate::color::Color;
use crate::column::Column;
use crate::graph::{Legend, Plot};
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

/// How many levels `col` holds, as a refusal says it: "three or more levels" from the third one on.
pub fn levels_held(col: &Column) -> String {
    match level_count(col) {
        3 => "three or more levels".to_string(),
        1 => "one level".to_string(),
        n => format!("{n} levels"),
    }
}

/// Whether the columns `a` and `b` are in one sheet.
pub fn same_sheet(project: &Project, a: ColumnId, b: ColumnId) -> bool {
    project.locate(a).is_some_and(|(_, sheet, _)| sheet.columns.iter().any(|c| c.id == b))
}

/// The split column `split` when it is a column of the sheet of Y column `y`, else `None`: the rows of a violin's
/// own sheet are the ones its halves are read from.
pub fn split_in_sheet(project: &Project, y: ColumnId, split: Option<ColumnId>) -> Option<ColumnId> {
    split.filter(|id| same_sheet(project, y, *id))
}

/// The two levels whose halves `plot` draws; `None` when it is not a split violin: another kind of plot, a half
/// violin (it has no second side), no split column, or one of another sheet or without exactly two levels.
pub fn drawn_levels(project: &Project, plot: &Plot) -> Option<[String; 2]> {
    if !plot.kind.is_violin() || plot.kind.is_half_violin() {
        return None;
    }
    let split = split_in_sheet(project, plot.y, plot.decor.violin.split_by)?;
    split_levels(project.column(split)?)
}

/// The automatic legend text `text`, with a line for each level in place of the lines of split violins: `ids` name
/// the listed `plots`. Violins with the same two levels and colours are one set, whose two lines stand where its
/// first violin stood.
pub(crate) fn legend_levels(project: &Project, text: String, ids: &[String], plots: &[&Plot]) -> String {
    if plots.iter().all(|p| p.decor.violin.split_by.is_none()) {
        return text;
    }
    let mut sets = Vec::new();
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let listed = ids.iter().zip(plots).find(|(id, _)| Legend::automatic_text(&[id]) == line);
        match listed.and_then(|(id, p)| Some((id, drawn_levels(project, p)?, p.decor.violin.split_colors))) {
            None => lines.push(line.to_string()),
            Some((id, levels, colors)) if !sets.contains(&(levels.clone(), colors)) => {
                lines.extend([1, 2].map(|k| format!("\\l({id},m{k}) %({id},m{k})")));
                sets.push((levels, colors));
            }
            Some(_) => {}
        }
    }
    lines.join("\n")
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

    #[test]
    fn the_level_count_stops_at_three_whatever_the_number_of_values() {
        let many: Vec<String> = (0..20_000).map(|i| format!("v{i}")).collect();
        let col = Column::new(ColumnId(2), "many", Designation::Y, ColumnData::text(many));
        assert_eq!(level_count(&col), 3, "the cap, not 20000");
        assert_eq!(levels_held(&col), "three or more levels");
        for (values, count, held) in [
            (&["a", "b", "c"][..], 3, "three or more levels"),
            (&["a", "b", "a", ""], 2, "2 levels"),
            (&["a", "a"], 1, "one level"),
            (&[""], 0, "0 levels"),
        ] {
            assert_eq!((level_count(&text(values)), levels_held(&text(values)).as_str()), (count, held), "{values:?}");
        }
    }

    /// A graph with one violin of the first of two sheets, split by its own column. Returns the project, the graph
    /// and Y and split column of both sheets.
    fn two_sheets() -> (Project, crate::ids::WindowId, [(ColumnId, ColumnId); 2]) {
        let mut p = Project::new();
        let columns = [("L", "R"), ("low", "high")].map(|(a, b)| {
            let book = p.add_workbook("data");
            let y = (0..12).map(f64::from).collect();
            let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
            let side = (0..12).map(|i| if i % 2 == 0 { a } else { b }.to_string()).collect();
            (y, p.add_column(book, 0, Designation::Y, ColumnData::text(side)).unwrap())
        });
        let g = p.plot_columns(crate::template::Template::SplitViolin, &[columns[0].0, columns[0].1]).unwrap();
        (p, g, columns)
    }

    #[test]
    fn a_new_violin_inherits_the_split_column_only_inside_its_sheet() {
        let (mut p, g, [(y1, side1), (y2, side2)]) = two_sheets();
        p.graph_mut(g).unwrap().layers[0].plots[0].decor.violin.scale = ViolinScale::Area;
        let inherited = |p: &Project, y| p.graph(g).unwrap().layers[0].inherited_violin(p, y);
        assert_eq!(inherited(&p, y1).split_by, Some(side1));
        assert_eq!(inherited(&p, y2).split_by, None, "a column of the other sheet");
        assert_eq!(inherited(&p, y2).scale, ViolinScale::Area, "the other settings are taken over");
        // With a split violin of its own sheet in the layer, the new one takes that column.
        p.add_plot(g, 0, y2).unwrap();
        p.graph_mut(g).unwrap().layers[0].plots[1].decor.violin.split_by = Some(side2);
        assert_eq!(inherited(&p, y2).split_by, Some(side2));
    }

    #[test]
    fn a_split_violin_of_a_column_of_many_values_is_refused_at_once() {
        let mut p = Project::new();
        let book = p.add_workbook("data");
        let n = 200_000;
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric((0..n).map(f64::from).collect())).unwrap();
        let many = ColumnData::text((0..n).map(|i| format!("v{i}")).collect());
        let many = p.add_column(book, 0, Designation::Y, many).unwrap();
        // Counting all levels took minutes for this column; the text shows that the count stops.
        let refusal = p.plot_columns(crate::template::Template::SplitViolin, &[y, many]).unwrap_err().to_string();
        assert!(refusal.ends_with("holds three or more levels"), "{refusal}");
        assert_eq!(p.graphs().count(), 0);
    }
}
