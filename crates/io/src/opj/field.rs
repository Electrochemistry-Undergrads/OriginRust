//! Heat maps and contours (opj-format.md 14.9, T744): the blocks of worksheet cells they show, the levels and colours
//! in the record of the plot, and the colour scale.

use super::graph::{PAGE_UNITS_PER_INCH, color_code, f64_at, font_family, u8_at, u16_at, u32_at};
use super::window::{WinAnnotation, WinColumn};
use argos_core::Color;
use argos_core::graph::{ColorScale, Font, LevelTable, ScaleLabels, ScalePlace};
use argos_core::ids::ColumnId;
use argos_core::worksheet::Workbook;
use std::collections::HashMap;

/// Plot types: a heat map of worksheet cells, a contour of X, Y and Z columns.
pub(super) const HEAT_MAP: u8 = 105;
pub(super) const XYZ_CONTOUR: u8 = 243;
/// Plots of a matrix: a colour map (contour, heat map, gray map) and an image.
pub(super) const MATRIX_MAP: u8 = 226;
pub(super) const MATRIX_IMAGE: u8 = 220;
/// Bits of the byte of a matrix colour map that say what it looks like.
pub(super) const MAP_FLAGS_AT: usize = 0x13;
pub(super) const MAP_CELLS: u8 = 0x02;
pub(super) const MAP_NO_FILL: u8 = 0x20;

/// A matrix sheet as graphs see it: the place of its book and of the sheet in it, and the range of its numbers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MatrixData {
    pub book: usize,
    pub sheet: usize,
    pub range: (f64, f64),
    /// The long name of the numbers.
    pub title: String,
}

/// An object of the project that names blocks of cells: the sheets they are on and each block with its name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RangeObject {
    pub id: u32,
    pub sheets: Vec<u32>,
    /// The name of the block (`X`, `Y`, `Z`) and its first row, first column, last row and last column; -1 is the
    /// end of the sheet.
    pub blocks: Vec<(String, [i32; 4])>,
}

/// A record of the table starts with this tag, the size of its first part comes 12 bytes in.
const OBJECT_TAG: [u8; 4] = [0x33, 0x11, 0x11, 0x11];
const TABLE_TAG: [u8; 4] = [0x28, 0x11, 0x11, 0x11];
const BLOCK_TAG: [u8; 8] = [0x34, 0x11, 0x11, 0x11, 5, 0, 1, 0];
const TABLE_HEAD: usize = 16;
/// Bytes of a block before its name.
const BLOCK_HEAD: usize = 28;
const MAX_OBJECTS: usize = 100_000;

/// The table of such objects: attribute record 3. Damage gives what was read before it.
pub(crate) fn range_objects(table: &[u8]) -> Vec<RangeObject> {
    let mut out = Vec::new();
    if table.get(..4) != Some(&TABLE_TAG[..]) {
        return out;
    }
    let mut at = TABLE_HEAD;
    while out.len() < MAX_OBJECTS && table.get(at..at + 4) == Some(&OBJECT_TAG[..]) {
        let Some((object, next)) = range_object(table, at) else { break };
        out.push(object);
        at = next;
    }
    out
}

fn range_object(table: &[u8], at: usize) -> Option<(RangeObject, usize)> {
    let part = |from: usize, len: usize| table.get(from..from.checked_add(len)?);
    let size = |from: usize| part(from, 4).map(|_| u32_at(table, from) as usize);
    let first = part(at + 16, size(at + 12)?)?;
    let ids = first.get(16..16 + first.get(12..16).map(|_| u32_at(first, 12) as usize)?)?;
    let sheets = ids.as_chunks::<4>().0.iter().map(|c| u32_at(c, 0)).collect();
    let second = at + 16 + first.len() + 4;
    let body = part(second + 4, size(second)?)?;
    let mut blocks = Vec::new();
    let mut k = 0;
    while let Some(found) = body.get(k..).and_then(|b| b.windows(BLOCK_TAG.len()).position(|w| w == BLOCK_TAG)) {
        let b = &body[k + found..];
        let len = u32_at(b, BLOCK_HEAD - 4) as usize;
        let name = b.get(BLOCK_HEAD..BLOCK_HEAD.checked_add(len)?)?;
        let corner = |i: usize| u32_at(b, 8 + 4 * i) as i32;
        let name = String::from_utf8_lossy(name).trim_end_matches('\0').to_string();
        blocks.push((name, [corner(0), corner(1), corner(2), corner(3)]));
        k += found + BLOCK_TAG.len();
    }
    // eight zero bytes close the object
    Some((RangeObject { id: u32_at(first, 8), sheets, blocks }, second + 4 + body.len() + 8))
}

