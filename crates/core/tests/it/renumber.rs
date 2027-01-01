//! What names a column or window by id still names the same one after the windows were appended, duplicated or made
//! from a template (T821).

use argos_core::book_template::BookTemplate;
use argos_core::cell_links::CellLink;
use argos_core::column::{ColumnData, Designation, RecalcMode};
use argos_core::copy_columns::{CopyDestination, CopyParts};
use argos_core::graph::{FieldSource, Indexed};
use argos_core::piper::PiperSpec;
use argos_core::project::ViewMode;
use argos_core::stock::StockSpec;
use argos_core::template::Template;
use argos_core::worksheet::CellSparkline;
use argos_core::{ColumnId, Document, Project, WindowId};

fn shown(p: &Project, id: ColumnId) -> Vec<String> {
    let c = p.column(id).expect("the column");
    (0..c.len()).map(|r| c.cell_text(r)).collect()
}

fn column(p: &mut Project, b: WindowId, sheet: usize, values: &[f64]) -> ColumnId {
    p.add_column(b, sheet, Designation::Y, ColumnData::numeric(values.to_vec())).unwrap()
}

fn nth(p: &Project, b: WindowId, sheet: usize, k: usize) -> ColumnId {
    p.workbook(b).unwrap().sheets[sheet].columns[k].id
}

fn set(d: &mut Document, id: ColumnId, row: usize, x: f64) {
    d.apply("type", |p| _ = p.column_mut(id).unwrap().set_cell_text(row, &x.to_string()));
}

/// A book with a source column, a mirror of it, a named cell and a named block, and a graph of the source.
fn source_book() -> (Document, WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("");
    let a = column(&mut p, b, 0, &[1.0, 2.0, 3.0]);
    let y = column(&mut p, b, 0, &[2.0, 4.0, 6.0]);
    let mut d = Document::new(p);
    d.edit("Mirror", |p| p.mirror_columns_to(&[y], CopyDestination::NewSheet(b), CopyParts::default())).unwrap();
    d.apply("names", |p| {
        p.define_name("rate", y, 1).unwrap();
        p.define_block("both", a, y, 0, 2).unwrap();
    });
    (d, b)
}

#[test]
fn appended_mirrors_and_names_keep_their_columns() {
    let (source, _) = source_book();
    // An empty project moves the ids by little, one with windows by more: an id left as it was would find
    // another column of the appended book in the first and nothing in the second.
    let mut full = Project::new();
    let other = full.add_workbook("");
    for k in 0..8 {
        column(&mut full, other, 0, &[7000.0 + f64::from(k); 3]);
    }
    for open in [Project::new(), full] {
        let mut d = Document::new(open);
        let (w, _) = d.apply("append", |p| p.append(source.project().clone(), "f"));
        let p = d.project();
        let (a, y, mirror) = (nth(p, w[0], 0, 0), nth(p, w[0], 0, 1), nth(p, w[0], 1, 0));
        assert_eq!(p.mirror_source(mirror), Some(y));
        assert_eq!(shown(p, mirror), ["2", "4", "6"]);
        let book = p.workbook(w[0]).unwrap();
        assert_eq!(book.named_value("rate"), Some(4.0));
        assert_eq!(book.named_columns("both"), [a, y]);
        set(&mut d, y, 0, 50.0);
        assert_eq!(shown(d.project(), mirror), ["50", "4", "6"]);
    }
}

#[test]
fn appended_windows_keep_their_comments_and_view_modes() {
    let mut p = Project::new();
    let b = p.add_workbook("");
    let y = column(&mut p, b, 0, &[1.0, 2.0]);
    let g = p.plot_columns(Template::Line, &[y]).unwrap();
    p.set_window_comments(b, "raw data");
    p.set_view_mode(g, ViewMode::Draft);
    // The open project has windows with comments and a view of their own.
    let mut open = p.clone();
    let (w, _) = open.append(p, "f");
    assert_eq!([open.window_comments(b), open.window_comments(w[0])], ["raw data"; 2]);
    assert_eq!([open.view_mode(g), open.view_mode(w[1])], [ViewMode::Draft; 2]);
}

