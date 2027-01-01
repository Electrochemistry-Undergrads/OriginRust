//! The formatting of a linked report's text (T439): bold, italic, bullet and numbered lists, pipe
//! tables and the three heading levels. One level only and no new dependency; the Markdown export
//! keeps the text as typed, so this module feeds the Preview and the HTML export alone.
//!
//! Structure is read from the text as typed, before links are resolved, so a value a link gives
//! (a number that starts a line, a `*` or a `|` in a text cell) is never read as a marker. Each span's
//! text is passed through `resolve` (the report's link resolution) after the marks are found.

/// A run of text with its emphasis.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
}

/// One block of a report's text.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// `#`, `##` or `###` and the spans of its text.
    Heading(u8, Vec<Span>),
    /// Paragraph lines; each line is a list of spans.
    Paragraph(Vec<Vec<Span>>),
    /// Consecutive `- ` or `* ` items (unordered) or `N. ` items (ordered). `start` is the number typed on
    /// the first item (1 when unordered), so a list shows the numbers as typed, as its HTML `start` does.
    List { ordered: bool, start: u64, items: Vec<Vec<Span>> },
    /// A header row, then body rows, each cell a list of spans. Rows have the header's width.
    Table { head: Vec<Vec<Span>>, rows: Vec<Vec<Vec<Span>>> },
}

/// The blocks of `text`. `resolve` gives the text of a span as typed (links resolved).
pub fn blocks(text: &str, resolve: &dyn Fn(&str) -> String) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.trim().is_empty() {
            i += 1;
        } else if let Some((level, rest)) = heading(line) {
            out.push(Block::Heading(level, spans(rest, resolve)));
            i += 1;
        } else if let Some((first, _)) = list_item(line) {
            let ordered = first.is_some();
            let start = first.unwrap_or(1);
            let mut items = Vec::new();
            while i < lines.len() {
                match list_item(lines[i]) {
                    Some((number, content)) if number.is_some() == ordered => items.push(spans(content, resolve)),
                    _ => break,
                }
                i += 1;
            }
            out.push(Block::List { ordered, start, items });
        } else if let Some((head, rows, next)) = table(&lines, i, resolve) {
            out.push(Block::Table { head, rows });
            i = next;
        } else {
            let mut para = Vec::new();
            while i < lines.len()
                && !lines[i].trim().is_empty()
                && heading(lines[i]).is_none()
                && list_item(lines[i]).is_none()
                && !starts_table(&lines, i)
            {
                para.push(spans(lines[i], resolve));
                i += 1;
            }
            out.push(Block::Paragraph(para));
        }
    }
    out
}

/// `# `, `## ` or `### ` at the start of a line, and the text after it.
fn heading(line: &str) -> Option<(u8, &str)> {
    ["### ", "## ", "# "].iter().zip([3u8, 2, 1]).find_map(|(m, level)| line.strip_prefix(m).map(|rest| (level, rest)))
}

/// A list item: its typed number (`None` for `- ` and `* `, which are unordered) and its text. A number too
/// large to read stays text.
fn list_item(line: &str) -> Option<(Option<u64>, &str)> {
    let t = line.trim_start();
    if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
        return Some((None, rest));
    }
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let number = t[..digits].parse::<u64>().ok()?;
    t[digits..].strip_prefix(". ").map(|rest| (Some(number), rest))
}

/// Whether a pipe table starts at line `i`: a line with `|`, then a separator line.
fn starts_table(lines: &[&str], i: usize) -> bool {
    lines[i].contains('|') && lines.get(i + 1).is_some_and(|next| is_separator(next))
}

/// `---`, `:--`, `--:` or `:-:` cells only (at least one `-` in each), with pipes and blanks.
fn is_separator(line: &str) -> bool {
    line.contains('-')
        && line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
        && split_cells(line).iter().all(|cell| cell.contains('-'))
}

/// A table from line `i`: the header, its rows (the lines with a pipe after the separator) and the line
/// after the table.
#[allow(clippy::type_complexity)]
fn table(
    lines: &[&str],
    i: usize,
    resolve: &dyn Fn(&str) -> String,
) -> Option<(Vec<Vec<Span>>, Vec<Vec<Vec<Span>>>, usize)> {
    if !starts_table(lines, i) {
        return None;
    }
    let head_cells = split_cells(lines[i]);
    let width = head_cells.len();
    let head: Vec<Vec<Span>> = head_cells.iter().map(|c| spans(c, resolve)).collect();
    let mut rows = Vec::new();
    let mut next = i + 2;
    while next < lines.len() && !lines[next].trim().is_empty() && lines[next].contains('|') {
        let mut cells: Vec<Vec<Span>> = split_cells(lines[next]).iter().map(|c| spans(c, resolve)).collect();
        // Short rows are filled with empty cells, long ones are cut to the header's width.
        cells.resize(width, Vec::new());
        rows.push(cells);
        next += 1;
    }
    Some((head, rows, next))
}

