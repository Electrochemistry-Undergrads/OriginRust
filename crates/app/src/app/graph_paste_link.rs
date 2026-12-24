//! Edit > Paste Link and Paste Link Transpose in a graph window (T756, graphing 17.11b).

use super::ArgosApp;
use argos_core::WindowId;

impl ArgosApp {
    /// Where the Edit menu's Paste and Paste Link put something: the last clicked point of the graph,
    /// else the middle of `layer` (page points).
    pub(super) fn graph_paste_point(&self, graph: WindowId, layer: usize) -> Option<(f64, f64)> {
        self.graphs.get(&graph).and_then(|s| s.last_click).or_else(|| {
            let g = self.doc.project().graph(graph)?;
            let f = g.absolute_frame(layer)?;
            Some(((f.left + f.width / 2.0) * g.page.width_pt, (f.top + f.height / 2.0) * g.page.height_pt))
        })
    }

    /// `at` is the layer and page point of the page's right-click menu; `None` for the Edit menu.
    pub(super) fn paste_link_in_graph(&mut self, graph: WindowId, at: Option<(usize, (f64, f64))>, transpose: bool) {
        let layer = at.map_or_else(|| self.graphs.get(&graph).map_or(0, |s| s.active_layer), |(layer, _)| layer);
        let Some(page) = at.map(|(_, page)| page).or_else(|| self.graph_paste_point(graph, layer)) else {
            return self.warn("The graph has no layer to put the text on");
        };
        let project = self.doc.project();
        let Some(g) = project.graph(graph) else { return };
        let label = match crate::cell_link_clip::label(project, g, layer, page, transpose) {
            Ok(label) => label,
            Err(e) => return self.warn(e),
        };
        let said = if label.table {
            let cells = label.cells();
            format!("Table linked to {} cell(s)", cells.iter().map(Vec::len).sum::<usize>())
        } else {
            "Text linked to the copied cell".to_string()
        };
        self.doc.apply(if transpose { "Paste Link Transpose" } else { "Paste Link" }, |p| {
            if let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) {
                l.labels.push(label);
            }
        });
        self.say(said);
    }
}
