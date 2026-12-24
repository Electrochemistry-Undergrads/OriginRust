//! The grid settings of a worksheet (T744): which label rows are shown, and the looks of cell ranges. An `.opj` file has
//! them in the annotation `__LayerGridStyle`, an `.opju` file packed in `_LGS2`.

use super::graph::u16_at;
use super::window::{WinAnnotation, WinLayer};
use argos_core::cellformat::{CellFormat, FormatTarget, HAlign, LabelKind};
use argos_core::color::Color;
use argos_core::column::ColumnData;
use argos_core::format::NumberFormat;
use argos_core::ids::ColumnId;
use argos_core::worksheet::Worksheet;

const PLAIN: (&str, [u8; 4]) = ("__LayerGridStyle", [0xF3, 0xC1, 0x7D, 0x5A]);
const PACKED: (&str, [u8; 4]) = ("_LGS2", [0xF3, 0x83, 0xF7, 0xD3]);
/// Where the number of shown label rows stands in each form.
const PLAIN_ROWS_AT: usize = 25;
const PACKED_ROWS_AT: usize = 11;
/// The layer header field that says which of Long Name, Units and Comments are shown (bits 0, 1 and 2).
const SHEET_LABEL_ROWS_AT: usize = 0x131;
/// A sheet has far fewer kinds of label rows.
const MOST_ROWS: usize = 64;

/// The kinds of label rows by their number in the file (a user parameter has 15 or more).
const LONG_NAME: u16 = 0;
const UNITS: u16 = 1;
const COMMENTS: u16 = 2;
const SPARKLINES: u16 = 14;
const FILTER: u16 = 144;
const FORMULA: u16 = 145;
const CATEGORIES: u16 = 146;

/// A row or column number that stands for "to the end".
const OPEN: usize = usize::MAX;

/// Reads the grid settings into `sheet`; `columns` has the column made from each column record. Returns whether some
/// cell formatting could not be read.
pub(super) fn apply(sheet: &mut Worksheet, layer: &WinLayer, columns: &[Option<ColumnId>]) -> bool {
    let settings = |(name, magic): (&str, [u8; 4])| {
        layer.annotations.iter().find(|a: &&WinAnnotation| a.name(28) == name && a.block2.starts_with(&magic))
    };
    if let Some(a) = settings(PACKED) {
        let Some(rows) = packed_rows(&a.block2) else { return true };
        show_rows(sheet, &rows);
        let (ranges, complete) = packed_ranges(&a.block2);
        for r in &ranges {
            r.apply(sheet, &rows, columns);
        }
        number_formats(sheet, &ranges, 1 + rows.len(), columns);
        return !complete;
    }
    if let Some(a) = settings(PLAIN) {
        let Some(rows) = plain_rows(&a.block2) else { return true };
        show_rows(sheet, &rows);
        return plain_ranges_present(&a.block2);
    }
    if let Some(&bits) = layer.header.get(SHEET_LABEL_ROWS_AT).filter(|bits| **bits != 0) {
        sheet.view.long_name = bits & 1 != 0;
        sheet.view.units = bits & 2 != 0;
        sheet.view.comments = bits & 4 != 0;
    }
    false
}

fn show_rows(sheet: &mut Worksheet, rows: &[u16]) {
    let view = &mut sheet.view;
    view.long_name = rows.contains(&LONG_NAME);
    view.units = rows.contains(&UNITS);
    view.comments = rows.contains(&COMMENTS);
    view.formula = rows.contains(&FORMULA);
    view.filter_row = rows.contains(&FILTER);
    view.sparklines = rows.contains(&SPARKLINES);
    view.categories = rows.contains(&CATEGORIES);
}

/// The count takes two bytes and each number four, in the files of every version seen (4.2811 to 4.3168).
fn plain_rows(b: &[u8]) -> Option<Vec<u16>> {
    let count = Some(usize::from(u16_at(b, PLAIN_ROWS_AT))).filter(|n| *n <= MOST_ROWS)?;
    let list = b.get(PLAIN_ROWS_AT + 2..PLAIN_ROWS_AT + 2 + 4 * count)?;
    list.as_chunks::<4>().0.iter().map(|c| u16::try_from(u32::from_le_bytes(*c)).ok()).collect()
}

/// Whether the settings of an `.opj` file have looks of cell ranges behind the last open range. Their form has not been
/// seen.
fn plain_ranges_present(b: &[u8]) -> bool {
    let Some(at) = b.windows(8).rposition(|w| w == [0xFF; 8]) else { return true };
    b.get(at + 8..at + 20).is_none_or(|counts| counts.iter().any(|x| *x != 0))
}

fn packed_rows(b: &[u8]) -> Option<Vec<u16>> {
    let mut r = Packed { b, at: PACKED_ROWS_AT };
    let count = r.count().filter(|n| *n <= MOST_ROWS)?;
    (0..count).map(|_| r.number().and_then(|n| u16::try_from(n >> 1).ok())).collect()
}

