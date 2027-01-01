//! Linked reports (T439; Origin 2019b's linked HTML/Markdown analysis reports, Argos's own design): a Notes window's
//! text read as a report. Links in it show live values of the project and a figure line embeds a graph; the report
//! is shown resolved in the Notes window's Preview and written as HTML or Markdown with the graphs as pictures.
//!
//! - `%([Book1]Sheet1,B,3)` (Origin's worksheet cell substitution, with an optional format `,.2`) is that cell;
//! - `$(formula)` is the first value of any formula over named sheets, `$(mean([Book1]Sheet1!col(B)))` for one;
//! - a line that is only `![caption](Graph1)` is graph Graph1 as a figure with its caption;
//! - a link that does not work shows `[link error: ...]` in its place.
//!
//! In the HTML and the Preview the text is formatted as [`report_text`] reads it: headings (`#`, `##`, `###`), paragraphs
//! (blank lines separate them), bold (`**`), italic (`*`), bullet and numbered lists and pipe tables. Every text is
//! escaped; the Markdown is the resolved text as typed.
//!
//! **Batch reuse** (T583): a report written against one book can be re-pointed at another: every `[Book]` reference
//! of that book (letter case ignored) is written with the other book's name, so File > Batch Processing writes the
//! report once for each book it makes.

use crate::ids::WindowId;
use crate::project::Project;
use crate::report_text::{self, Block, Span};

/// A piece of a resolved report.
#[derive(Clone, Debug, PartialEq)]
pub enum ReportPart {
    /// Resolved text, lines separated by `\n` (the Markdown export as typed), and its blocks for the
    /// Preview and the HTML export: bold, italic, lists and tables (T439).
    Text { text: String, blocks: Vec<Block> },
    /// A figure line: the graph named (when the project has it) and the caption.
    Figure { name: String, graph: Option<WindowId>, caption: String },
}

/// `![caption](name)` alone on a line.
fn figure(line: &str) -> Option<(String, String)> {
    let rest = line.trim().strip_prefix("![")?;
    let (caption, rest) = rest.split_once("](")?;
    let name = rest.strip_suffix(')')?;
    (!name.is_empty() && !name.contains(['(', ')'])).then(|| (caption.to_string(), name.trim().to_string()))
}

/// The first book a report's links name (`[Book1]` in `%([Book1]Sheet1,B,3)` or `$(mean([Book1]Sheet1!col(B)))`),
/// the one batch reuse re-points by default (T583).
pub fn first_book(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let close = after.find(']')?;
        let name = &after[..close];
        let before = &rest[..open];
        // Only inside a link: the nearest link opener before it is not yet closed.
        let in_link = before.rfind("%(").into_iter().chain(before.rfind("$(")).max().is_some_and(|k| {
            let between = &before[k..];
            between.matches('(').count() > between.matches(')').count()
        });
        if in_link && !name.is_empty() && !name.contains(['[', '(', ')']) {
            return Some(name.to_string());
        }
        rest = &after[close + 1..];
    }
    None
}

/// `text` with every `[from]` book reference (letter case ignored) written `[to]` (T583).
pub fn rebind_book(text: &str, from: &str, to: &str) -> String {
    let pattern = format!("[{from}]").to_lowercase();
    let lower = text.to_lowercase();
    if from.is_empty() || lower.len() != text.len() {
        // A name whose lower case changes the byte length: replace exactly as typed.
        return text.replace(&format!("[{from}]"), &format!("[{to}]"));
    }
    let mut out = String::new();
    let mut i = 0;
    while let Some(k) = lower[i..].find(&pattern) {
        out.push_str(&text[i..i + k]);
        out.push_str(&format!("[{to}]"));
        i += k + pattern.len();
    }
    out.push_str(&text[i..]);
    out
}

/// The end (exclusive, after the `)`) of a link whose `(` is at `open`; parentheses inside quotes do not count.
pub(crate) fn link_end(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0;
    let mut quote = false;
    for (k, &c) in chars.iter().enumerate().skip(open) {
        match c {
            '"' => quote = !quote,
            '(' if !quote => depth += 1,
            ')' if !quote => {
                depth -= 1;
                if depth == 0 {
                    return Some(k + 1);
                }
            }
            _ => {}
        }
    }
    None
}