#[test]
fn references_by_name_follow_the_new_name_of_an_appended_book() {
    let mut p = Project::new();
    let b = p.add_workbook("");
    column(&mut p, b, 0, &[2.0, 3.0]);
    let quoted = column(&mut p, b, 0, &[]);
    let cell = column(&mut p, b, 0, &[0.0]);
    let name = p.workbook(b).unwrap().name.clone();
    let formula = format!("[\"{name}\"]\"Sheet1\"!col(A)*10");
    p.set_column_values_with(quoted, &formula, None, RecalcMode::Auto).unwrap();
    let mut source = Document::new(p);
    source.apply("formula", |p| p.set_cell_formula(cell, 0, &format!("[{name}]Sheet1!A1+1")).unwrap());
    // The open project has a book of the same name, with other values.
    let mut open = Project::new();
    let taken = open.add_workbook("");
    let theirs = column(&mut open, taken, 0, &[900.0, 900.0]);
    let mut d = Document::new(open);
    let (w, _) = d.apply("append", |p| p.append(source.project().clone(), "f"));
    let (a, quoted, cell) = (nth(d.project(), w[0], 0, 0), nth(d.project(), w[0], 0, 1), nth(d.project(), w[0], 0, 2));
    set(&mut d, a, 0, 5.0);
    set(&mut d, theirs, 0, 901.0);
    assert_eq!(shown(d.project(), quoted), ["50", "30"]);
    assert_eq!(shown(d.project(), cell), ["6"]);
}

#[test]
fn appended_graphs_plot_their_own_columns_and_matrix() {
    let mut p = Project::new();
    let b = p.add_workbook("");
    let ids: Vec<ColumnId> = (0..6).map(|k| column(&mut p, b, 0, &[f64::from(k), 1.0])).collect();
    let g = p.plot_columns(Template::Line, &[ids[0]]).unwrap();
    let matrix = p.add_matrix_book("");
    p.plot_matrix(argos_core::template::FieldTemplate::ContourFill, matrix, 0).unwrap();
    let [i, j, k, l, m, n] = <[ColumnId; 6]>::try_from(ids).unwrap();
    let graph = p.graph_mut(g).unwrap();
    let layer = &mut graph.layers[0];
    let plot = &mut layer.plots[0];
    plot.indexed = Some(Indexed { group: j, subset: Some((k, "a".into())), error: Default::default() });
    (plot.sankey.source, plot.sankey.target, plot.sankey.stages) = (Some(j), Some(k), vec![l, m]);
    plot.decor.vector = Some(
        serde_json::from_value(serde_json::json!({"a": j, "b": k, "c": l, "head_pt": 8.0, "head_angle_deg": 30.0}))
            .unwrap(),
    );
    let down = plot.line.color;
    plot.decor.stock = Some(StockSpec { open: Some(i), high: j, low: k, close: l, down, width: 0.5 });
    plot.decor.piper = Some(PiperSpec { mg: j, na_k: k, cl: l, so4: m, hco3: n, sample_id: None });

    let mut open = Project::new();
    let taken = open.add_workbook("");
    column(&mut open, taken, 0, &[9.0]);
    let (w, _) = open.append(p, "f");
    let new: Vec<ColumnId> = open.workbook(w[0]).unwrap().sheets[0].columns.iter().map(|c| c.id).collect();
    let [i, j, k, l, m, n] = <[ColumnId; 6]>::try_from(new).unwrap();
    let source = &open.graph(w[3]).unwrap().layers[0].field.as_ref().unwrap().source;
    assert_eq!(*source, FieldSource::Matrix { window: w[2], sheet: 0 });
    assert_ne!(w[2], matrix);
    let layer = &open.graph(w[1]).unwrap().layers[0];
    let plot = &layer.plots[0];
    let indexed = plot.indexed.as_ref().unwrap();
    assert_eq!((indexed.group, indexed.subset.as_ref().unwrap().0), (j, k));
    assert_eq!((plot.sankey.source, plot.sankey.target, &plot.sankey.stages[..]), (Some(j), Some(k), &[l, m][..]));
    let v = plot.decor.vector.unwrap();
    assert_eq!((v.a, v.b, v.c), (j, k, Some(l)));
    let s = plot.decor.stock.unwrap();
    assert_eq!((s.open, s.high, s.low, s.close), (Some(i), j, k, l));
    let q = plot.decor.piper.unwrap();
    assert_eq!([q.mg, q.na_k, q.cl, q.so4, q.hco3], [j, k, l, m, n]);
}

