//! Plot > Statistics > Run Chart (T270): Origin 2025b's Run Chart (`plot_runchart`, also in Origin
//! 2026's Graph Maker), written from OriginLab's help page on a computer whose Origin (2016) has no
//! such chart, so nothing here was measured:
//!
//! - Documented: a column is cut into subgroups by a size; the mean or median of each subgroup is a
//!   Line+Symbol plot over the subgroup sequence; the individual values can be shown at their
//!   subgroup; a horizontal dashed line at the mean or median of the whole data is the reference.
//! - Documented too: the subgroups may be named by a reference column (T270, `RunGroups::Column`).
//! - Argos's choices: subgroups of `size` consecutive rows (missing values left out, the last
//!   subgroup may be shorter, an empty one gets no point), subgroup numbers 1, 2, ... on X, the
//!   reference statistic the same as the connected one, black squares and line for the statistic,
//!   small grey circles for the values, a blue dashed reference line labelled "Mean = 4.5" right of
//!   the frame. The data go to a new workbook `RunChart<n>` (Subgroup, Mean or Median, and the
//!   values with their subgroup numbers), the graph is `RunChart<n>` too.

use crate::Color;
use crate::column::{ColumnData, Designation};
use crate::graph::{Dash, Font, PlotKind, SymbolShape, TextLabel, TickLabelSource};
use crate::ids::{ColumnId, WindowId};
use crate::indexed;
use crate::project::{Project, ProjectError};
use crate::straight_line::StraightLine;
use crate::template::Template;
use std::collections::HashMap;

/// The statistic a run chart connects (and draws its reference line at).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStat {
    Mean,
    Median,
}

impl RunStat {
    pub fn label(self) -> &'static str {
        match self {
            RunStat::Mean => "Mean",
            RunStat::Median => "Median",
        }
    }

    /// The statistic of `v` (no missing values in it); NaN when empty.
    pub fn of(self, v: &[f64]) -> f64 {
        if v.is_empty() {
            return f64::NAN;
        }
        match self {
            RunStat::Mean => v.iter().sum::<f64>() / v.len() as f64,
            RunStat::Median => {
                let mut s = v.to_vec();
                s.sort_by(f64::total_cmp);
                let m = s.len() / 2;
                if s.len() % 2 == 1 { s[m] } else { 0.5 * (s[m - 1] + s[m]) }
            }
        }
    }
}

/// The largest subgroup size the dialog offers.
pub const MAX_SIZE: usize = 1000;

/// What a run chart shows: one statistic per subgroup (NaN for a subgroup with no value), the
/// individual values with their subgroup number, and the statistic of all values.
#[derive(Clone, Debug, PartialEq)]
pub struct RunChartData {
    pub stats: Vec<f64>,
    pub points: Vec<(f64, f64)>,
    pub reference: f64,
}

/// How the subgroups of a run chart are made (T270): consecutive rows of a size, or the rows that a column of
/// the same sheet names (each distinct name is one subgroup).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunGroups {
    Size(usize),
    Column(ColumnId),
}

/// Cuts `values` into subgroups named by `names` (T270). A subgroup is each distinct name, in the order of its
/// first row (Argos's choice). Rows without a name are left out of everything, and so are missing values; a
/// subgroup whose rows hold no value has a NaN statistic. The reference is the statistic of all values used.
/// Returns the names of the subgroups with the data; `None` when no value is left.
pub fn run_chart_groups(
    values: &[f64],
    names: &[Option<String>],
    stat: RunStat,
) -> Option<(Vec<String>, RunChartData)> {
    let mut labels: Vec<String> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut members: Vec<Vec<f64>> = Vec::new();
    let mut all = Vec::new();
    let mut points = Vec::new();
    for (v, name) in values.iter().zip(names) {
        let Some(name) = name else { continue };
        let g = match index.get(name) {
            Some(&g) => g,
            None => {
                index.insert(name.clone(), labels.len());
                labels.push(name.clone());
                members.push(Vec::new());
                labels.len() - 1
            }
        };
        if v.is_finite() {
            members[g].push(*v);
            all.push(*v);
            points.push(((g + 1) as f64, *v));
        }
    }
    if all.is_empty() {
        return None;
    }
    let stats = members.iter().map(|m| stat.of(m)).collect();
    Some((labels, RunChartData { stats, points, reference: stat.of(&all) }))
}

