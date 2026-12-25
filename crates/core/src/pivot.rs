//! Worksheet > Pivot Table (Origin's X-Function `wpivot`): one row per distinct value, or
//! combination of values, of the row source columns, one column per distinct value of the column
//! source, and in each cell the count of the rows or the sum, mean, minimum or maximum of a data
//! column over them. The table goes to a new sheet of the same workbook (one undo step). The
//! options and their defaults are `wpivot`'s; the output's layout details are Argos's own and
//! unmeasured (docs/spec/workbook-model.md "Pivot Table"). Smaller values can be combined into one
//! "Others" column or row, extra categories added, and the column keys put into a user parameter row
//! (`wpivot`'s published pages; not measured).

use crate::analysis::AnalysisError;
use crate::column::{Column, ColumnData, Designation};
use crate::ids::{ColumnId, WindowId};
use crate::project::Project;
use crate::worksheet::Worksheet;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

/// `wpivot`'s `method`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Method {
    #[default]
    Count,
    Sum,
    Mean,
    Min,
    Max,
}

impl Method {
    pub const ALL: [Method; 5] = [Method::Count, Method::Sum, Method::Mean, Method::Min, Method::Max];

    pub fn label(self) -> &'static str {
        match self {
            Method::Count => "Count",
            Method::Sum => "Sum",
            Method::Mean => "Mean",
            Method::Min => "Min",
            Method::Max => "Max",
        }
    }
}

/// `wpivot`'s `sort_total` (rows) and `sort_col` (columns): by the labels, by the totals, or in
/// order of first appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    LabelsAscending,
    LabelsDescending,
    TotalsAscending,
    TotalsDescending,
    None,
}

impl Sort {
    /// The row choices in `sort_total`'s order (0 to 4).
    pub const ROWS: [Sort; 5] =
        [Sort::LabelsAscending, Sort::TotalsDescending, Sort::TotalsAscending, Sort::LabelsDescending, Sort::None];
    /// The column choices in `sort_col`'s order (0 to 4).
    pub const COLUMNS: [Sort; 5] =
        [Sort::LabelsAscending, Sort::LabelsDescending, Sort::TotalsAscending, Sort::TotalsDescending, Sort::None];

    /// The name of the choice for rows (`row`) or columns.
    pub fn label(self, row: bool) -> &'static str {
        match (self, row) {
            (Sort::LabelsAscending, true) => "Row Labels Ascending",
            (Sort::LabelsDescending, true) => "Row Labels Descending",
            (Sort::LabelsAscending, false) => "Column Labels Ascending",
            (Sort::LabelsDescending, false) => "Column Labels Descending",
            (Sort::TotalsAscending, true) => "Ascending by Row Totals",
            (Sort::TotalsDescending, true) => "Descending by Row Totals",
            (Sort::TotalsAscending, false) => "Ascending by Column Totals",
            (Sort::TotalsDescending, false) => "Descending by Column Totals",
            (Sort::None, _) => "None",
        }
    }
}

/// `wpivot`'s `normalize`: each column divided by its column total.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Normalize {
    #[default]
    None,
    Fraction,
    Percent,
}

/// `wpivot`'s `pos`: where a value column's label goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InfoPosition {
    LongName,
    #[default]
    Comments,
    /// After the data column's Long Name (or the method's name for Count), separated by a space.
    AppendToLongName,
    /// Into a user parameter row (`udl`), see [`PivotOptions::param_from`].
    Parameter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PivotOptions {
    pub rows: Vec<ColumnId>,
    pub column: ColumnId,
    /// Not read by Count.
    pub data: Option<ColumnId>,
    pub method: Method,
    pub row_totals: bool,
    pub column_totals: bool,
    pub sort_rows: Sort,
    pub sort_columns: Sort,
    pub normalize: Normalize,
    /// Missing combinations as 0 (`zero`, default on) or empty.
    pub zeros: bool,
    pub info: InfoPosition,
    /// Which smaller categories are combined into one (`dir`).
    pub combine: Combine,
    /// What makes a category small (`vmode`).
    pub mode: CombineMode,
    /// The percent, or N of the top N modes (`threshold`).
    pub threshold: Option<f64>,
    /// The reference row (combining columns) or column (combining rows) of the reference modes
    /// (`refrow`): its label, several row sources joined by `_`.
    pub reference: String,
    /// The label of the combined column or row (`label`); empty is "Others".
    pub others_label: String,
    /// Row categories the result must have (`exrow`), separated by `|`; several row sources
    /// joined by `_`.
    pub extra_rows: String,
    /// Column categories the result must have (`excol`), separated by `|`.
    pub extra_columns: String,
    /// With `InfoPosition::Parameter`, where the parameter row's name comes from (`udlabel`): `L`,
    /// `G`, `C` or `U` of the column source, or a name. Empty is the column source's name.
    pub param_from: String,
}

/// `wpivot`'s `dir`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Combine {
    #[default]
    None,
    Column,
    Row,
}

/// `wpivot`'s `vmode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CombineMode {
    /// Total below `threshold` percent of the grand total.
    #[default]
    PercentOfTotal,
    /// Value in the reference row or column below `threshold` percent of its total.
    PercentOfReference,
    /// Totals not among the top N.
    TopOfTotal,
    /// Values in the reference row or column not among the top N.
    TopOfReference,
}

impl CombineMode {
    pub const ALL: [CombineMode; 4] = [
        CombineMode::PercentOfTotal,
        CombineMode::PercentOfReference,
        CombineMode::TopOfTotal,
        CombineMode::TopOfReference,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CombineMode::PercentOfTotal => "By Percent of Grand Total",
            CombineMode::PercentOfReference => "By Percent of Reference Row/Col",
            CombineMode::TopOfTotal => "Top N of Grand Total",
            CombineMode::TopOfReference => "Top N of Reference Row/Col",
        }
    }

    pub fn uses_reference(self) -> bool {
        matches!(self, CombineMode::PercentOfReference | CombineMode::TopOfReference)
    }

    pub fn is_top(self) -> bool {
        matches!(self, CombineMode::TopOfTotal | CombineMode::TopOfReference)
    }
}

impl PivotOptions {
    /// `wpivot`'s defaults for these sources.
    pub fn new(rows: Vec<ColumnId>, column: ColumnId, data: Option<ColumnId>) -> Self {
        PivotOptions {
            rows,
            column,
            data,
            method: Method::Count,
            row_totals: false,
            column_totals: false,
            sort_rows: Sort::TotalsDescending,
            sort_columns: Sort::LabelsAscending,
            normalize: Normalize::None,
            zeros: true,
            info: InfoPosition::Comments,
            combine: Combine::None,
            mode: CombineMode::PercentOfTotal,
            threshold: None,
            reference: String::new(),
            others_label: String::new(),
            extra_rows: String::new(),
            extra_columns: String::new(),
            param_from: String::new(),
        }
    }
}

/// A distinct value of a source column: numbers sort before texts, numbers by value, texts by
/// their characters.
#[derive(Clone, Debug)]
pub enum Key {
    Num(f64),
    Text(String),
}

impl Key {
    pub fn label(&self) -> String {
        match self {
            Key::Num(x) => x.to_string(),
            Key::Text(t) => t.clone(),
        }
    }

    fn id(&self) -> (bool, u64, &str) {
        match self {
            Key::Num(x) => (false, if *x == 0.0 { 0 } else { x.to_bits() }, ""),
            Key::Text(t) => (true, 0, t.as_str()),
        }
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Eq for Key {}

impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id().hash(state);
    }
}