/// Sheet1 holds the source; Sheet2 holds a linked cell, a sparkline and a mirror of it.
fn two_sheets() -> (Document, WindowId, ColumnId) {
    let mut p = Project::new();
    let b = p.add_workbook("");
    let y = column(&mut p, b, 0, &[2.0, 4.0]);
    let mut d = Document::new(p);
    d.edit("Mirror", |p| p.mirror_columns_to(&[y], CopyDestination::NewSheet(b), CopyParts::default())).unwrap();
    d.apply("cells", |p| {
        let linked = p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        let s = &mut p.workbook_mut(b).unwrap().sheets[1];
        s.set_cell_links(vec![CellLink { column: linked, row: 0, source: y, source_row: 0 }]);
        s.cell_sparklines.push(CellSparkline { column: linked, row: 1, source: y });
        p.define_name("first", y, 0).unwrap();
    });
    (d, b, y)
}

/// The copy of Sheet2 in `b` follows `source`: its link, sparkline and mirror, also after `source` changes.
fn follows(d: &mut Document, b: WindowId, sheet: usize, source: ColumnId) {
    let (mirror, linked) = (nth(d.project(), b, sheet, 0), nth(d.project(), b, sheet, 1));
    let s = &d.project().workbook(b).unwrap().sheets[sheet];
    assert_eq!(s.cell_links.iter().map(|l| (l.column, l.source)).collect::<Vec<_>>(), [(linked, source)]);
    assert_eq!(s.cell_sparklines.iter().map(|l| (l.column, l.source)).collect::<Vec<_>>(), [(linked, source)]);
    set(d, source, 0, 30.0);
    assert_eq!(d.project().mirror_source(mirror), Some(source));
    assert_eq!(shown(d.project(), mirror), ["30", "4"]);
    assert_eq!(shown(d.project(), linked)[0], "30");
}

#[test]
fn a_duplicated_sheet_goes_on_following_the_other_sheets() {
    let (mut d, b, y) = two_sheets();
    let at = d.edit("Duplicate", |p| p.duplicate_sheet(b, 1)).unwrap();
    follows(&mut d, b, at, y);
}

#[test]
fn sheets_duplicated_together_follow_one_another() {
    let (mut d, b, y) = two_sheets();
    let new = d.edit("Duplicate", |p| p.duplicate_sheets_to_new_book(b, &[0, 1])).unwrap();
    let copy = nth(d.project(), new, 0, 0);
    assert_ne!(copy, y);
    follows(&mut d, new, 1, copy);
}

#[test]
fn a_duplicated_book_follows_its_own_columns_and_keeps_its_names() {
    let (mut d, b, y) = two_sheets();
    let new = d.apply("Duplicate", |p| p.duplicate_window(b).unwrap());
    let copy = nth(d.project(), new, 0, 0);
    assert_eq!(d.project().workbook(new).unwrap().named_value("first"), Some(2.0));
    follows(&mut d, new, 1, copy);
    assert_eq!(d.project().workbook(new).unwrap().named_value("first"), Some(30.0));
    assert_eq!(shown(d.project(), y), ["2", "4"]);
}

#[test]
fn a_book_from_a_template_mirrors_and_names_its_own_columns() {
    let (source, b) = source_book();
    let template = BookTemplate::from_workbook("t", source.project().workbook(b).unwrap());
    // The project the template is used in has columns under the ids the template was made with.
    let mut open = Project::new();
    let other = open.add_workbook("");
    for _ in 0..6 {
        column(&mut open, other, 0, &[9.0; 3]);
    }
    let mut d = Document::new(open);
    let new = d.apply("new", |p| p.new_workbook_from_template(&template));
    let (y, mirror) = (nth(d.project(), new, 0, 1), nth(d.project(), new, 1, 0));
    assert_eq!(d.project().mirror_source(mirror), Some(y));
    set(&mut d, y, 1, 7.0);
    assert_eq!(shown(d.project(), mirror)[1], "7");
    assert_eq!(d.project().workbook(new).unwrap().named_value("rate"), Some(7.0));
}

#[test]
fn a_template_forgets_a_mirror_of_a_column_it_does_not_hold() {
    let (mut source, b) = source_book();
    let y = nth(source.project(), b, 0, 1);
    let (other, _) =
        source.edit("Mirror", |p| p.mirror_columns_to(&[y], CopyDestination::NewBook, CopyParts::default())).unwrap();
    let template = BookTemplate::from_workbook("t", source.project().workbook(other).unwrap());
    let mut open = source.project().clone();
    let new = open.new_workbook_from_template(&template);
    assert_eq!(open.workbook(new).unwrap().sheets[0].columns[0].mirror_of, None);
}
