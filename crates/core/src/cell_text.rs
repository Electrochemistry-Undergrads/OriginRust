//! How the text of a data cell with a Set Data Style switch on fills its cell: which cells wrap
//! (T753) or float (T214), where lines end, and how far floating text reaches. Free of fonts: the caller
//! says how wide a character is, so the grid (egui, pixels) and the print and image export
//! (`argos_plot`, points) share this code; where the grid has gone further is listed in
//! `docs/spec/gui-look.md`, Set Data Style.

use crate::Worksheet;
use crate::cellformat::{HAlign, ResolvedStyle};
use crate::column::Column;
use std::ops::Range;

/// What stands for the part of a text that does not show.
pub const CUT: &str = "…";

/// Whether a data cell holds a number, a date or a time, which stand at the right by default.
pub fn is_number(column: &Column, row: usize) -> bool {
    column.data.is_numeric() && column.data.text_cell(row).is_none()
}

/// Whether a data cell's text goes on in further lines of its cell (Set Data Style > Wrap Text, T753).
/// Only text does: part of a number in a line of its own would read as another number.
pub fn wraps(style: &ResolvedStyle<'_>, column: &Column, row: usize) -> bool {
    style.wrap && !is_number(column, row)
}

/// Whether a data cell's text may run on over the empty cells to its right (Set Data Style > Float, T214):
/// only left-aligned text does, Wrap Text keeps it in its cell, and text in a colour made for its own
/// cell's background could not be read beside it.
pub fn floats(style: &ResolvedStyle<'_>, column: &Column, row: usize) -> bool {
    let left_aligned = match style.h_align {
        Some(HAlign::Left) => true,
        None => !is_number(column, row),
        _ => false,
    };
    style.float && left_aligned && !wraps(style, column, row) && !(style.fill.is_some() && style.text_color.is_some())
}

/// How far a floating cell's text may run on: the widths of the columns to its `right`, nearest first,
/// whose cell in `row` is empty and holds no graph, picture, sparkline or arrow, up to the first one that
/// is not, that is hidden from the text (`covered`), or that starts beyond `limit`. No
/// further cell is taken once there are `need` pixels or points.
pub fn float_room<'a>(
    sheet: &Worksheet,
    row: usize,
    right: impl Iterator<Item = (usize, &'a Column)>,
    (limit, need): (f64, f64),
    covered: impl Fn(usize, &Column) -> bool,
    width: impl Fn(usize, &Column) -> f64,
) -> f64 {
    let mut room = 0.0;
    for (at, c) in right {
        let empty = c.shown_text(row).is_empty()
            && sheet.cell_graph(c.id, row).is_none()
            && sheet.cell_image(c.id, row).is_none()
            && sheet.cell_sparkline(c.id, row).is_none()
            && sheet.cell_arrow(c.id, row).is_none();
        if room >= limit || room >= need || !empty || covered(at, c) {
            break;
        }
        room += width(at, c);
    }
    room.min(limit.max(0.0))
}

/// Ideographs, kana and Hangul: a line may end before and after them. Full-width digits, Latin letters and
/// signs are not among them: they form words and numbers like their ordinary forms.
fn ideograph(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11FF}' | '\u{2E80}'..='\u{2FFF}' | '\u{3005}'..='\u{3007}' | '\u{3040}'..='\u{9FFF}'
        | '\u{AC00}'..='\u{D7AF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF66}'..='\u{FF9D}' | '\u{FFA0}'..='\u{FFDC}'
        | '\u{20000}'..='\u{3FFFF}')
}

/// Whether a character is as wide as the type is high in the fonts of its script (an ideograph, a
/// full-width form), for a caller whose own font lacks it and so cannot tell its width.
pub fn is_full_width(c: char) -> bool {
    let half = matches!(c, '\u{FF61}'..='\u{FFDC}' | '\u{FFE8}'..='\u{FFEE}');
    !half && (ideograph(c) || matches!(c, '\u{3000}'..='\u{303F}' | '\u{FF01}'..='\u{FFEF}'))
}

/// Whether a line may end between two characters that no blank separates: beside an ideograph and after
/// the closing punctuation of those scripts, but not before closing or after opening punctuation, and not
/// between punctuation and a digit, which may be one number.
fn may_break_between(before: char, after: char) -> bool {
    const OPENING: &str = "（［｛「『【〈《〔〖〘〚([{＄￥￡＃＋－$£€#+-−";
    const CLOSING: &str =
        "、。，．！？：；％）］｝」』】〉》〕〗〙〛ー々ぁぃぅぇぉっゃゅょァィゥェォッャュョヵヶ)]},.!?:;%‰°℃";
    if OPENING.contains(before) || CLOSING.contains(after) {
        return false;
    }
    let digit = after.is_ascii_digit() || ('\u{FF10}'..='\u{FF19}').contains(&after);
    ideograph(before) || ideograph(after) || (!before.is_ascii() && CLOSING.contains(before) && !digit)
}

