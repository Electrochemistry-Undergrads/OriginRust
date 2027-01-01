//! Column > Flash Fill (T430; Origin 2026's Flash Fill and Smart Formula, Argos's own rules): the cells typed in a
//! column are examples of what it should hold; Flash Fill finds one rule that builds every example from the other
//! cells of its row, and fills the column's other rows by it, either as values or as a column formula that follows
//! its sources.
//!
//! A rule joins pieces, each one of: a fixed text; a whole cell of a source column; a word of one (a run of
//! letters and digits, counted from the start or from the end), or its first or last one to four characters (T468);
//! each read as it is, in upper case or in lower case. The search tries the longest pieces first, prefers a cell to a word, a word to a
//! letter and a letter to fixed text, and a word counted from the nearer end (from the start when equal), so that
//! "John Smith" -> "Smith, J." gives `token(col(A)$, -1) + ", " + left(token(col(A)$, 1), 1) + "."`.
//!
//! Number examples (T521) may instead follow an arithmetic rule ([`Arith`]): the sum, difference, product, ratio or
//! mean of two number columns (one example is enough), or `a * x + b` of one (two examples fix it), rounded to the
//! typed decimals when that is what makes the examples (`1 / 3` typed as `0.33`). A text rule made of the sources
//! alone (no fixed text) still wins, so `7` copied from a cell holding 7 stays a copy; a text rule that needs fixed
//! text (a typed `5` for 2 and 3 is otherwise the fixed text "5") gives way to an arithmetic rule that fits.
//!
//! Arithmetic reads a date or time cell by its stored value (days, T594), so that the days between two date columns
//! are their difference and a date column of examples can be a date column plus a fixed number of days (two examples
//! fix it); the results of a date column are written as the column shows dates.

use crate::ids::ColumnId;
use crate::project::{Project, ProjectError};
use argos_expr::{token, tokens};

/// How a piece's text is cased.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    AsIs,
    Upper,
    Lower,
}

impl Case {
    fn apply(self, s: &str) -> String {
        match self {
            Case::AsIs => s.to_string(),
            Case::Upper => s.to_uppercase(),
            Case::Lower => s.to_lowercase(),
        }
    }
}

/// The part of a word a piece takes (T468: the first or last few characters as well as the whole word).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Whole,
    /// The first n characters (1 is the initial).
    First(u8),
    /// The last n characters.
    Last(u8),
}

/// One piece of a rule; `source` indexes the rule's source columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Cell {
        source: usize,
        case: Case,
    },
    /// Word `index` (1 the first, -1 the last), or the part of it `part` takes.
    Word {
        source: usize,
        index: i32,
        case: Case,
        part: Part,
    },
}

impl Piece {
    fn eval(&self, row: &[String]) -> String {
        match self {
            Piece::Text(t) => t.clone(),
            Piece::Cell { source, case } => case.apply(&row[*source]),
            Piece::Word { source, index, case, part } => {
                let w = token(&row[*source], f64::from(*index));
                let n = w.chars().count();
                let w: String = match part {
                    Part::Whole => w,
                    Part::First(k) => w.chars().take(*k as usize).collect(),
                    Part::Last(k) => w.chars().skip(n.saturating_sub(*k as usize)).collect(),
                };
                case.apply(&w)
            }
        }
    }

    /// The formula of the piece, `names` being the source columns' short names.
    fn formula(&self, names: &[String]) -> String {
        let cased = |e: String, case: Case| match case {
            Case::AsIs => e,
            Case::Upper => format!("upper({e})"),
            Case::Lower => format!("lower({e})"),
        };
        match self {
            Piece::Text(t) => format!("\"{t}\""),
            Piece::Cell { source, case } => cased(format!("col({})$", names[*source]), *case),
            Piece::Word { source, index, case, part } => {
                let w = format!("token(col({})$, {index})", names[*source]);
                let w = match part {
                    Part::Whole => w,
                    Part::First(k) => format!("left({w}, {k})"),
                    Part::Last(k) => format!("right({w}, {k})"),
                };
                cased(w, *case)
            }
        }
    }
}

/// An arithmetic rule of number cells (T521); the numbers index the rule's source columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arith {
    Sum(usize, usize),
    /// The first minus the second.
    Difference(usize, usize),
    Product(usize, usize),
    /// The first over the second.
    Ratio(usize, usize),
    Mean(usize, usize),
    /// `a * x + b` of one source.
    Affine {
        source: usize,
        a: f64,
        b: f64,
    },
}

