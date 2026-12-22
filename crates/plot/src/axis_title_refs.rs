//! Numeric plot references in axis titles. Inserted metadata is not rescanned.
use argos_core::Project;
use argos_core::graph::{Graph, Layer, Plot};

struct Reference<'a> {
    start: usize,
    end: usize,
    id: &'a str,
    layer: Option<&'a str>,
    automatic: bool,
    x: bool,
    option: &'a str,
}

impl Reference<'_> {
    fn layer_index(&self) -> Option<usize> {
        self.layer?.parse::<usize>().ok()?.checked_sub(1)
    }

    fn source<'a>(&self, project: &Project, graph: &'a Graph, layer: &'a Layer) -> Option<&'a Plot> {
        let layer = match self.layer {
            Some(index) => graph.layers.get(index.parse::<usize>().ok()?.checked_sub(1)?)?,
            None => layer,
        };
        let index = self.id.parse::<usize>().ok()?.checked_sub(1)?;
        let plot = layer.plots.get(index)?;
        let column = if self.x { plot.x? } else { plot.y };
        project.column(column).map(|_| plot)
    }
}

pub(crate) fn closing_parenthesis(body: &str) -> Option<usize> {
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
                let (layer, id) = id.split_once('.').map_or((None, id), |(layer, id)| (Some(layer.trim()), id.trim()));
                let automatic = layer.is_some() && matches!(id.as_bytes(), [b'?', b'X' | b'x' | b'Y' | b'y']);
                let (id, x) = match id.as_bytes().last() {
                    Some(b'X' | b'x') => (&id[..id.len() - 1], true),
                    Some(b'Y' | b'y') => (&id[..id.len() - 1], false),
                    _ => (id, false),
                };
                let numeric = |value: &str| !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
                if (numeric(id) || automatic)
                    && layer.is_none_or(numeric)
                    && (!option.contains(['(', ')', ',']) || crate::axis_title_format::supported(option))
                {
                    return Some(Reference { start, end: at, id, layer, automatic, x, option });
                }
                // Consume the entire unsupported outer token; its nested references stay literal.
                continue;
            }
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
        None
    })
}

pub(crate) fn first_plot<'a>(
    project: &Project,
    graph: &'a Graph,
    layer: &'a Layer,
    text: &str,
    mut automatic: impl FnMut(usize) -> Option<&'a Plot>,
) -> Option<&'a Plot> {
    references(text).find_map(|reference| {
        if reference.automatic {
            let index = reference.layer_index()?;
            graph.layers.get(index)?;
            automatic(index)
        } else {
            reference.source(project, graph, layer)
        }
    })
}

pub(crate) fn substitute(
    project: &Project,
    graph: &Graph,
    layer: &Layer,
    text: &str,
    mut automatic: impl FnMut(&str) -> String,
    mut qualified: impl FnMut(usize, bool, &str) -> Option<String>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for reference in references(text) {
        let replacement = if reference.automatic {
            let Some(index) = reference.layer_index().filter(|&index| graph.layers.get(index).is_some()) else {
                continue;
            };
            let Some(resolved) = qualified(index, !reference.x, reference.option) else { continue };
            resolved
        } else {
            let Some(plot) = reference.source(project, graph, layer) else { continue };
            if reference.x {
                // Reuse the existing metadata/default decoder with this plot's X column. The
                // transient copy keeps row/options context and never changes the saved plot.
                let mut selected = plot.clone();
                selected.y = plot.x.expect("validated reference X column");
                reference_text(project, &selected, reference.option)
            } else {
                reference_text(project, plot, reference.option)
            }
        };
        out.push_str(&automatic(&text[from..reference.start]));
        out.push_str(&replacement);
        from = reference.end;
    }
    out.push_str(&automatic(&text[from..]));
    out
}

fn reference_text(project: &Project, plot: &Plot, option: &str) -> String {
    if crate::axis_title_format::supported(option)
        && let Some(column) = project.column(plot.y)
    {
        crate::layout::title_option_text(project, column, option)
    } else {
        crate::layout::legend_name(project, plot, option)
    }
}