/// Puts line breaks into `text` where it would run over `width`, in at most `max_lines` lines. The text is
/// made of `runs` (byte ranges in order that cover it), each in its own font; `advance(run, c)` is the width
/// of a character in the font of that run. As Origin documents, a word is never broken. Whatever does not
/// show leaves a "…": a word wider than the cell ends in it, and so does the last line when more text
/// follows. So part of a text ("-5" of "-5 to 5") is never taken for the whole.
///
/// `None` when the text can stay as it is, otherwise what to show: the runs that still have any text, with
/// their lines separated by '\n'.
pub fn wrap(
    text: &str,
    runs: &[Range<usize>],
    width: f64,
    max_lines: usize,
    advance: impl FnMut(usize, char) -> f64,
) -> Option<Vec<(usize, String)>> {
    let edits = edits(text, runs, width, max_lines, advance);
    if edits.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    let mut edits = edits.into_iter().peekable();
    let mut skip_to = 0;
    for (k, run) in runs.iter().enumerate() {
        let mut shown = String::new();
        for (i, c) in text[run.clone()].char_indices() {
            let at = run.start + i;
            while let Some((range, with)) = edits.next_if(|e| e.0.start == at) {
                shown.push_str(with);
                skip_to = range.end;
            }
            if at >= skip_to {
                shown.push(c);
            }
        }
        if !shown.is_empty() {
            out.push((k, shown));
        }
    }
    Some(out)
}