/// Bytes with numbers in groups of 7 bits, the lowest first.
struct Packed<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Packed<'a> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.b.get(self.at)?;
        self.at += 1;
        Some(b)
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let part = self.b.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(part)
    }

    fn number(&mut self) -> Option<u32> {
        let mut out = 0u64;
        for shift in (0..35).step_by(7) {
            let b = self.byte()?;
            out |= u64::from(b & 0x7F) << shift;
            if b < 0x80 {
                return u32::try_from(out).ok();
            }
        }
        None
    }

    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.number()?).ok()
    }

    /// A row or a column: twice its number, or all ones for none.
    fn place(&mut self) -> Option<usize> {
        let n = self.number()?;
        if n == u32::MAX { Some(OPEN) } else { (n % 2 == 0).then_some(n as usize / 2) }
    }

    fn color(&mut self) -> Option<Option<Color>> {
        let n = self.number()?;
        Some((n <= 0xFF_FFFF).then(|| Color::rgb(n as u8, (n >> 8) as u8, (n >> 16) as u8)))
    }

    fn text(&mut self) -> Option<&'a [u8]> {
        let n = self.count()?;
        self.take(n)
    }
}

/// The look of a rectangle of cells. Row 0 is the column headings, then come the shown label rows and the data; column 0
/// is the row numbers.
#[derive(Clone, Debug, Default, PartialEq)]
struct Range {
    rows: (usize, usize),
    columns: (usize, usize),
    style: CellFormat,
    number: Option<NumberFormat>,
}

/// The ranges behind the last open range of the settings, and whether all of them could be read.
fn packed_ranges(b: &[u8]) -> (Vec<Range>, bool) {
    const OPEN_RANGE: [u8; 12] = [0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F];
    let mut out = Vec::new();
    let Some(at) = b.windows(OPEN_RANGE.len()).rposition(|w| w == OPEN_RANGE) else { return (out, false) };
    let mut r = Packed { b, at: at + OPEN_RANGE.len() };
    let complete = (|| {
        for _ in 0..r.count()? {
            r.take(5)?; // the height of a row or the width of a column
        }
        r.byte()?;
        let count = r.count()? / 2;
        for _ in 0..count {
            out.push(range(&mut r)?);
        }
        Some(())
    })();
    (out, complete.is_some())
}

/// Which parts a style has.
const HORIZONTAL: u32 = 1 << 0;
const VERTICAL: u32 = 1 << 1;
/// What the cells hold, such as text and numbers.
const KIND: u32 = 1 << 3;
const FILL: u32 = 1 << 4;
const TEXT_COLOR: u32 = 1 << 5;
/// Two switches of one byte each.
const FLAGS: u32 = 1 << 6 | 1 << 7;
const FONT: u32 = 1 << 9;
const SETTINGS: u32 = 1 << 18;
/// Parts that are only a mark, without a value of their own here.
const MARKS: u32 = SETTINGS | 1 << 21 | 1 << 23 | 1 << 26;
/// Which parts a font has.
const WEIGHT: u32 = 1 << 6;
const SIZE: u32 = 1 << 7;
const FACE: u32 = 1 << 9;
const BOLD_FROM: u32 = 600;
/// The setting of a style that is a custom number format.
const NUMBER_FORMAT: u32 = 0x17;

fn range(r: &mut Packed<'_>) -> Option<Range> {
    let (top, left, bottom, right) = (r.place()?, r.place()?, r.place()?, r.place()?);
    let mut out = Range { rows: (top, bottom), columns: (left, right), ..Range::default() };
    (r.byte()? == 6).then_some(())?;
    let parts = r.number()?;
    if parts & !(HORIZONTAL | VERTICAL | KIND | FILL | TEXT_COLOR | FLAGS | FONT | MARKS) != 0 {
        return None;
    }
    let style = &mut out.style;
    if parts & HORIZONTAL != 0 {
        style.h_align = match r.byte()? {
            0 => Some(HAlign::Left),
            1 => Some(HAlign::Center),
            2 => Some(HAlign::Right),
            _ => None,
        };
    }
    if parts & VERTICAL != 0 {
        r.byte()?;
    }
    if parts & KIND != 0 {
        r.number()?;
    }
    if parts & FILL != 0 {
        r.byte()?;
        style.fill = r.color()?;
        r.take(2)?;
        r.number()?; // the second colour of a pattern
    }
    if parts & TEXT_COLOR != 0 {
        style.text_color = r.color()?;
    }
    r.take((parts & FLAGS).count_ones() as usize)?;
    if parts & FONT != 0 {
        (r.take(2)? == [1, 2]).then_some(())?;
        let has = r.number()?;
        if has & !(WEIGHT | SIZE | FACE) != 0 {
            return None;
        }
        if has & WEIGHT != 0 {
            style.bold = Some(r.number()? >= BOLD_FROM);
        }
        if has & SIZE != 0 {
            style.size_pt = Some(r.number()? as f32 / 10.0).filter(|s| *s > 0.0);
        }
        if has & FACE != 0 {
            style.font = Some(String::from_utf8_lossy(r.text()?).into_owned()).filter(|f| !f.trim().is_empty());
            r.take(2)?;
        }
    }
    r.byte()?;
    // more follows than for a style of alignment and settings alone
    let more = parts & !(HORIZONTAL | VERTICAL | SETTINGS) != 0;
    match r.byte()? {
        0 => {
            r.take(2 + usize::from(more))?;
        }
        1 => {
            for _ in 0..r.count()? {
                // a text: its type, the text and the number of the setting; otherwise a byte and a number
                if r.byte()? != 1 {
                    r.byte()?;
                    r.number()?;
                    continue;
                }
                r.byte()?;
                let value = r.text()?;
                if r.number()? == NUMBER_FORMAT {
                    out.number = super::custom_format(&String::from_utf8_lossy(value));
                }
            }
            r.take(if more { 4 } else { 2 })?;
        }
        _ => return None,
    }
    Some(out)
}

