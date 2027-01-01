//! The text of a legend: Origin's notation with `\l(n)` for the symbol of plot n and `%(n)` for
//! its name, and the ids those numbers refer to.

use crate::data::PlotData;
use argos_core::Project;
use argos_core::color::Color;
use argos_core::graph::{Dash, Graph, Layer, LineStyle};

/// Substitutes plot names and metadata in plain text, as used by batch graph names.
/// Numbered references count the graph's plots from one. `layer.plot` selects a specific layer.
pub fn substitute_plot_names(project: &Project, graph: &Graph, text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    let index = |number: &str| number.trim().parse::<usize>().ok()?.checked_sub(1);
    while let Some((literal, after_open)) = rest.split_once("%(") {
        let Some(close) = closing_parenthesis(after_open) else { break };
        let (body, after_close) = (&after_open[..close], &after_open[close + 1..]);
        result.push_str(literal);
        let (id, option) = body.split_once(',').unwrap_or((body, ""));
        if option.trim().starts_with("@(") && !crate::axis_title_format::supported(option) {
            result.push_str("%(");
            result.push_str(&after_open[..close + 1]);
            rest = after_close;
            continue;
        }
        let plot = if let Some((layer, plot)) = id.split_once('.') {
            index(layer).and_then(|n| graph.layers.get(n)).and_then(|l| l.plots.get(index(plot)?))
        } else {
            index(id).and_then(|n| graph.layers.iter().flat_map(|l| &l.plots).nth(n))
        };
        if let Some(plot) = plot {
            result.push_str(&crate::layout::legend_name(project, plot, option));
        } else {
            result.push_str("%(");
            result.push_str(body);
            result.push(')');
        }
        rest = after_close;
    }
    result.push_str(rest);
    result
}