/// The cells of a pipe row: outer pipes dropped, `\|` a pipe inside a cell.
fn split_cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = if t.ends_with('|') && !t.ends_with("\\|") { &t[..t.len() - 1] } else { t };
    let mut cells = Vec::new();
    let mut cell = String::new();
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if matches!(c, '%' | '$')
            && chars.get(i + 1) == Some(&'(')
            && let Some(end) = crate::report::link_end(&chars, i + 1)
        {
            // A link is copied whole: a `|` inside it (`||` is a formula's or) does not cut the row.
            cell.extend(&chars[i..end]);
            i = end;
            continue;
        }
        match c {
            '\\' if chars.get(i + 1) == Some(&'|') => {
                cell.push('|');
                i += 1;
            }
            '|' => cells.push(std::mem::take(&mut cell).trim().to_string()),
            _ => cell.push(c),
        }
        i += 1;
    }
    cells.push(cell.trim().to_string());
    cells
}

/// One piece of a line before the marks are paired: text (already with `\*` as a star), or a run of
/// one or two stars with whether it can open and close emphasis.
#[derive(Debug)]
enum Token {
    Text(String),
    Mark { stars: usize, open: bool, close: bool, matched: Option<bool> },
}

/// Whether emphasis can begin at `i`: the start of the text, or after a space, an opening bracket or quote or a
/// long dash. A straight quote, a hyphen or a star counts only where it begins a word itself, so `f'*g` and
/// `run-*` do not open.
fn starts_word(chars: &[char], i: usize) -> bool {
    let Some(&before) = i.checked_sub(1).and_then(|p| chars.get(p)) else { return true };
    match before {
        '"' | '\'' | '-' | '*' => starts_word(chars, i - 1),
        _ => before.is_whitespace() || "([{\u{201c}\u{2018}\u{201e}\u{ab}\u{2013}\u{2014}".contains(before),
    }
}

/// Whether emphasis can end before `i`: the end of the text, a space, closing punctuation, a quote or a long dash.
fn ends_word(chars: &[char], i: usize) -> bool {
    chars
        .get(i)
        .is_none_or(|&c| c.is_whitespace() || ".,;:!?)]}\"'\u{201d}\u{2019}\u{bb}\u{2026}\u{2013}\u{2014}".contains(c))
}

/// Whether the `\*` at `i` is a folder separator and a star of a Windows path (`C:\runs\*.csv`), not an escaped
/// star. It is one when its word is a path already (a drive, or a `\` before something else than a star), and
/// after a plain word when the star begins a file pattern (`runs\*.csv`) or is a whole folder (`runs\*\raw`).
fn path_star(chars: &[char], i: usize) -> bool {
    let breaks = |c: &char| c.is_whitespace() || "\"'([{".contains(*c);
    let word = chars[..i].iter().rposition(breaks).map_or(0, |p| p + 1);
    let drive = i == word + 2 && chars[word].is_ascii_alphabetic() && chars[word + 1] == ':';
    let folder = |k: usize| chars[k] == '\\' && chars.get(k + 1).is_some_and(|&c| c != '*');
    let pattern = chars.get(i + 2) == Some(&'.') && chars.get(i + 3).is_some_and(|&c| c.is_alphabetic() || c == '*');
    let whole = i + 2 < chars.len() && folder(i + 2);
    drive || (word..i).any(folder) || (i > word && (pattern || whole))
}