impl Ord for Key {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Key::Num(a), Key::Num(b)) => a.total_cmp(b),
            (Key::Num(_), Key::Text(_)) => Ordering::Less,
            (Key::Text(_), Key::Num(_)) => Ordering::Greater,
            (Key::Text(a), Key::Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The table before it becomes columns: labels in their final order and the cells (NaN for an
/// empty one), plus the totals when asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub rows: Vec<Vec<Key>>,
    pub columns: Vec<Key>,
    /// `cells[r][c]`.
    pub cells: Vec<Vec<f64>>,
    pub row_totals: Option<Vec<f64>>,
    pub column_totals: Option<Vec<f64>>,
    /// The total of the Row Total column, when both totals are on.
    pub grand_total: Option<f64>,
    /// The last column (row) is the combined one; its key is the label.
    pub combined: Combine,
}

/// One source row: its row keys, column key and data value (NaN when missing).
pub type Record = (Vec<Key>, Key, f64);

fn sum(v: impl Iterator<Item = f64>) -> f64 {
    v.filter(|x| !x.is_nan()).sum()
}

#[derive(Clone, Copy)]
struct Acc {
    /// Records, with or without a data value.
    n: usize,
    /// Records with a data value.
    values: usize,
    sum: f64,
    /// The sum of the absolute values: what rounding in `sum` is measured against.
    abs: f64,
    min: f64,
    max: f64,
}

impl Acc {
    const EMPTY: Acc = Acc { n: 0, values: 0, sum: 0.0, abs: 0.0, min: f64::INFINITY, max: f64::NEG_INFINITY };

    fn add(&mut self, v: f64) {
        self.n += 1;
        if !v.is_nan() {
            self.values += 1;
            self.sum += v;
            self.abs += v.abs();
            self.min = self.min.min(v);
            self.max = self.max.max(v);
        }
    }

    fn merge(&mut self, other: &Acc) {
        self.n += other.n;
        self.values += other.values;
        self.sum += other.sum;
        self.abs += other.abs;
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
    }

    fn value(&self, method: Method) -> f64 {
        match method {
            Method::Count => self.n as f64,
            Method::Sum => self.sum,
            _ if self.values == 0 => f64::NAN,
            Method::Mean => self.sum / self.values as f64,
            Method::Min => self.min,
            Method::Max => self.max,
        }
    }
}

/// One side of the table: the categories in order of first appearance, extra ones last.
struct Axis {
    keys: Vec<Vec<Key>>,
    totals: Vec<Acc>,
    /// Asked for by the extra values (with or without records).
    extra: Vec<bool>,
}

impl Axis {
    fn joined(keys: &[Key]) -> String {
        keys.iter().map(Key::label).collect::<Vec<_>>().join("_")
    }

    /// The category with this label: as given first, then without the blanks around it (around
    /// each part, for several row sources).
    fn find(&self, label: &str) -> Option<usize> {
        let bare = |label: &str| {
            if self.keys.first().is_some_and(|k| k.len() > 1) {
                label.split('_').map(str::trim).collect::<Vec<_>>().join("_")
            } else {
                label.trim().to_string()
            }
        };
        let exact = self.keys.iter().position(|k| Self::joined(k) == label);
        let trimmed = || {
            let label = bare(label);
            self.keys.iter().position(|k| bare(&Self::joined(k)) == label)
        };
        exact.or_else(trimmed).or_else(|| {
            // A number written another way, for example 2001.0.
            let x: f64 = label.trim().parse().ok()?;
            self.keys.iter().position(|k| matches!(k[..], [Key::Num(y)] if y == x))
        })
    }

    /// Adds the categories of an extra values text, separated by `|`.
    fn add_extras(&mut self, text: &str, parts: usize) -> Result<(), AnalysisError> {
        for piece in text.split('|').filter(|p| !p.trim().is_empty()) {
            if let Some(i) = self.find(piece) {
                self.extra[i] = true;
                continue;
            }
            let piece = piece.trim();
            let words: Vec<&str> = if parts == 1 { vec![piece] } else { piece.split('_').map(str::trim).collect() };
            if words.len() != parts {
                return Err(AnalysisError::BadOption(format!(
                    "the extra value \"{piece}\" needs {parts} values joined by _, one for each row source"
                )));
            }
            let key: Vec<Key> = words
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    let text = self.keys.iter().any(|k| matches!(k[i], Key::Text(_)));
                    match w.parse::<f64>() {
                        Ok(x) if !text && x.is_finite() => Key::Num(x),
                        _ => Key::Text((*w).to_string()),
                    }
                })
                .collect();
            if let Some(i) = self.keys.iter().position(|k| *k == key) {
                self.extra[i] = true;
                continue;
            }
            self.keys.push(key);
            self.totals.push(Acc::EMPTY);
            self.extra.push(true);
        }
        Ok(())
    }
}

/// Which categories of `axis` are small (`dir`'s side), or an error saying why the rule cannot be
/// applied. `reference` gives each category's records in the reference row or column, and that
/// row's or column's total, for the reference modes.
fn small_categories(
    o: &PivotOptions,
    axis: &Axis,
    reference: Option<(Vec<Acc>, Acc)>,
    all: &Acc,
) -> Result<Vec<bool>, AnalysisError> {
    let bad = |m: &str| AnalysisError::BadOption(m.to_string());
    let threshold = o.threshold.filter(|t| t.is_finite()).ok_or_else(|| {
        bad(if o.mode.is_top() { "give N, the number to keep" } else { "give the percent to combine below" })
    })?;
    // The value each category is judged by. Without records a count or sum is 0; other methods
    // have no value.
    let (values, of): (Vec<f64>, &Acc) = match &reference {
        Some((cells, total)) => (cells.iter().map(|a| a.value(o.method)).collect(), total),
        None => (axis.totals.iter().map(|a| a.value(o.method)).collect(), all),
    };
    let total = of.value(o.method);
    if o.mode.is_top() {
        if threshold < 1.0 || threshold.fract() != 0.0 {
            return Err(bad("N must be a whole number of at least 1"));
        }
        let mut order: Vec<usize> = (0..values.len()).collect();
        // Largest first, a missing value last; equal ones by label.
        order.sort_by(|a, b| axis.keys[*a].cmp(&axis.keys[*b]));
        order.sort_by(|a, b| nan_last(values[*a], values[*b], true));
        let mut small = vec![true; values.len()];
        for i in order.into_iter().take(threshold.min(values.len() as f64) as usize) {
            small[i] = false;
        }
        return Ok(small);
    }
    if threshold < 0.0 {
        return Err(bad("the percent must not be negative"));
    }
    // A sum or mean whose values cancel out to rounding noise has no percentages. The noise is
    // judged against those values only, not against the rest of the table.
    let noise = matches!(o.method, Method::Sum | Method::Mean) && of.sum.abs() <= of.abs * 1e-12;
    if !total.is_finite() || total == 0.0 || noise {
        return Err(bad(if reference.is_some() {
            "the total of the reference row or column is zero or missing, so it has no percentages"
        } else {
            "the grand total is zero or missing, so it has no percentages"
        }));
    }
    // Exactly the threshold stays ("less than"), also when rounding puts it a hair below.
    let limit = threshold * (1.0 - 1e-12);
    Ok(values.iter().map(|v| v.is_nan() || v / total * 100.0 < limit).collect())
}