/// Worksheet cells that stand for a matrix.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CellBlock {
    pub columns: Vec<ColumnId>,
    pub first_row: usize,
    pub end_row: usize,
    /// The X values stand in a column, so that the rows of the sheet run along X.
    pub rows_along_x: bool,
    /// The titles of X, Y and Z.
    pub titles: [String; 3],
}

/// What the graphs need besides the columns.
#[derive(Default)]
pub(crate) struct Extras {
    /// The blocks of cells and the texts of label cells by the position of the data set that stands for them.
    pub blocks: HashMap<usize, CellBlock>,
    pub texts: HashMap<usize, Vec<String>>,
    /// The X column of each column.
    pub x_of: HashMap<ColumnId, ColumnId>,
    /// The matrix sheet by the position of its data set.
    pub matrices: HashMap<usize, MatrixData>,
}

impl Extras {
    /// `ids` gives the object id and the titles of a data set that stands for cells; `sheets` the workbook and sheet of each sheet id.
    pub fn new(
        ids: &[(usize, (u32, [String; 3]))],
        objects: &[RangeObject],
        sheets: &HashMap<u32, (usize, usize)>,
        books: &[Workbook],
    ) -> Self {
        let mut out = Self::default();
        for sheet in books.iter().flat_map(|b| &b.sheets) {
            for (i, c) in sheet.columns.iter().enumerate() {
                if let Some(x) = sheet.x_for(i) {
                    out.x_of.insert(c.id, x.id);
                }
            }
        }
        for (set, (id, titles)) in ids {
            let Some(object) = objects.iter().find(|o| o.id == *id) else { continue };
            let Some(sheet) = object
                .sheets
                .first()
                .and_then(|s| sheets.get(s))
                .and_then(|&(book, sheet)| books.get(book)?.sheets.get(sheet))
            else {
                continue;
            };
            let place = |k: usize| object.blocks.get(k).map(|b| b.1);
            let rows = sheet.columns.iter().map(argos_core::column::Column::len).max().unwrap_or(0);
            let range = |first: i32, last: i32, len: usize| {
                let first = usize::try_from(first).unwrap_or(0).min(len);
                first..usize::try_from(last).map_or(len, |l| l + 1).clamp(first, len)
            };
            let cells = |[r1, c1, r2, c2]: [i32; 4]| (range(r1, r2, rows), range(c1, c2, sheet.columns.len()));
            if let Some((z, x)) = object.blocks.iter().position(|b| b.0 == "Z").and_then(place).zip(place(0)) {
                let (rows, columns) = cells(z);
                let block = CellBlock {
                    columns: sheet.columns[columns].iter().map(|c| c.id).collect(),
                    first_row: rows.start,
                    end_row: rows.end,
                    rows_along_x: x[0] != x[2],
                    titles: titles.clone(),
                };
                out.blocks.insert(*set, block);
            } else if let Some(line) = place(0) {
                let (rows, columns) = cells(line);
                let texts = rows.flat_map(|r| sheet.columns[columns.clone()].iter().map(move |c| c.shown_text(r)));
                out.texts.insert(*set, texts.collect());
            }
        }
        out
    }
}