/// Whether the run of `run` stars at `i` can open and can close emphasis. An allow list: an opener stands where a
/// word starts and a closer where one ends, so a star inside a formula (`a*x`, `[m]*[s]`) is neither. A star alone
/// between brackets or quotes, in a file pattern (`*.csv`, `*.*`, `run_*`) or as a whole folder (`data/*/raw`) is
/// neither too.
fn mark_sides(chars: &[char], i: usize, run: usize) -> (bool, bool) {
    let before = i.checked_sub(1).map(|p| chars[p]);
    let end = i + run;
    let after = chars.get(end).copied();
    let quote = |c: Option<char>| matches!(c, Some('"' | '\''));
    let pattern = run == 1
        && (after == Some('.') && chars.get(end + 1).is_some_and(|&e| e.is_alphanumeric() || e == '*')
            || i >= 2 && chars[i - 2..i] == ['*', '.']);
    if pattern || quote(before) && quote(after) {
        return (false, false);
    }
    let folder = after == Some('/') || after == Some('\\') && chars.get(end + 1) != Some(&'*');
    let (starts, ends) = (starts_word(chars, i), ends_word(chars, end));
    // Bold text can begin with a dot (`**.NET**`) and any emphasis with a quote.
    let open = starts && !folder && (!ends || quote(after) || after == Some('.'));
    let close = ends && !starts && !matches!(before, Some('_' | '/'));
    (open, close)
}

/// The spans of one line: `**bold**` and `*italic*`; [`mark_sides`] says where a mark can stand. An unmatched mark
/// stays as typed; `\*` is a star, except in a Windows path ([`path_star`]).
/// Text inside `%(...)` and `$(...)` links is not read for marks.
pub fn spans(line: &str, resolve: &dyn Fn(&str) -> String) -> Vec<Span> {
    let chars: Vec<char> = line.chars().collect();
    let mut tokens: Vec<Token> = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && chars.get(i + 1) == Some(&'*') {
            if path_star(&chars, i) {
                text.push('\\');
            }
            text.push('*');
            i += 2;
        } else if matches!(c, '%' | '$') && chars.get(i + 1) == Some(&'(') {
            // A link is copied whole, marks and all.
            let end = crate::report::link_end(&chars, i + 1).unwrap_or(i + 2);
            text.extend(&chars[i..end]);
            i = end;
        } else if c == '*' {
            // A run of one or two stars is a mark; longer runs stay as typed.
            let run = chars[i..].iter().take_while(|&&s| s == '*').count();
            if run > 2 {
                text.extend(&chars[i..i + run]);
            } else {
                if !text.is_empty() {
                    tokens.push(Token::Text(std::mem::take(&mut text)));
                }
                let (open, close) = mark_sides(&chars, i, run);
                tokens.push(Token::Mark { stars: run, open, close, matched: None });
            }
            i += run;
        } else {
            text.push(c);
            i += 1;
        }
    }
    if !text.is_empty() {
        tokens.push(Token::Text(text));
    }
    pair(&mut tokens);
    // Text pieces with the same emphasis are resolved together, so a link is never cut.
    let mut out: Vec<(String, bool, bool)> = Vec::new();
    let (mut bold, mut italic) = (false, false);
    for token in tokens {
        match token {
            Token::Text(t) => push_piece(&mut out, t, bold, italic),
            // Paired marks alternate: `**` toggles bold, `*` italic.
            Token::Mark { stars, matched: Some(_), .. } => {
                if stars == 2 {
                    bold = !bold;
                } else {
                    italic = !italic;
                }
            }
            Token::Mark { stars, matched: None, .. } => push_piece(&mut out, "*".repeat(stars), bold, italic),
        }
    }
    out.into_iter()
        .filter(|(raw, _, _)| !raw.is_empty())
        .map(|(raw, bold, italic)| Span { text: resolve(&raw), bold, italic })
        .collect()
}

/// Pairs the marks of each kind in order: an opener that can open is paired with the next mark of its kind
/// that can close.
fn pair(tokens: &mut [Token]) {
    for stars in [2, 1] {
        let mut open: Option<usize> = None;
        for k in 0..tokens.len() {
            let Token::Mark { stars: s, open: can_open, close: can_close, .. } = tokens[k] else { continue };
            if s != stars {
                continue;
            }
            if let Some(o) = open
                && can_close
            {
                set_matched(tokens, o, true);
                set_matched(tokens, k, true);
                open = None;
            } else if can_open {
                open = Some(k);
            }
        }
    }
}

fn set_matched(tokens: &mut [Token], k: usize, value: bool) {
    if let Token::Mark { matched, .. } = &mut tokens[k] {
        *matched = Some(value);
    }
}

