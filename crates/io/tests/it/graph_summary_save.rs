//! T794: the graphs of Graphical Summary's arrangements survive a save and an open of the project file: their names,
//! their panel labels, the links between their panels, their table under the panels and the curve values.

use argos_core::analysis::{GraphArrangement, GraphSummarySpec, Request, RowRange, Tool};
use argos_core::graph::Graph;
use argos_core::{ColumnData, ColumnId, Designation, Project};
use argos_io::{open_project, save::save_project};

fn project() -> (Project, Vec<ColumnId>, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("summary");
    let h = p
        .add_column(
            book,
            0,
            Designation::Y,
            ColumnData::numeric(vec![12.1, 14.3, 11.8, 13.0, 15.2, 12.7, 10.4, 9.8, 11.1]),
        )
        .unwrap();
    p.column_mut(h).unwrap().long_name = "Height".into();
    p.column_mut(h).unwrap().units = "cm".into();
    let m = p
        .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![3.1, 2.8, 3.5, 3.0, 2.9, 3.3, 4.4, 4.1, 3.9]))
        .unwrap();
    p.column_mut(m).unwrap().long_name = "Mass".into();
    let g = p
        .add_column(
            book,
            0,
            Designation::Y,
            ColumnData::text(["a", "a", "a", "a", "a", "a", "b", "b", "b"].iter().map(|s| s.to_string()).collect()),
        )
        .unwrap();
    p.column_mut(g).unwrap().long_name = "Lot".into();
    (p, vec![h, m], g)
}

/// The graphs of a project in their order, as the things a reader sees: name, labels, links, table and curves.
fn picture(p: &Project) -> Vec<String> {
    p.graphs()
        .map(|gr: &Graph| {
            let mut out = vec![format!("name {}", gr.long_name), format!("layers {}", gr.layers.len())];
            for (k, layer) in gr.layers.iter().enumerate() {
                let texts: Vec<&str> = layer.labels.iter().map(|l| l.text.as_str()).collect();
                out.push(format!("layer {k} labels {texts:?}"));
                out.push(format!("layer {k} link {:?}", layer.link.as_ref().map(|l| l.parent)));
                out.push(format!("layer {k} title {:?}", layer.x_axis.title));
                for plot in &layer.plots {
                    let curve = plot.x.and_then(|id| p.column(id)).and_then(|c| c.numeric()).unwrap_or(&[]);
                    let heights = p.column(plot.y).and_then(|c| c.numeric()).unwrap_or(&[]);
                    out.push(format!("layer {k} plot {:?} x {curve:?} y {heights:?}", plot.kind));
                }
            }
            out
        })
        .flatten()
        .collect()
}

#[test]
fn the_arrangement_graphs_read_the_same_after_a_save_and_an_open() {
    let (mut p, vars, g) = project();
    let folder = std::env::temp_dir().join(format!("argos-graph-summary-save-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for arrangement in [GraphArrangement::PerVariable, GraphArrangement::PerGroup, GraphArrangement::AllInOne] {
        let spec = GraphSummarySpec { groups: vec![g], level: 95.0, arrangement };
        p.analyze(&Request { columns: vars.clone(), rows: RowRange::All, tool: Tool::GraphSummary(spec) }).unwrap();
    }
    let before = picture(&p);
    assert!(before.iter().any(|l| l.contains("labels")), "the graphs have labels");
    assert!(before.iter().any(|l| l.contains("link Some(")), "some panels are linked");

    let path = folder.join("summary.argos");
    let saved = save_project(&p, &path).unwrap();
    assert!(saved.main_written && saved.refusal.is_none());
    let opened = open_project(&path).unwrap();
    assert_eq!(picture(&opened.project), before, "the saved and opened graphs read the same");
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(folder).unwrap();
}