/// Bytes of a level record: the fill colour, the colour of its line, the value and more. An `.opju` says the length;
/// in an `.opj` the records are shorter and follow the "no value" at once.
const LEVEL_LEN: usize = 64;
const OPJ_LEVEL_LEN: usize = 56;
/// The missing value that stands in front of the list of levels, 40 bytes after the start of the scale.
const MISSING_BYTES: [u8; 8] = [0x0E, 0x2C, 0x13, 0x1C, 0xFE, 0x74, 0xAA, 0x81];
const SCALE_LEN: usize = 40;
/// Where the number of bands is, before the scale.
const BANDS_BEFORE: usize = 0x6C - 10;
const MAX_AT: usize = 8;
const MAJOR_AT: usize = 32;
const MINOR_AT: usize = 36;
/// The records in front of the first band. In an `.opju` the third is for values above the scale, in an `.opj` for
/// missing values; the fourth is for values below the scale.
const FIRST_BAND: usize = 4;
const ABOVE: usize = 2;
const MISSING: usize = 2;
const BELOW: usize = 3;
const LEVEL_VALUE_AT: usize = 8;
/// Whether a contour line is drawn at the level: 1 yes, 2 no, 0 for a plot without lines.
const LEVEL_LINE_AT: usize = 42;
/// The labels of the contour lines: a list of records with X, Y and the level.
const LABELS_TAG: [u8; 8] = [0x1C, 0xDE, 0x5F, 0x67, 0, 0, 1, 0];
const LABEL_LEN: usize = 136;
const LABEL_X_AT: usize = 24;
const LABEL_SIZE_AT: usize = 100;

/// The levels and colours of a heat map or contour, with what the scale needs of them.
pub(super) struct Levels {
    pub table: LevelTable,
    /// The bands between two major levels.
    pub per_major: usize,
    pub label_size_pt: Option<f64>,
    /// Read from an `.opj`, whose colour scale differs in places.
    pub opj: bool,
}

pub(super) fn levels(rec: &WinColumn) -> Option<Levels> {
    let r = &rec.note;
    let found = |q: &usize| r[*q..q + 8] == MISSING_BYTES;
    let mut places = (SCALE_LEN..r.len().saturating_sub(16)).filter(found);
    let counted = |q: usize| {
        q >= SCALE_LEN + BANDS_BEFORE
            && u32_at(r, q + 12) as usize == LEVEL_LEN
            && u32_at(r, q + 8) as usize > FIRST_BAND
    };
    let (at, start, len, bands) = if let Some(at) = places.clone().find(|&q| counted(q)) {
        let bands = u32_at(r, at - SCALE_LEN - BANDS_BEFORE) as usize;
        if FIRST_BAND + bands >= u32_at(r, at + 8) as usize {
            return None;
        }
        (at, at + 16, LEVEL_LEN, bands)
    } else {
        // the levels rise from the first band to the highest number of the scale
        places.find_map(|at| {
            let start = at + 8;
            let (low, top) = (f64_at(r, at - SCALE_LEN), f64_at(r, at - SCALE_LEN + MAX_AT));
            // the highest level is a sum of steps, so it may differ in the last digits
            let near = (top - low) * 1e-9;
            let value = |k: usize| {
                let p = start + (FIRST_BAND + k) * OPJ_LEVEL_LEN;
                r.get(p..p + OPJ_LEVEL_LEN).map(|record| f64_at(record, LEVEL_VALUE_AT))
            };
            let mut bands = 0;
            while value(bands)? < top - near && value(bands + 1)? > value(bands)? {
                bands += 1;
            }
            ((value(bands)? - top).abs() <= near).then_some((at, start, OPJ_LEVEL_LEN, bands))
        })?
    };
    if bands == 0 {
        return None;
    }
    let records = r.get(start..start.checked_add((FIRST_BAND + bands + 1).checked_mul(len)?)?)?;
    let record = |i: usize| &records[i * len..(i + 1) * len];
    let color = |i: usize| color_code(record(i), 0);
    let minor = u32_at(r, at - SCALE_LEN + MINOR_AT) as usize;
    let mut table = LevelTable {
        values: (0..=bands).map(|k| f64_at(record(FIRST_BAND + k), LEVEL_VALUE_AT)).collect(),
        colors: (0..bands).map(|k| color(FIRST_BAND + k).unwrap_or(Color::WHITE)).collect(),
        below: color(BELOW),
        // an `.opj` keeps the colour above in the record of the highest level
        above: color(if len == OPJ_LEVEL_LEN { FIRST_BAND + bands } else { ABOVE }),
        missing: if len == OPJ_LEVEL_LEN { color(MISSING) } else { None },
        lines: (0..=bands)
            .filter(|&k| {
                // `.opju`: 1 a line; `.opj`: 2 none, 0 or 5 a line
                let flag = record(FIRST_BAND + k)[LEVEL_LINE_AT];
                if len == OPJ_LEVEL_LEN { flag != 2 } else { flag == 1 }
            })
            .collect(),
        labels: Vec::new(),
    };
    let mut label_size_pt = None;
    if let Some(p) = r.windows(LABELS_TAG.len()).position(|w| w == LABELS_TAG).map(|p| p + LABELS_TAG.len() + 4) {
        let n = u32_at(r, p) as usize;
        for label in r.get(p + 4..).unwrap_or(&[]).as_chunks::<LABEL_LEN>().0.iter().take(n) {
            let place = [0, 8, 16].map(|o| f64_at(label, LABEL_X_AT + o));
            if place.iter().all(|v| v.is_finite()) {
                table.labels.push(place);
                label_size_pt = Some(f64::from(u16_at(label, LABEL_SIZE_AT))).filter(|s| (1.0..=600.0).contains(s));
            }
        }
    }
    let major = u32_at(r, at - SCALE_LEN + MAJOR_AT);
    let per_major = if major > 0 { minor + 1 } else { 1 };
    let opj = len == OPJ_LEVEL_LEN;
    table.is_valid().then_some(Levels { table, per_major, label_size_pt, opj })
}