impl Project {
    /// `line` with its `%(...)` and `$(...)` links replaced by their values.
    pub fn resolve_links(&self, line: &str) -> String {
        let chars: Vec<char> = line.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if matches!(c, '%' | '$')
                && chars.get(i + 1) == Some(&'(')
                && let Some(end) = link_end(&chars, i + 1)
            {
                // `%(...)` is read whole (the formula language knows it); `$(...)` is its inside.
                let value = if c == '%' {
                    self.report_cell(&chars[i..end].iter().collect::<String>())
                } else {
                    self.evaluate_link(&chars[i + 2..end - 1].iter().collect::<String>())
                };
                match value {
                    Ok(v) => out.push_str(&v),
                    Err(e) => out.push_str(&format!("[link error: {e}]")),
                }
                i = end;
                continue;
            }
            out.push(c);
            i += 1;
        }
        out
    }

    /// The value of a report's `%(...)` link: the text of the cell, or its number in the link's format. A number
    /// without a format has the few digits reports always gave it.
    fn report_cell(&self, link: &str) -> Result<String, crate::formula::FormulaError> {
        if let Some((column, row, false)) = self.linked_cell(link)
            && self
                .column(column)
                .is_some_and(|c| c.data.text_cell(row).is_none() && c.data.is_numeric() && row < c.len())
        {
            return self.evaluate_link(link);
        }
        // In quotes the formula language gives the substituted text; else it would read a number from it.
        self.evaluate_link(&format!("\"{link}\""))
    }

    /// `text` as a report: its links resolved and its figure lines split out.
    pub fn report_parts(&self, text: &str) -> Vec<ReportPart> {
        let mut parts = Vec::new();
        // The lines as typed (for the structure) and resolved (for the Markdown export), until a figure.
        let mut typed: Vec<&str> = Vec::new();
        let mut buf: Vec<String> = Vec::new();
        let text_part = |typed: &mut Vec<&str>, buf: &mut Vec<String>| {
            let blocks = report_text::blocks(&typed.join("\n"), &|s| self.resolve_links(s));
            ReportPart::Text { text: buf.join("\n"), blocks }
        };
        for line in text.lines() {
            if let Some((caption, name)) = figure(line) {
                if !buf.is_empty() {
                    parts.push(text_part(&mut typed, &mut buf));
                    typed.clear();
                    buf.clear();
                }
                let graph = self.graphs().find(|g| g.name.eq_ignore_ascii_case(&name)).map(|g| g.id);
                parts.push(ReportPart::Figure { name, graph, caption });
            } else {
                typed.push(line);
                buf.push(self.resolve_links(line));
            }
        }
        if !buf.is_empty() {
            parts.push(text_part(&mut typed, &mut buf));
        }
        parts
    }
}