fn push_piece(out: &mut Vec<(String, bool, bool)>, text: String, bold: bool, italic: bool) {
    match out.last_mut() {
        Some((last, b, it)) if *b == bold && *it == italic => last.push_str(&text),
        _ => out.push((text, bold, italic)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(line: &str) -> Vec<Span> {
        spans(line, &|s| s.to_string())
    }

    /// The spans as `text` with `**` for bold and `_` for italic, so a test reads at a glance.
    fn shown(spans: &[Span]) -> String {
        spans
            .iter()
            .map(|s| {
                let t = if s.italic { format!("_{}_", s.text) } else { s.text.clone() };
                if s.bold { format!("**{t}**") } else { t }
            })
            .collect()
    }

    #[test]
    fn bold_and_italic_sit_inside_a_sentence() {
        assert_eq!(shown(&plain("a **bold** and *italic* word")), "a **bold** and _italic_ word");
        assert_eq!(shown(&plain("**x** and *y*")), "**x** and _y_");
    }

    #[test]
    fn unmatched_marks_stay_as_typed() {
        assert_eq!(shown(&plain("a **b")), "a **b");
        assert_eq!(shown(&plain("a *b")), "a *b");
        assert_eq!(shown(&plain("**x*")), "**x*");
        // A mark followed or preceded by a space is not a mark.
        assert_eq!(shown(&plain("2 * 3 * 4")), "2 * 3 * 4");
        assert_eq!(shown(&plain("-5 mA")), "-5 mA");
    }

    #[test]
    fn an_escaped_star_is_a_star_and_a_long_run_stays() {
        assert_eq!(shown(&plain(r"5 \* 6 and \*x\*")), "5 * 6 and *x*");
        assert_eq!(shown(&plain("***x***")), "***x***");
    }

    #[test]
    fn a_link_is_read_whole_and_its_value_is_not_read_for_marks() {
        let value = |s: &str| s.replace("$(2*3)", "6*7*");
        let got = spans("**$(2*3)** and $(2*3)", &value);
        assert_eq!(shown(&got), "**6*7*** and 6*7*");
        assert_eq!(got[0].text, "6*7*");
        assert!(got[0].bold && !got[1].bold);
    }

    #[test]
    fn blocks_make_lists_numbered_from_one_and_keep_paragraphs() {
        let b = blocks("Intro\n- one\n* two\n\n3. three\n4. four\nAfter", &|s| s.to_string());
        assert_eq!(b.len(), 4, "{b:?}");
        assert!(matches!(&b[0], Block::Paragraph(lines) if lines.len() == 1));
        assert!(matches!(&b[1], Block::List { ordered: false, items, .. } if items.len() == 2));
        assert!(matches!(&b[2], Block::List { ordered: true, start: 3, items } if items.len() == 2));
        assert!(matches!(&b[3], Block::Paragraph(lines) if lines.len() == 1));
    }

    #[test]
    fn typed_numbers_are_kept_and_a_split_list_goes_on() {
        // A year typed as a list number stays that number; a list split by a blank line goes on counting.
        let b = blocks("2027. Results of the run", &|s| s.to_string());
        assert!(matches!(&b[0], Block::List { ordered: true, start: 2027, items } if items.len() == 1), "{b:?}");
        let b = blocks("1. a\n\n2. b", &|s| s.to_string());
        assert!(matches!(&b[0], Block::List { start: 1, .. }), "{b:?}");
        assert!(matches!(&b[1], Block::List { start: 2, .. }), "{b:?}");
        // A number too large to read is text.
        let b = blocks("99999999999999999999999999. x", &|s| s.to_string());
        assert!(matches!(&b[0], Block::Paragraph(_)), "{b:?}");
    }

    #[test]
    fn a_number_from_a_link_is_not_a_list() {
        // The list is read from the text as typed: the value "2. x" of a link stays a paragraph.
        let b = blocks("$(1+1). x", &|_| "2. x".to_string());
        assert!(matches!(&b[0], Block::Paragraph(lines) if lines[0][0].text == "2. x"), "{b:?}");
        // And a value with a star does not make emphasis.
        let b = blocks("$(a)", &|_| "*b*".to_string());
        assert!(
            matches!(&b[0], Block::Paragraph(lines) if lines[0] == vec![Span { text: "*b*".into(), bold: false, italic: false }])
        );
    }

    #[test]
    fn a_table_has_a_header_rows_of_its_width_and_escaped_pipes() {
        let b = blocks("| a | b |\n|:--|--:|\n| 1 |\n| 2 | 3 | 4 |\n| x \\| y | z |\nnext", &|s| s.to_string());
        let Block::Table { head, rows } = &b[0] else { panic!("{b:?}") };
        assert_eq!(head.len(), 2);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].len(), 2, "a short row is filled");
        assert!(rows[0][1].is_empty());
        assert_eq!(rows[1].len(), 2, "a long row is cut");
        assert_eq!(rows[2][0][0].text, "x | y");
        assert!(matches!(&b[1], Block::Paragraph(_)));
    }

    #[test]
    fn a_star_inside_a_word_or_a_formula_is_not_emphasis() {
        // Stars between letters, digits or underscores are part of the text (a formula or a file name).
        assert_eq!(shown(&plain("y = a*x + b*x")), "y = a*x + b*x");
        assert_eq!(shown(&plain("x**2 + y**2")), "x**2 + y**2");
        assert_eq!(shown(&plain("L*W*H")), "L*W*H");
        assert_eq!(shown(&plain("run_*.csv and data_*.csv")), "run_*.csv and data_*.csv");
        // One name can begin with the star: the two stars are no pair.
        for names in ["Read *.csv and run_*.txt", "Read *.csv and data/*.txt", "all *.* or run_*", "*a and run_*"] {
            assert_eq!(shown(&plain(names)), names);
        }
        // Emphasis still works next to punctuation and at a line end.
        assert_eq!(shown(&plain("(*x*) and **y**.")), "(_x_) and **y**.");
    }

    #[test]
    fn a_star_in_a_formula_or_a_file_name_stays_as_typed() {
        for text in [
            "data/*/raw and logs/*/raw",
            "*/raw and logs/*",
            "[m]*[s] and [kg]*[m]",
            "speed = d[m]*(1/t) + v[0]*(2)",
            "|x|*|y| + |z|*|w|",
            "f'*g and h'*k, f'*",
            "a*x + b*x",
            "x**2 + y**2",
            "run_*.csv data_*.csv",
            "run-*_a and run-*",
            "*a and *.*",
            "p < 0.05 (*), p < 0.01 (*)",
            r#"the signs "*" and "*""#,
            "***both***",
        ] {
            assert_eq!(shown(&plain(text)), text);
        }
    }

    #[test]
    fn emphasis_stands_at_the_edges_of_words() {
        for (text, want) in [
            ("**bold**, *it*.", "**bold**, _it_."),
            ("(*x*) [*y*] \"*z*\"", "(_x_) [_y_] \"_z_\""),
            ("*\"quoted\"* and **\"*both*\"**", "_\"quoted\"_ and **\"****_both_****\"**"),
            ("**Note**\u{2014}*see* **.NET**", "**Note**\u{2014}_see_ **.NET**"),
            ("*see data/*.csv or data/* first*", "_see data/*.csv or data/* first_"),
        ] {
            assert_eq!(shown(&plain(text)), want);
        }
    }

    #[test]
    fn a_windows_path_keeps_its_backslash_before_a_star() {
        for path in [r"C:\runs\*.csv", r"C:\*\*.csv", r"(D:\runs\*)", r"runs\*.csv", r"runs\*\raw", r"\\server\runs\*"]
        {
            assert_eq!(shown(&plain(path)), path);
        }
        for (escaped, want) in [(r"\*.csv", "*.csv"), (r"a\*\*2", "a**2"), (r"2\*.5", "2*.5"), (r"B\*", "B*")] {
            assert_eq!(shown(&plain(escaped)), want);
        }
    }

    #[test]
    fn a_heading_is_read_for_marks() {
        let b = blocks("## **Run** 3 with *n* = $(n)\n# 5 \\* 6", &|s| s.replace("$(n)", "*5*"));
        let Block::Heading(2, text) = &b[0] else { panic!("{b:?}") };
        assert_eq!(shown(text), "**Run** 3 with _n_ = *5*");
        let Block::Heading(1, text) = &b[1] else { panic!("{b:?}") };
        assert_eq!(shown(text), "5 * 6");
    }

    #[test]
    fn a_pipe_inside_a_link_does_not_cut_a_table_cell() {
        let b = blocks("| ok | $(1>2||3>2) |\n|---|---|\n| a | b |", &|s| s.to_string());
        let Block::Table { head, rows } = &b[0] else { panic!("{b:?}") };
        assert_eq!(head.len(), 2, "{head:?}");
        assert_eq!(head[1][0].text, "$(1>2||3>2)");
        assert_eq!(rows[0].len(), 2);
    }

    #[test]
    fn a_lone_pipe_line_stays_a_paragraph() {
        let b = blocks("a | b\nc", &|s| s.to_string());
        assert_eq!(b.len(), 1);
        assert!(matches!(&b[0], Block::Paragraph(lines) if lines.len() == 2));
    }
}
