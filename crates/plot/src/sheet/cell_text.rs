//! The text of a worksheet cell with Rich Text (T208), Wrap Text (T753) or Float (T214) on, for the print
//! and the worksheet image. Lines end where [`argos_core::cell_text`] says, as in the grid; this module
//! measures them with the export's fonts and places the runs of label markup.

use super::FAMILY;
use crate::fonts::TextMeasurer;
use crate::markup::{self, Run};
use crate::scene::{Anchor, Item, Stroke, TextItem, line_to, move_to};
use crate::text::{ASCENT, DESCENT};
use argos_core::Color;
use argos_core::cell_text::{whole_lines, wrap};
use argos_core::graph::Font;
use argos_core::sheet_print::{Align, TextFmt};
use std::collections::HashMap;

/// The smallest type of a run in points: `\p5(..)` stays visible, as in the grid.
const SMALLEST_PT: f64 = 8.0 / 3.0;

/// The box of a cell on the page and the text in it (`PrintOp::CellText`).
pub(super) struct Cell<'a> {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub pad: f64,
    pub text: &'a str,
    pub align: Align,
    pub bold: bool,
    pub size: f64,
    pub fmt: &'a TextFmt,
    pub rich: bool,
    pub wrap: bool,
}

/// The height of a line in em units of a font: family, bold, italic.
pub(super) type LineEm<'a> = &'a dyn Fn(&str, bool, bool) -> f64;

/// A run of the text in its own font.
struct Styled {
    run: Run,
    font: Font,
    size: f64,
    /// The height of its lines.
    high: f64,
}

/// A line: its runs (index and text), how far it reaches above and below its baseline, and how far its
/// letters reach above it (a line on the baseline has some space above them).
struct Line {
    parts: Vec<(usize, String)>,
    up: f64,
    down: f64,
    ink: f64,
}

/// The drawn text of a cell, and whether it is larger than its box, so that it must be clipped to it.
pub(super) fn place(cell: &Cell<'_>, m: &dyn TextMeasurer, line_em: LineEm<'_>) -> (Vec<Item>, bool) {
    let runs = styled_runs(cell, line_em);
    let mut advances: HashMap<(usize, char), f64> = HashMap::new();
    let mut advance = |k: usize, c: char| {
        *advances.entry((k, c)).or_insert_with(|| {
            let s: &Styled = &runs[k];
            m.width(c.encode_utf8(&mut [0; 4]), &s.font, s.size)
        })
    };
    let mut text = String::new();
    let mut ranges = Vec::with_capacity(runs.len());
    for s in &runs {
        let start = text.len();
        text.push_str(&s.run.text);
        ranges.push(start..text.len());
    }
    if text.trim().is_empty() {
        return (Vec::new(), false);
    }
    // A little more, so that a text exactly as wide as its cell fits whatever the rounding of the sum.
    let width = cell.w - 2.0 * cell.pad + 0.01;
    let lay_out = |max_lines: usize| {
        let shown = wrap(&text, &ranges, width, max_lines, &mut advance)
            .unwrap_or_else(|| runs.iter().map(|s| s.run.text.clone()).enumerate().collect());
        lines(shown, &runs, cell.align)
    };
    let lowest = runs.iter().map(|s| s.high).fold(f64::INFINITY, f64::min).max(0.75);
    let lines = whole_lines(if cell.wrap { cell.h } else { 0.0 }, lowest, lay_out, |lines| {
        let mut y = 0.0;
        lines
            .iter()
            .map(|l| {
                y += l.up + l.down;
                y
            })
            .collect()
    });

    let high: f64 = lines.iter().map(|l| l.up + l.down).sum();
    // Up to 1 pt too high, as a fraction is in a row of the usual height: it stands out into the blank of the
    // next row, and clipping it would cut its letters.
    let near = high <= cell.h + 1.0;
    let mut outside = !near;
    // Centred in height, on the baseline of an unformatted cell in the same row when it is one line. Text
    // higher than the cell starts at its top edge when it wraps.
    let middle = (cell.h - high) / 2.0;
    let mut y = if cell.wrap { middle.max(0.0) } else { middle } - 0.5;
    if cell.fmt.top {
        // The top of the letters at the top of the cell.
        y = lines.first().map_or(y, |first| first.ink - first.up);
    } else if (near || cell.wrap)
        && let Some(first) = lines.first()
    {
        // Letters begin no higher than the cell does.
        y = y.max(first.ink - first.up);
    }
    y += cell.y;
    let mut items = Vec::new();
    for line in &lines {
        let widths: Vec<f64> = line.parts.iter().map(|(k, t)| t.chars().map(|c| advance(*k, c)).sum()).collect();
        let total: f64 = widths.iter().sum();
        outside |= total > width + 0.1;
        let (anchor, at) = match cell.align {
            Align::Left => (Anchor::Start, cell.x + cell.pad),
            Align::Center => (Anchor::Middle, cell.x + cell.w / 2.0),
            Align::Right => (Anchor::End, cell.x + cell.w - cell.pad),
        };
        let mut x = match cell.align {
            Align::Left => at,
            Align::Center => at - total / 2.0,
            Align::Right => at - total,
        };
        let baseline = y + line.up;
        for ((k, text), w) in line.parts.iter().zip(&widths) {
            let s = &runs[*k];
            let base = baseline - s.run.rise * cell.size;
            let mut rule = |y: f64, thickness: f64| {
                let mut d = String::new();
                move_to(&mut d, x, y);
                line_to(&mut d, x + w, y);
                items.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(s.font.color, thickness)) });
            };
            if cell.fmt.underline || s.run.underline {
                rule(base + s.size * 0.12 + 0.6, (s.size / 16.0).max(0.4));
            }
            if cell.fmt.strikeout || s.run.strikeout {
                let metrics = m.strikeout_metrics(&s.font);
                rule(base + metrics.center * s.size, metrics.thickness * s.size);
            }
            // A line of one run stands by its own anchor, so that it is placed exactly with any font.
            let (anchor, x_text) = if line.parts.len() == 1 { (anchor, at) } else { (Anchor::Start, x) };
            items.push(Item::Text(TextItem {
                x: x_text,
                y: base,
                text: text.clone(),
                family: s.font.family.clone(),
                size: s.size,
                bold: s.font.bold,
                italic: s.font.italic,
                color: s.font.color,
                anchor,
                rotate_ccw: 0.0,
            }));
            x += w;
        }
        y += line.up + line.down;
    }
    (items, outside)
}