/// The report as Markdown; `picture(name)` is the file a figure's graph is written to.
pub fn to_markdown(parts: &[ReportPart], picture: &dyn Fn(&str) -> String) -> String {
    let mut out = String::new();
    for p in parts {
        match p {
            ReportPart::Text { text, .. } => out.push_str(text),
            ReportPart::Figure { name, caption, .. } => out.push_str(&format!("![{caption}]({})", picture(name))),
        }
        out.push('\n');
    }
    out
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The report as a web page titled `title`; `picture(name)` as for [`to_markdown`].
pub fn to_html(title: &str, parts: &[ReportPart], picture: &dyn Fn(&str) -> String) -> String {
    let mut body = String::new();
    let mut has_table = false;
    for p in parts {
        match p {
            ReportPart::Text { blocks, .. } => {
                for block in blocks {
                    html_block(block, &mut body, &mut has_table);
                }
            }
            ReportPart::Figure { name, caption, .. } => body.push_str(&format!(
                "<figure><img src=\"{}\" alt=\"{}\"><figcaption>{}</figcaption></figure>\n",
                escape(&picture(name)),
                escape(caption),
                escape(caption)
            )),
        }
    }
    // Table borders only when the report has a table.
    let style = if has_table {
        "<style>\ntable, th, td {\n  border: 1px solid #888;\n  border-collapse: collapse;\n  padding: 2px 6px;\n}\n</style>\n"
    } else {
        ""
    };
    format!(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title>{}</title>\n{style}</head>\n<body>\n{body}</body>\n</html>\n",
        escape(title)
    )
}

/// One block of a report as HTML. Every text is escaped, table cells and list items included.
fn html_block(block: &Block, body: &mut String, has_table: &mut bool) {
    match block {
        Block::Heading(level, text) => body.push_str(&format!("<h{level}>{}</h{level}>\n", html_spans(text))),
        Block::Paragraph(lines) => {
            let lines: Vec<String> = lines.iter().map(|line| html_spans(line)).collect();
            body.push_str(&format!("<p>{}</p>\n", lines.join("<br>\n")));
        }
        Block::List { ordered, start, items } => {
            let tag = if *ordered { "ol" } else { "ul" };
            // The numbers as typed: an `ol` starts at the first item's number.
            let open = if *ordered && *start != 1 { format!("<{tag} start=\"{start}\">") } else { format!("<{tag}>") };
            body.push_str(&format!("{open}\n"));
            for item in items {
                body.push_str(&format!("<li>{}</li>\n", html_spans(item)));
            }
            body.push_str(&format!("</{tag}>\n"));
        }
        Block::Table { head, rows } => {
            *has_table = true;
            let cells = |tag: &str, row: &[Vec<Span>]| -> String {
                row.iter().map(|cell| format!("<{tag}>{}</{tag}>", html_spans(cell))).collect()
            };
            body.push_str(&format!("<table>\n<tr>{}</tr>\n", cells("th", head)));
            for row in rows {
                body.push_str(&format!("<tr>{}</tr>\n", cells("td", row)));
            }
            body.push_str("</table>\n");
        }
    }
}

/// The spans as HTML: `<strong>` for bold, `<em>` for italic, each text escaped.
fn html_spans(spans: &[Span]) -> String {
    let mut out = String::new();
    for span in spans {
        let mut text = escape(&span.text);
        if span.italic {
            text = format!("<em>{text}</em>");
        }
        if span.bold {
            text = format!("<strong>{text}</strong>");
        }
        out.push_str(&text);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_re_pointed_at_another_book() {
        // T583: the first linked book, and every reference to it rewritten (letter case ignored).
        let text = "Mean $(mean([Assay]Data!col(B)))\nFirst %([assay]Data,B,1) of [Assay] and %([Other]Data,B,1)";
        assert_eq!(first_book(text).as_deref(), Some("Assay"));
        assert_eq!(first_book("[not a link] %([Book2]Sheet1,A,1)").as_deref(), Some("Book2"));
        assert_eq!(first_book("no links"), None);
        let moved = rebind_book(text, "Assay", "Book7");
        assert!(moved.contains("[Book7]Data!col(B)") && moved.contains("%([Book7]Data,B,1)"), "{moved}");
        assert!(moved.contains("%([Other]Data,B,1)"), "other books stay: {moved}");
        // The values follow the book each report is pointed at.
        let mut p = Project::new();
        let a = p.add_workbook("");
        let b = p.add_workbook("");
        p.add_column(a, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![1.0, 3.0])).unwrap();
        p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![10.0, 30.0])).unwrap();
        let (na, nb) = (p.workbook(a).unwrap().name.clone(), p.workbook(b).unwrap().name.clone());
        let report = format!("m=$(mean([{na}]Sheet1!col(A)))");
        assert_eq!(p.resolve_links(&report), "m=2");
        assert_eq!(p.resolve_links(&rebind_book(&report, &na, &nb)), "m=20");
    }
    use crate::column::{ColumnData, Designation};
    use crate::template::Template;

    #[test]
    fn links_resolve_and_figures_split_the_report() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0, 60.0])).unwrap();
        let g = p.plot_columns(Template::Line, &[y]).unwrap();
        let (book, graph) = (p.workbook(b).unwrap().name.clone(), p.graph(g).unwrap().name.clone());
        let text = format!(
            "# Run 3\nThe last value is %([{book}]Sheet1,B,3) and the mean $(mean([{book}]Sheet1!col(B))).\n![Figure 1. B against A]({graph})\nBad: $(nope(1))"
        );
        let parts = p.report_parts(&text);
        assert_eq!(parts.len(), 3);
        let ReportPart::Text { text, .. } = &parts[0] else { panic!() };
        assert_eq!(text, "# Run 3\nThe last value is 60 and the mean 30.");
        assert_eq!(
            parts[1],
            ReportPart::Figure { name: graph.clone(), graph: Some(g), caption: "Figure 1. B against A".into() }
        );
        let ReportPart::Text { text: bad, .. } = &parts[2] else { panic!() };
        assert!(bad.starts_with("Bad: [link error:"), "{bad}");
        let md = to_markdown(&parts, &|n| format!("run_{n}.png"));
        assert!(md.contains(&format!("![Figure 1. B against A](run_{graph}.png)")));
        let html = to_html("Run <3>", &parts, &|n| format!("run_{n}.png"));
        assert!(html.contains("<title>Run &lt;3&gt;</title>") && html.contains("<h1>Run 3</h1>"));
        assert!(html.contains("<p>The last value is 60 and the mean 30.</p>"));
        assert!(html.contains(&format!("<img src=\"run_{graph}.png\"")));
        // Text that only looks like a link stays.
        assert_eq!(p.resolve_links("costs $5 (approx.)"), "costs $5 (approx.)");
    }

    #[test]
    fn bold_lists_and_tables_reach_the_html_and_the_text_stays_escaped() {
        // T439: marks are formatted in HTML; the Markdown export keeps the text as typed; a link's value
        // is never read for marks, and a note cannot add a tag.
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let text =
            "**$(1+1)** mA\n- first\n- <b>x</b>\n\n| Name | Value |\n|---|---|\n| **a** & b | $(1+1) *2* |\n| only |";
        let parts = p.report_parts(text);
        let html = to_html("T", &parts, &|n| n.to_string());
        assert!(html.contains("<strong>2</strong> mA"), "{html}");
        assert!(html.contains("<ul>\n<li>first</li>\n<li>&lt;b&gt;x&lt;/b&gt;</li>\n</ul>"), "{html}");
        assert!(html.contains("<th>Name</th>") && html.contains("<th>Value</th>"), "{html}");
        assert!(html.contains("<td><strong>a</strong> &amp; b</td>"), "{html}");
        assert!(html.contains("<td>2 <em>2</em></td>") && html.contains("<td>only</td><td></td>"), "{html}");
        assert!(html.contains("<style>"), "{html}");
        assert!(!html.contains("<b>"), "{html}");
        // Marks in a heading are formatted too, its text escaped.
        let heading = to_html("T", &p.report_parts("## **Run** 3 with *n* < 5"), &|n| n.to_string());
        assert!(heading.contains("<h2><strong>Run</strong> 3 with <em>n</em> &lt; 5</h2>"), "{heading}");
        // A report without a table has no table style.
        assert!(!to_html("T", &p.report_parts("plain"), &|n| n.to_string()).contains("<style>"));
        // The Markdown export is the text as typed, with the values.
        let md = to_markdown(&parts, &|n| n.to_string());
        assert!(md.starts_with("**2** mA\n- first\n"), "{md}");
        assert!(md.contains("| **a** & b | 2 *2* |"), "{md}");
    }

    #[test]
    fn a_numbered_list_keeps_the_number_typed_for_its_first_item() {
        // A year typed as a list number stays as typed in the HTML (`start`); a list from 1 has no attribute.
        let p = Project::new();
        let html = to_html("T", &p.report_parts("2027. Results\n2028. More"), &|n| n.to_string());
        assert!(html.contains("<ol start=\"2027\">\n<li>Results</li>"), "{html}");
        let plain = to_html("T", &p.report_parts("1. a\n2. b"), &|n| n.to_string());
        assert!(plain.contains("<ol>\n<li>a</li>"), "{plain}");
    }

    /// A text cell is its text, and a format of the link counts; a number without one keeps its digits.
    #[test]
    fn a_cell_link_gives_the_cells_text_and_format() {
        use crate::format::NumberFormat;
        let mut p = Project::new();
        let b = p.add_workbook("");
        let texts = ["007", "", "1e3", "Zn 5", "2.50"].map(String::from).to_vec();
        p.add_column(b, 0, Designation::Y, ColumnData::text(texts)).unwrap();
        let v = vec![1.0 / 3.0, 1234.5, f64::NAN, 2.0];
        let n = p.add_column(b, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let day = crate::datetime::parse("2026-12-23", Default::default()).unwrap().value;
        let d = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![day])).unwrap();
        p.column_mut(d).unwrap().format = NumberFormat::Date(Default::default());
        let date = p.column(d).unwrap().shown_text(0);
        assert!(date.contains("2026"), "{date}");
        for (link, want) in [
            ("A,1", "007"),
            ("A,2", ""),
            ("A,3", "1e3"),
            ("A,4", "Zn 5"),
            ("A,5", "2.50"),
            ("A,9", ""),
            ("B,9", ""),
            ("B,1", "0.33333"),
            ("B,2", "1234.5"),
            ("B,3", "--"),
            ("B,2,.3", "1234.500"),
            ("B,4,W", "2.0"),
            ("C,1,W", date.as_str()),
        ] {
            p.column_mut(n).unwrap().format = NumberFormat::Decimal(1);
            assert_eq!(p.resolve_links(&format!("<%([Book1]Sheet1,{link})>")), format!("<{want}>"), "{link}");
        }
        assert!(p.resolve_links("%([Nope]Sheet1,B,2)").starts_with("[link error:"));
    }
}
