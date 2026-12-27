//! Indexed data (T76): one data column whose rows are split by the values (levels) of one or two group columns.
//! The grouped column and grouped box plots read their levels from here.

use crate::column::{Column, ColumnData};
use std::collections::HashMap;

/// A group cell as text: the cell itself, trimmed, or a number written without a trailing ".0". `None` when empty
/// (the row is left out).
pub fn level_text(col: &Column, row: usize) -> Option<String> {
    match &col.data {
        ColumnData::Text(v) => v.get(row).map(|s| s.trim()).filter(|s| !s.is_empty()).map(str::to_string),
        ColumnData::Mixed { .. } if col.data.text_cell(row).is_some() => {
            col.data.text_cell(row).map(|s| s.trim().to_string())
        }
        ColumnData::Numeric(v) | ColumnData::Mixed { numbers: v, .. } => v
            .get(row)
            .copied()
            .filter(|x| !x.is_nan())
            .map(|x| if x.fract() == 0.0 && x.abs() < 1e15 { format!("{}", x as i64) } else { format!("{x}") }),
    }
}

/// A group cell as the factor of a test reads it (ANOVA, cross tabulation), by Origin's measured rule
/// (statistics.md, "Level names of a factor column"): the text exactly as it is, blanks before, after or alone
/// included, so `a`, `a ` and ` a` are three levels. `None` for an empty cell and for `--`. Numbers are written
/// as [`level_text`] writes them. Names that differ only in case are one level: compare them with [`factor_index`].
pub fn factor_text(col: &Column, row: usize) -> Option<String> {
    let text = match &col.data {
        ColumnData::Text(v) => v.get(row).map(String::as_str),
        ColumnData::Mixed { .. } => col.data.text_cell(row),
        ColumnData::Numeric(_) => None,
    };
    match text {
        Some(t) => Some(t).filter(|t| !t.is_empty() && *t != "--").map(str::to_string),
        None => level_text(col, row),
    }
}

/// The number of factor level `name` in `levels`, ignoring case; a new name is added, so that the levels stand in
/// the order they first appear, spelled as first met.
pub fn factor_index(levels: &mut Vec<String>, name: &str) -> usize {
    let key = name.to_lowercase();
    levels.iter().position(|l| l.to_lowercase() == key).unwrap_or_else(|| {
        levels.push(name.to_string());
        levels.len() - 1
    })
}

/// The factor levels of a column in the order they first appear, each spelled as it first appears: names that differ
/// only in case are one level, as [`factor_index`] reads them. A lookup is a hash lookup, so many levels stay quick.
#[derive(Default)]
pub struct FactorLevels {
    pub names: Vec<String>,
    at: HashMap<String, usize>,
}

impl FactorLevels {
    /// The number of level `name`; a new name is added at the end.
    pub fn index(&mut self, name: &str) -> usize {
        if let Some(&i) = self.at.get(&name.to_lowercase()) {
            return i;
        }
        self.names.push(name.to_string());
        self.at.insert(name.to_lowercase(), self.names.len() - 1);
        self.names.len() - 1
    }
}

/// Orders two level names: numerically when `numeric` (every level is a number), else by plain string order
/// (case-sensitive; Argos's choice, Origin sorts alphabetically).
fn compare(numeric: bool, a: &str, b: &str) -> std::cmp::Ordering {
    if numeric && let (Ok(x), Ok(y)) = (a.parse::<f64>(), b.parse::<f64>()) {
        return x.total_cmp(&y);
    }
    a.cmp(b)
}

/// The distinct levels of `col`, sorted: numerically when every level parses as a number, else in string order.
/// Empty cells are no level.
pub fn levels(col: &Column) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for row in 0..col.data.len() {
        if let Some(t) = level_text(col, row)
            && !out.contains(&t)
        {
            out.push(t);
        }
    }
    sort_levels(&mut out);
    out
}

/// Sorts level names the way [`levels`] does: numerically when every one parses as a number, else in string order.
pub fn sort_levels(levels: &mut [String]) {
    let numeric = levels.iter().all(|l| l.parse::<f64>().is_ok_and(f64::is_finite));
    levels.sort_by(|a, b| compare(numeric, a, b));
}

/// The cells of `col` counted per distinct value (T83, Pareto chart): `(value as text, count)`, most frequent first,
/// values with the same count in the order of their first cell. Empty cells are not counted (Argos's choice).
pub fn counts_descending(col: &Column) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for row in 0..col.data.len() {
        let Some(t) = level_text(col, row) else { continue };
        match out.iter_mut().find(|(l, _)| *l == t) {
            Some((_, n)) => *n += 1,
            None => out.push((t, 1)),
        }
    }
    out.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    out
}

/// The position of `level` in `levels`.
pub fn level_position(levels: &[String], level: &str) -> Option<usize> {
    levels.iter().position(|l| l == level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::Designation;
    use crate::ids::ColumnId;

    fn text(v: &[&str]) -> Column {
        Column::new(ColumnId(1), "G", Designation::Y, ColumnData::text(v.iter().map(|s| s.to_string()).collect()))
    }

    #[test]
    fn factor_names_ignore_case_and_keep_blanks() {
        // The groups Origin made of these cells (statistics.md, "Level names of a factor column").
        let c = text(&["a", "a ", " a", "A", "", " ", "--", "1", "1.0"]);
        let mut levels = Vec::new();
        let got: Vec<Option<usize>> =
            (0..c.data.len()).map(|r| factor_text(&c, r).map(|t| factor_index(&mut levels, &t))).collect();
        assert_eq!(got, [Some(0), Some(1), Some(2), Some(0), None, Some(3), None, Some(4), Some(5)]);
        assert_eq!(levels, ["a", "a ", " a", " ", "1", "1.0"]);
    }

    #[test]
    fn non_finite_words_do_not_make_levels_numeric() {
        let mut l = vec!["NaN".to_string(), "5".to_string()];
        sort_levels(&mut l);
        assert_eq!(l, ["5", "NaN"].map(String::from));
        let mut l = vec!["Inf".to_string(), "10".to_string()];
        sort_levels(&mut l);
        assert_eq!(l, ["10", "Inf"].map(String::from));
    }

    #[test]
    fn text_levels_sort_in_string_order_and_skip_empty_cells() {
        let c = text(&["b", "a", "", "b", " c ", "B"]);
        assert_eq!(levels(&c), ["B", "a", "b", "c"]);
        assert_eq!(level_text(&c, 2), None);
        assert_eq!(level_text(&c, 4).as_deref(), Some("c"));
    }

    #[test]
    fn numeric_levels_sort_numerically() {
        let c = Column::new(ColumnId(1), "G", Designation::Y, ColumnData::numeric(vec![10.0, 2.0, f64::NAN, 2.0, 1.5]));
        assert_eq!(levels(&c), ["1.5", "2", "10"]);
        // Text that is all numbers sorts numerically too.
        assert_eq!(levels(&text(&["10", "9", "100"])), ["9", "10", "100"]);
    }

    #[test]
    fn mixed_levels_use_string_order() {
        assert_eq!(levels(&text(&["10", "9", "a"])), ["10", "9", "a"]);
        assert_eq!(level_position(&levels(&text(&["x", "y"])), "y"), Some(1));
    }
}