/// Numbers in `total_cmp` order (reversed when `descending`), missing ones last either way.
fn nan_last(a: f64, b: f64, descending: bool) -> Ordering {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) if descending => b.total_cmp(&a),
        (false, false) => a.total_cmp(&b),
    }
}

fn order_of(axis: &Axis, sort: Sort, method: Method, combined: bool) -> Vec<usize> {
    // The combined category is always last.
    let n = axis.keys.len() - usize::from(combined);
    let mut order: Vec<usize> = (0..n).collect();
    let by_label = |a: &usize, b: &usize| axis.keys[*a].cmp(&axis.keys[*b]);
    match sort {
        Sort::LabelsAscending => order.sort_by(by_label),
        Sort::LabelsDescending => order.sort_by(|a, b| by_label(b, a)),
        Sort::TotalsAscending | Sort::TotalsDescending => {
            // Stable sorts, so equal totals keep the labels' ascending order.
            order.sort_by(by_label);
            let desc = sort == Sort::TotalsDescending;
            order.sort_by(|a, b| nan_last(axis.totals[*a].value(method), axis.totals[*b].value(method), desc));
        }
        Sort::None => {}
    }
    if combined {
        order.push(n);
    }
    order
}

/// Builds the table from the usable source rows (in sheet order).
pub fn build(records: &[Record], o: &PivotOptions) -> Result<Table, AnalysisError> {
    let mut rows = Axis { keys: Vec::new(), totals: Vec::new(), extra: Vec::new() };
    let mut cols = Axis { keys: Vec::new(), totals: Vec::new(), extra: Vec::new() };
    let mut row_index: HashMap<&[Key], usize> = HashMap::new();
    let mut col_index: HashMap<&Key, usize> = HashMap::new();
    let mut acc: HashMap<(usize, usize), Acc> = HashMap::new();
    // Every record of a row, of a column and of the table, for the totals (T276: Origin applies the
    // method to them: the Row Total of a Mean table is the mean of the row's records).
    let mut all = Acc::EMPTY;
    for (rk, ck, v) in records {
        if o.method != Method::Count && v.is_nan() {
            continue;
        }
        let r = *row_index.entry(rk.as_slice()).or_insert_with(|| {
            rows.keys.push(rk.clone());
            rows.totals.push(Acc::EMPTY);
            rows.extra.push(false);
            rows.keys.len() - 1
        });
        let c = *col_index.entry(ck).or_insert_with(|| {
            cols.keys.push(vec![ck.clone()]);
            cols.totals.push(Acc::EMPTY);
            cols.extra.push(false);
            cols.keys.len() - 1
        });
        acc.entry((r, c)).or_insert(Acc::EMPTY).add(*v);
        rows.totals[r].add(*v);
        cols.totals[c].add(*v);
        all.add(*v);
    }
    rows.add_extras(&o.extra_rows, o.rows.len())?;
    cols.add_extras(&o.extra_columns, 1)?;
    // Combine the small categories of one side; extra values stay on their own.
    let mut combined = Combine::None;
    if o.combine != Combine::None {
        let by_column = o.combine == Combine::Column;
        let (axis, other) = if by_column { (&cols, &rows) } else { (&rows, &cols) };
        let cell = |i: usize, fixed: usize| {
            let at = if by_column { (fixed, i) } else { (i, fixed) };
            acc.get(&at).copied().unwrap_or(Acc::EMPTY)
        };
        let reference = if o.mode.uses_reference() {
            let what = if by_column { "row" } else { "column" };
            if o.reference.trim().is_empty() {
                return Err(AnalysisError::BadOption(format!("give the reference {what}")));
            }
            let at = other.find(&o.reference).ok_or_else(|| {
                AnalysisError::BadOption(format!("there is no {what} \"{}\" to refer to", o.reference.trim()))
            })?;
            Some(((0..axis.keys.len()).map(|i| cell(i, at)).collect(), other.totals[at]))
        } else {
            None
        };
        let small = small_categories(o, axis, reference, &all)?;
        // With none small there is no combined category; with only extra ones it stays, empty.
        if small.contains(&true) {
            let merged: Vec<bool> = small.iter().zip(&axis.extra).map(|(s, e)| *s && !*e).collect();
            let kept: Vec<usize> = (0..merged.len()).filter(|i| !merged[*i]).collect();
            // Old index to new; the combined one is last.
            let new: Vec<usize> = {
                let mut new = vec![kept.len(); merged.len()];
                for (j, i) in kept.iter().enumerate() {
                    new[*i] = j;
                }
                new
            };
            let mut moved: HashMap<(usize, usize), Acc> = HashMap::new();
            // In index order, so that the sums do not depend on the map's order.
            let mut cells_in_order: Vec<_> = acc.iter().collect();
            cells_in_order.sort_by_key(|(k, _)| **k);
            for (&(r, c), a) in cells_in_order {
                let at = if by_column { (r, new[c]) } else { (new[r], c) };
                moved.entry(at).or_insert(Acc::EMPTY).merge(a);
            }
            acc = moved;
            let axis = if by_column { &mut cols } else { &mut rows };
            let label = match o.others_label.trim() {
                "" => "Others",
                l => l,
            };
            let mut key = vec![Key::Text(label.to_string())];
            key.resize(axis.keys.first().map_or(1, Vec::len), Key::Text(String::new()));
            let mut total = Acc::EMPTY;
            for i in (0..merged.len()).filter(|i| merged[*i]) {
                total.merge(&axis.totals[i]);
            }
            axis.keys = kept.iter().map(|i| axis.keys[*i].clone()).chain([key]).collect();
            axis.totals = kept.iter().map(|i| axis.totals[*i]).chain([total]).collect();
            axis.extra = kept.iter().map(|i| axis.extra[*i]).chain([false]).collect();
            combined = o.combine;
        }
    }
    let missing = if o.zeros { 0.0 } else { f64::NAN };
    let mut cells: Vec<Vec<f64>> = (0..rows.keys.len())
        .map(|r| {
            (0..cols.keys.len())
                .map(|c| match acc.get(&(r, c)) {
                    Some(a) => a.value(o.method),
                    // A category with no records at all has no mean, minimum or maximum.
                    None if (rows.totals[r].n == 0 || cols.totals[c].n == 0)
                        && !matches!(o.method, Method::Count | Method::Sum) =>
                    {
                        f64::NAN
                    }
                    None => missing,
                })
                .collect()
        })
        .collect();
    // The totals apply the method to every record of the row or column (for Count and Sum the same as
    // adding the cells); sorting by totals uses them before normalizing.
    let raw_row_total: Vec<f64> = rows.totals.iter().map(|a| a.value(o.method)).collect();
    let raw_col_total: Vec<f64> = cols.totals.iter().map(|a| a.value(o.method)).collect();
    // Normalize each column by its total.
    if o.normalize != Normalize::None {
        let scale = if o.normalize == Normalize::Percent { 100.0 } else { 1.0 };
        for c in 0..cols.keys.len() {
            let total = sum(cells.iter().map(|row| row[c]));
            for row in &mut cells {
                if !row[c].is_nan() {
                    row[c] = if total != 0.0 { row[c] / total * scale } else { f64::NAN };
                }
            }
        }
    }
    // The Row Total column is the raw row totals; normalized, it is divided by its own total as the other
    // columns are (Origin 2016, T276: East 16 of 36 is 44.44 %, not the sum of East's percentages).
    let row_total: Vec<f64> = if o.normalize == Normalize::None {
        raw_row_total
    } else {
        let scale = if o.normalize == Normalize::Percent { 100.0 } else { 1.0 };
        let total = sum(raw_row_total.iter().copied());
        raw_row_total.iter().map(|t| if total != 0.0 { t / total * scale } else { f64::NAN }).collect()
    };
    // Normalized, each column's total is its share (100 % or 1); otherwise the method's total.
    let col_total: Vec<f64> = if o.normalize == Normalize::None {
        raw_col_total
    } else {
        (0..cols.keys.len()).map(|c| sum(cells.iter().map(|row| row[c]))).collect()
    };
    let grand = if o.normalize == Normalize::None { all.value(o.method) } else { sum(row_total.iter().copied()) };
    let row_order = order_of(&rows, o.sort_rows, o.method, combined == Combine::Row);
    let col_order = order_of(&cols, o.sort_columns, o.method, combined == Combine::Column);
    let row_totals_v: Vec<f64> = row_order.iter().map(|r| row_total[*r]).collect();
    Ok(Table {
        rows: row_order.iter().map(|r| rows.keys[*r].clone()).collect(),
        columns: col_order.iter().map(|c| cols.keys[*c][0].clone()).collect(),
        cells: row_order.iter().map(|r| col_order.iter().map(|c| cells[*r][*c]).collect()).collect(),
        grand_total: (o.row_totals && o.column_totals).then_some(grand),
        row_totals: o.row_totals.then_some(row_totals_v),
        column_totals: o.column_totals.then(|| col_order.iter().map(|c| col_total[*c]).collect()),
        combined,
    })
}