/// The 32 grays of an image, from black at the lowest number to white at the highest (measured: a
/// number `v` takes gray `floor(32 (v - lo) / (hi - lo))`, the highest one the last). Equal numbers all take the
/// middle gray 16, and places without a number are black.
pub(super) fn gray_levels((lo, hi): (f64, f64)) -> Option<LevelTable> {
    let (lo, hi) = if hi > lo {
        (lo, hi)
    } else {
        // any range with the one number in its middle; wide enough that large numbers keep 32 different levels
        let middle = if lo.is_finite() { lo } else { 0.0 };
        let half = (middle.abs() * 1e-9).max(0.5);
        (middle - half, middle + half)
    };
    let gray = |i: u8| (i << 3) | (i >> 2);
    let table = LevelTable {
        values: (0..=32).map(|k| lo + (hi - lo) * f64::from(k) / 32.0).collect(),
        colors: (0..32u8).map(|i| Color::rgb(gray(i), gray(i), gray(i))).collect(),
        below: None,
        above: None,
        missing: Some(Color::BLACK),
        lines: Vec::new(),
        labels: Vec::new(),
    };
    table.is_valid().then_some(table)
}

/// The object of the colour scale.
pub(super) const SCALE_NAME: &str = "SPECTRUM1";
/// Its place in widths and heights of the frame of the layer, in the header.
const PLACE_X_AT: usize = 0x13;
const PLACE_Y_AT: usize = 0x1B;
const HEIGHT_AT: usize = 0x03;
// The settings, in the second block.
const OPTIONS_AT: usize = 0x18;
const MAJOR_LABELS_BIT: u8 = 0x02;
const ROUND_LABELS_BIT: u8 = 0x04;
const NO_ENDS_BIT: u8 = 0x40;
const TICKS_AT: usize = 0x19;
const TICKS_BIT: u8 = 0x20;
const STEP_AT: usize = 0x26;
const SIZE_AT: usize = 0x50;
const TITLE_TAG: [u8; 8] = [0x69, 0x11, 0x11, 0x11, 6, 0, 1, 0];
/// From the tag of the title to the size of its settings.
const TITLE_SIZE_AT: usize = 24;
/// The width of the bar in font sizes, with and without ticks.
const BAR_TICKS: f64 = 2.45;
const BAR_PLAIN: f64 = 2.3;

