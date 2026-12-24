//! Edit markup at character cursors, keeping the raw text outside the selection intact.
use super::palette::TextColor;
use eframe::egui::text::{CCursor, CCursorRange};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Format {
    Normal,
    Bold,
    Italic,
    Underline,
    Strike,
    Superscript,
    Subscript,
    Greek,
    Color(TextColor),
    Family(&'static str),
}

impl Format {
    /// The buttons of Origin's Object Properties dialog, in its order (graphing 7.13).
    pub const DIALOG: [Self; 7] =
        [Self::Normal, Self::Bold, Self::Italic, Self::Underline, Self::Superscript, Self::Subscript, Self::Greek];

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Bold => "Bold selection",
            Self::Italic => "Italic selection",
            Self::Underline => "Underline selection",
            Self::Strike => "Strikethrough selection",
            Self::Superscript => "Superscript",
            Self::Subscript => "Subscript",
            Self::Greek => "Greek",
            Self::Color(_) => "Text color",
            Self::Family(_) => "Text font",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Normal => "N",
            Self::Bold => "B",
            Self::Italic => "I",
            Self::Underline => "U",
            Self::Strike => "S",
            Self::Superscript => "x²",
            Self::Subscript => "x₂",
            Self::Greek => "\u{393}",
            Self::Color(_) => "Color",
            Self::Family(_) => "Font",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Self::Normal => "Normal: remove the outer code of the selection",
            Self::Bold => "Bold (Ctrl+B)",
            Self::Italic => "Italic (Ctrl+I)",
            Self::Underline => "Underline (Ctrl+U)",
            Self::Strike => "Strikethrough",
            Self::Superscript => "Superscript (Ctrl+Shift+=)",
            Self::Subscript => "Subscript (Ctrl+=)",
            Self::Greek => "Greek letters (Ctrl+G)",
            Self::Color(_) => "Color selected text, or insert colored text at the caret",
            Self::Family(_) => "Set the font of selected text, or insert text in that font at the caret",
        }
    }

    fn prefix(self) -> String {
        let prefix = match self {
            Self::Normal => "",
            Self::Bold => r"\b(",
            Self::Italic => r"\i(",
            Self::Underline => r"\u(",
            Self::Strike => r"\s(",
            Self::Superscript => r"\+(",
            Self::Subscript => r"\-(",
            Self::Greek => r"\g(",
            Self::Color(color) => return color.prefix(),
            Self::Family(name) => return format!("\\f:{name}("),
        };
        prefix.to_string()
    }
}