/// The key of a cell, or `None` for an empty one.
fn key_of(c: &Column, row: usize) -> Option<Key> {
    match c.data.text_cell(row) {
        Some(t) => Some(Key::Text(t.to_string())),
        None => c.numeric().and_then(|v| v.get(row).copied()).filter(|x| !x.is_nan()).map(Key::Num),
    }
}

/// The usable source rows: rows included in analysis, with every row source and the column source set
/// and none of their cells masked. A masked or text data cell counts as missing.
pub fn records(sheet: &Worksheet, o: &PivotOptions) -> Result<Vec<Record>, AnalysisError> {
    let find = |id: ColumnId| sheet.columns.iter().find(|c| c.id == id).ok_or(AnalysisError::NoSuchColumn(id));
    if o.rows.is_empty() {
        return Err(AnalysisError::BadOption("choose at least one row source column".into()));
    }
    let rows: Vec<&Column> = o.rows.iter().map(|id| find(*id)).collect::<Result<_, _>>()?;
    let col = find(o.column)?;
    let data = match (o.method, o.data) {
        (Method::Count, _) => None,
        (_, Some(id)) => Some(find(id)?),
        (_, None) => return Err(AnalysisError::BadOption("choose a data column to summarize".into())),
    };
    if let Some(d) = data
        && d.numeric().is_none()
    {
        return Err(AnalysisError::NotNumeric(d.display_name().to_string()));
    }
    let masked = |c: &Column, r: usize| c.active_mask().is_some_and(|m| m.contains(&r));
    let mut out = Vec::new();
    for r in 0..sheet.row_count() {
        if !sheet.analysis_includes_row(r) || rows.iter().chain([&col]).any(|c| masked(c, r)) {
            continue;
        }
        let Some(rk) = rows.iter().map(|c| key_of(c, r)).collect::<Option<Vec<Key>>>() else { continue };
        let Some(ck) = key_of(col, r) else { continue };
        let v = data
            .filter(|d| !masked(d, r) && d.data.text_cell(r).is_none())
            .and_then(|d| d.numeric().and_then(|v| v.get(r).copied()))
            .unwrap_or(f64::NAN);
        out.push((rk, ck, v));
    }
    if out.is_empty() {
        return Err(AnalysisError::BadOption("no row has values in every source column".into()));
    }
    Ok(out)
}

/// A column from keys and a trailing label: numbers stay numbers.
fn key_column(keys: Vec<Option<Key>>) -> ColumnData {
    let has_text = keys.iter().any(|k| matches!(k, Some(Key::Text(_))));
    let numbers: Vec<f64> = keys.iter().map(|k| if let Some(Key::Num(x)) = k { *x } else { f64::NAN }).collect();
    if !has_text {
        return ColumnData::numeric(numbers);
    }
    let texts: BTreeMap<usize, String> = keys
        .iter()
        .enumerate()
        .filter_map(|(i, k)| if let Some(Key::Text(t)) = k { Some((i, t.clone())) } else { None })
        .collect();
    ColumnData::mixed(numbers, texts)
}