fn styled_runs(cell: &Cell<'_>, line_em: LineEm<'_>) -> Vec<Styled> {
    let runs = if cell.rich {
        markup::parse(cell.text)
    } else {
        vec![Run {
            text: cell.text.to_string(),
            bold: false,
            italic: false,
            underline: false,
            strikeout: false,
            color: None,
            family: None,
            scale: 1.0,
            rise: 0.0,
        }]
    };
    runs.into_iter()
        .map(|mut run| {
            // A tab is four blanks wide in the grid; a carriage return is no character of its own.
            if run.text.contains(['\t', '\r']) {
                run.text = run.text.replace('\t', "    ").replace('\r', "");
            }
            let mut font = Font::new(run.family.as_deref().or(cell.fmt.family.as_deref()).unwrap_or(FAMILY), cell.size);
            font.bold = cell.bold || run.bold;
            font.italic = cell.fmt.italic || run.italic;
            font.color = run.color.or(cell.fmt.color).unwrap_or(Color::BLACK);
            let size = (cell.size * run.scale).max(SMALLEST_PT);
            let high = size * line_em(&font.family, font.bold, font.italic);
            Styled { run, font, size, high }
        })
        .collect()
}

/// Splits the laid out runs at their line breaks. Blanks at a line's end, which may run over the edge, are
/// left out; so are those before a line that does not begin at the left.
fn lines(shown: Vec<(usize, String)>, runs: &[Styled], align: Align) -> Vec<Line> {
    let mut lines: Vec<(usize, Vec<(usize, String)>)> = Vec::new();
    for (k, text) in shown {
        for (i, part) in text.split('\n').enumerate() {
            if i > 0 || lines.is_empty() {
                lines.push((k, Vec::new()));
            }
            if !part.is_empty()
                && let Some(last) = lines.last_mut()
            {
                last.1.push((k, part.to_string()));
            }
        }
    }
    lines
        .into_iter()
        .map(|(first, mut parts)| {
            while let Some((_, text)) = parts.last_mut() {
                text.truncate(text.trim_end().len());
                if !text.is_empty() {
                    break;
                }
                parts.pop();
            }
            while align != Align::Left
                && let Some((_, text)) = parts.first_mut()
            {
                text.drain(..text.len() - text.trim_start().len());
                if !text.is_empty() {
                    break;
                }
                parts.remove(0);
            }
            // A run on the baseline takes a whole line's height, a raised or lowered one only its letters'.
            let (mut up, mut down, mut ink) = (0.0_f64, 0.0_f64, 0.0_f64);
            let mut on_baseline = false;
            for (k, _) in &parts {
                let s = &runs[*k];
                ink = ink.max(s.run.rise * s.font.size_pt + ASCENT * s.size);
                if s.run.rise == 0.0 {
                    on_baseline = true;
                    up = up.max((s.high + 0.7 * s.size) / 2.0);
                    down = down.max((s.high - 0.7 * s.size) / 2.0);
                } else {
                    let rise = s.run.rise * s.font.size_pt;
                    up = up.max(rise + ASCENT * s.size);
                    down = down.max(DESCENT * s.size - rise);
                }
            }
            if !on_baseline {
                let s = &runs[first];
                up = up.max((s.high + 0.7 * s.size) / 2.0);
                down = down.max((s.high - 0.7 * s.size) / 2.0);
            }
            Line { parts, up, down, ink }
        })
        .collect()
}