/// Parts of the text and what stands there instead, in order.
fn edits(
    text: &str,
    runs: &[Range<usize>],
    width: f64,
    max_lines: usize,
    mut advance: impl FnMut(usize, char) -> f64,
) -> Vec<(Range<usize>, &'static str)> {
    /// A character of the line so far: where it starts, how far in, and how wide "…" is in its font.
    struct Placed {
        at: usize,
        x: f64,
        mark: f64,
    }
    let over = |x: f64| x > width;
    // The last character of the line that "…" can stand in for.
    let cut_at = |line: &[Placed]| line.iter().rev().find(|p| !over(p.x + p.mark)).unwrap_or(&line[0]).at;
    let mut edits: Vec<(Range<usize>, &'static str)> = Vec::new();
    let len = text.len();
    let mut x = 0.0;
    let mut line: Vec<Placed> = Vec::new();
    // The last place where this line may end (the blank that gives way to the break, or an empty
    // range), how many characters of the line come before what follows it, and how far they reach.
    let mut place: Option<(Range<usize>, usize, f64)> = None;
    // Where the rest of a word that is too wide starts to be left out.
    let mut cut: Option<usize> = None;
    let mut has_ink = false;
    // The character before, unless it is a blank or the line begins.
    let mut before: Option<char> = None;
    let mut lines = 1;
    for (k, run) in runs.iter().enumerate() {
        let mark = advance(k, '…');
        for (i, c) in text[run.clone()].char_indices() {
            let at = run.start + i;
            let blank = matches!(c, ' ' | '\t' | '\u{3000}');
            if cut.is_some() && !blank && c != '\n' {
                continue;
            }
            if let Some(from) = cut.take() {
                edits.push((from..at, CUT));
            }
            if c == '\n' {
                if lines == max_lines {
                    if text[at..].trim().is_empty() {
                        edits.push((at..len, ""));
                    } else {
                        line.push(Placed { at, x, mark });
                        edits.push((cut_at(&line)..len, CUT));
                    }
                    return edits;
                }
                (x, place, has_ink, before) = (0.0, None, false, None);
                line.clear();
                lines += 1;
                continue;
            }
            let wide = advance(k, c);
            if blank {
                // A blank at the end of a line may run over the edge.
                line.push(Placed { at, x, mark });
                x += wide;
                before = None;
                if has_ink {
                    place = Some((at..at + c.len_utf8(), line.len(), x));
                }
                continue;
            }
            if before.is_some_and(|b| may_break_between(b, c)) {
                place = Some((at..at, line.len(), x));
            }
            if over(x + wide)
                && lines < max_lines
                && let Some((range, count, reach)) = place.take()
            {
                edits.push((range, "\n"));
                line.drain(..count);
                line.iter_mut().for_each(|p| p.x -= reach);
                x -= reach;
                lines += 1;
            }
            line.push(Placed { at, x, mark });
            if over(x + wide) {
                if lines == max_lines {
                    edits.push((cut_at(&line)..len, CUT));
                    return edits;
                }
                cut = Some(cut_at(&line));
            }
            x += wide;
            has_ink = true;
            before = Some(c);
        }
    }
    if let Some(from) = cut {
        edits.push((from..len, CUT));
    }
    edits
}

/// A text laid out in as many whole lines as `room` is high, but at least one. `lay_out` makes the layout of
/// at most so many lines, `lowest` is the height of a line in the smallest type of the text (so that a long
/// text is not laid out for nothing), and `bottoms` are the lower edges of a layout's lines, from the top of
/// the text (the lines of rich text differ in height).
pub fn whole_lines<T>(
    room: f64,
    lowest: f64,
    mut lay_out: impl FnMut(usize) -> T,
    bottoms: impl Fn(&T) -> Vec<f64>,
) -> T {
    let most = ((room / lowest + 0.01).floor() as usize).max(1);
    let layout = lay_out(most);
    let edges = bottoms(&layout);
    let fit = edges.iter().filter(|b| **b <= room + 0.1).count().max(1);
    if fit < edges.len() { lay_out(fit) } else { layout }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines of `text` in one font whose characters are all 1 wide.
    fn lines(text: &str, width: f64, max: usize) -> Vec<String> {
        let shown = match wrap(text, std::slice::from_ref(&(0..text.len())), width, max, |_, _| 1.0) {
            Some(runs) => runs.into_iter().map(|r| r.1).collect::<String>(),
            None => text.to_string(),
        };
        shown.split('\n').map(str::to_string).collect()
    }

    #[test]
    fn lines_break_between_words_and_mark_what_does_not_show() {
        assert_eq!(lines("one two three", 7.0, 9), ["one two", "three"]);
        assert_eq!(lines("one two three", 7.0, 1), ["one tw…"]);
        assert_eq!(lines("one two three", 5.0, 2), ["one", "two …"]);
        assert_eq!(lines("an unbreakable word", 6.0, 9), ["an", "unbre…", "word"]);
        assert_eq!(lines("fits", 4.0, 1), ["fits"]);
        assert_eq!(lines("12\nmg", 9.0, 1), ["12…"]);
        assert_eq!(lines("12\n ", 9.0, 1), ["12"]);
        assert_eq!(lines("anything", 0.0, 1), ["…"]);
        for width in 1..8 {
            for max in 1..4 {
                let shown = lines("-5 to 5", f64::from(width), max);
                assert!(
                    shown.join(" ") == "-5 to 5" || shown.iter().any(|l| l.ends_with('…')),
                    "{width} {max}: {shown:?}"
                );
            }
        }
    }

    #[test]
    fn ideographs_break_anywhere_but_not_before_closing_punctuation() {
        assert_eq!(lines("测量温度。关系", 4.0, 9), ["测量温", "度。关系"]);
        assert_eq!(lines("１２３４５", 3.0, 9), ["１２…"]);
        assert!(is_full_width('测') && is_full_width('１') && is_full_width('。'));
        assert!(!is_full_width('a') && !is_full_width('ｱ') && !is_full_width('°'));
    }

    #[test]
    fn runs_keep_their_fonts_and_empty_ones_go() {
        // "ab " in a font 1 wide, "cd" 2 wide, " e" 1 wide.
        let runs = [0..3, 3..5, 5..7];
        let wide = |k: usize, _: char| if k == 1 { 2.0 } else { 1.0 };
        assert_eq!(wrap("ab cd e", &runs, 9.0, 1, wide), None);
        assert_eq!(
            wrap("ab cd e", &runs, 6.0, 9, wide),
            Some(vec![(0, "ab\n".into()), (1, "cd".into()), (2, " e".into())])
        );
        assert_eq!(wrap("ab cd e", &runs, 3.0, 1, wide), Some(vec![(0, "ab…".into())]));
    }

    #[test]
    fn only_whole_lines_are_kept_but_always_one() {
        let kept = |room: f64| whole_lines(room, 5.0, |n| n.min(4), |n| (1..=*n).map(|k| k as f64 * 10.0).collect());
        assert_eq!([kept(1.0), kept(19.0), kept(20.0), kept(35.0), kept(500.0)], [1, 1, 2, 3, 4]);
    }

    #[test]
    fn float_needs_left_aligned_text_that_can_be_read_beside_its_cell() {
        use crate::{Color, ColumnData, ColumnId, Designation};
        let text = Column::new(ColumnId(1), "A", Designation::Y, ColumnData::text(vec!["a".into()]));
        let number = Column::new(ColumnId(2), "B", Designation::Y, ColumnData::numeric(vec![1.0]));
        let on = ResolvedStyle { float: true, ..Default::default() };
        assert!(floats(&on, &text, 0) && !floats(&on, &number, 0));
        assert!(!floats(&ResolvedStyle::default(), &text, 0));
        assert!(floats(&ResolvedStyle { h_align: Some(HAlign::Left), ..on }, &number, 0));
        assert!(!floats(&ResolvedStyle { h_align: Some(HAlign::Right), ..on }, &text, 0));
        assert!(!floats(&ResolvedStyle { wrap: true, ..on }, &text, 0), "Wrap Text wins");
        let filled = ResolvedStyle { fill: Some(Color::RED), ..on };
        assert!(floats(&filled, &text, 0));
        assert!(!floats(&ResolvedStyle { text_color: Some(Color::WHITE), ..filled }, &text, 0));
    }
}