/// The closing parenthesis belonging to the open parenthesis just before `body`.
fn closing(chars: &[char], body: usize) -> Option<usize> {
    let mut depth = 0;
    for (index, ch) in chars.iter().enumerate().skip(body) {
        match ch {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(index),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Recognize formatting prefixes for clearing, without interpreting their contents.
fn prefix_end(chars: &[char], start: usize) -> Option<usize> {
    if chars.get(start) != Some(&'\\') {
        return None;
    }
    let code = *chars.get(start + 1)?;
    let open = match code {
        'b' | 'i' | 'u' | 's' | '+' | '-' | 'g' => start + 2,
        'p' | 'c' => {
            let digits = chars.get(start + 2..)?.iter().take_while(|c| c.is_ascii_digit()).count();
            if !(1..=10).contains(&digits) {
                return None;
            }
            start + 2 + digits
        }
        'f' if chars.get(start + 2) == Some(&':') => {
            (start + 3..chars.len().min(start + 68)).find(|&i| chars[i] == '(')?
        }
        _ => return None,
    };
    (chars.get(open) == Some(&'(')).then_some(open + 1)
}

#[derive(Clone, Copy)]
enum Clear {
    Color,
    Family,
}

fn clear(chars: &[char], depth: usize, kind: Clear) -> String {
    if depth == 24 {
        return chars.iter().collect();
    }
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        if let Some(body) = prefix_end(chars, index)
            && let Some(end) = closing(chars, body)
        {
            let retain = match kind {
                Clear::Color => chars.get(index + 1) != Some(&'c'),
                Clear::Family => chars.get(index + 1) != Some(&'f'),
            };
            if retain {
                out.extend(chars[index..body].iter());
            }
            out.push_str(&clear(&chars[body..end], depth + 1, kind));
            if retain {
                out.push(')');
            }
            index = end + 1;
        } else if chars.get(index) == Some(&'\\')
            && chars.get(index + 1) == Some(&'v')
            && chars.get(index + 2) == Some(&'(')
            && let Some(end) = closing(chars, index + 3)
        {
            // Literal blocks can themselves contain formatting-looking text.
            out.extend(chars[index..=end].iter());
            index = end + 1;
        } else {
            out.push(chars[index]);
            index += 1;
        }
    }
    out
}

/// Escape unmatched parentheses in a selected raw-text fragment. Unclosed markup stays untouched.
pub(super) fn safe_body(chars: &[char]) -> Option<String> {
    let mut opens = Vec::new();
    let mut escape = vec![false; chars.len()];
    for (index, ch) in chars.iter().enumerate() {
        match ch {
            '(' => opens.push(index),
            ')' if opens.pop().is_none() => escape[index] = true,
            _ => {}
        }
    }
    for index in opens {
        if (0..index).any(|i| prefix_end(chars, i) == Some(index + 1))
            || (index >= 2 && chars[index - 2] == '\\' && matches!(chars[index - 1], 'v' | 'x' | '='))
        {
            return None;
        }
        escape[index] = true;
    }
    let mut out = String::new();
    for (index, ch) in chars.iter().enumerate() {
        match (*ch, escape[index]) {
            ('(', true) => out.push_str(r"\x(0028)"),
            (')', true) => out.push_str(r"\x(0029)"),
            _ => out.push(*ch),
        }
    }
    Some(out)
}

/// Puts `new` in place of the selection, or at the caret; the caret goes behind it.
pub(super) fn replace(text: &mut String, cursor: CCursorRange, new: &str) -> CCursorRange {
    let mut chars: Vec<_> = text.chars().collect();
    let selected = cursor.as_sorted_char_range();
    let range = selected.start.min(chars.len())..selected.end.min(chars.len());
    let caret = range.start + new.chars().count();
    chars.splice(range, new.chars());
    *text = chars.into_iter().collect();
    CCursorRange::one(CCursor::new(caret))
}

/// The selected characters are exactly one group: its opening code and its closing parenthesis.
fn group_body(chars: &[char], start: usize, end: usize) -> Option<usize> {
    prefix_end(chars, start).filter(|&body| body < end && closing(chars, body) == Some(end - 1))
}

/// Whether a group can wrap the selection without changing what else the text says. A family switch may
/// intentionally start or end Symbol Greek mapping (graphing 7.6), so a neutral style stands in for it here.
pub(super) fn wraps_cleanly(chars: &[char], start: usize, end: usize) -> bool {
    let Some(body) = safe_body(&chars[start..end]) else { return false };
    let mut candidate: Vec<char> = chars.to_vec();
    candidate.splice(start..end, format!(r"\u({body})").chars());
    let text = |c: &[char]| argos_plot::markup::plain(&c.iter().collect::<String>());
    text(&candidate) == text(chars)
}

/// What Origin reads as the inside of a code on the selected characters (graphing 7.13): the selection must start with
/// a backslash and end with `)`; what is left after the first `(` and before that last `)` is the inside, whether or
/// not the two belong together.
fn inside_code(selected: &[char]) -> Option<&[char]> {
    if selected.first() != Some(&'\\') || selected.last() != Some(&')') {
        return None;
    }
    let open = selected.iter().position(|c| *c == '(')?;
    selected.get(open + 1..selected.len() - 1)
}

/// One button of the text window, as Origin's Object Properties dialog does it (graphing 7.13): a style button
/// wraps the selected characters in its code and selects the new group. A selection that starts with a backslash and
/// the button's code character, ends with `)` and contains `(` is not wrapped: everything through the first `(`
/// becomes the button's own prefix (so `\ib(a)` + I gives `\i(a)`, and an exact prefix changes nothing). Normal
/// keeps only what [`inside_code`] leaves.
/// Color and font replace the colour or font the selection already has.
pub(super) fn apply(text: &mut String, cursor: CCursorRange, format: Format) -> CCursorRange {
    let original = text.clone();
    let mut chars: Vec<char> = text.chars().collect();
    let backwards = cursor.primary.index < cursor.secondary.index;
    let range = cursor.as_sorted_char_range();
    let (mut start, mut end) = (range.start.min(chars.len()), range.end.min(chars.len()));
    if let Format::Family(name) = format
        && (!super::family::valid(name) || !wraps_cleanly(&chars, start, end))
    {
        return cursor;
    }
    let replacement;
    let selected_len;
    let selected_start;
    // A style button rewriting a code changes the rendered text, as N does.
    let mut rewrites = false;
    if format == Format::Normal {
        let Some(body) = inside_code(&chars[start..end]) else {
            return cursor;
        };
        replacement = body.iter().collect::<String>();
        selected_len = replacement.chars().count();
        selected_start = start;
    } else if matches!(format, Format::Color(_) | Format::Family(_)) {
        let (code, kind) = if matches!(format, Format::Family(_)) { ('f', Clear::Family) } else { ('c', Clear::Color) };
        let adjacent = (0..start).rev().find(|&i| {
            chars.get(i + 1) == Some(&code)
                && prefix_end(&chars, i) == Some(start)
                && closing(&chars, start) == Some(end)
        });
        let whole = (chars.get(start + 1) == Some(&code)).then(|| group_body(&chars, start, end)).flatten();
        let body = if let Some(outer) = adjacent {
            let body: Vec<char> = chars[start..end].to_vec();
            start = outer;
            end += 1;
            body
        } else if let Some(body) = whole {
            chars[body..end - 1].to_vec()
        } else {
            let Some(body) = safe_body(&chars[start..end]) else { return cursor };
            body.chars().collect()
        };
        let body = clear(&body, 0, kind);
        replacement = format!("{}{body})", format.prefix());
        selected_len = body.chars().count();
        selected_start = start + format.prefix().chars().count();
    } else {
        let prefix: Vec<char> = format.prefix().chars().collect();
        let selected = &chars[start..end];
        // The first two characters of a prefix are the backslash and the code character.
        let own_code = selected.starts_with(&prefix[..2]).then(|| inside_code(selected)).flatten();
        if let Some(body) = own_code {
            replacement = format!("{}{})", format.prefix(), body.iter().collect::<String>());
            if replacement.chars().eq(selected.iter().copied()) {
                return cursor;
            }
            rewrites = true;
        } else {
            let Some(body) = safe_body(selected) else { return cursor };
            replacement = format!("{}{body})", format.prefix());
        }
        // With a bare caret the insertion point is inside the new group; otherwise the group is selected.
        (selected_start, selected_len) =
            if start == end { (start + prefix.len(), 0) } else { (start, replacement.chars().count()) };
    }
    chars.splice(start..end, replacement.chars());
    let candidate: String = chars.into_iter().collect();
    if !rewrites
        && !matches!(format, Format::Normal | Format::Greek | Format::Family(_))
        && argos_plot::markup::plain(&candidate) != argos_plot::markup::plain(&original)
    {
        return cursor;
    }
    *text = candidate;
    let (first, last) = (selected_start, selected_start + selected_len);
    let (anchor, caret) = if backwards { (last, first) } else { (first, last) };
    CCursorRange { primary: CCursor::new(caret), secondary: CCursor::new(anchor), h_pos: None }
}

/// Legend symbols and row boundaries are outside text-format groups. Name substitutions stay raw.
pub(super) fn apply_legend(text: &mut String, cursor: CCursorRange, format: Format) -> CCursorRange {
    let chars: Vec<char> = text.chars().collect();
    let selected = cursor.as_sorted_char_range();
    let (start, end) = (selected.start.min(chars.len()), selected.end.min(chars.len()));
    if start == end {
        return apply(text, cursor, format);
    }
    let mut protected = vec![false; chars.len()];
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], '\n' | '\r') {
            protected[i] = true;
        }
        if chars[i] == '\\'
            && chars.get(i + 1).is_some_and(|c| matches!(c, 'l' | 'L'))
            && chars.get(i + 2) == Some(&'(')
            && let Some(offset) = chars[i + 3..].iter().position(|c| *c == ')')
        {
            let close = i + 3 + offset;
            let raw: String = chars[i + 3..close].iter().collect();
            let id = raw.split(',').next().unwrap_or_default().trim();
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit() || c == '.') {
                let mut after = close + 1;
                while after < chars.len() && matches!(chars[after], ' ' | '\t') {
                    after += 1;
                }
                protected[i..after].fill(true);
                i = after;
                continue;
            }
        }
        i += 1;
    }
    if !protected[start..end].iter().any(|p| *p) {
        return apply(text, cursor, format);
    }
    let mut ranges = Vec::new();
    let mut i = start;
    while i < end {
        if protected[i] {
            i += 1;
            continue;
        }
        let begin = i;
        while i < end && !protected[i] {
            i += 1;
        }
        ranges.push(begin..i);
    }
    for range in ranges.into_iter().rev() {
        apply(text, CCursorRange::two(CCursor::new(range.start), CCursor::new(range.end)), format);
    }
    let new_len = text.chars().count();
    let end = new_len.saturating_sub(chars.len() - end);
    let start = start.min(new_len);
    let backwards = cursor.primary.index < cursor.secondary.index;
    let (caret, anchor) = if backwards { (start, end) } else { (end, start) };
    CCursorRange { primary: CCursor::new(caret), secondary: CCursor::new(anchor), h_pos: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_rgb_preserves_paired_scripts_and_font_family_groups() {
        let mut text = r"\f:Courier New(P\=(\c4(i),\c2(2))Q)".to_string();
        let plain = argos_plot::markup::plain(&text);
        let end = text.chars().count();
        apply(
            &mut text,
            CCursorRange::two(CCursor::new(0), CCursor::new(end)),
            Format::Color(TextColor::Rgb([13, 99, 201])),
        );
        assert_eq!(argos_plot::markup::plain(&text), plain);
        assert!(text.contains(r"\f:Courier New(P\=(i,2)Q)"), "{text}");
        assert!(argos_plot::markup::parse(&text).iter().all(|r| r.color == Some(argos_core::Color::rgb(13, 99, 201))));
    }

    #[test]
    fn custom_rgb_recolors_styles_and_literals_without_growing_repeated_groups() {
        let mut text = r"\b(\c4(\g(m))) cm\+(-2) \v(\c2(raw))".to_string();
        let plain = argos_plot::markup::plain(&text);
        let end = text.chars().count();
        let cursor = apply(
            &mut text,
            CCursorRange::two(CCursor::new(end), CCursor::new(0)),
            Format::Color(TextColor::Rgb([17, 34, 51])),
        );
        let applied = text.clone();
        let cursor = apply(&mut text, cursor, Format::Color(TextColor::Rgb([17, 34, 51])));
        assert_eq!(text, applied);
        assert_eq!(argos_plot::markup::plain(&text), plain);
        assert!(text.contains(r"\v(\c2(raw))"));
        let runs = argos_plot::markup::parse(&text);
        assert!(runs.iter().all(|r| r.color == Some(argos_core::Color::rgb(17, 34, 51))));
        assert!(runs.iter().any(|r| r.text == "μ" && r.bold));
        assert!(runs.iter().any(|r| r.text == "-2" && r.scale < 1.0));
        apply(&mut text, cursor, Format::Color(TextColor::Blue));
        assert!(argos_plot::markup::parse(&text).iter().all(|r| r.color == Some(argos_core::Color::BLUE)));
    }

    #[test]
    fn recoloring_preserves_nested_styles_and_literal_blocks() {
        let mut text = r"\b(\c4(j)) / \g(m) cm\+(\c16908545(-2)) \v(\c4(raw))".to_string();
        let plain = argos_plot::markup::plain(&text);
        let cursor = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
        apply(&mut text, cursor, Format::Color(TextColor::Red));
        assert_eq!(argos_plot::markup::plain(&text), plain);
        assert!(text.contains(r"\v(\c4(raw))"), "literal syntax stays literal: {text}");
        let runs = argos_plot::markup::parse(&text);
        assert!(runs.iter().all(|run| run.color == Some(argos_core::Color::RED)), "{runs:?}");
        assert!(runs.iter().any(|run| run.text == "j" && run.bold));
        assert!(runs.iter().any(|run| run.text == "-2" && run.scale < 1.0));
    }

    #[test]
    fn recoloring_a_backwards_unicode_selection_is_idempotent_and_preserves_its_body() {
        let mut text = "μA cm-2".to_string();
        let cursor = CCursorRange::two(CCursor::new(7), CCursor::new(5));
        let cursor = apply(&mut text, cursor, Format::Color(TextColor::Blue));
        let blue = text.clone();
        let cursor = apply(&mut text, cursor, Format::Color(TextColor::Blue));
        assert_eq!(text, blue);
        let cursor = apply(&mut text, cursor, Format::Color(TextColor::Red));
        assert_eq!(text, r"μA cm\c2(-2)");
        assert_eq!(text.chars().skip(cursor.as_sorted_char_range().start).take(2).collect::<String>(), "-2");
    }

    #[test]
    fn white_uses_the_published_classic_white_entry_instead_of_olive() {
        let mut text = "White".to_string();
        apply(&mut text, CCursorRange::two(CCursor::new(0), CCursor::new(5)), Format::Color(TextColor::White));
        let runs = argos_plot::markup::parse(&text);
        assert_eq!(runs[0].color, Some(argos_core::Color::WHITE));
        assert_eq!(argos_plot::markup::plain(&text), "White");
    }

    #[test]
    fn selected_parenthesis_formatting_preserves_the_rendered_text() {
        for range in [3..4, 5..6] {
            let mut text = "cm (V)".to_string();
            apply(&mut text, CCursorRange::two(CCursor::new(range.start), CCursor::new(range.end)), Format::Bold);
            assert_eq!(argos_plot::markup::plain(&text), "cm (V)", "{text}");
        }
    }

    /// Run one button on the characters `from..to` (raw positions) and return the text and what is selected.
    fn press(text: &str, from: usize, to: usize, format: Format) -> (String, String) {
        let mut out = text.to_string();
        let cursor = apply(&mut out, CCursorRange::two(CCursor::new(from), CCursor::new(to)), format);
        let range = cursor.as_sorted_char_range();
        let selected = out.chars().skip(range.start).take(range.end - range.start).collect();
        (out, selected)
    }

    /// The cases measured in Origin's Object Properties dialog (graphing 7.13).
    #[test]
    fn buttons_act_as_origins_properties_dialog() {
        use Format::{Bold, Greek, Italic, Normal, Subscript, Superscript, Underline};
        let cases: &[(&str, usize, usize, Format, &str, &str)] = &[
            ("abc def", 0, 3, Bold, r"\b(abc) def", r"\b(abc)"),
            (r"\b(abc) def", 0, 7, Bold, r"\b(abc) def", r"\b(abc)"),
            (r"\b(abc) def", 3, 6, Bold, r"\b(\b(abc)) def", r"\b(abc)"),
            (r"\b(abc) def", 3, 6, Italic, r"\b(\i(abc)) def", r"\i(abc)"),
            (r"\i(\b(abc)) def", 6, 9, Normal, r"\i(\b(abc)) def", "abc"),
            (r"\i(\b(abc)) def", 7, 7, Normal, r"\i(\b(abc)) def", ""),
            (r"\i(\b(abc)) def", 0, 11, Normal, r"\b(abc) def", r"\b(abc)"),
            (r"\b(abc) def", 0, 7, Normal, "abc def", "abc"),
            (r"a\b(bc) def", 0, 11, Normal, r"a\b(bc) def", r"a\b(bc) def"),
            (r"abc \b(def) ghi", 7, 10, Normal, r"abc \b(def) ghi", "def"),
            (r"\c2(abc) def", 0, 8, Normal, "abc def", "abc"),
            (r"\p120(abc) def", 0, 10, Normal, "abc def", "abc"),
            (r"\p120(abc) def", 0, 9, Normal, r"\p120(abc) def", r"\p120(abc"),
            (r"\u(abc) def", 0, 7, Normal, "abc def", "abc"),
            (r"\+(abc) def", 0, 7, Normal, "abc def", "abc"),
            (r"\-(abc) def", 0, 7, Normal, "abc def", "abc"),
            (r"\g(abc) def", 0, 7, Normal, "abc def", "abc"),
            (r"\f:Arial(abc) def", 0, 13, Normal, "abc def", "abc"),
            (r"\+(abc) def", 0, 7, Superscript, r"\+(abc) def", r"\+(abc)"),
            (r"\+(abc) def", 0, 7, Subscript, r"\-(\+(abc)) def", r"\-(\+(abc))"),
            (r"\g(abc) def", 0, 7, Greek, r"\g(abc) def", r"\g(abc)"),
            (r"\b(abc) def", 0, 11, Bold, r"\b(\b(abc) def)", r"\b(\b(abc) def)"),
            ("a(b) c", 0, 6, Bold, r"\b(a(b) c)", r"\b(a(b) c)"),
            ("abc def", 3, 3, Bold, r"abc\b() def", ""),
            // A style button does nothing on anything that starts with its exact prefix and ends with `)`.
            (r"\i(a)\i(b) def", 0, 10, Italic, r"\i(a)\i(b) def", r"\i(a)\i(b)"),
            (r"\b(a) x \b(c)", 0, 13, Bold, r"\b(a) x \b(c)", r"\b(a) x \b(c)"),
            (r"\g(a) \g(b) z", 0, 11, Greek, r"\g(a) \g(b) z", r"\g(a) \g(b)"),
            (r"\+(a)b(c) z", 0, 9, Superscript, r"\+(a)b(c) z", r"\+(a)b(c)"),
            (r"\-(a) \i(b) z", 0, 11, Subscript, r"\-(a) \i(b) z", r"\-(a) \i(b)"),
            (r"\u(a) b) z", 0, 8, Underline, r"\u(a) b) z", r"\u(a) b)"),
            // With its own code character but not its exact prefix, everything through the first `(` becomes the
            // prefix.
            (r"\i (abc) def", 0, 8, Italic, r"\i(abc) def", r"\i(abc)"),
            (r"\ib(abc) def", 0, 8, Italic, r"\i(abc) def", r"\i(abc)"),
            (r"\b (abc) def", 0, 8, Bold, r"\b(abc) def", r"\b(abc)"),
            (r"\u x(abc) def", 0, 9, Underline, r"\u(abc) def", r"\u(abc)"),
            (r"\+x(abc) def", 0, 8, Superscript, r"\+(abc) def", r"\+(abc)"),
            (r"\-9(abc) def", 0, 8, Subscript, r"\-(abc) def", r"\-(abc)"),
            (r"\g (abc) def", 0, 8, Greek, r"\g(abc) def", r"\g(abc)"),
            (r"\ib(a) \b(c) z", 0, 12, Italic, r"\i(a) \b(c) z", r"\i(a) \b(c)"),
            (r"\b\i(abc) def", 0, 9, Bold, r"\b(abc) def", r"\b(abc)"),
            (r"\bold(abc) def", 0, 10, Bold, r"\b(abc) def", r"\b(abc)"),
            (r"\iq(x) \u(y) z", 0, 12, Italic, r"\i(x) \u(y) z", r"\i(x) \u(y)"),
            (r"\b9((a)) z", 0, 8, Bold, r"\b((a)) z", r"\b((a))"),
            (r"\+-x(abc) z", 0, 9, Superscript, r"\+(abc) z", r"\+(abc)"),
            (r"\-x(a) b) z", 0, 9, Subscript, r"\-(a) b) z", r"\-(a) b)"),
            (r"\gq(m)\g(n) z", 0, 11, Greek, r"\g(m)\g(n) z", r"\g(m)\g(n)"),
            (r"\u\b(a)(b) z", 0, 10, Underline, r"\u(a)(b) z", r"\u(a)(b)"),
            (r"\bb(a) b) z", 0, 9, Bold, r"\b(a) b) z", r"\b(a) b)"),
            (r"\b:(a) x(b) z", 0, 11, Bold, r"\b(a) x(b) z", r"\b(a) x(b)"),
            (r"\iz() z", 0, 5, Italic, r"\i() z", r"\i()"),
            (r"q \ix(abc) z", 2, 10, Italic, r"q \i(abc) z", r"\i(abc)"),
            // Without that code character, a `)` at the end and a `(`, the selection is wrapped.
            (r"\bx abc) z", 0, 8, Bold, r"\b(\bx abc\x(0029)) z", r"\b(\bx abc\x(0029))"),
            (r"\B (abc) z", 0, 8, Bold, r"\b(\B (abc)) z", r"\b(\B (abc))"),
            (r"\+(abc) z", 0, 7, Subscript, r"\-(\+(abc)) z", r"\-(\+(abc))"),
            (r"\i\b(abc) z", 0, 9, Bold, r"\b(\i\b(abc)) z", r"\b(\i\b(abc))"),
            (r"\f:Arial(abc) z", 0, 13, Bold, r"\b(\f:Arial(abc)) z", r"\b(\f:Arial(abc))"),
            // N takes off the leading code and the last `)`, whatever they are.
            (r"\i(a)\i(b) def", 0, 10, Normal, r"a)\i(b def", r"a)\i(b"),
            (r"\b(a) \i(c)", 0, 11, Normal, r"a) \i(c", r"a) \i(c"),
            (r"\=(a,b) def", 0, 7, Normal, "a,b def", "a,b"),
            (r"\ab(abc) def", 0, 8, Normal, "abc def", "abc"),
            (r"\x(0041) def", 0, 8, Normal, "0041 def", "0041"),
            (r"\l(1) abc", 0, 5, Normal, "1 abc", "1"),
            (r"\v(abc) def", 0, 7, Normal, "abc def", "abc"),
            (r"\q(abc) def", 0, 7, Normal, "abc def", "abc"),
            (r"\foo(abc) def", 0, 9, Normal, "abc def", "abc"),
            (r"\(abc) def", 0, 6, Normal, "abc def", "abc"),
            (r"\b x(abc) def", 0, 9, Normal, "abc def", "abc"),
            (r"\b\i(abc) def", 0, 9, Normal, "abc def", "abc"),
            (r"\b(abc)) def", 0, 8, Normal, "abc) def", "abc)"),
            (r"\a) b(c)", 0, 8, Normal, "c", "c"),
            (r"\q w(x) y(t) z", 0, 12, Normal, "x) y(t z", "x) y(t"),
            (r"\b() z", 0, 4, Normal, " z", ""),
            (r"\n a) z", 0, 5, Normal, r"\n a) z", r"\n a)"),
            (r"\b(abc def", 0, 10, Normal, r"\b(abc def", r"\b(abc def"),
            ("(abc) def", 0, 5, Normal, "(abc) def", "(abc)"),
            ("f(abc) def", 0, 6, Normal, "f(abc) def", "f(abc)"),
            ("%(1,@WS) def", 0, 8, Normal, "%(1,@WS) def", "%(1,@WS)"),
        ];
        for &(text, from, to, format, expected, selected) in cases {
            assert_eq!(
                press(text, from, to, format),
                (expected.into(), selected.into()),
                "{text} {from}..{to} {format:?}"
            );
        }
    }
}