/// One piece of a legend line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Part<'a> {
    /// Literal text (with the label markup).
    Text(&'a str),
    /// `\ww(text)`: a wrapped caption whose contents are kept literal.
    Wrap(&'a str),
    /// `\l(id, options)`: the line and symbol sample of a plot, with optional arguments.
    Symbol(&'a str, &'a str),
    /// `\l(O options)`: a sample that stands for no plot and has the look its options name (T744).
    Line(&'a str),
    /// `%(id)` or `%(id, option)`: the name of a plot, or what the option names (`@LL` the long
    /// name, ...; T339). The option is empty without a comma.
    Name(&'a str, &'a str),
}

/// Whether `text` refers to a plot with `\l(n)` or `%(n)` on any line: a free text label with such a
/// reference is drawn with the legend's line layout (T178).
pub(crate) fn has_plot_refs(text: &str) -> bool {
    lines(text).iter().any(|l| parse_line(l).iter().any(|p| matches!(p, Part::Symbol(..) | Part::Name(..))))
}

/// The plot ids that a legend line refers to with `\l(n)` and `%(n)`, in order and without their options.
pub fn legend_plot_refs(line: &str) -> Vec<&str> {
    legend_refs(line).into_iter().map(|(id, _)| id).collect()
}

/// The plot ids of [`legend_plot_refs`], each with the options after its comma.
pub fn legend_refs(line: &str) -> Vec<(&str, &str)> {
    let reference = |part| match part {
        Part::Symbol(id, options) | Part::Name(id, options) => Some((id, options)),
        Part::Text(_) | Part::Wrap(_) | Part::Line(_) => None,
    };
    parse_line(line).into_iter().filter_map(reference).collect()
}

/// The plots that the lines of a legend can name, as Update Legend asks for them.
pub struct LegendPlots<'a> {
    /// The legend's own layer.
    owner: usize,
    /// The ids of the plots that the legend lists by itself.
    listed: Vec<String>,
    /// The drawn plots of every layer with the full number of each, `2.1`.
    plots: Vec<(String, PlotData<'a>)>,
}

impl<'a> LegendPlots<'a> {
    /// `None` when graph `graph` or its layer `owner` does not exist.
    pub fn new(project: &'a Project, graph: argos_core::WindowId, owner: usize) -> Option<LegendPlots<'a>> {
        let g = project.graph(graph)?;
        let stock = g.layers.get(owner)?.legend.stock_multi_y;
        let mut plots = Vec::new();
        let mut slots = Vec::new();
        for (j, layer) in g.layers.iter().enumerate() {
            // The plots of the Graph Slicer's rows: a plot without any of them is in neither list (T444).
            let data = crate::data::collect_layer(project, g, j).plots;
            let of_layer = plot_slots(layer, &data, stock);
            plots.extend(of_layer.iter().map(|slot| format!("{}.{}", j + 1, slot + 1)).zip(data));
            slots.push(of_layer);
        }
        let listed = g.legend_ids_by_slot(owner, |j| slots[j].clone());
        Some(LegendPlots { owner, listed, plots })
    }

    /// The full number of the plot that `\l(id, options)` or `%(id, options)` stands for, whichever way `id` names it:
    /// `1`, or `1.1` in the legend of the first layer. `None` when the plot is gone, or when `m1` names a category that
    /// it does not have (any more).
    pub fn full_id(&self, id: &str, options: &str) -> Option<String> {
        let listed = resolve(&self.listed, id).map(|k| self.listed[k].clone());
        let full = match listed {
            Some(id) if !id.contains('.') => format!("{}.{id}", self.owner + 1),
            Some(id) => id,
            None => id.to_string(),
        };
        let (_, plot) = self.plots.iter().find(|(n, _)| *n == full)?;
        (!lost_category(plot, options)).then_some(full)
    }
}

/// The first line of a legend text as it is written, up to its line end or its `%(CRLF)`, `%(CR)` or
/// `%(LF)`, and the text after that end.
fn split_first_line(text: &str) -> (&str, &str) {
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        let closed = |open: &str| {
            let body = rest.strip_prefix(open)?;
            Some(closing_parenthesis(body).map_or(rest.len(), |end| open.len() + end + 1))
        };
        if let Some(after) = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix(['\r', '\n'])) {
            return (&text[..at], after);
        }
        if let Some((_, after)) = keyword_token(rest).filter(|(value, _)| *value != "\t") {
            return (&text[..at], after);
        }
        at += literal_block_len(rest).or_else(|| closed("\\ww(")).or_else(|| closed("%(")).unwrap_or(c.len_utf8());
    }
    (text, "")
}

/// Takes a title out of a legend text whose first line can be one: that line and the text below it. Such
/// a line has text, refers to no plot and shows no sample line of its own (T751). An empty first line is
/// an empty title: it is the place of one.
pub fn legend_split_title(text: &str) -> Option<(&str, &str)> {
    let (line, below) = split_first_line(text);
    let entry = parse_line(line).iter().any(|p| !matches!(p, Part::Text(_) | Part::Wrap(_)));
    if line.trim().is_empty() {
        return (!below.is_empty()).then_some(("", below));
    }
    (separation_percent(line).is_none() && !entry).then_some((line, below))
}

/// Takes the samples of a line out of the escapes around them, `\\b(\\l(1) %(1))` becomes `\\l(1)\\b( %(1))`: a format is
/// for the text only.
pub(crate) fn hoist_symbols(line: &str) -> String {
    let symbol = |s: &str| s.starts_with("\\l(") || s.starts_with("\\L(");
    let mut out = String::with_capacity(line.len());
    // the open brackets: the escape that opened one, or nothing for a bracket of the text
    let mut open: Vec<Option<&str>> = Vec::new();
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        if let Some(len) = literal_block_len(rest) {
            out.push_str(&rest[..len]);
            i += len;
        } else if symbol(rest)
            && let Some(end) = rest.find(')')
        {
            if open.iter().all(Option::is_some) {
                for escape in open.iter().rev().flatten() {
                    // an escape without text in front of the sample is not needed
                    match out.strip_suffix(escape) {
                        Some(front) => out.truncate(front.len()),
                        None => out.push(')'),
                    }
                }
                out.push_str(&rest[..=end]);
                out.extend(open.iter().flatten().copied());
            } else {
                out.push_str(&rest[..=end]);
            }
            i += end + 1;
        } else if rest.starts_with('\\')
            && let Some(at) = rest.find('(').filter(|&at| at > 1 && !rest[1..at].contains(['\\', ')', '%']))
        {
            open.push(Some(&rest[..=at]));
            out.push_str(&rest[..=at]);
            i += at + 1;
        } else {
            let c = rest.chars().next().unwrap_or(' ');
            match c {
                '(' => open.push(None),
                ')' => {
                    open.pop();
                }
                _ => {}
            }
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// Splits one legend line into its pieces. An escape that is not closed, or that holds anything
/// but a plot id, stays literal text.
pub(crate) fn parse_line(line: &str) -> Vec<Part<'_>> {
    let mut out = Vec::new();
    let mut text_from = 0;
    let mut i = 0;
    let mut parens = 0usize;
    let bytes = line.as_bytes();
    while i < bytes.len() {
        let rest = &line[i..];
        if let Some(skip) = literal_block_len(rest) {
            i += skip;
            continue;
        }
        if parens == 0
            && let Some(body) = rest.strip_prefix("\\ww(")
        {
            let Some(close) = closing_parenthesis(body) else { break };
            if text_from < i {
                out.push(Part::Text(&line[text_from..i]));
            }
            out.push(Part::Wrap(&body[..close]));
            i += 5 + close;
            text_from = i;
            continue;
        }
        let (kind, skip) = if rest.starts_with("\\l(") || rest.starts_with("\\L(") {
            (0, 3)
        } else if rest.starts_with("%(") {
            (1, 2)
        } else {
            match bytes[i] {
                b'(' => parens += 1,
                b')' => parens = parens.saturating_sub(1),
                _ => {}
            }
            i += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        };
        let close = if kind == 1 { closing_parenthesis(&rest[skip..]) } else { rest[skip..].find(')') };
        let Some(close) = close else {
            if kind == 1 {
                break;
            }
            i += skip;
            continue;
        };
        let inner = &rest[skip..skip + close];
        if kind == 0
            && let Some(options) = inner.trim_start().strip_prefix(['O', 'o']).filter(|o| o.starts_with(' '))
        {
            if text_from < i {
                out.push(Part::Text(&line[text_from..i]));
            }
            out.push(Part::Line(options));
            i += skip + close + 1;
            text_from = i;
            continue;
        }
        let (id, option) = inner.split_once(',').unwrap_or((inner, ""));
        let (id, option) = (id.trim(), option.trim());
        if id.is_empty()
            || !id.chars().all(|c| c.is_ascii_digit() || c == '.')
            || (kind == 1 && option.starts_with("@(") && !crate::axis_title_format::supported(option))
        {
            // A rejected outer name cannot expose nested references to the scanner.
            i += if kind == 1 { skip + close + 1 } else { skip };
            continue;
        }
        if text_from < i {
            out.push(Part::Text(&line[text_from..i]));
        }
        out.push(if kind == 0 { Part::Symbol(id, option) } else { Part::Name(id, option) });
        i += skip + close + 1;
        text_from = i;
    }
    if text_from < line.len() {
        out.push(Part::Text(&line[text_from..]));
    }
    out
}

/// The number of the first argument `m3`.
fn category_number(options: &str) -> Option<usize> {
    options.split(',').next()?.trim().strip_prefix(['m', 'M'])?.parse().ok()
}

/// The half of a split violin that a symbol or a name with the first argument `m1` or `m2` stands for: 0 or 1
/// (T805).
pub(crate) fn split_half(entry: &PlotData, options: &str) -> Option<usize> {
    entry.violin.as_ref()?.split.as_ref()?;
    category_number(options)?.checked_sub(1).filter(|half| *half < 2)
}

/// Whether the first argument is `m1` (or another number) and the plot has neither halves nor a colour list that it
/// could stand for: a violin that is no longer split.
pub(crate) fn lost_category(entry: &PlotData, options: &str) -> bool {
    category_number(options).is_some() && split_half(entry, options).is_none() && entry.plot.decor.colors.is_none()
}

/// The point that a symbol or a name with the first argument `m3` stands for: the first one with colour 3 of the
/// colour list of the plot, as Origin's legend of a plot coloured by categories writes it.
pub(crate) fn category_row(project: &Project, entry: &PlotData, options: &str) -> Option<usize> {
    let number = category_number(options)?;
    let colors = entry.plot.decor.colors.as_ref()?;
    colors.row_of(number.checked_sub(1)?, entry.y.len(), colors.by.and_then(|id| project.column(id)))
}

/// The name of that category: the text of the column that gives the colours, or the level of the half of a split
/// violin.
pub(crate) fn category_name(project: &Project, entry: &PlotData, options: &str) -> Option<String> {
    if let Some(half) = split_half(entry, options) {
        return Some(entry.violin.as_ref()?.split.as_ref()?[half].level.clone());
    }
    let row = category_row(project, entry, options)?;
    Some(project.column(entry.plot.decor.colors.as_ref()?.by?)?.cell_text(row))
}

/// The plots of the other layers and of the own layer under their full numbers, `\\l(2.1)`, for a text that names plots
/// in that way. A plain number still counts the first `own` entries.
pub(crate) fn add_layers<'a, 'b>(
    text: Option<&str>,
    entries: &mut Vec<&'b PlotData<'a>>,
    ids: &mut Vec<String>,
    all: &'b [crate::data::LayerData<'a>],
) {
    let full = |line: &str| {
        parse_line(line).iter().any(|p| matches!(p, Part::Symbol(id, _) | Part::Name(id, _) if id.contains('.')))
    };
    if !text.is_some_and(|t| t.contains('(') && lines(t).iter().any(|l| full(l))) {
        return;
    }
    for (k, layer) in all.iter().enumerate() {
        for (i, plot) in layer.plots.iter().enumerate() {
            let id = format!("{}.{}", k + 1, i + 1);
            if !ids.contains(&id) {
                ids.push(id);
                entries.push(plot);
            }
        }
    }
}

/// Whether a sample is an error bar (`\l(1,err)`, T316): one of the options is `err`, in any letter case.
pub(crate) fn error_sample(options: &str) -> bool {
    options.split(',').any(|option| option.trim().eq_ignore_ascii_case("err"))
}

/// The optional one-based source row in the first argument after the plot.
pub(crate) fn symbol_row(options: &str) -> Option<usize> {
    options.split(',').next()?.trim().parse::<usize>().ok()?.checked_sub(1)
}

/// A custom marker size in a plot's sample. The size limits approximate the Origin 2016
/// measurements in graphing 6.4. Other sample arguments can precede or follow the size.
pub(crate) fn symbol_size(options: &str, font_pt: f64) -> Option<f64> {
    if !font_pt.is_finite() || font_pt <= 0.0 {
        return None;
    }
    sample_values(options, "s").find_map(|value| {
        if let Some(relative) = value.strip_prefix(['p', 'P']) {
            let percent = relative.trim().parse::<u32>().ok()?;
            (1..=1000).contains(&percent).then(|| 0.87 * font_pt * (f64::from(percent.max(18)) / 100.0))
        } else {
            let points = value.parse::<u32>().ok()?;
            (points > 0).then(|| f64::from(points).min(0.8 * font_pt))
        }
    })
}

fn sample_values<'a>(options: &'a str, name: &'a str) -> impl Iterator<Item = &'a str> {
    options.split(',').filter_map(move |option| {
        let (key, value) = option.split_once(':')?;
        key.trim().eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

fn sample_dimension(value: &str) -> Option<f64> {
    let value = value.trim().parse::<f64>().ok()?;
    (value > 0.0 && value <= 1000.0).then_some(value)
}

/// A line sample's absolute width in points or a percentage of the plotted line's width.
pub(crate) fn line_width(options: &str, original: f64) -> Option<f64> {
    sample_values(options, "linewidth").find_map(|value| {
        let width = if let Some(percent) = value.strip_prefix(['p', 'P']) {
            original * (sample_dimension(percent)? / 100.0)
        } else {
            sample_dimension(value)?
        };
        (width.is_finite() && width > 0.0).then_some(width)
    })
}

/// The line of a sample that stands for no plot: `LineStyle`, `LineColor` (`#RRGGBB` or a number of the text
/// colours) and `LineWidth`.
pub(crate) fn free_line(options: &str) -> LineStyle {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let dash = sample_values(options, "linestyle").find_map(|v| {
        let index = v.parse::<usize>().ok();
        Dash::ALL
            .iter()
            .enumerate()
            .find(|(i, d)| index == Some(*i) || plain(&format!("{d:?}")) == plain(v))
            .map(|(_, d)| *d)
    });
    let color = sample_values(options, "linecolor").find_map(|v| match v.parse::<u32>() {
        Ok(n) => Some(crate::markup::text_palette_color(n)),
        Err(_) => v.parse().ok(),
    });
    LineStyle {
        dash: dash.unwrap_or_default(),
        ..LineStyle::solid(color.unwrap_or(Color::BLACK), line_width(options, 0.5).unwrap_or(0.5))
    }
}

/// The fraction of the standard sample length to draw.
pub(crate) fn line_length_scale(options: &str) -> Option<f64> {
    sample_values(options, "length").find_map(|value| Some(sample_dimension(value.strip_prefix(['p', 'P'])?)? / 100.0))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LineSampleStyle {
    #[default]
    Standard,
    MarkerOnly,
    LineOnly,
    EndMarkers,
}

/// The optional selection of line and marker components for a Line+Symbol sample.
pub(crate) fn line_sample_style(options: &str) -> LineSampleStyle {
    sample_values(options, "style")
        .find_map(|value| {
            if value.eq_ignore_ascii_case("s") {
                Some(LineSampleStyle::MarkerOnly)
            } else if value.eq_ignore_ascii_case("l") {
                Some(LineSampleStyle::LineOnly)
            } else if value.eq_ignore_ascii_case("sls") {
                Some(LineSampleStyle::EndMarkers)
            } else {
                None
            }
        })
        .unwrap_or_default()
}

/// Leaves a protected block whole so the markup renderer can draw its literal contents.
fn literal_block_len(rest: &str) -> Option<usize> {
    let body = rest.strip_prefix("\\h(").or_else(|| rest.strip_prefix("\\v("))?;
    Some(closing_parenthesis(body).map_or(rest.len(), |i| i + 4))
}

fn closing_parenthesis(body: &str) -> Option<usize> {
    let mut depth = 1;
    for (i, byte) in body.bytes().enumerate() {
        if byte == b'(' {
            depth += 1;
        } else if byte == b')' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// Wraps a literal caption at whitespace and returns its lines and maximum measured width.
/// A word wider than the available space is kept whole.
pub(crate) fn wrap_literal(text: &str, available: f64, measure: impl Fn(&str) -> f64) -> (Vec<String>, f64) {
    let text = text.trim();
    let mut lines = Vec::new();
    let mut widest: f64 = 0.0;
    let (mut line_start, mut word_start, mut last_word_end) = (0, 0, 0);
    let mut current_width = 0.0;
    for part in text.split_inclusive(char::is_whitespace) {
        let word_end = word_start + part.trim_end().len();
        if word_end > word_start {
            let width = measure(&text[line_start..word_end]);
            if width > available && word_start > line_start {
                lines.push(text[line_start..last_word_end].to_string());
                widest = widest.max(current_width);
                line_start = word_start;
                current_width = measure(&text[line_start..word_end]);
            } else {
                current_width = width;
            }
            last_word_end = word_end;
        }
        word_start += part.len();
    }
    if !text.is_empty() {
        lines.push(text[line_start..].to_string());
        widest = widest.max(current_width);
    }
    (lines, widest)
}

/// The lines of a legend text. Authored line-break and tab tokens are expanded before resolving
/// plot references. CR LF, LF and CR end a line, and a final empty line is dropped.
pub(crate) fn lines(text: &str) -> Vec<String> {
    let expanded;
    let text = if text.contains("%(") {
        expanded = expand_keywords(text);
        expanded.as_str()
    } else {
        text
    };
    let normal = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out: Vec<String> = normal.split('\n').map(str::to_string).collect();
    if out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

fn expand_keywords(text: &str) -> String {
    let mut expanded = String::with_capacity(text.len());
    for mut line in text.split_inclusive(['\r', '\n']) {
        while let Some(start) = line.find(['%', '\\']) {
            expanded.push_str(&line[..start]);
            line = &line[start..];
            let protected = literal_block_len(line).or_else(|| {
                let body = line.strip_prefix("\\ww(")?;
                Some(closing_parenthesis(body).map_or(line.len(), |end| end + 5))
            });
            if let Some(len) = protected {
                expanded.push_str(&line[..len]);
                line = &line[len..];
            } else if let Some((value, rest)) = keyword_token(line) {
                expanded.push_str(value);
                line = rest;
            } else if let Some(body) = line.strip_prefix("%(") {
                // Keywords inside an unsupported compound must remain authored text.
                let len = closing_parenthesis(body).map_or(line.len(), |end| end + 3);
                expanded.push_str(&line[..len]);
                line = &line[len..];
            } else {
                // Both starting characters are one byte.
                expanded.push_str(&line[..1]);
                line = &line[1..];
            }
        }
        expanded.push_str(line);
    }
    expanded
}

fn keyword_token(text: &str) -> Option<(&'static str, &str)> {
    let (keyword, rest) = text.strip_prefix("%(")?.split_once(')')?;
    let keyword = keyword.trim();
    let value = if keyword.eq_ignore_ascii_case("CRLF") {
        "\r\n"
    } else if keyword.eq_ignore_ascii_case("CR") {
        "\r"
    } else if keyword.eq_ignore_ascii_case("LF") {
        "\n"
    } else if keyword.eq_ignore_ascii_case("TAB") {
        "\t"
    } else {
        return None;
    };
    Some((value, rest))
}

/// The next strictly greater tab stop, measured from the start of the legend row.
pub(crate) fn tab_advance(offset: f64, step: f64) -> f64 {
    if step.is_finite() && step > 0.0 { ((offset / step).floor() + 1.0) * step - offset } else { 0.0 }
}

/// A standalone `\sep:nn` adds this percentage of font height before the next entry.
pub(crate) fn separation_percent(line: &str) -> Option<u32> {
    let number = line.trim().strip_prefix("\\sep:")?;
    if !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    number.parse().ok()
}

/// Ordinary legends number the drawable plots consecutively. Stock multi-Y legends
/// preserve model slots so that hiding a first plot does not change its layer's other rows.
pub(crate) fn plot_slots(layer: &Layer, plots: &[PlotData], stock_multi_y: bool) -> Vec<usize> {
    if stock_multi_y { layer.stock_legend_plot_slots(plots.iter().map(|p| p.plot)) } else { (0..plots.len()).collect() }
}

/// The entry that `id` names among `ids`: an exact match, or else a plain number counts the
/// entries from 1.
pub(crate) fn resolve(ids: &[String], id: &str) -> Option<usize> {
    ids.iter().position(|s| s == id).or_else(|| {
        let n: usize = id.parse().ok()?;
        (n >= 1 && n <= ids.len()).then(|| n - 1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_leaves_the_formats_around_it() {
        assert_eq!(hoist_symbols("\\b(\\l(1) %(1))"), "\\l(1)\\b( %(1))");
        assert_eq!(hoist_symbols("\\p99(a \\i(\\l(2) b))"), "\\p99(a )\\l(2)\\p99(\\i( b))");
        for same in ["\\l(1) %(1)", "(\\l(1)) x", "\\l(1)\\b( %(1))", "\\h(\\b(\\l(1)))", "a) \\+(2)"] {
            assert_eq!(hoist_symbols(same), same);
        }
    }

    #[test]
    fn lines_split_on_any_line_end() {
        assert_eq!(lines("a\r\nb\nc\rd"), vec!["a", "b", "c", "d"]);
        assert_eq!(lines("a\n\nb\n"), vec!["a", "", "b"]);
        assert!(lines("").is_empty());
    }

    #[test]
    fn legend_line_break_tokens_act_like_authored_cr_and_lf() {
        assert_eq!(lines("a%(crlf)b%( CR )%(lF)c%(CRLF)%(LF)d%(CRLF)"), ["a", "b", "c", "", "d"]);
        assert_eq!(lines("α%(LF)β\r\nγ%(cr)δ"), ["α", "β", "γ", "δ"]);
        assert_eq!(lines(r"start %(CRLFX) end %(CRLF"), ["start %(CRLFX) end %(CRLF"]);
    }

    #[test]
    fn literal_legend_spans_protect_line_break_tokens() {
        let text = r"\v(a%(CRLF))\h(b%(CR))\ww(c%(LF))%(CRLF)end";
        assert_eq!(lines(text), [r"\v(a%(CRLF))\h(b%(CR))\ww(c%(LF))", "end"]);
        assert_eq!(lines(r"\h(unclosed %(CRLF)"), [r"\h(unclosed %(CRLF)"]);
    }

    #[test]
    fn legend_tabs_are_tokens_and_respect_literal_spans() {
        let text = r"\l(1) %(1)%( TaB )\h(%(TAB))%(TAB)\ww(%(TAB))";
        let expanded = lines(text);
        assert_eq!(
            parse_line(&expanded[0]),
            [
                Part::Symbol("1", ""),
                Part::Text(" "),
                Part::Name("1", ""),
                Part::Text("\t\\h(%(TAB))\t"),
                Part::Wrap("%(TAB)"),
            ]
        );
        assert_eq!(lines("A%(TAB)%(TAB)B%(TAB)"), ["A\t\tB\t"]);
        assert_eq!(tab_advance(24.0, 20.0), 16.0);
        assert_eq!(tab_advance(40.0, 20.0), 20.0);
    }

    #[test]
    fn a_first_line_with_text_and_no_plot_can_be_taken_as_the_title() {
        assert_eq!(legend_split_title("Sample\n\\l(1) %(1)"), Some(("Sample", "\\l(1) %(1)")));
        assert_eq!(legend_split_title("Sample\r\n\\l(1)"), Some(("Sample", "\\l(1)")));
        assert_eq!(legend_split_title(r"\b(T / K)%(CRLF)\l(1) %(1)"), Some((r"\b(T / K)", r"\l(1) %(1)")));
        let literal = r"\v(a%(CRLF)b)%(LF)c";
        assert_eq!(legend_split_title(literal), Some((r"\v(a%(CRLF)b)", "c")), "a literal block is kept whole");
        // Not a plot reference: `%(v/v)` stays text.
        assert_eq!(legend_split_title("Water, 50 %(v/v)\n\\l(1)"), Some(("Water, 50 %(v/v)", "\\l(1)")));
        assert_eq!(legend_split_title("alone"), Some(("alone", "")));
        for text in ["\n\\l(1)", "  \n\\l(1)", "%(CRLF)\\l(1)"] {
            assert_eq!(legend_split_title(text), Some(("", "\\l(1)")), "{text:?}");
        }
        for text in ["", "\\sep:50\n\\l(1)", "\\l(1) %(1)\nnote", "%(1,@LC)\n", "\\l(O LineStyle:1) other\n\\l(1)"] {
            assert_eq!(legend_split_title(text), None, "{text:?}");
        }
    }

    #[test]
    fn plot_refs_leave_out_options_and_other_parentheses() {
        assert_eq!(legend_plot_refs(r"\l(1, s:5) %(2.1, @LL) 5 %(w/w) %(CRLF)"), ["1", "2.1"]);
    }

    #[test]
    fn symbols_names_and_text_are_found() {
        assert_eq!(
            parse_line("\\l(1) %(1) at 5\\+(2) K"),
            vec![Part::Symbol("1", ""), Part::Text(" "), Part::Name("1", ""), Part::Text(" at 5\\+(2) K")]
        );
        assert_eq!(parse_line("%(2.1,@LG)"), vec![Part::Name("2.1", "@LG")]);
        assert_eq!(parse_line("\\L(2.1)"), vec![Part::Symbol("2.1", "")], "the capital form is the same");
        assert_eq!(parse_line(r"\L(2.1, 3, S:P50)"), [Part::Symbol("2.1", "3, S:P50")]);
        // Not plot ids, or not closed: literal.
        assert_eq!(parse_line("%(x) \\l(1"), vec![Part::Text("%(x) \\l(1")]);
        assert_eq!(parse_line("\u{b0}C \u{3b1}%(1)"), vec![Part::Text("\u{b0}C \u{3b1}"), Part::Name("1", "")]);
    }

    #[test]
    fn sample_size_options_use_a_legend_font_relative_cap_and_floor() {
        let near = |option, font, expected: f64| {
            assert!((symbol_size(option, font).unwrap() - expected).abs() < 1e-9, "{option}");
        };
        near("2, s : 5", 22.0, 5.0);
        near("s:24", 11.0, 8.8);
        near("s:24", 33.0, 24.0);
        near("2,, S:P50", 22.0, 9.57);
        near("s:p1", 22.0, 3.4452);
        near("s:p150", 33.0, 43.065);
        near("s:p1000", 22.0, 191.4);
        for option in ["", "2", "s:0", "s:-1", "s:8.5", "s:p0", "s:p1001", "s:bad", "width:12"] {
            assert_eq!(symbol_size(option, 22.0), None, "{option}");
        }
    }

    #[test]
    fn error_sample_is_the_err_option_and_leaves_the_other_arguments_alone() {
        assert!(error_sample("err"));
        assert!(error_sample(" ERR "));
        assert!(error_sample("s:p50, err"));
        assert!(!error_sample(""));
        assert!(!error_sample("error"));
        assert!(!error_sample("errs"));
        // The other arguments read as before: no row, no size, no category.
        assert_eq!(symbol_row("err"), None);
        assert_eq!(symbol_size("err", 22.0), None);
        assert_eq!(category_number("err"), None);
    }

    #[test]
    fn symbol_rows_are_one_based_and_precede_other_options() {
        assert_eq!(symbol_row(" 2 , s:p50"), Some(1));
        assert_eq!(symbol_row("1"), Some(0));
        for options in ["", "s:3", "0", "-1", "1.5", "s:3, 2"] {
            assert_eq!(symbol_row(options), None, "{options}");
        }
    }

    #[test]
    fn plain_numbers_count_entries_and_dotted_ids_match_exactly() {
        let ids: Vec<String> = vec!["1.1".into(), "2.1".into()];
        assert_eq!(resolve(&ids, "2.1"), Some(1));
        assert_eq!(resolve(&ids, "2"), Some(1));
        assert_eq!(resolve(&ids, "3"), None);
        assert_eq!(resolve(&ids, "0"), None);
    }

    #[test]
    fn literal_blocks_keep_legend_references_together() {
        let protected = r"\b(\h(μ \l(1) %(1))) \v(\L(2) %(2)) ";
        let line = format!("{protected}\\l(1) %(2)");
        assert_eq!(
            parse_line(&line),
            [Part::Text(protected), Part::Symbol("1", ""), Part::Text(" "), Part::Name("2", "")],
        );
        let open = r"\h(Text %(1)";
        assert_eq!(parse_line(open), [Part::Text(open)]);
    }

    #[test]
    fn wrapped_captions_are_balanced_and_protect_literal_plot_references() {
        let text = r"\l(1) \ww(α (%(2)) \l(3)) %(1)";
        assert_eq!(
            parse_line(text),
            [
                Part::Symbol("1", ""),
                Part::Text(" "),
                Part::Wrap(r"α (%(2)) \l(3)"),
                Part::Text(" "),
                Part::Name("1", "")
            ],
        );
        assert!(!has_plot_refs(r"\ww(%(2))"));
        let protected = r"\v(\ww(text))";
        let unclosed = r"\ww(caption %(1)";
        assert_eq!(parse_line(protected), [Part::Text(protected)]);
        assert_eq!(parse_line(unclosed), [Part::Text(unclosed)]);
    }

    #[test]
    fn literal_wrap_keeps_internal_spacing_and_does_not_split_long_words() {
        let (lines, width) = wrap_literal("élan  A Longword tail", 7.0, |text| text.chars().count() as f64);
        assert_eq!(lines, ["élan  A", "Longword", "tail"]);
        assert_eq!(width, 8.0);
    }
}