/// Cuts `values` into subgroups of `size` consecutive rows; `None` when there is no value or the size is 0.
pub fn run_chart_data(values: &[f64], size: usize, stat: RunStat) -> Option<RunChartData> {
    if size == 0 {
        return None;
    }
    let all: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if all.is_empty() {
        return None;
    }
    let mut stats = Vec::new();
    let mut points = Vec::new();
    for (k, chunk) in values.chunks(size).enumerate() {
        let good: Vec<f64> = chunk.iter().copied().filter(|v| v.is_finite()).collect();
        points.extend(good.iter().map(|v| ((k + 1) as f64, *v)));
        stats.push(stat.of(&good));
    }
    Some(RunChartData { stats, points, reference: stat.of(&all) })
}

impl Project {
    /// Makes a run chart of column `y` in subgroups (`groups`) connecting their `stat`, with the individual
    /// values when `points`. Returns the new workbook and the graph. With a group column (T270) the workbook
    /// gets a Group column of the subgroup names, which the X axis shows as its tick labels.
    pub fn plot_run_chart(
        &mut self,
        y: ColumnId,
        groups: RunGroups,
        stat: RunStat,
        points: bool,
    ) -> Result<(WindowId, WindowId), ProjectError> {
        // Masked cells are missing values here, as in analysis and statistics (Argos's choice).
        let yc = self.column(y).ok_or(ProjectError::NoSuchColumn(y))?;
        let values = yc.numeric_unmasked().ok_or(ProjectError::NoSuchColumn(y))?.into_owned();
        let source = yc.display_name().to_string();
        // The subgroups: by a size, or by the names of a column of y's sheet.
        let (labels, d, group) = match groups {
            RunGroups::Size(size) => {
                (None, run_chart_data(&values, size, stat).ok_or(ProjectError::QcSubgroup(size))?, None)
            }
            RunGroups::Column(column) => {
                let (_, sheet, _) = self.locate(y).ok_or(ProjectError::NoSuchColumn(y))?;
                let named = sheet.column(column).ok_or(ProjectError::NoSuchColumn(column))?;
                // A masked group cell names no subgroup, as in Statistics on Columns with a group column.
                let masked = |r: usize| named.active_mask().is_some_and(|m| m.contains(&r));
                let names: Vec<Option<String>> =
                    (0..values.len()).map(|r| if masked(r) { None } else { indexed::level_text(named, r) }).collect();
                let (keys, d) = run_chart_groups(&values, &names, stat).ok_or(ProjectError::RunChartGroups)?;
                // The label of a subgroup is its first row that is not masked, as the worksheet shows it (dates, rounding).
                let mut shown: HashMap<&str, String> = HashMap::new();
                for (r, key) in names.iter().enumerate() {
                    if let Some(key) = key {
                        shown.entry(key.as_str()).or_insert_with(|| named.shown_text(r).trim().to_string());
                    }
                }
                let labels = keys.iter().map(|k| shown.get(k.as_str()).cloned().unwrap_or_else(|| k.clone())).collect();
                (Some(labels), d, Some(named.display_name().to_string()))
            }
        };
        let name = self.unique_name("RunChart");
        let book = self.add_workbook("");
        if let Some(b) = self.workbook_mut(book) {
            b.name = name.clone();
        }
        let groups: Vec<f64> = (1..=d.stats.len()).map(|k| k as f64).collect();
        let mut columns = vec![("Subgroup", Designation::X, groups), (stat.label(), Designation::Y, d.stats.clone())];
        if points {
            columns.push(("Point Subgroup", Designation::X, d.points.iter().map(|p| p.0).collect()));
            columns.push(("Data", Designation::Y, d.points.iter().map(|p| p.1).collect()));
        }
        let mut ids = Vec::new();
        for (short, des, data) in columns {
            let c = self.add_column(book, 0, des, ColumnData::numeric(data))?;
            if let Some(col) = self.column_mut(c) {
                col.short_name = short.into();
            }
            ids.push(c);
        }
        let group_column = match labels {
            Some(labels) => {
                let c = self.add_column(book, 0, Designation::Label, ColumnData::text(labels))?;
                if let Some(col) = self.column_mut(c) {
                    col.short_name = "Group".into();
                }
                Some(c)
            }
            None => None,
        };
        let graph = self.add_graph(Template::Scatter);
        if points {
            self.add_plot_xy(graph, 0, Some(ids[2]), ids[3], None)?;
        }
        self.add_plot_xy(graph, 0, Some(ids[0]), ids[1], None)?;
        let g = self.graph_mut(graph).expect("the graph was just added");
        g.name = name;
        let l = &mut g.layers[0];
        for p in &mut l.plots {
            p.auto_color = false;
        }
        if points {
            let p = &mut l.plots[0];
            p.kind = PlotKind::Scatter;
            p.symbol.shape = SymbolShape::Circle;
            p.symbol.color = Color::rgb(128, 128, 128);
            p.symbol.filled = true;
            p.symbol.size_pt = 4.0;
            p.label = Some("Data".into());
        }
        let p = l.plots.last_mut().expect("the statistic's plot");
        p.kind = PlotKind::LineSymbol;
        p.line.color = Color::BLACK;
        p.symbol.shape = SymbolShape::Square;
        p.symbol.color = Color::BLACK;
        p.symbol.filled = true;
        p.symbol.size_pt = 6.0;
        p.label = Some(stat.label().into());
        let groups = d.stats.len() as f64;
        l.x_axis.min = Some(0.0);
        l.x_axis.max = Some(groups + 1.0);
        if groups <= 20.0 {
            l.x_axis.major_step = Some(1.0);
        }
        if let Some(c) = group_column {
            l.x_axis.tick_label_source = TickLabelSource::Column { column: c };
        }
        l.x_axis.title = Some(group.unwrap_or_else(|| "Subgroup".to_string()));
        l.y_axis.title = Some(if source.is_empty() { stat.label().to_string() } else { source });
        let mut line = StraightLine::new(false, d.reference);
        line.color = Color::rgb(0, 0, 255);
        line.dash = Dash::Dash;
        line.show_label = false;
        line.name = StraightLine::next_name(&l.straight_lines, false);
        l.straight_lines.push(line);
        let font = Font { color: Color::rgb(0, 0, 255), ..l.x_axis.tick_font.clone() };
        let text = format!("{} = {}", stat.label(), crate::qc::four_digits(d.reference));
        // Right of the frame; the vertical place follows the automatic range, so it is the middle.
        l.labels.push(TextLabel::new(text, 1.01, 0.5, font));
        Ok((book, graph))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datetime::DatePattern;
    use crate::format::NumberFormat;

    #[test]
    fn subgroups_take_consecutive_rows_and_skip_missing_values() {
        let v = [1.0, 2.0, 3.0, 4.0, f64::NAN, 6.0, 7.0];
        let d = run_chart_data(&v, 3, RunStat::Mean).unwrap();
        assert_eq!(d.stats, [2.0, 5.0, 7.0], "the last subgroup is shorter; NaN is left out");
        assert_eq!(d.points.len(), 6);
        assert_eq!(d.points[3], (2.0, 4.0));
        assert_eq!(d.reference, 23.0 / 6.0);
        let m = run_chart_data(&v, 3, RunStat::Median).unwrap();
        assert_eq!(m.stats, [2.0, 5.0, 7.0]);
        assert_eq!(m.reference, 3.5);
        let gap = run_chart_data(&[1.0, f64::NAN, f64::NAN, 2.0], 1, RunStat::Mean).unwrap();
        assert!(gap.stats[1].is_nan(), "an empty subgroup has no point");
        assert!(run_chart_data(&[f64::NAN], 1, RunStat::Mean).is_none());
        assert!(run_chart_data(&v, 0, RunStat::Mean).is_none());
    }

    #[test]
    fn the_chart_has_the_statistic_the_values_and_a_dashed_reference_line() {
        let mut p = Project::new();
        let book = p.add_workbook("d");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric((1..=10).map(f64::from).collect())).unwrap();
        let (rb, g) = p.plot_run_chart(y, RunGroups::Size(2), RunStat::Mean, true).unwrap();
        let ws = p.workbook(rb).unwrap().sheet();
        assert_eq!(ws.columns.len(), 4);
        assert_eq!(ws.columns[1].numeric().unwrap(), [1.5, 3.5, 5.5, 7.5, 9.5]);
        let l = &p.graph(g).unwrap().layers[0];
        assert_eq!(l.plots.len(), 2);
        assert_eq!(l.plots[1].kind, PlotKind::LineSymbol);
        assert_eq!(l.plots[0].kind, PlotKind::Scatter);
        assert_eq!(l.straight_lines.len(), 1);
        assert_eq!((l.straight_lines[0].value, l.straight_lines[0].dash), (5.5, Dash::Dash));
        assert!(l.labels.iter().any(|t| t.text == "Mean = 5.5"));
        assert!(p.window(g).unwrap().title().starts_with("RunChart"));
        let (_, g2) = p.plot_run_chart(y, RunGroups::Size(1), RunStat::Median, false).unwrap();
        assert_eq!(p.graph(g2).unwrap().layers[0].plots.len(), 1);
    }