impl Project {
    /// Builds the pivot table of a sheet into a new sheet `Pivot1`, `Pivot2`, ... of the same
    /// workbook and returns its index. Columns: one label column per row source (Long Name the
    /// source's name), one value column per column key (its label placed as `info` says), then
    /// Row Total; a last row Column Total when asked for.
    pub fn pivot_table(&mut self, book: WindowId, sheet: usize, o: &PivotOptions) -> Result<usize, AnalysisError> {
        let ws = self.workbook(book).and_then(|b| b.sheets.get(sheet)).ok_or(AnalysisError::NoSuchSheet)?;
        let table = build(&records(ws, o)?, o)?;
        let name_of = |id: ColumnId| {
            ws.columns.iter().find(|c| c.id == id).map(|c| c.display_name().to_string()).unwrap_or_default()
        };
        let row_names: Vec<String> = o.rows.iter().map(|id| name_of(*id)).collect();
        // Origin 2016's names (T276, measured): "Count", or "Sum of C", "Mean of C", ... after the data column;
        // the Row Total column is "Total_<row source>" and the Column Total row "Total_<column source>".
        let method_label = match (o.method, o.data) {
            (Method::Count, _) | (_, None) => o.method.label().to_string(),
            (_, Some(id)) => format!("{} of {}", o.method.label(), name_of(id)),
        };
        // pos 2 appends "_<key>" to the data column's own Long Name (empty for none).
        let data_long = o
            .data
            .and_then(|id| ws.columns.iter().find(|c| c.id == id))
            .map(|c| c.long_name.clone())
            .unwrap_or_default();
        let row_total_name = format!("Total_{}", row_names.first().map(String::as_str).unwrap_or(""));
        let column_total_name = format!("Total_{}", name_of(o.column));
        let total_row = table.column_totals.is_some();
        let mut out: Vec<(String, String, String, Designation, ColumnData)> = Vec::new();
        // The parameter row of `pos` 3, named after the column source or as written.
        let param_name = {
            let c = ws.columns.iter().find(|c| c.id == o.column);
            let display = name_of(o.column);
            let of = |text: Option<String>| text.filter(|t| !t.is_empty()).unwrap_or_else(|| display.clone());
            match o.param_from.trim() {
                "" => display.clone(),
                "G" | "g" => of(c.map(|c| c.short_name.clone())),
                "L" | "l" => of(c.map(|c| c.long_name.clone())),
                "C" | "c" => of(c.map(|c| c.comments.lines().next().unwrap_or_default().to_string())),
                "U" | "u" => of(c.map(|c| c.units.clone())),
                other => other.to_string(),
            }
        };
        for (i, name) in row_names.iter().enumerate() {
            let merged_row = |r: usize| table.combined == Combine::Row && r + 1 == table.rows.len();
            let mut keys: Vec<Option<Key>> = table
                .rows
                .iter()
                .enumerate()
                // The combined row has its label in the first column only.
                .map(|(r, k)| (i == 0 || !merged_row(r)).then(|| k[i].clone()))
                .collect();
            if total_row {
                keys.push((i == 0).then(|| Key::Text(column_total_name.clone())));
            }
            let d = if i == 0 { Designation::X } else { Designation::Y };
            // With the key in Comments the source's name is the Long Name; otherwise it moves to Comments.
            let (long, comments) = match o.info {
                InfoPosition::Comments | InfoPosition::Parameter => (name.clone(), String::new()),
                _ => (String::new(), name.clone()),
            };
            out.push((long, String::new(), comments, d, key_column(keys)));
        }
        // `label` is a column key (or the Row Total name); the method's label takes the other place.
        let labelled = |label: &str| -> (String, String) {
            match o.info {
                InfoPosition::LongName => (label.to_string(), method_label.clone()),
                InfoPosition::Comments => (method_label.clone(), label.to_string()),
                InfoPosition::AppendToLongName => (format!("{data_long}_{label}"), method_label.clone()),
                InfoPosition::Parameter => (method_label.clone(), String::new()),
            }
        };
        for (c, key) in table.columns.iter().enumerate() {
            let mut v: Vec<f64> = table.cells.iter().map(|row| row[c]).collect();
            if let Some(t) = &table.column_totals {
                v.push(t[c]);
            }
            let (long, comments) = labelled(&key.label());
            out.push((long, String::new(), comments, Designation::Y, ColumnData::numeric(v)));
        }
        if let Some(t) = &table.row_totals {
            let mut v = t.clone();
            if total_row {
                v.push(table.grand_total.unwrap_or(f64::NAN));
            }
            let (long, comments) = labelled(&row_total_name);
            out.push((long, String::new(), comments, Designation::Y, ColumnData::numeric(v)));
        }
        // The label each value column carries in the parameter row.
        let parameters: Vec<String> = table
            .columns
            .iter()
            .map(Key::label)
            .chain(table.row_totals.is_some().then(|| row_total_name.clone()))
            .collect();
        let columns: Vec<Column> = out
            .into_iter()
            .enumerate()
            .map(|(i, (long, units, comments, d, data))| {
                let mut column = Column::new(ColumnId(self.fresh_id()), crate::column::default_short_name(i), d, data)
                    .with_labels(&long, &units, &comments);
                if o.info == InfoPosition::Parameter
                    && let Some(label) = i.checked_sub(row_names.len()).map(|k| parameters[k].clone())
                {
                    column.params.insert(param_name.clone(), label);
                }
                column
            })
            .collect();
        let b = self.workbook_mut(book).expect("checked above");
        let name = (1..)
            .map(|n| format!("Pivot{n}"))
            .find(|n| !b.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n)))
            .expect("unbounded");
        let mut new = Worksheet::new(name);
        new.columns = columns;
        b.sheets.push(new);
        Ok(b.sheets.len() - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Key {
        Key::Text(s.into())
    }

    /// Region x product with sales: the shape of Origin's examples.
    fn sales() -> Vec<Record> {
        vec![
            (vec![t("East")], t("Pen"), 10.0),
            (vec![t("West")], t("Pen"), 5.0),
            (vec![t("East")], t("Ink"), 2.0),
            (vec![t("East")], t("Pen"), 4.0),
            (vec![t("North")], t("Ink"), 7.0),
            (vec![t("West")], t("Ink"), f64::NAN),
        ]
    }

    fn opts(method: Method) -> PivotOptions {
        PivotOptions { method, ..PivotOptions::new(vec![ColumnId(1)], ColumnId(2), Some(ColumnId(3))) }
    }

    #[test]
    fn count_with_wpivots_default_sorts() {
        let tb = build(&sales(), &opts(Method::Count)).unwrap();
        // Columns by label ascending; rows by row total descending (East 3, West 2, North 1).
        assert_eq!(tb.columns, vec![t("Ink"), t("Pen")]);
        assert_eq!(tb.rows, vec![vec![t("East")], vec![t("West")], vec![t("North")]]);
        assert_eq!(tb.cells, vec![vec![1.0, 2.0], vec![1.0, 1.0], vec![1.0, 0.0]]);
        assert!(tb.row_totals.is_none() && tb.column_totals.is_none());
    }

    #[test]
    fn sum_mean_min_max_skip_missing_data() {
        let o = PivotOptions { sort_rows: Sort::LabelsAscending, ..opts(Method::Sum) };
        let tb = build(&sales(), &o).unwrap();
        assert_eq!(tb.rows, vec![vec![t("East")], vec![t("North")], vec![t("West")]]);
        // West/Ink has only a missing value: no entry, shown as 0.
        assert_eq!(tb.cells, vec![vec![2.0, 14.0], vec![7.0, 0.0], vec![0.0, 5.0]]);
        let mean = build(&sales(), &PivotOptions { method: Method::Mean, ..o.clone() }).unwrap();
        assert_eq!(mean.cells[0], vec![2.0, 7.0]);
        let min = build(&sales(), &PivotOptions { method: Method::Min, ..o.clone() }).unwrap();
        assert_eq!(min.cells[0], vec![2.0, 4.0]);
        let max = build(&sales(), &PivotOptions { method: Method::Max, zeros: false, ..o.clone() }).unwrap();
        assert_eq!(max.cells[0], vec![2.0, 10.0]);
        assert!(max.cells[1][1].is_nan(), "without zeros a missing combination is empty");
    }

    #[test]
    fn totals_normalize_and_column_sorts() {
        let o = PivotOptions {
            row_totals: true,
            column_totals: true,
            sort_rows: Sort::LabelsAscending,
            sort_columns: Sort::TotalsDescending,
            ..opts(Method::Sum)
        };
        let tb = build(&sales(), &o).unwrap();
        assert_eq!(tb.columns, vec![t("Pen"), t("Ink")], "Pen 19 before Ink 9");
        assert_eq!(tb.row_totals, Some(vec![16.0, 7.0, 5.0]));
        assert_eq!(tb.column_totals, Some(vec![19.0, 9.0]));
        assert_eq!(tb.grand_total, Some(28.0));
        let pct = build(&sales(), &PivotOptions { normalize: Normalize::Percent, ..o.clone() }).unwrap();
        assert!(pct.column_totals.unwrap().iter().all(|t| (t - 100.0).abs() < 1e-9));
        assert!((pct.cells[0][1] - 2.0 / 9.0 * 100.0).abs() < 1e-12);
        let frac = build(&sales(), &PivotOptions { normalize: Normalize::Fraction, ..o.clone() }).unwrap();
        assert!(frac.column_totals.unwrap().iter().all(|t| (t - 1.0).abs() < 1e-12));
        let none = build(&sales(), &PivotOptions { sort_rows: Sort::None, sort_columns: Sort::None, ..o }).unwrap();
        assert_eq!(none.rows[0], vec![t("East")]);
        assert_eq!(none.columns, vec![t("Pen"), t("Ink")], "first appearance");
    }

    #[test]
    fn keys_sort_numbers_before_text_and_combine_row_sources() {
        let recs = vec![
            (vec![Key::Num(2.0), t("b")], Key::Num(10.0), 1.0),
            (vec![Key::Num(1.0), t("z")], Key::Num(2.0), 1.0),
            (vec![t("x"), t("a")], Key::Num(10.0), 1.0),
            (vec![Key::Num(1.0), t("a")], Key::Num(10.0), 1.0),
        ];
        let o = PivotOptions { sort_rows: Sort::LabelsAscending, ..opts(Method::Count) };
        let tb = build(&recs, &o).unwrap();
        assert_eq!(tb.columns, vec![Key::Num(2.0), Key::Num(10.0)], "numeric order, not text order");
        assert_eq!(
            tb.rows,
            vec![
                vec![Key::Num(1.0), t("a")],
                vec![Key::Num(1.0), t("z")],
                vec![Key::Num(2.0), t("b")],
                vec![t("x"), t("a")]
            ]
        );
        let desc = build(&recs, &PivotOptions { sort_rows: Sort::LabelsDescending, ..o }).unwrap();
        assert_eq!(desc.rows[0], vec![t("x"), t("a")]);
    }

    #[test]
    fn project_writes_a_new_sheet_with_labels_and_totals() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let region = p
            .add_column(
                book,
                0,
                Designation::X,
                ColumnData::text(["East", "West", "East", ""].map(String::from).to_vec()),
            )
            .unwrap();
        let product = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 1.0, 2.0, 2.0])).unwrap();
        let sales = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![5.0, 6.0, 7.0, 8.0])).unwrap();
        let o = PivotOptions {
            method: Method::Sum,
            row_totals: true,
            column_totals: true,
            sort_rows: Sort::LabelsAscending,
            ..PivotOptions::new(vec![region], product, Some(sales))
        };
        let s = p.pivot_table(book, 0, &o).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[s];
        assert_eq!(ws.name, "Pivot1");
        let names: Vec<&str> = ws.columns.iter().map(|c| c.short_name.as_str()).collect();
        assert_eq!(names, ["A", "B", "C", "D"]);
        // Labels: the row source's name, then the column keys in Comments (wpivot's pos 1).
        assert_eq!(ws.columns[1].comments, "1");
        assert_eq!(ws.columns[2].comments, "2");
        assert_eq!(ws.columns[3].comments, "Total_A");
        assert_eq!(ws.columns[1].long_name, "Sum of C");
        assert_eq!(ws.columns[0].long_name, "A");
        assert_eq!(ws.columns[0].cell_text(0), "East");
        assert_eq!(ws.columns[0].cell_text(2), "Total_B");
        // East: 5 (product 1) and 7 (product 2); West: 6; the empty region is left out.
        assert_eq!(ws.columns[1].numeric().unwrap(), &[5.0, 6.0, 11.0]);
        assert_eq!(ws.columns[2].numeric().unwrap(), &[7.0, 0.0, 7.0]);
        assert_eq!(ws.columns[3].numeric().unwrap(), &[12.0, 6.0, 18.0]);
        // A second table is Pivot2; a missing data column is refused for Sum.
        let o2 = PivotOptions { data: None, ..o };
        assert!(p.pivot_table(book, 0, &o2).is_err());
        let s2 = p.pivot_table(book, 0, &PivotOptions::new(vec![region], product, None)).unwrap();
        assert_eq!(p.workbook(book).unwrap().sheets[s2].name, "Pivot2");
    }

    /// Origin 2016's `wpivot` on Region (A), Product (B), Sales (C), measured 2026-11-21 (T276;
    /// `re-workspace/scratch/pivot-measure/p3.out.txt`).
    #[test]
    fn origin_2016_wpivot_cases() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let text = |v: [&str; 8]| ColumnData::text(v.map(String::from).to_vec());
        let a = p
            .add_column(
                book,
                0,
                Designation::X,
                text(["East", "West", "East", "North", "West", "East", "North", "East"]),
            )
            .unwrap();
        let b = p
            .add_column(book, 0, Designation::Y, text(["pen", "pen", "ink", "pen", "ink", "pad", "ink", "pen"]))
            .unwrap();
        let c = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![5.0, 3.0, 2.0, 7.0, 4.0, 1.0, 6.0, 8.0]))
            .unwrap();
        let sheet = |p: &Project, s: usize| p.workbook(book).unwrap().sheets[s].clone();
        let nums = |ws: &Worksheet, k: usize| ws.columns[k].numeric().unwrap().to_vec();
        // Count, defaults: rows East, North, West (totals 4, 2, 2; ties by label), Long Name "Count".
        let s = p.pivot_table(book, 0, &PivotOptions::new(vec![a], b, Some(c))).unwrap();
        let ws = sheet(&p, s);
        assert_eq!((0..3).map(|r| ws.columns[0].cell_text(r)).collect::<Vec<_>>(), ["East", "North", "West"]);
        assert_eq!(
            (1..4).map(|k| (ws.columns[k].long_name.as_str(), ws.columns[k].comments.as_str())).collect::<Vec<_>>(),
            [("Count", "ink"), ("Count", "pad"), ("Count", "pen")]
        );
        assert_eq!(nums(&ws, 3), [2.0, 1.0, 1.0]);
        // Sum with both totals.
        let sum = PivotOptions {
            method: Method::Sum,
            row_totals: true,
            column_totals: true,
            ..PivotOptions::new(vec![a], b, Some(c))
        };
        let s = p.pivot_table(book, 0, &sum).unwrap();
        let ws = sheet(&p, s);
        assert_eq!(nums(&ws, 4), [16.0, 13.0, 7.0, 36.0]);
        assert_eq!(nums(&ws, 3), [13.0, 7.0, 3.0, 23.0]);
        assert_eq!((ws.columns[4].long_name.as_str(), ws.columns[4].comments.as_str()), ("Sum of C", "Total_A"));
        assert_eq!(ws.columns[0].cell_text(3), "Total_B");
        // Percent: the Row Total column divided by its own total.
        let s = p.pivot_table(book, 0, &PivotOptions { normalize: Normalize::Percent, ..sum.clone() }).unwrap();
        let ws = sheet(&p, s);
        let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9);
        assert!(close(&nums(&ws, 1), &[16.666_666_666_667, 50.0, 33.333_333_333_333, 100.0]), "{:?}", nums(&ws, 1));
        assert!(close(&nums(&ws, 4), &[44.444_444_444_444, 36.111_111_111_111, 19.444_444_444_444, 100.0]));
        // Mean without zeros: rows by the totals of the means (North 13, East 9.5, West 7).
        let mean = PivotOptions { method: Method::Mean, zeros: false, ..PivotOptions::new(vec![a], b, Some(c)) };
        let s = p.pivot_table(book, 0, &mean).unwrap();
        let ws = sheet(&p, s);
        assert_eq!((0..3).map(|r| ws.columns[0].cell_text(r)).collect::<Vec<_>>(), ["North", "East", "West"]);
        assert_eq!(nums(&ws, 3), [7.0, 6.5, 3.0]);
        assert!(nums(&ws, 2)[0].is_nan());
        assert_eq!(ws.columns[1].long_name, "Mean of C");
        // Labels descending, columns by descending totals.
        let s = p
            .pivot_table(
                book,
                0,
                &PivotOptions {
                    sort_rows: Sort::LabelsDescending,
                    sort_columns: Sort::TotalsDescending,
                    ..sum.clone()
                },
            )
            .unwrap();
        let ws = sheet(&p, s);
        assert_eq!(ws.columns[0].cell_text(0), "West");
        assert_eq!((1..4).map(|k| ws.columns[k].comments.as_str()).collect::<Vec<_>>(), ["pen", "ink", "pad"]);
        // pos 0: the key is the Long Name, the method in Comments, the source's name in Comments.
        let s = p
            .pivot_table(
                book,
                0,
                &PivotOptions {
                    info: InfoPosition::LongName,
                    method: Method::Sum,
                    ..PivotOptions::new(vec![a], b, Some(c))
                },
            )
            .unwrap();
        let ws = sheet(&p, s);
        assert_eq!((ws.columns[0].long_name.as_str(), ws.columns[0].comments.as_str()), ("", "A"));
        assert_eq!((ws.columns[1].long_name.as_str(), ws.columns[1].comments.as_str()), ("ink", "Sum of C"));
        // pos 2: "_<key>" after the data column's (empty) Long Name.
        let s = p
            .pivot_table(
                book,
                0,
                &PivotOptions {
                    info: InfoPosition::AppendToLongName,
                    method: Method::Max,
                    ..PivotOptions::new(vec![a], b, Some(c))
                },
            )
            .unwrap();
        let ws = sheet(&p, s);
        assert_eq!((ws.columns[1].long_name.as_str(), ws.columns[1].comments.as_str()), ("_ink", "Max of C"));
        assert_eq!(nums(&ws, 3), [8.0, 7.0, 3.0], "rows East, North, West: by the max of each row's records");
        // Totals apply the method to the records: Mean table, North 6.5, ink 4, pen 5.75, grand 4.5.
        let s = p.pivot_table(book, 0, &PivotOptions { row_totals: true, column_totals: true, ..mean }).unwrap();
        let ws = sheet(&p, s);
        assert_eq!(nums(&ws, 4), [6.5, 4.0, 3.5, 4.5]);
        assert_eq!(nums(&ws, 1), [6.0, 2.0, 4.0, 4.0]);
        assert_eq!(nums(&ws, 3), [7.0, 6.5, 3.0, 5.75]);
    }

    fn labels(keys: &[Key]) -> Vec<String> {
        keys.iter().map(Key::label).collect()
    }

    /// Three categories by year, one above 30 percent: the structure of OriginLab's Pivot Table
    /// tutorial ("Combine Small Values" and "Extra Categories Source"), with our own numbers.
    fn yearly() -> Vec<Record> {
        let r = |y: f64, c: &str, v: f64| (vec![Key::Num(y)], t(c), v);
        vec![
            r(2001.0, "Bikes", 500.0),
            r(2002.0, "Bikes", 600.0),
            r(2003.0, "Bikes", 700.0),
            r(2003.0, "Hats", 20.0),
            r(2003.0, "Socks", 10.0),
            r(2003.0, "Hats", 5.0),
        ]
    }

    fn yearly_options() -> PivotOptions {
        PivotOptions {
            sort_rows: Sort::LabelsAscending,
            combine: Combine::Column,
            threshold: Some(30.0),
            others_label: "Other Smaller Items".into(),
            ..opts(Method::Sum)
        }
    }

    #[test]
    fn small_categories_are_combined_into_the_last_column() {
        let tb = build(&yearly(), &yearly_options()).unwrap();
        assert_eq!(labels(&tb.columns), ["Bikes", "Other Smaller Items"]);
        assert_eq!(tb.cells, vec![vec![500.0, 0.0], vec![600.0, 0.0], vec![700.0, 35.0]]);
        // Nothing small: no combined column.
        let none = build(&yearly(), &PivotOptions { threshold: Some(0.0), ..yearly_options() }).unwrap();
        assert_eq!(none.columns.len(), 3);
        assert_eq!(none.combined, Combine::None);
        // Extra values stay on their own; the combined column is kept, empty, as the tutorial's
        // picture shows.
        let extra = PivotOptions { extra_columns: "Hats|Socks|Gloves".into(), ..yearly_options() };
        let tb = build(&yearly(), &extra).unwrap();
        assert_eq!(labels(&tb.columns), ["Bikes", "Gloves", "Hats", "Socks", "Other Smaller Items"]);
        assert_eq!(tb.cells[2], vec![700.0, 0.0, 25.0, 10.0, 0.0]);
        // Without Combine there is no combined column.
        let plain = PivotOptions { combine: Combine::None, ..extra };
        assert_eq!(build(&yearly(), &plain).unwrap().columns.len(), 4);
    }

    #[test]
    fn a_total_at_the_threshold_stays_and_ties_of_top_n_go_by_label() {
        let records: Vec<Record> = [("d", 30.0), ("c", 20.0), ("b", 20.0), ("a", 30.0)]
            .iter()
            .map(|(c, v)| (vec![t("x")], t(c), *v))
            .collect();
        let o = PivotOptions { combine: Combine::Column, threshold: Some(30.0), ..opts(Method::Sum) };
        let tb = build(&records, &o).unwrap();
        assert_eq!(labels(&tb.columns), ["a", "d", "Others"]);
        assert_eq!(tb.cells, vec![vec![30.0, 30.0, 40.0]]);
        // 0.1 + 0.2 is a hair above 0.3; exactly 50 percent is not "less than".
        let noisy = vec![(vec![t("x")], t("a"), 0.1), (vec![t("x")], t("a"), 0.2), (vec![t("x")], t("b"), 0.3)];
        let at = build(&noisy, &PivotOptions { threshold: Some(50.0), ..o.clone() }).unwrap();
        assert_eq!(labels(&at.columns), ["a", "b"]);
        let top = PivotOptions { mode: CombineMode::TopOfTotal, threshold: Some(3.0), ..o };
        assert_eq!(labels(&build(&records, &top).unwrap().columns), ["a", "b", "d", "Others"]);
        let all = PivotOptions { threshold: Some(4.0), ..top };
        assert_eq!(build(&records, &all).unwrap().columns.len(), 4);
    }

    #[test]
    fn combine_refusals_say_why() {
        let base = yearly_options();
        let why = |o: PivotOptions| build(&yearly(), &o).unwrap_err().to_string();
        assert!(why(PivotOptions { threshold: None, ..base.clone() }).contains("percent"));
        assert!(why(PivotOptions { threshold: Some(-1.0), ..base.clone() }).contains("negative"));
        let top = PivotOptions { mode: CombineMode::TopOfTotal, threshold: Some(1.5), ..base.clone() };
        assert!(why(top).contains("whole number"));
        let reference = PivotOptions { mode: CombineMode::PercentOfReference, ..base.clone() };
        assert!(why(reference.clone()).contains("reference row"));
        assert!(why(PivotOptions { reference: "1999".into(), ..reference.clone() }).contains("no row"));
        let extra_ref = PivotOptions { reference: "1999".into(), extra_rows: "1999".into(), ..reference };
        assert!(why(extra_ref).contains("reference row or column is zero"));
        let zero = vec![(vec![t("x")], t("a"), 0.1), (vec![t("x")], t("b"), 0.2), (vec![t("x")], t("c"), -0.3)];
        assert!(build(&zero, &base).unwrap_err().to_string().contains("grand total is zero"));
        let two = PivotOptions { rows: vec![ColumnId(1), ColumnId(4)], extra_rows: "2001".into(), ..base };
        let records: Vec<Record> = vec![(vec![Key::Num(1.0), t("u")], t("a"), 1.0)];
        assert!(build(&records, &two).unwrap_err().to_string().contains("joined by _"));
    }

    #[test]
    fn a_mean_that_cancels_to_noise_has_no_percentages() {
        let o = PivotOptions { combine: Combine::Column, threshold: Some(10.0), ..opts(Method::Mean) };
        for data in [[0.1, 0.2, -0.3], [0.1, 0.7, -0.8]] {
            let records: Vec<Record> = ["a", "b", "c"].iter().zip(data).map(|(c, v)| (vec![t("x")], t(c), v)).collect();
            for method in [Method::Sum, Method::Mean] {
                let why = build(&records, &PivotOptions { method, ..o.clone() }).unwrap_err().to_string();
                assert!(why.contains("grand total is zero"), "{method:?} {data:?}: {why}");
            }
        }
    }

    #[test]
    fn a_small_reference_row_beside_large_rows_has_percentages() {
        let records: Vec<Record> = [("big", "a", 1e13), ("big", "b", 1e13), ("small", "a", 4.0), ("small", "b", 0.1)]
            .iter()
            .map(|(r, c, v)| (vec![t(r)], t(c), *v))
            .collect();
        let o = PivotOptions {
            combine: Combine::Column,
            mode: CombineMode::PercentOfReference,
            reference: "small".into(),
            threshold: Some(10.0),
            ..opts(Method::Sum)
        };
        for method in [Method::Sum, Method::Mean] {
            let tb = build(&records, &PivotOptions { method, ..o.clone() }).unwrap();
            assert_eq!(labels(&tb.columns), ["a", "Others"], "{method:?}");
        }
    }

    #[test]
    fn a_label_with_blanks_around_it_is_still_its_own_category() {
        let records: Vec<Record> = [("East ", "a", 5.0), ("East ", "b", 1.0), ("West", "a", 2.0)]
            .iter()
            .map(|(r, c, v)| (vec![t(r)], t(c), *v))
            .collect();
        let o = PivotOptions {
            combine: Combine::Column,
            mode: CombineMode::TopOfReference,
            threshold: Some(1.0),
            sort_rows: Sort::LabelsAscending,
            ..opts(Method::Sum)
        };
        // As the dialog's list gives it, and typed without the blank.
        for reference in ["East ", "East"] {
            let tb = build(&records, &PivotOptions { reference: reference.into(), ..o.clone() }).unwrap();
            assert_eq!(labels(&tb.columns), ["a", "Others"]);
        }
        for extra in ["East ", "East", "West | East "] {
            let tb = build(&records, &PivotOptions { combine: Combine::None, extra_rows: extra.into(), ..o.clone() })
                .unwrap();
            assert_eq!(tb.rows, vec![vec![t("East ")], vec![t("West")]], "{extra:?}");
        }
        // Several row sources: each part is compared without its blanks.
        let two = vec![(vec![t("East "), Key::Num(2001.0)], t("a"), 1.0)];
        let o =
            PivotOptions { rows: vec![ColumnId(1), ColumnId(4)], extra_rows: "East_2001".into(), ..opts(Method::Sum) };
        assert_eq!(build(&two, &o).unwrap().rows.len(), 1);
    }

    #[test]
    fn extra_values_are_sorted_in_and_empty_without_records() {
        let o = PivotOptions {
            extra_rows: " 2000 | | 2004".into(),
            extra_columns: "Gloves".into(),
            row_totals: true,
            column_totals: true,
            combine: Combine::None,
            ..yearly_options()
        };
        let tb = build(&yearly(), &o).unwrap();
        assert_eq!(tb.rows[0], vec![Key::Num(2000.0)]);
        assert_eq!(tb.rows.len(), 5);
        assert_eq!(labels(&tb.columns), ["Bikes", "Gloves", "Hats", "Socks"]);
        assert_eq!(tb.cells[0], vec![0.0; 4]);
        assert_eq!(tb.row_totals.as_ref().unwrap()[4], 0.0);
        // A minimum of nothing is missing, not 0.
        let min = build(&yearly(), &PivotOptions { method: Method::Min, ..o.clone() }).unwrap();
        assert!(min.cells[0].iter().all(|v| v.is_nan()));
        assert!(min.cells[1][1].is_nan(), "the extra column too");
        assert_eq!(min.cells[1][2], 0.0, "another empty combination is shown as before");
        assert!(min.column_totals.unwrap()[1].is_nan());
        // Sorted by totals, a category without a total comes last either way.
        for sort in [Sort::TotalsAscending, Sort::TotalsDescending] {
            let tb = build(&yearly(), &PivotOptions { method: Method::Mean, sort_columns: sort, ..o.clone() }).unwrap();
            assert_eq!(labels(&tb.columns)[3], "Gloves");
        }
    }

    #[test]
    fn several_row_sources_join_their_labels_and_the_row_label_goes_to_the_first() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 1.0, 2.0, 2.0])).unwrap();
        let b = p
            .add_column(book, 0, Designation::Y, ColumnData::text(["u", "v", "u", "v"].map(String::from).to_vec()))
            .unwrap();
        let c = p
            .add_column(book, 0, Designation::Y, ColumnData::text(["k", "k", "k", "k"].map(String::from).to_vec()))
            .unwrap();
        let d = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![50.0, 3.0, 40.0, 4.0])).unwrap();
        p.column_mut(c).unwrap().long_name = "Kind".into();
        let o = PivotOptions {
            method: Method::Sum,
            sort_rows: Sort::LabelsAscending,
            combine: Combine::Row,
            mode: CombineMode::TopOfReference,
            threshold: Some(2.0),
            reference: "k".into(),
            extra_rows: "3_u".into(),
            info: InfoPosition::Parameter,
            param_from: "L".into(),
            row_totals: true,
            ..PivotOptions::new(vec![a, b], c, Some(d))
        };
        let s = p.pivot_table(book, 0, &o).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[s];
        let cells = |k: usize| (0..4).map(|r| ws.columns[k].cell_text(r)).collect::<Vec<_>>();
        assert_eq!(cells(0), ["1", "2", "3", "Others"]);
        assert_eq!(cells(1), ["u", "u", "u", "--"], "as the Column Total row's other label cells");
        assert_eq!(cells(2), ["50", "40", "0", "7"]);
        // pos 3: the key in a parameter row named by the column source's Long Name.
        assert_eq!(ws.columns[2].params["Kind"], "k");
        assert_eq!(ws.columns[3].params["Kind"], "Total_A");
        assert!(ws.columns[0].params.is_empty());
        assert_eq!((ws.columns[2].long_name.as_str(), ws.columns[2].comments.as_str()), ("Sum of D", ""));
        assert_eq!(ws.columns[0].long_name, "A");
        for (from, name) in [("", "Kind"), ("G", "C"), ("C", "Kind"), ("Batch", "Batch")] {
            let s = p.pivot_table(book, 0, &PivotOptions { param_from: from.into(), ..o.clone() }).unwrap();
            assert!(p.workbook(book).unwrap().sheets[s].columns[2].params.contains_key(name), "{from}");
        }
    }

    #[test]
    fn masked_and_filtered_rows_are_left_out() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 1.0, 2.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![5.0, 5.0, 5.0])).unwrap();
        p.workbook_mut(book).unwrap().sheets[0].columns[0].mask.insert(1);
        let o = PivotOptions::new(vec![a], b, None);
        let recs = records(&p.workbook(book).unwrap().sheets[0], &o).unwrap();
        assert_eq!(recs.len(), 2);
        p.set_row_filter(book, 0, "col(A) > 1").unwrap();
        let recs = records(&p.workbook(book).unwrap().sheets[0], &o).unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!((&recs[0].0, &recs[0].1), (&vec![Key::Num(2.0)], &Key::Num(5.0)));
    }
}