/// The colour scale from its annotation; `frame` is the size of the layer in points.
pub(super) fn color_scale(a: &WinAnnotation, frame: (f64, f64), per_major: usize, usual: &ColorScale) -> ColorScale {
    let b = &a.block2;
    let options = u8_at(b, OPTIONS_AT);
    let ticks = u8_at(b, TICKS_AT) & TICKS_BIT != 0;
    let mut font = Font { color: Color::BLACK, ..usual.font.clone() };
    let size = f64::from(u16_at(b, SIZE_AT));
    if (1.0..=600.0).contains(&size) {
        font.size_pt = size;
    }
    if let Some(family) = font_family(b, (SIZE_AT + 2, SIZE_AT - 4)) {
        font.family = family.into();
    }
    let labels = if options & ROUND_LABELS_BIT != 0 {
        ScaleLabels::Round
    } else if options & MAJOR_LABELS_BIT != 0 {
        ScaleLabels::Every { step: per_major }
    } else {
        ScaleLabels::Every { step: usize::from(u16_at(b, STEP_AT)).max(1) }
    };
    let rect = |k: usize| f64::from(u16_at(&a.header, HEIGHT_AT + 2 * k) as i16) * 72.0 / PAGE_UNITS_PER_INCH;
    let (x, y) = (f64_at(&a.header, PLACE_X_AT), f64_at(&a.header, PLACE_Y_AT));
    let height = (rect(3) - rect(1)) / frame.1;
    let whole = x.is_finite() && y.is_finite() && height > 0.0 && height.is_finite();
    let place = whole.then_some(ScalePlace {
        x,
        y,
        height,
        width_pt: font.size_pt * if ticks { BAR_TICKS } else { BAR_PLAIN },
        ends: options & NO_ENDS_BIT == 0,
        ticks,
        labels,
    });
    let mut title_font = Font { color: Color::BLACK, ..usual.title_font.clone() };
    let title = scale_title(b, &mut title_font).unwrap_or_default();
    ColorScale { visible: true, title: Some(title), font, title_font, place }
}

/// The title of the colour scale. Its settings are numbers in 7-bit groups that end with the text; the size is stored
/// times 20, after the code of the font.
fn scale_title(b: &[u8], font: &mut Font) -> Option<String> {
    let at = b.windows(TITLE_TAG.len()).position(|w| w == TITLE_TAG)? + TITLE_SIZE_AT;
    let len = usize::from(*b.get(at + 4)?);
    let item = b.get(at + 5..at + 5 + len)?;
    let start = (0..item.len()).find(|&k| {
        usize::from(item[k]) + k + 2 == item.len()
            && item[k] > 0
            && item[k + 1..item.len() - 1].iter().all(|c| *c >= 0x20)
    })?;
    let settings = &item[..start];
    if let Some(p) = settings.windows(3).position(|w| w == [0x80, 0x80, 0x20]) {
        let mut numbers = Vec::new();
        let (mut value, mut shift) = (0u64, 0);
        for c in &settings[p + 3..] {
            value |= u64::from(c & 0x7F) << shift;
            shift += 7;
            if c & 0x80 == 0 {
                numbers.push(value);
                (value, shift) = (0, 0);
            } else if shift > 35 {
                break;
            }
        }
        if let Some(size) = numbers.iter().find(|n| (20..=4000).contains(*n) && *n % 20 == 0) {
            font.size_pt = *size as f64 / 20.0;
        }
        if let Some(code) = numbers.first().and_then(|n| u32::try_from(*n).ok())
            && let Some(family) = font_family(&code.to_le_bytes(), (0, 2))
        {
            font.family = family.into();
        }
    }
    Some(super::strings::decode_cp1252(&item[start + 1..item.len() - 1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opj::strings::TextCode;

    #[test]
    fn an_opj_level_table_keeps_the_colours_of_missing_and_outer_values() {
        let mut note = vec![0u8; SCALE_LEN];
        note[MAX_AT..MAX_AT + 8].copy_from_slice(&2.0f64.to_le_bytes());
        note[MAJOR_AT] = 2;
        note.extend(MISSING_BYTES);
        let mut record = |color: [u8; 4], value: f64| {
            let mut r = [0u8; OPJ_LEVEL_LEN];
            r[..4].copy_from_slice(&color);
            r[LEVEL_VALUE_AT..LEVEL_VALUE_AT + 8].copy_from_slice(&value.to_le_bytes());
            note.extend(r);
        };
        let rgb = |k: u8| [k, k, k, 1];
        for color in [rgb(1), rgb(1), rgb(2), rgb(3)] {
            record(color, 0.0);
        }
        for (k, value) in [(10, 0.0), (11, 1.0), (12, 2.0)] {
            record(rgb(k), value);
        }
        let column = WinColumn {
            dataset: 1,
            designation: 0,
            short_name: String::new(),
            value_type: 0,
            note,
            record: Vec::new(),
            storage: Vec::new(),
            code: TextCode::default(),
        };
        let table = levels(&column).expect("a table").table;
        let gray = |k| Some(Color::rgb(k, k, k));
        assert_eq!((table.missing, table.below, table.above), (gray(2), gray(3), gray(12)));
        assert_eq!(table.values, [0.0, 1.0, 2.0]);
    }
}