    #[test]
    fn groups_by_name_take_the_rows_of_each_name() {
        // T270: rows 1, 2, 4 are b, row 3 and row 6 are a, row 5 has no name. Row 6 holds no value.
        let v = [1.0, 2.0, 3.0, 4.0, 5.0, f64::NAN];
        let n: Vec<Option<String>> =
            ["b", "b", "a", "b", "", "a"].iter().map(|s| (!s.is_empty()).then(|| s.to_string())).collect();
        let (labels, d) = run_chart_groups(&v, &n, RunStat::Mean).unwrap();
        assert_eq!(labels, ["b", "a"], "the order of the first row of each name");
        assert_eq!(d.stats, [7.0 / 3.0, 3.0]);
        assert_eq!(d.points, [(1.0, 1.0), (1.0, 2.0), (2.0, 3.0), (1.0, 4.0)]);
        assert_eq!(d.reference, 2.5, "the mean of 1, 2, 3 and 4: row 5 has no name, row 6 no value");
        let (_, m) = run_chart_groups(&v, &n, RunStat::Median).unwrap();
        assert_eq!(m.stats, [2.0, 3.0]);
        // A name whose rows hold no value is a subgroup with no point; no value at all gives None.
        let gap = [Some("a".to_string()), Some("b".to_string())];
        let (labels, g) = run_chart_groups(&[1.0, f64::NAN], &gap, RunStat::Mean).unwrap();
        assert_eq!((labels.len(), g.stats[0]), (2, 1.0));
        assert!(g.stats[1].is_nan());
        assert!(run_chart_groups(&[f64::NAN], &gap[..1], RunStat::Mean).is_none());
        assert!(run_chart_groups(&[1.0, 2.0], &[None, None], RunStat::Mean).is_none());
    }

