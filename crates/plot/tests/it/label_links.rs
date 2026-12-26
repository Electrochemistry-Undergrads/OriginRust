//! A worksheet cell linked in a graph's text or table (T756) as it is drawn.

use argos_core::graph::{Font, TextLabel};
use argos_core::template::Template;
use argos_core::{ColumnData, ColumnId, Designation, Project, WindowId};

/// A graph of column B, "Current", and the text column C with `cells`.
fn setup(cells: &[&str]) -> (Project, WindowId, ColumnId) {
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1234567.0, 20.0, 30.0])).unwrap();
    p.column_mut(y).unwrap().long_name = "Current".into();
    let t = ColumnData::text(cells.iter().map(|s| s.to_string()).collect());
    let t = p.add_column(b, 0, Designation::Y, t).unwrap();
    let g = p.plot_columns(Template::Line, &[y]).unwrap();
    (p, g, t)
}

/// All text of the drawn graph with `label` on it.
fn drawn(p: &Project, g: WindowId, label: TextLabel) -> String {
    let mut p = p.clone();
    p.graph_mut(g).unwrap().layers[0].labels = vec![label];
    let svg = argos_plot::render_svg(&p, g).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let texts = doc.descendants().filter(|n| n.is_text()).filter_map(|n| n.text());
    texts.collect::<Vec<_>>().join("")
}

#[test]
fn a_cells_text_is_drawn_as_the_cell_has_it() {
    let cells = ["Zn 50 %(1)", r"x \l(1) y", "A %(?X)", "%([Book1]Sheet1,B,1)", "p<0.05"];
    let (p, g, t) = setup(&cells);
    let font = || Font::new("Arial", 12.0);
    for (row, cell) in cells.iter().enumerate() {
        let link = p.label_link(t, row).unwrap();
        let text = drawn(&p, g, TextLabel::new(format!("<{link}>"), 0.1, 0.1, font()));
        assert!(text.contains(&format!("<{cell}>")), "{cell} in a text: {text}");
        let text = drawn(&p, g, TextLabel::table(&[vec![link, "z".into()]], 0.1, 0.1, font()));
        assert!(text.contains(cell), "{cell} in a table: {text}");
    }
    // The label's own tokens still work beside a link, and a number is the worksheet's.
    let number = p.label_link(p.workbooks().next().unwrap().sheets[0].columns[1].id, 0).unwrap();
    let text = drawn(&p, g, TextLabel::new(format!("%(1) = {number}"), 0.1, 0.1, font()));
    assert!(text.contains("Current = 1234567"), "{text}");
}