impl Arith {
    fn eval(self, row: &[String]) -> Option<f64> {
        let x = |k: usize| number(&row[k]);
        Some(match self {
            Arith::Sum(i, j) => x(i)? + x(j)?,
            Arith::Difference(i, j) => x(i)? - x(j)?,
            Arith::Product(i, j) => x(i)? * x(j)?,
            Arith::Ratio(i, j) => x(i)? / x(j)?,
            Arith::Mean(i, j) => (x(i)? + x(j)?) / 2.0,
            Arith::Affine { source, a, b } => a * x(source)? + b,
        })
        .filter(|v| v.is_finite())
    }

    fn formula(self, names: &[String]) -> String {
        let c = |k: usize| format!("col({})", names[k]);
        match self {
            Arith::Sum(i, j) => format!("{} + {}", c(i), c(j)),
            Arith::Difference(i, j) => format!("{} - {}", c(i), c(j)),
            Arith::Product(i, j) => format!("{} * {}", c(i), c(j)),
            Arith::Ratio(i, j) => format!("{} / {}", c(i), c(j)),
            Arith::Mean(i, j) => format!("({} + {}) / 2", c(i), c(j)),
            Arith::Affine { source, a, b } => {
                let x = if a == 1.0 { c(source) } else { format!("{} * {}", clean_text(a), c(source)) };
                if b == 0.0 {
                    x
                } else if b < 0.0 {
                    format!("{x} - {}", clean_text(-b))
                } else {
                    format!("{x} + {}", clean_text(b))
                }
            }
        }
    }
}

/// An arithmetic rule and the decimals its results are rounded to (`None`: not rounded).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArithRule {
    pub arith: Arith,
    pub decimals: Option<u32>,
}

impl ArithRule {
    fn apply(&self, row: &[String]) -> String {
        match self.arith.eval(row) {
            Some(v) => match self.decimals {
                Some(d) => format!("{:.*}", d as usize, round_to(v, d)),
                None => clean_text(v),
            },
            None => String::new(),
        }
    }

    fn formula(&self, names: &[String]) -> String {
        let f = self.arith.formula(names);
        match self.decimals {
            Some(d) => format!("round({f}, {d})"),
            None => f,
        }
    }
}