    #[test]
    fn a_group_column_makes_the_group_column_and_the_tick_labels() {
        let mut p = Project::new();
        let book = p.add_workbook("d");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
        // Names that come back later ("lot a" in rows 1 and 3), and a column of another book as the refused one.
        let names = lots(&["lot a", "lot b", "lot a", "lot c", "lot b"]);
        let g = p.add_column(book, 0, Designation::Label, ColumnData::text(names)).unwrap();
        let other = p.add_workbook("other");
        let far = p.add_column(other, 0, Designation::Label, ColumnData::text(lots(&["x"; 5]))).unwrap();
        assert!(matches!(
            p.plot_run_chart(y, RunGroups::Column(far), RunStat::Mean, false),
            Err(ProjectError::NoSuchColumn(c)) if c == far
        ));
        p.column_mut(g).unwrap().long_name = "Lot".into();
        let (rb, gr) = p.plot_run_chart(y, RunGroups::Column(g), RunStat::Mean, false).unwrap();
        let ws = p.workbook(rb).unwrap().sheet();
        let group = ws.columns.last().unwrap();
        assert_eq!(group.short_name, "Group");
        assert_eq!(group.designation, Designation::Label);
        assert_eq!(group.text().unwrap(), ["lot a", "lot b", "lot c"]);
        let l = &p.graph(gr).unwrap().layers[0];
        assert_eq!(l.x_axis.tick_label_source, TickLabelSource::Column { column: group.id });
        assert_eq!(l.x_axis.title.as_deref(), Some("Lot"), "the group column's name is the X title");
        assert_eq!(l.plots[0].kind, PlotKind::LineSymbol);
        assert_eq!(ws.columns[1].numeric().unwrap(), [2.0, 3.5, 4.0], "lot a holds 1 and 3, lot b 2 and 5");
        // A size leaves the sheet and the axis as before.
        let (rb2, gr2) = p.plot_run_chart(y, RunGroups::Size(2), RunStat::Mean, false).unwrap();
        assert_eq!(p.workbook(rb2).unwrap().sheet().columns.len(), 2);
        assert_eq!(p.graph(gr2).unwrap().layers[0].x_axis.tick_label_source, TickLabelSource::Auto);
    }