impl Range {
    /// The columns of the range that were made.
    fn made(&self, columns: &[Option<ColumnId>]) -> Vec<ColumnId> {
        let inside = |k: usize| self.columns.0 == OPEN || (self.columns.0..=self.columns.1).contains(&(k + 1));
        columns.iter().enumerate().filter(|(k, _)| inside(*k)).filter_map(|(_, c)| *c).collect()
    }

    /// The data rows of the range below `head` rows of headings and labels; the end is [`OPEN`] for all that follow.
    fn data_rows(&self, head: usize) -> Option<(usize, usize)> {
        if self.rows.0 == OPEN {
            return Some((0, OPEN));
        }
        let last = if self.rows.1 == OPEN { OPEN } else { self.rows.1.checked_sub(head)? };
        Some((self.rows.0.saturating_sub(head), last))
    }

    fn apply(&self, sheet: &mut Worksheet, shown: &[u16], columns: &[Option<ColumnId>]) {
        let made = self.made(columns);
        if made.is_empty() || self.style.is_empty() {
            return;
        }
        let labels: Vec<LabelKind> = shown
            .iter()
            .enumerate()
            .filter(|(k, _)| self.rows.0 == OPEN || (self.rows.0..=self.rows.1).contains(&(k + 1)))
            .filter_map(|(_, kind)| label_kind(*kind))
            .collect();
        if !labels.is_empty() {
            sheet.apply_cell_format(FormatTarget::label_rows(made.clone(), labels), self.style.clone());
        }
        if let Some((first, last)) = self.data_rows(1 + shown.len()) {
            let last = (last != OPEN).then_some(last);
            sheet.apply_cell_format(FormatTarget::cells(made, first, last), self.style.clone());
        }
    }
}

fn label_kind(kind: u16) -> Option<LabelKind> {
    match kind {
        LONG_NAME => Some(LabelKind::LongName),
        UNITS => Some(LabelKind::Units),
        COMMENTS => Some(LabelKind::Comments),
        FORMULA => Some(LabelKind::Formula),
        SPARKLINES => Some(LabelKind::Sparklines),
        CATEGORIES => Some(LabelKind::Categories),
        _ => None,
    }
}

/// Gives a column the number format of its cells when the ranges say the same one for every filled cell. (A cell has no
/// number format of its own here.)
fn number_formats(sheet: &mut Worksheet, ranges: &[Range], head: usize, columns: &[Option<ColumnId>]) {
    for column in &mut sheet.columns {
        let mut said: Vec<Option<NumberFormat>> = vec![None; column.len()];
        for r in ranges.iter().filter(|r| r.number.is_some() && r.made(columns).contains(&column.id)) {
            if let Some((first, last)) = r.data_rows(head) {
                let end = last.saturating_add(1).min(said.len());
                said[first.min(end)..end].fill(r.number);
            }
        }
        let filled = |row: &usize| match &column.data {
            ColumnData::Numeric(v) | ColumnData::Mixed { numbers: v, .. } => {
                v.get(*row).is_some_and(|x| !x.is_nan()) || column.data.text_cell(*row).is_some()
            }
            ColumnData::Text(_) => false,
        };
        let mut formats = (0..said.len()).filter(filled).map(|row| said[row]);
        if let Some(Some(first)) = formats.next()
            && formats.all(|f| f == Some(first))
        {
            column.format = first;
        }
    }
}

#[cfg(test)]
#[path = "grid_style_tests.rs"]
mod tests;
