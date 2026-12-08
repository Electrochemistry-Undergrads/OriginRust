//! Current-layer numeric plot references in axis titles. Inserted metadata is not rescanned.
use sheaf_core::Project;
use sheaf_core::graph::{Layer, Plot};

struct Reference<'a> {
    start: usize,
    end: usize,
    id: &'a str,
    x: bool,
    option: &'a str,
}

impl Reference<'_> {
    fn source<'a>(&self, project: &Project, layer: &'a Layer) -> Option<&'a Plot> {
        let index = self.id.parse::<usize>().ok()?.checked_sub(1)?;
        let plot = layer.plots.get(index)?;
        let column = if self.x { plot.x? } else { plot.y };
        project.column(column).map(|_| plot)
    }
}

fn closing_parenthesis(body: &str) -> Option<usize> {
    let mut depth = 1usize;
    for (i, byte) in body.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

fn references(text: &str) -> impl Iterator<Item = Reference<'_>> {
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < text.len() {
            let start = at;
            let rest = &text[at..];
            if rest.starts_with(r"\\") {
                at += 2;
                continue;
            }
            let protected = [r"\h(", r"\v(", r"\ww("].into_iter().find(|prefix| rest.starts_with(prefix));
            if let Some(prefix) = protected {
                at += closing_parenthesis(&rest[prefix.len()..]).map_or(rest.len(), |i| prefix.len() + i + 1);
                continue;
            }
            if let Some(body) = rest.strip_prefix("%(") {
                let Some(close) = closing_parenthesis(body) else {
                    at = text.len();
                    break;
                };
                at += close + 3;
                let (id, option) = body[..close].split_once(',').unwrap_or((&body[..close], ""));
                let (id, option) = (id.trim(), option.trim());
                let (id, x) = match id.as_bytes().last() {
                    Some(b'X' | b'x') => (&id[..id.len() - 1], true),
                    Some(b'Y' | b'y') => (&id[..id.len() - 1], false),
                    _ => (id, false),
                };
                if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) && !option.contains(['(', ')', ',']) {
                    return Some(Reference { start, end: at, id, x, option });
                }
                // Consume the entire unsupported outer token; its nested references stay literal.
                continue;
            }
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
        None
    })
}

pub(crate) fn first_plot<'a>(project: &Project, layer: &'a Layer, text: &str) -> Option<&'a Plot> {
    references(text).find_map(|reference| reference.source(project, layer))
}

pub(crate) fn substitute(
    project: &Project,
    layer: &Layer,
    text: &str,
    mut automatic: impl FnMut(&str) -> String,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for reference in references(text) {
        let Some(plot) = reference.source(project, layer) else { continue };
        out.push_str(&automatic(&text[from..reference.start]));
        if reference.x {
            // Reuse the existing metadata/default decoder with this plot's X column. The
            // transient copy keeps row/options context and never changes the saved plot.
            let mut selected = plot.clone();
            selected.y = plot.x.expect("validated reference X column");
            out.push_str(&crate::layout::legend_name(project, &selected, reference.option));
        } else {
            out.push_str(&crate::layout::legend_name(project, plot, reference.option));
        }
        from = reference.end;
    }
    out.push_str(&automatic(&text[from..]));
    out
}