    #[test]
    fn group_labels_are_the_cells_as_the_sheet_shows_them() {
        // Dates (Origin's day numbers of 2026-03-01 and 2026-03-02) and rounded General numbers: the labels are
        // the cells' text, not the stored numbers.
        let mut p = Project::new();
        let book = p.add_workbook("d");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let first = crate::datetime::date_value(2026, 3, 1).unwrap();
        let days = vec![first, first + 1.0, first];
        let day = p.add_column(book, 0, Designation::Label, ColumnData::numeric(days)).unwrap();
        p.column_mut(day).unwrap().format = NumberFormat::Date(DatePattern::Iso);
        let (rb, _) = p.plot_run_chart(y, RunGroups::Column(day), RunStat::Mean, false).unwrap();
        let ws = p.workbook(rb).unwrap().sheet();
        assert_eq!(ws.columns.last().unwrap().text().unwrap(), ["2026-03-01", "2026-03-02"]);
        let sums =
            p.add_column(book, 0, Designation::Label, ColumnData::numeric(vec![0.1 + 0.2, 1.0, 0.1 + 0.2])).unwrap();
        let (rb2, _) = p.plot_run_chart(y, RunGroups::Column(sums), RunStat::Mean, false).unwrap();
        let ws2 = p.workbook(rb2).unwrap().sheet();
        assert_eq!(ws2.columns.last().unwrap().text().unwrap(), ["0.3", "1"], "the sheet shows 0.3, not its digits");
    }

    #[test]
    fn masked_cells_are_left_out_of_a_run_chart() {
        // Row 3 (value 100) is masked: the subgroup mean and the reference are those of 1 and 2 only.
        let mut p = Project::new();
        let book = p.add_workbook("d");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 100.0])).unwrap();
        let g = p.add_column(book, 0, Designation::Label, ColumnData::text(lots(&["a", "a", "a"]))).unwrap();
        p.column_mut(y).unwrap().mask.insert(2);
        let (rb, gr) = p.plot_run_chart(y, RunGroups::Column(g), RunStat::Mean, true).unwrap();
        let ws = p.workbook(rb).unwrap().sheet();
        assert_eq!(ws.columns[1].numeric().unwrap(), [1.5]);
        assert_eq!(ws.columns[3].numeric().unwrap(), [1.0, 2.0], "the masked point is not drawn");
        let l = &p.graph(gr).unwrap().layers[0];
        assert_eq!(l.straight_lines[0].value, 1.5);
        let (rb2, _) = p.plot_run_chart(y, RunGroups::Size(3), RunStat::Mean, false).unwrap();
        assert_eq!(p.workbook(rb2).unwrap().sheet().columns[1].numeric().unwrap(), [1.5]);
        // The same row with its group cell masked instead of its value: the row belongs to no subgroup.
        p.column_mut(y).unwrap().mask.clear();
        p.column_mut(g).unwrap().mask.insert(2);
        let (rb3, gr3) = p.plot_run_chart(y, RunGroups::Column(g), RunStat::Mean, true).unwrap();
        let ws3 = p.workbook(rb3).unwrap().sheet();
        assert_eq!(ws3.columns[1].numeric().unwrap(), [1.5]);
        assert_eq!(ws3.columns[3].numeric().unwrap(), [1.0, 2.0], "the row without a name is not drawn");
        assert_eq!(p.graph(gr3).unwrap().layers[0].straight_lines[0].value, 1.5);
        // With masking switched off the row counts again.
        p.column_mut(g).unwrap().mask_disabled = true;
        let (rb4, _) = p.plot_run_chart(y, RunGroups::Column(g), RunStat::Mean, false).unwrap();
        assert_eq!(p.workbook(rb4).unwrap().sheet().columns[1].numeric().unwrap(), [103.0 / 3.0]);
    }

    fn lots(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }
}
