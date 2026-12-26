//! What a drawn picture was made from (T827), so that it is drawn again only when something it shows changed.
//!
//! A picture reads its own graph, the Master page, the workbooks and matrix books its graph names, the cells its
//! labels name (`%([Book]Sheet,column,row)`) and a few switches of the project. [`DrawnFrom`] keeps those parts
//! as they were; [`DrawnFrom::still`] compares them with the project as it is now.
//!
//! The rule is to draw again when in doubt. A workbook or matrix book counts as a whole: any change in it draws
//! the graphs that use it again. Copying a window shares its numbers (see [`crate::column::ColumnData`]), and
//! comparing two shared columns compares only the pointers, so neither costs a look at the data.

use crate::graph::Graph;
use crate::history::Document;
use crate::ids::{ColumnId, WindowId};
use crate::project::{DrawnSettings, Project, Window};
use std::cell::Cell;
use std::collections::BTreeSet;

/// A text with worksheet cell links and what it read.
#[derive(Debug)]
struct Link {
    text: String,
    table: bool,
    shown: String,
}

/// The parts of the project one picture was drawn from.
#[derive(Debug)]
pub struct DrawnFrom {
    settings: DrawnSettings,
    /// Every window the picture reads, as it was; `None` for one that did not exist.
    windows: Vec<(WindowId, Option<Window>)>,
    /// Columns the graph names that did not exist.
    missing: Vec<ColumnId>,
    /// The graph, and the Master page it showed.
    master: Option<(WindowId, Option<WindowId>)>,
    links: Vec<Link>,
    /// The revision at which [`DrawnFrom::current`] last found the picture out of date.
    changed_at: Cell<Option<u64>>,
}

impl Link {
    fn read(project: &Project, text: &str, table: bool) -> Self {
        let shown = project.resolve_label_links(text, table).into_owned();
        Link { text: text.to_string(), table, shown }
    }
}

/// The numbers written after each `name(` in `text`.
fn numbers<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = u64> + 'a {
    text.split(name).skip(1).filter_map(|rest| {
        let digits = rest.strip_prefix('(')?;
        digits[..digits.find(|c: char| !c.is_ascii_digit())?].parse().ok()
    })
}

/// Every column and window id that `graph` holds. They are read off its `Debug` form, which is derived for
/// everything a graph is made of: a new field that holds an id is found without being listed here. A text that
/// happens to look like an id only adds to what is compared.
fn ids(graph: &Graph) -> (BTreeSet<ColumnId>, BTreeSet<WindowId>) {
    let text = format!("{graph:?}");
    (numbers(&text, "ColumnId").map(ColumnId).collect(), numbers(&text, "WindowId").map(WindowId).collect())
}

impl DrawnFrom {
    /// Whether the picture drawn at `revision` of the document is still the right one; then `revision` moves on
    /// to the document's. Either answer is kept for that revision, so that the comparison is made once per change
    /// of the document and not per frame, also while an out-of-date picture stays on screen.
    pub fn current(&self, revision: &mut u64, document: &Document) -> bool {
        let now = document.revision();
        if *revision != now && self.changed_at.get() != Some(now) {
            if self.still(document.project()) {
                *revision = now;
            } else {
                self.changed_at.set(Some(now));
            }
        }
        *revision == now
    }

    /// What a picture of graph `id` of `project` is made from.
    pub fn graph(project: &Project, id: WindowId) -> Self {
        let graph = project.graph(id);
        let master = graph.and_then(|g| project.master_graph_for(g));
        let mut windows = BTreeSet::from([id]);
        let mut missing = BTreeSet::new();
        let mut links = Vec::new();
        for g in graph.into_iter().chain(master) {
            let (columns, named) = ids(g);
            windows.insert(g.id);
            windows.extend(named);
            for column in columns {
                match project.locate(column) {
                    Some((book, ..)) => {
                        windows.insert(book.id);
                    }
                    None => {
                        missing.insert(column);
                    }
                }
            }
            // The books a link names are not kept: what the link reads is, and it is read again each time.
            for label in g.layers.iter().flat_map(|l| &l.labels).filter(|l| l.text.contains("%(")) {
                links.push(Link::read(project, &label.text, label.table));
            }
        }
        DrawnFrom {
            settings: project.drawn_settings(),
            windows: windows.into_iter().map(|w| (w, project.window(w).cloned())).collect(),
            missing: missing.into_iter().collect(),
            master: Some((id, master.map(|m| m.id))),
            links,
            changed_at: Cell::new(None),
        }
    }

    /// What a picture of one window alone is made from, as a worksheet on a layout page.
    pub fn window(project: &Project, id: WindowId) -> Self {
        DrawnFrom {
            settings: project.drawn_settings(),
            windows: vec![(id, project.window(id).cloned())],
            missing: Vec::new(),
            master: None,
            links: Vec::new(),
            changed_at: Cell::new(None),
        }
    }

    /// What a picture of a text that can name worksheet cells is made from, as a text or a table on a layout page
    /// (T823).
    pub fn text(project: &Project, text: &str, table: bool) -> Self {
        let mut from = DrawnFrom::nothing(project);
        if text.contains("%(") {
            from.links.push(Link::read(project, text, table));
        }
        from
    }

    /// What a picture that reads nothing of the project is made from, as a drawn object on a layout page.
    pub fn nothing(project: &Project) -> Self {
        DrawnFrom {
            settings: project.drawn_settings(),
            windows: Vec::new(),
            missing: Vec::new(),
            master: None,
            links: Vec::new(),
            changed_at: Cell::new(None),
        }
    }

    /// Whether `project` still has everything the picture was made from, so that drawing it again would give the
    /// same picture.
    pub fn still(&self, project: &Project) -> bool {
        self.settings == project.drawn_settings()
            && self.windows.iter().all(|(id, was)| project.window(*id) == was.as_ref())
            && self.master.is_none_or(|(id, master)| {
                project.graph(id).and_then(|g| project.master_graph_for(g)).map(|m| m.id) == master
            })
            && self.missing.iter().all(|c| project.column(*c).is_none())
            && self.links.iter().all(|l| project.resolve_label_links(&l.text, l.table) == l.shown.as_str())
    }
}

#[cfg(test)]
mod tests;
