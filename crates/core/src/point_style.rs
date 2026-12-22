//! Styles of single points of a plot (T744): the points that were edited on their own, and the colour lists that give
//! each point its colour by its row or by the value of a column.

use crate::color::Color;
use crate::column::{Column, ColumnData};
use crate::graph::{FillPattern, LevelTable, SymbolInterior, SymbolShape};
use crate::ids::ColumnId;
use serde::{Deserialize, Serialize};

/// What one point draws in another way than the rest of its plot; `None` follows the plot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PointStyle {
    /// The row of the point, counted from 0.
    pub row: usize,
    /// The colour of the symbol or the fill of the bar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// The outline of the bar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_pt: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<SymbolShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interior: Option<SymbolInterior>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<FillPattern>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern_color: Option<Color>,
}

/// A list of colours that the points of a plot take in turn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointColors {
    pub colors: Vec<Color>,
    /// The column that names the place in the list: a number is the place itself (1 is the first colour), a text the
    /// place of its first appearance in the column. `None` counts the rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<ColumnId>,
    /// Colours by the value in the column `by`; they replace the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<LevelTable>,
}

impl PointColors {
    /// The colour of each of `rows` rows; `column` is the one named by `by`. A row without a value has none.
    pub fn of_rows(&self, rows: usize, column: Option<&Column>) -> Vec<Option<Color>> {
        if let Some(table) = &self.levels {
            let values = column.and_then(|c| c.numeric()).unwrap_or(&[]);
            return (0..rows).map(|r| values.get(r).and_then(|v| table.color_of(*v))).collect();
        }
        let n = self.colors.len();
        if n == 0 {
            return vec![None; rows];
        }
        self.places(rows, column).into_iter().map(|p| Some(self.colors[p? % n])).collect()
    }

    /// The first row that takes the colour number `place`, counted from 0: what a legend line of that colour stands for.
    pub fn row_of(&self, place: usize, rows: usize, column: Option<&Column>) -> Option<usize> {
        self.places(rows, column).iter().position(|p| *p == Some(place))
    }

    /// The 0-based number of the colour of each row before the list starts again.
    fn places(&self, rows: usize, column: Option<&Column>) -> Vec<Option<usize>> {
        let Some(column) = column else {
            return (0..rows).map(Some).collect();
        };
        let mut seen: Vec<String> = Vec::new();
        let numeric = matches!(column.data, ColumnData::Numeric(_));
        (0..rows)
            .map(|r| {
                let text = if r < column.len() { column.cell_text(r) } else { String::new() };
                let text = text.trim();
                if text.is_empty() || text == "--" {
                    return None;
                }
                match text.parse::<f64>() {
                    Ok(v) if numeric => (v.is_finite() && v >= 1.0).then(|| v as usize - 1),
                    _ => Some(seen.iter().position(|s| s == text).unwrap_or_else(|| {
                        seen.push(text.to_string());
                        seen.len() - 1
                    })),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_of_a_list_are_taken_by_row_and_by_the_text_of_a_column() {
        let list = PointColors { colors: vec![Color::RED, Color::BLACK], by: None, levels: None };
        assert_eq!(list.of_rows(3, None), [Some(Color::RED), Some(Color::BLACK), Some(Color::RED)]);
        let mut c = Column::new(ColumnId(1), "A", crate::Designation::Y, ColumnData::text(Vec::new()));
        c.data = ColumnData::text(["b", "a", "", "b"].map(String::from).to_vec());
        assert_eq!(list.of_rows(5, Some(&c)), [Some(Color::RED), Some(Color::BLACK), None, Some(Color::RED), None]);
        assert_eq!((list.row_of(1, 4, Some(&c)), list.row_of(2, 4, Some(&c))), (Some(1), None));
        c.data = ColumnData::numeric(vec![2.0, 1.0, f64::NAN, 3.0]);
        assert_eq!(list.of_rows(4, Some(&c)), [Some(Color::BLACK), Some(Color::RED), None, Some(Color::RED)]);
    }
}