/// A cell's number: its text read as a plain decimal number (`None` for any other text).
fn number(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || t.chars().any(|c| c.is_alphabetic() && c != 'e' && c != 'E') {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// The decimals typed in a number's text (`None` in exponent notation).
fn decimals_of(s: &str) -> Option<u32> {
    let t = s.trim();
    if t.contains(['e', 'E']) {
        return None;
    }
    Some(t.split_once('.').map_or(0, |(_, f)| f.len() as u32))
}

/// `v` rounded half away from zero to `d` decimals, as `round(v, d)` of the formula the rule becomes (T785).
fn round_to(v: f64, d: u32) -> f64 {
    argos_expr::round_decimals(v, d as i32)
}

/// A number written without the noise of binary arithmetic (`0.1 + 0.2` is `0.3`): rounded to 12 significant digits.
fn clean_text(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let c: f64 = format!("{v:.11e}").parse().unwrap_or(v);
    format!("{c}")
}

/// Whether `v` makes the example `e` (typed with `d` decimals): equal, or with `round` equal once rounded to the
/// example's decimals.
fn makes(v: f64, e: f64, d: Option<u32>, round: Option<u32>) -> bool {
    let tol = 1e-9 * e.abs().max(1.0);
    if (v - e).abs() <= tol {
        return true;
    }
    match (round, d) {
        (Some(r), Some(_)) if r >= 1 => (round_to(v, r) - e).abs() <= tol,
        _ => false,
    }
}

/// The arithmetic rule that makes every number example from the number sources of its row, the first that fits in
/// the order: for each pair of sources (in column order) their sum, difference (either way), product, ratio (either
/// way) and mean; then, with two examples or more, `a * x + b` of each source through the first two examples (not a
/// constant and not a copy, which a text rule gives).
pub fn infer_arith(examples: &[(Vec<String>, String)]) -> Option<ArithRule> {
    let first = examples.first()?;
    let targets: Vec<(f64, Option<u32>)> =
        examples.iter().map(|(_, e)| number(e).map(|v| (v, decimals_of(e)))).collect::<Option<_>>()?;
    let sources: Vec<usize> =
        (0..first.0.len()).filter(|&k| examples.iter().all(|(row, _)| number(&row[k]).is_some())).collect();
    let most = targets.iter().filter_map(|t| t.1).max();
    let fits = |arith: Arith| -> Option<ArithRule> {
        let mut rounded = false;
        for ((row, _), &(e, d)) in examples.iter().zip(&targets) {
            let v = arith.eval(row)?;
            if (v - e).abs() <= 1e-9 * e.abs().max(1.0) {
                continue;
            }
            if !makes(v, e, d, most) {
                return None;
            }
            rounded = true;
        }
        Some(ArithRule { arith, decimals: if rounded { most } else { None } })
    };
    let mut tries = Vec::new();
    for (n, &i) in sources.iter().enumerate() {
        for &j in &sources[n + 1..] {
            tries.extend([
                Arith::Sum(i, j),
                Arith::Difference(i, j),
                Arith::Difference(j, i),
                Arith::Product(i, j),
                Arith::Ratio(i, j),
                Arith::Ratio(j, i),
                Arith::Mean(i, j),
            ]);
        }
    }
    if let Some(found) = tries.into_iter().find_map(fits) {
        return Some(found);
    }
    if examples.len() < 2 {
        return None;
    }
    for &k in &sources {
        let xs: Vec<f64> = examples.iter().map(|(row, _)| number(&row[k]).unwrap_or(f64::NAN)).collect();
        let Some(second) = (1..xs.len()).find(|&m| xs[m] != xs[0]) else { continue };
        let a = (targets[second].0 - targets[0].0) / (xs[second] - xs[0]);
        let b = targets[0].0 - a * xs[0];
        let (a, b) = (clean(a), clean(b));
        if a == 0.0 || (a == 1.0 && b == 0.0) {
            continue;
        }
        if let Some(found) = fits(Arith::Affine { source: k, a, b }) {
            return Some(found);
        }
    }
    None
}

/// `v` rounded to 12 significant digits.
fn clean(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { format!("{v:.11e}").parse().unwrap_or(v) }
}

/// A Flash Fill rule: the pieces joined in order, or an arithmetic rule of number cells (T521).
#[derive(Clone, Debug, PartialEq)]
pub struct FlashRule {
    pub pieces: Vec<Piece>,
    /// Set for an arithmetic rule (then `pieces` is empty).
    pub arith: Option<ArithRule>,
}

impl FlashRule {
    /// The rule's text for one row (`row[k]` the text of source k).
    pub fn apply(&self, row: &[String]) -> String {
        if let Some(a) = &self.arith {
            return a.apply(row);
        }
        self.pieces.iter().map(|p| p.eval(row)).collect()
    }

    /// The rule as a column formula, or `None` when a fixed text holds a `"` (formulas cannot write one).
    pub fn formula(&self, names: &[String]) -> Option<String> {
        if let Some(a) = &self.arith {
            return Some(a.formula(names));
        }
        if self.pieces.iter().any(|p| matches!(p, Piece::Text(t) if t.contains('"'))) {
            return None;
        }
        Some(self.pieces.iter().map(|p| p.formula(names)).collect::<Vec<_>>().join(" + "))
    }
}

/// How many partial rules the search may look at before it gives up.
const BUDGET: usize = 2_000;

/// The pieces worth trying in a row: every cell, word and initial of its sources in every case, the more
/// general first (cells, then words from the nearer end, then initials).
fn candidates(sources: usize, rows: &[&[String]]) -> Vec<Piece> {
    let mut out = Vec::new();
    for source in 0..sources {
        for case in [Case::AsIs, Case::Upper, Case::Lower] {
            out.push(Piece::Cell { source, case });
        }
    }
    let most = rows.iter().flat_map(|r| r.iter().map(|s| tokens(s).len())).max().unwrap_or(0) as i32;
    let mut words = Vec::new();
    for source in 0..sources {
        for k in 1..=most {
            for index in [k, -k] {
                let parts = [Part::Whole].into_iter().chain((1..=4).map(Part::First)).chain((1..=4).map(Part::Last));
                for part in parts {
                    for case in [Case::AsIs, Case::Upper, Case::Lower] {
                        words.push(Piece::Word { source, index, case, part });
                    }
                }
            }
        }
    }
    // Whole words before parts (an initial first among them), then the nearer end, then from the start, then as-is
    // before cased.
    words.sort_by_key(|p| match p {
        Piece::Word { index, part, case, .. } => (*part, index.unsigned_abs(), *index < 0, *case as u8),
        _ => unreachable!(),
    });
    out.extend(words);
    out
}

/// Finds the rule that builds `examples[i].1` from `examples[i].0` (the row's source texts) for every example.
/// `None` when no rule of the pieces above does within the search budget.
pub fn infer(examples: &[(Vec<String>, String)]) -> Option<FlashRule> {
    let first = examples.first()?;
    let sources = first.0.len();
    let rows: Vec<&[String]> = examples.iter().map(|e| e.0.as_slice()).collect();
    let pieces = candidates(sources, &rows);
    let mut budget = BUDGET;
    let mut found = Vec::new();
    let start = vec![0; examples.len()];
    if search(examples, &pieces, &start, &mut found, &mut budget) {
        Some(FlashRule { pieces: merge(found), arith: None })
    } else {
        None
    }
}

/// Depth-first: at positions `at` (one per example) try each piece that every example continues with, longest
/// first; fixed text (one character, the same in every example) last.
fn search(
    examples: &[(Vec<String>, String)],
    pieces: &[Piece],
    at: &[usize],
    found: &mut Vec<Piece>,
    budget: &mut usize,
) -> bool {
    if examples.iter().zip(at).all(|(e, &i)| i == e.1.len()) {
        return true;
    }
    if *budget == 0 || examples.iter().zip(at).any(|(e, &i)| i >= e.1.len()) {
        return false;
    }
    *budget -= 1;
    // The pieces that fit every example here, the longest (in the first example) first.
    let mut fits: Vec<(usize, &Piece, Vec<usize>)> = Vec::new();
    for p in pieces {
        let mut next = Vec::with_capacity(at.len());
        for (e, &i) in examples.iter().zip(at) {
            let t = p.eval(&e.0);
            if t.is_empty() || !e.1[i..].starts_with(&t) {
                break;
            }
            next.push(i + t.len());
        }
        if next.len() == at.len() {
            fits.push((next[0] - at[0], p, next));
        }
    }
    fits.sort_by_key(|f| std::cmp::Reverse(f.0));
    for (_, p, next) in fits {
        found.push(p.clone());
        if search(examples, pieces, &next, found, budget) {
            return true;
        }
        found.pop();
    }
    // One character of fixed text, when it is the same in every example.
    let Some(c) = examples[0].1[at[0]..].chars().next() else { return false };
    if examples.iter().zip(at).all(|(e, &i)| e.1[i..].starts_with(c)) {
        let next: Vec<usize> = at.iter().map(|i| i + c.len_utf8()).collect();
        found.push(Piece::Text(c.to_string()));
        if search(examples, pieces, &next, found, budget) {
            return true;
        }
        found.pop();
    }
    false
}

/// Joins runs of fixed text into one piece.
fn merge(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for p in pieces {
        match (out.last_mut(), p) {
            (Some(Piece::Text(a)), Piece::Text(b)) => a.push_str(&b),
            (_, p) => out.push(p),
        }
    }
    out
}

/// A cell as Flash Fill reads it: as the sheet shows it for a date or time (T493), else its text or number.
fn shown(c: &crate::column::Column, r: usize) -> String {
    if c.format.is_date_time()
        && c.data.text_cell(r).is_none()
        && c.numeric().and_then(|v| v.get(r)).is_some_and(|x| !x.is_nan())
    {
        c.cell_text(r)
    } else {
        crate::indexed::level_text(c, r).unwrap_or_default()
    }
}

/// A cell as Flash Fill's arithmetic reads it (T594): a date or time by its stored value (days), else as shown.
fn stored(c: &crate::column::Column, r: usize) -> String {
    match c.numeric().and_then(|v| v.get(r)).filter(|x| !x.is_nan()) {
        Some(x) if c.format.is_date_time() && c.data.text_cell(r).is_none() => format!("{x}"),
        _ => shown(c, r),
    }
}

/// What Flash Fill found for a column: the rule, its sources, the example rows and the column's new texts.
#[derive(Clone, Debug, PartialEq)]
pub struct FlashFill {
    pub rule: FlashRule,
    pub sources: Vec<ColumnId>,
    /// The formula that keeps the rule (`None` when it cannot be written as one).
    pub formula: Option<String>,
    /// Rows (0-based) whose cells were the examples.
    pub examples: Vec<usize>,
    /// The column's texts by the rule, for every row of the sheet.
    pub values: Vec<String>,
}

impl Project {
    /// The columns Flash Fill reads for `target` when nothing is chosen (T430): those left of it in its sheet
    /// that hold any text or number, in sheet order.
    pub fn flash_fill_sources(&self, target: ColumnId) -> Vec<ColumnId> {
        let Some((_, sheet, _)) = self.locate(target) else { return Vec::new() };
        let at = sheet.columns.iter().position(|c| c.id == target).unwrap_or(0);
        sheet.columns[..at].iter().filter(|c| (0..c.len()).any(|r| !shown(c, r).is_empty())).map(|c| c.id).collect()
    }

    /// Flash Fill for column `target`: its non-empty cells are the examples, the columns left of it in its sheet
    /// (those with any text or number) the sources. An error when there is no example or no rule fits.
    pub fn flash_fill(&self, target: ColumnId) -> Result<FlashFill, ProjectError> {
        self.flash_fill_from(target, None)
    }

    /// Flash Fill for column `target` reading only the columns `only` (T430) of the sources that
    /// [`Project::flash_fill_sources`] gives; `None` is the default. With `only` and no source left, an error.
    pub fn flash_fill_from(&self, target: ColumnId, only: Option<&[ColumnId]>) -> Result<FlashFill, ProjectError> {
        let (_, sheet, col) = self.locate(target).ok_or(ProjectError::NoSuchColumn(target))?;
        let rows = sheet.row_count();
        let text = shown;
        let at = sheet.columns.iter().position(|c| c.id == target).unwrap_or(0);
        let sources: Vec<&crate::column::Column> = sheet.columns[..at]
            .iter()
            .filter(|c| only.is_none_or(|o| o.contains(&c.id)))
            .filter(|c| (0..c.len()).any(|r| !text(c, r).is_empty()))
            .collect();
        let row_of = |r: usize| sources.iter().map(|c| text(c, r)).collect::<Vec<String>>();
        // Arithmetic reads dates and times by their stored values (T594).
        let raw_of = |r: usize| sources.iter().map(|c| stored(c, r)).collect::<Vec<String>>();
        let examples: Vec<usize> = (0..col.len()).filter(|&r| !text(col, r).is_empty()).collect();
        if examples.is_empty() {
            return Err(ProjectError::FlashFillNoExample);
        }
        if only.is_some() && sources.is_empty() {
            return Err(ProjectError::FlashFillNoRule);
        }
        let pairs: Vec<(Vec<String>, String)> = examples.iter().map(|&r| (row_of(r), text(col, r))).collect();
        let raw: Vec<(Vec<String>, String)> = examples.iter().map(|&r| (raw_of(r), stored(col, r))).collect();
        // A text rule of the sources alone wins; one that needs fixed text gives way to an arithmetic rule (T521).
        let rule = match infer(&pairs) {
            Some(r) if r.pieces.iter().all(|p| !matches!(p, Piece::Text(_))) => r,
            text_rule => infer_arith(&raw)
                .map(|a| FlashRule { pieces: Vec::new(), arith: Some(a) })
                .or(text_rule)
                .ok_or(ProjectError::FlashFillNoRule)?,
        };
        let names: Vec<String> = sources.iter().map(|c| c.short_name.clone()).collect();
        // A row with no source text stays empty; an arithmetic rule works on the stored values and writes a date
        // column's results as it shows dates.
        let mut shows = (rule.arith.is_some() && col.format.is_date_time()).then(|| col.clone());
        let values = (0..rows)
            .map(|r| {
                let row = row_of(r);
                if row.iter().all(String::is_empty) {
                    return String::new();
                }
                if rule.arith.is_none() {
                    return rule.apply(&row);
                }
                let v = rule.apply(&raw_of(r));
                match shows.as_mut() {
                    Some(c) if !v.is_empty() => {
                        if c.set_cell_text(r, &v) {
                            c.cell_text(r)
                        } else {
                            v
                        }
                    }
                    _ => v,
                }
            })
            .collect();
        Ok(FlashFill {
            formula: rule.formula(&names),
            values,
            sources: sources.iter().map(|c| c.id).collect(),
            examples,
            rule,
        })
    }

    /// Writes `fill`'s texts into column `target` as values (the examples are kept as typed). A number or date
    /// column stays one when every other value reads as a number (a date or time in a date column) as typed into
    /// it (T493); a Text & Numeric column takes each value as typed; otherwise the column becomes text.
    pub fn apply_flash_fill(&mut self, target: ColumnId, fill: &FlashFill) -> Result<(), ProjectError> {
        use crate::column::ColumnData;
        let col = self.column_mut(target).ok_or(ProjectError::NoSuchColumn(target))?;
        let examples = |r: usize| fill.examples.contains(&r);
        let kept = match &col.data {
            ColumnData::Numeric(_) | ColumnData::Mixed { .. } => {
                let mut typed = col.clone();
                typed.data = if matches!(col.data, ColumnData::Mixed { .. }) {
                    ColumnData::mixed_numbers(Vec::new())
                } else {
                    ColumnData::numeric(Vec::new())
                };
                let old = col.numeric().unwrap_or_default();
                let mut fits = true;
                for (r, v) in fill.values.iter().enumerate() {
                    if examples(r) {
                        // The example as it is: its number, or its text in a Text & Numeric column.
                        let text = shown(col, r);
                        match old.get(r).filter(|x| !x.is_nan()) {
                            Some(x) => typed.set_cell_text(r, &format!("{x:?}")),
                            None => typed.set_cell_text(r, &text),
                        };
                    } else {
                        fits &= typed.set_cell_text(r, v);
                    }
                }
                (fits || matches!(col.data, ColumnData::Mixed { .. })).then_some(typed.data)
            }
            ColumnData::Text(_) => None,
        };
        col.data = match kept {
            Some(data) => data,
            None => {
                let mut values = fill.values.clone();
                for &r in &fill.examples {
                    if let Some(v) = values.get_mut(r) {
                        *v = shown(col, r);
                    }
                }
                ColumnData::text(values)
            }
        };
        col.trim_missing_tail();
        let filled = (0..fill.values.len()).filter(|r| !fill.examples.contains(r)).map(|r| (target, r)).collect();
        self.cells_written_at(&filled);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};

    fn ex(rows: &[(&[&str], &str)]) -> Vec<(Vec<String>, String)> {
        rows.iter().map(|(s, o)| (s.iter().map(|x| x.to_string()).collect(), o.to_string())).collect()
    }

    #[test]
    fn number_examples_follow_arithmetic() {
        let names = ["A".to_string(), "B".to_string(), "C".to_string()];
        let arith = |rows: &[(&[&str], &str)]| infer_arith(&ex(rows)).unwrap();
        // One example of two numbers: the sum, then the difference, product and ratio.
        let r = arith(&[(&["2", "3"], "5")]);
        assert_eq!((r.arith, r.decimals), (Arith::Sum(0, 1), None));
        assert_eq!(r.formula(&names), "col(A) + col(B)");
        assert_eq!(arith(&[(&["2", "3"], "-1")]).arith, Arith::Difference(0, 1));
        assert_eq!(arith(&[(&["2", "3"], "1")]).arith, Arith::Difference(1, 0));
        assert_eq!(arith(&[(&["2", "3"], "6")]).arith, Arith::Product(0, 1));
        assert_eq!(arith(&[(&["3", "2"], "1.5")]).arith, Arith::Ratio(0, 1));
        assert_eq!(arith(&[(&["3", "2"], "2.5")]).arith, Arith::Mean(0, 1));
        // A text column among the sources is skipped.
        assert_eq!(arith(&[(&["x", "4", "6"], "10")]).arith, Arith::Sum(1, 2));
        // Typed to two decimals: the ratio rounded.
        let r = arith(&[(&["1", "3"], "0.33")]);
        assert_eq!((r.arith, r.decimals), (Arith::Ratio(0, 1), Some(2)));
        assert_eq!(r.formula(&names), "round(col(A) / col(B), 2)");
        assert_eq!(r.apply(&["2".into(), "3".into()]), "0.67");
        // Rounding is not guessed for whole numbers: 5 / 2 is not 2.
        assert!(infer_arith(&ex(&[(&["5", "2"], "2")])).is_none_or(|r| r.arith != Arith::Ratio(0, 1)));
        // Two examples fix a * x + b of one column.
        let r = arith(&[(&["1"], "5"), (&["2"], "7")]);
        assert_eq!(r.arith, Arith::Affine { source: 0, a: 2.0, b: 3.0 });
        assert_eq!(r.formula(&names), "2 * col(A) + 3");
        assert_eq!(r.apply(&["10".into()]), "23");
        let r = arith(&[(&["10"], "8.5"), (&["20"], "18.5")]);
        assert_eq!(r.formula(&names), "col(A) - 1.5");
        // Celsius to Fahrenheit, without binary noise.
        let r = arith(&[(&["0"], "32"), (&["100"], "212")]);
        assert_eq!(r.formula(&names), "1.8 * col(A) + 32");
        assert_eq!(r.apply(&["37".into()]), "98.6");
        // One example of one column is ambiguous (2x? x + 2?): no rule; a second example that disagrees: none.
        assert!(infer_arith(&ex(&[(&["2"], "4")])).is_none());
        assert!(infer_arith(&ex(&[(&["1"], "5"), (&["2"], "7"), (&["3"], "10")])).is_none());
        // A row whose source is not a number gives an empty cell.
        assert_eq!(arith(&[(&["2", "3"], "5")]).apply(&["2".into(), "n/a".into()]), "");
    }

    #[test]
    fn a_column_of_sums_fills_and_keeps_its_formula() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0, 10.0, 0.5, 7.0])).unwrap();
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![3.0, 4.0, 0.25, -7.0])).unwrap();
        let out = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0])).unwrap();
        let fill = p.flash_fill(out).unwrap();
        assert_eq!(fill.formula.as_deref(), Some("col(A) + col(B)"));
        assert_eq!(fill.values, ["5", "14", "0.75", "0"]);
        p.apply_flash_fill(out, &fill).unwrap();
        assert_eq!(p.column(out).unwrap().numeric().unwrap(), [5.0, 14.0, 0.75, 0.0]);
        // The formula gives the same numbers.
        let check = p.add_column(b, 0, Designation::Y, ColumnData::numeric(Vec::new())).unwrap();
        p.set_column_values(check, fill.formula.as_deref().unwrap(), None).unwrap();
        assert_eq!(p.column(check).unwrap().numeric().unwrap(), [5.0, 14.0, 0.75, 0.0]);
        // A copied number stays a copy (a text rule of the source alone).
        let copy = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0])).unwrap();
        assert_eq!(p.flash_fill(copy).unwrap().formula.as_deref(), Some("col(A)$"));
    }

    /// T430: the columns Flash Fill reads can be chosen; with none chosen the rule is the default one.
    #[test]
    fn flash_fill_reads_only_the_chosen_columns() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["x1".into(), "x2".into()])).unwrap();
        let bc = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["x1".into(), "y2".into()])).unwrap();
        let out = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["x1".into(), String::new()])).unwrap();
        assert_eq!(p.flash_fill_sources(out), [a, bc]);
        assert_eq!(p.flash_fill(out).unwrap().values, ["x1", "x2"]);
        let chosen = p.flash_fill_from(out, Some(&[bc])).unwrap();
        assert_eq!(chosen.values, ["x1", "y2"]);
        assert_eq!(chosen.sources, [bc]);
        assert_eq!(chosen.formula.as_deref(), Some("col(B)$"));
        // Nothing chosen: no rule, even though the examples are there.
        assert_eq!(p.flash_fill_from(out, Some(&[])).unwrap_err(), ProjectError::FlashFillNoRule);
    }

    #[test]
    fn parts_of_words_are_read() {
        // T468: the first two letters of a first name and the last two digits of a year.
        let rule = infer(&ex(&[(&["John Smith", "2017"], "Jo-17")])).unwrap();
        let names = ["A".to_string(), "B".to_string()];
        assert_eq!(rule.formula(&names).unwrap(), r#"left(token(col(A)$, 1), 2) + "-" + right(token(col(B)$, 1), 2)"#);
        assert_eq!(rule.apply(&["Grace Hopper".into(), "1952".into()]), "Gr-52");
    }

    #[test]
    fn a_name_turns_round_with_an_initial() {
        let rule = infer(&ex(&[(&["John Smith"], "Smith, J.")])).unwrap();
        let names = ["A".to_string()];
        assert_eq!(rule.formula(&names).unwrap(), r#"token(col(A)$, -1) + ", " + left(token(col(A)$, 1), 1) + ".""#);
        assert_eq!(rule.apply(&["Mary Ann Lee".into()]), "Lee, M.");
    }

    #[test]
    fn two_columns_join_and_case_changes() {
        let rule = infer(&ex(&[(&["ada", "Lovelace"], "LOVELACE ada")])).unwrap();
        assert_eq!(rule.apply(&["alan".into(), "Turing".into()]), "TURING alan");
        let rule = infer(&ex(&[(&["2024-03-17"], "17/03")])).unwrap();
        assert_eq!(rule.apply(&["1999-12-31".into()]), "31/12");
    }

    #[test]
    fn a_second_example_settles_an_ambiguous_one() {
        // "b" is word 2 and the last word of "a b"; "c d e" shows it is word 2.
        let rule = infer(&ex(&[(&["a b"], "b"), (&["c d e"], "d")])).unwrap();
        assert_eq!(rule.apply(&["x y z w".into()]), "y");
        assert!(infer(&ex(&[(&["a"], "b"), (&["c"], "q")])).is_none(), "no rule makes b and q");
    }

    #[test]
    fn the_column_fills_from_its_examples() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let names = ["John Smith", "Grace Hopper", "Alan Turing"].iter().map(|s| s.to_string()).collect();
        p.add_column(b, 0, Designation::Y, ColumnData::text(names)).unwrap();
        let out = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["Smith, J.".into()])).unwrap();
        let fill = p.flash_fill(out).unwrap();
        assert_eq!(fill.values, ["Smith, J.", "Hopper, G.", "Turing, A."]);
        assert_eq!(fill.examples, [0]);
        assert!(fill.formula.as_deref().unwrap().starts_with("token(col(A)$, -1)"));
        // The formula gives the same texts.
        let check = p.add_column(b, 0, Designation::Y, ColumnData::text(Vec::new())).unwrap();
        p.set_column_values(check, fill.formula.as_deref().unwrap(), None).unwrap();
        let by_formula: Vec<String> =
            (0..3).map(|r| crate::indexed::level_text(p.column(check).unwrap(), r).unwrap_or_default()).collect();
        assert_eq!(by_formula, fill.values);
        p.apply_flash_fill(out, &fill).unwrap();
        assert_eq!(crate::indexed::level_text(p.column(out).unwrap(), 2).as_deref(), Some("Turing, A."));
        let empty = p.add_column(b, 0, Designation::Y, ColumnData::text(Vec::new())).unwrap();
        assert!(p.flash_fill(empty).is_err(), "no example");
    }

    #[test]
    fn numbers_and_dates_stay_numbers_and_dates() {
        use crate::datetime::DatePattern;
        use crate::format::NumberFormat;
        let mut p = Project::new();
        let b = p.add_workbook("");
        let ids = ["run 2017 a", "run 2020 b", "run 1999 c"].iter().map(|s| s.to_string()).collect();
        p.add_column(b, 0, Designation::Y, ColumnData::text(ids)).unwrap();
        // T493: a year typed as a number: the column stays numeric.
        let year = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2017.0])).unwrap();
        let fill = p.flash_fill(year).unwrap();
        assert_eq!(fill.values, ["2017", "2020", "1999"]);
        p.apply_flash_fill(year, &fill).unwrap();
        assert_eq!(p.column(year).unwrap().data, ColumnData::numeric(vec![2017.0, 2020.0, 1999.0]));
        // Not every value a number: the column turns to text, as before.
        let word = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN; 3])).unwrap();
        p.column_mut(word).unwrap().data = ColumnData::text(vec!["2017a".into()]);
        let fill = p.flash_fill(word).unwrap();
        p.apply_flash_fill(word, &fill).unwrap();
        assert!(matches!(p.column(word).unwrap().data, ColumnData::Text(_)));
        // A date column: dates built from text stay dates.
        let days = ["2024-03-17 x", "1999-12-31 y"].iter().map(|s| s.to_string()).collect();
        let b2 = p.add_workbook("");
        p.add_column(b2, 0, Designation::Y, ColumnData::text(days)).unwrap();
        let date = p.add_column(b2, 0, Designation::Y, ColumnData::numeric(Vec::new())).unwrap();
        let c = p.column_mut(date).unwrap();
        c.format = NumberFormat::Date(DatePattern::Iso);
        assert!(c.set_cell_text(0, "2024-03-17"));
        let first = c.numeric().unwrap()[0];
        let fill = p.flash_fill(date).unwrap();
        assert_eq!(fill.values, ["2024-03-17", "1999-12-31"]);
        p.apply_flash_fill(date, &fill).unwrap();
        let c = p.column(date).unwrap();
        let v = c.numeric().expect("still a date column");
        assert_eq!(v[0], first, "the example as typed");
        assert_eq!(c.cell_text(1), "1999-12-31");
    }

    #[test]
    fn dates_take_part_in_arithmetic_by_their_stored_days() {
        use crate::datetime::DatePattern;
        use crate::format::NumberFormat;
        let mut p = Project::new();
        let b = p.add_workbook("");
        let date_col = |p: &mut Project, cells: &[&str]| {
            let id = p.add_column(b, 0, Designation::Y, ColumnData::numeric(Vec::new())).unwrap();
            let c = p.column_mut(id).unwrap();
            c.format = NumberFormat::Date(DatePattern::Iso);
            for (r, t) in cells.iter().enumerate() {
                assert!(c.set_cell_text(r, t));
            }
            id
        };
        date_col(&mut p, &["2026-01-01", "2026-02-01", "2026-03-01"]);
        date_col(&mut p, &["2026-01-11", "2026-03-01", "2026-03-02"]);
        // The days between the two dates (two examples: "10" alone is also "1" and "0" picked from the dates).
        let days = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.0, 28.0])).unwrap();
        let fill = p.flash_fill(days).unwrap();
        assert_eq!(fill.values, ["10", "28", "1"]);
        assert_eq!(fill.formula.as_deref(), Some("col(B) - col(A)"));
        // A date column: the first date plus 7 days, from two examples, shown as dates.
        let due = date_col(&mut p, &["2026-01-08", "2026-02-08"]);
        let fill = p.flash_fill(due).unwrap();
        assert_eq!(fill.values, ["2026-01-08", "2026-02-08", "2026-03-08"]);
        assert_eq!(fill.formula.as_deref(), Some("col(A) + 7"));
        p.apply_flash_fill(due, &fill).unwrap();
        assert_eq!(p.column(due).unwrap().cell_text(2), "2026-03-08");
    }
}
