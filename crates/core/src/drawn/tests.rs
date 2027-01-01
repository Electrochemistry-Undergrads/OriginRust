use super::*;
use crate::column::{Column, ColumnData, Designation};
use crate::data_range::DataRange;
use crate::format::NumberFormat;
use crate::graph::{FieldPlot, FieldSource, Font, Plot, TextLabel, TickLabelSource};
use crate::graph_style::Indexed;
use crate::piper::PiperSpec;
use crate::project::Project;
use crate::rowfilter::RowFilter;
use crate::slicer::{GraphSlicer, SlicerColumn};
use crate::template::Template;

/// Book "Data" with X and Y and a line graph of them, and what no graph uses: a book, a matrix and a graph of
/// the unused book.
struct Sample {
    p: Project,
    book: WindowId,
    other: ColumnId,
    other_book: WindowId,
    graph: WindowId,
    x: ColumnId,
    y: ColumnId,
}

fn sample() -> Sample {
    let mut p = Project::new();
    let book = p.add_workbook("");
    p.rename_window(book, "Data").unwrap();
    let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![4.0, f64::NAN, 6.0])).unwrap();
    let graph = p.plot_columns(Template::Line, &[y]).unwrap();
    let other_book = p.add_workbook("");
    p.rename_window(other_book, "Other").unwrap();
    let other = p.add_column(other_book, 0, Designation::Y, ColumnData::numeric(vec![7.0, 8.0])).unwrap();
    Sample { p, book, other, other_book, graph, x, y }
}

/// Whether a picture of `graph` drawn from `p` is drawn again after `change`.
fn redraws(p: &Project, graph: WindowId, change: impl FnOnce(&mut Project)) -> bool {
    let from = DrawnFrom::graph(p, graph);
    assert!(from.still(&p.clone()), "a copy of the project is not a change");
    let mut after = p.clone();
    change(&mut after);
    !from.still(&after)
}

fn put(p: &mut Project, column: ColumnId) {
    p.column_mut(column).unwrap().data = ColumnData::numeric(vec![30.0, 8.0, 9.0]);
}

fn column(p: &mut Project, id: ColumnId) -> &mut Column {
    p.column_mut(id).unwrap()
}

fn plot(p: &mut Project, graph: WindowId) -> &mut Plot {
    &mut p.graph_mut(graph).unwrap().layers[0].plots[0]
}

#[test]
fn what_no_graph_uses_is_not_drawn_again() {
    let s = sample();
    let (other, other_book) = (s.other, s.other_book);
    assert!(!redraws(&s.p, s.graph, |p| put(p, other)), "a value of an unused book");
    assert!(!redraws(&s.p, s.graph, |p| column(p, other).long_name = "Volt".into()));
    assert!(!redraws(&s.p, s.graph, |p| drop(p.rename_window(other_book, "Renamed").unwrap())));
    assert!(!redraws(&s.p, s.graph, |p| {
        p.add_workbook("New");
    }));
    assert!(!redraws(&s.p, s.graph, |p| {
        p.add_matrix_book("");
    }));
    assert!(!redraws(&s.p, s.graph, |p| {
        p.add_graph(Template::Line);
    }));
    assert!(!redraws(&s.p, s.graph, |p| {
        p.remove_window(other_book);
    }));
}

#[test]
fn the_plotted_columns_and_their_sheet_draw_again() {
    let s = sample();
    let (book, x, y) = (s.book, s.x, s.y);
    let changes: [(&str, &dyn Fn(&mut Project)); 14] = [
        ("y value", &|p| put(p, y)),
        ("x value", &|p| put(p, x)),
        ("mask", &|p| {
            column(p, y).mask.insert(0);
        }),
        ("long name", &|p| column(p, y).long_name = "Current".into()),
        ("units", &|p| column(p, y).units = "A".into()),
        ("comments", &|p| column(p, y).comments = "c".into()),
        ("short name", &|p| column(p, y).short_name = "Q".into()),
        ("format", &|p| column(p, x).format = NumberFormat::Decimal(3)),
        ("data range", &|p| column(p, y).data_range = Some(DataRange { begin: 2, end: None })),
        ("filter", &|p| {
            let filter = RowFilter { condition: "col(A) > 1".into(), enabled: true, keep: vec![false, true] };
            p.workbook_mut(book).unwrap().sheet_mut().filter = Some(filter);
        }),
        ("hidden rows", &|p| p.workbook_mut(book).unwrap().sheet_mut().view.ignore_hidden_rows ^= true),
        ("sheet name", &|p| p.workbook_mut(book).unwrap().sheets[0].name = "Run".into()),
        ("book long name", &|p| p.workbook_mut(book).unwrap().long_name = "Run 1".into()),
        ("column removed", &|p| p.workbook_mut(book).unwrap().sheet_mut().columns.retain(|c| c.id != y)),
    ];
    for (name, change) in changes {
        assert!(redraws(&s.p, s.graph, change), "{name}");
    }
}

#[test]
fn the_graph_and_the_project_switches_draw_again() {
    let s = sample();
    let (graph, y) = (s.graph, s.y);
    assert!(redraws(&s.p, graph, |p| p.graph_mut(graph).unwrap().layers[0].x_axis.title = Some("t".into())));
    assert!(redraws(&s.p, graph, |p| p.graph_mut(graph).unwrap().page.width_pt += 1.0));
    assert!(redraws(&s.p, graph, |p| p.hide_masked = true));
    assert!(redraws(&s.p, graph, |p| p.cycle_mask_color()));
    assert!(redraws(&s.p, graph, |p| p.plots_wait = true));
    let mut masked = s.p.clone();
    column(&mut masked, y).mask.insert(0);
    assert!(redraws(&masked, graph, |p| p.set_masking_disabled(true)));
    assert!(redraws(&s.p, graph, |p| {
        p.remove_window(graph);
    }));
}

/// A field plot of `source`.
fn field(source: FieldSource) -> FieldPlot {
    let mut p = Project::new();
    let m = p.add_matrix_book("");
    let g = p.plot_matrix(crate::template::FieldTemplate::HeatMap, m, 0).unwrap();
    let mut field = p.graph(g).unwrap().layers[0].field.clone().unwrap();
    field.source = source;
    field
}

/// A column that a plot names in any of its places is found, also where `Graph::referenced_columns` and
/// `Graph::remap_columns` do not look.
#[test]
fn every_column_a_graph_names_draws_again() {
    type Name = fn(&mut Project, WindowId, ColumnId);
    let roles: [(&str, Name); 18] = [
        ("y error", |p, g, c| plot(p, g).y_error = Some(c)),
        ("minus error", |p, g, c| plot(p, g).error.minus_column = Some(c)),
        ("x error", |p, g, c| plot(p, g).x_error = Some(c)),
        ("base", |p, g, c| plot(p, g).y_base = Some(c)),
        ("size", |p, g, c| plot(p, g).size_from = Some(c)),
        ("colour", |p, g, c| plot(p, g).color_from = Some(c)),
        ("group", |p, g, c| plot(p, g).indexed = Some(Indexed { group: c, subset: None, error: Default::default() })),
        ("subset", |p, g, c| {
            let group = plot(p, g).y;
            plot(p, g).indexed = Some(Indexed { group, subset: Some((c, "a".into())), error: Default::default() });
        }),
        ("sankey source", |p, g, c| plot(p, g).sankey.source = Some(c)),
        ("alluvial stage", |p, g, c| plot(p, g).sankey.stages.push(c)),
        ("treemap", |p, g, c| plot(p, g).treemap.categories.push(c)),
        ("sunburst", |p, g, c| plot(p, g).sunburst.categories.push(c)),
        ("piper", |p, g, c| {
            let y = plot(p, g).y;
            plot(p, g).decor.piper = Some(PiperSpec { mg: y, na_k: y, cl: y, so4: y, hco3: c, sample_id: None });
        }),
        ("slicer", |p, g, c| {
            let filter = RowFilter { condition: String::new(), enabled: true, keep: Vec::new() };
            let slicer =
                GraphSlicer { column: c, values: Vec::new(), filter, layer: None, plot: None, more: Vec::new() };
            p.graph_mut(g).unwrap().slicer = Some(Box::new(slicer));
        }),
        ("further slicer column", |p, g, c| {
            let y = plot(p, g).y;
            let filter = RowFilter { condition: String::new(), enabled: true, keep: Vec::new() };
            let more = vec![SlicerColumn { column: c, values: Vec::new() }];
            let slicer = GraphSlicer { column: y, values: Vec::new(), filter, layer: None, plot: None, more };
            p.graph_mut(g).unwrap().slicer = Some(Box::new(slicer));
        }),
        ("tick labels", |p, g, c| {
            p.graph_mut(g).unwrap().layers[0].x_axis.tick_label_source = TickLabelSource::Column { column: c };
        }),
        ("xyz field", |p, g, c| {
            let y = plot(p, g).y;
            p.graph_mut(g).unwrap().layers[0].field = Some(field(FieldSource::Xyz { x: y, y, z: c }));
        }),
        ("cells field", |p, g, c| {
            let source = FieldSource::Cells { columns: vec![c], first_row: 0, end_row: 1, rows_along_x: false };
            p.graph_mut(g).unwrap().layers[0].field = Some(field(source));
        }),
    ];
    for (role, name) in roles {
        let mut s = sample();
        name(&mut s.p, s.graph, s.other);
        let other = s.other;
        assert!(redraws(&s.p, s.graph, |p| put(p, other)), "{role}");
    }
}

#[test]
fn a_matrix_source_draws_again() {
    let mut p = Project::new();
    let m = p.add_matrix_book("");
    p.matrix_sheet_mut(m, 0).unwrap().set_values("i + j").unwrap();
    let g = p.plot_matrix(crate::template::FieldTemplate::HeatMap, m, 0).unwrap();
    assert!(redraws(&p, g, |p| p.matrix_sheet_mut(m, 0).unwrap().set_values("i * j").unwrap()));
    assert!(!redraws(&p, g, |p| {
        p.add_matrix_book("");
    }));
}

#[test]
fn a_cell_named_in_a_label_draws_again() {
    let mut s = sample();
    let g = s.graph;
    let other_book = s.other_book;
    let name = s.p.column(s.other).unwrap().short_name.clone();
    let other = s.other;
    let label = |text: String| TextLabel::new(text, 0.1, 0.1, Font::new("Arial", 12.0));
    s.p.graph_mut(g).unwrap().layers[0].labels = vec![label(format!("E = %([Other]Sheet1,{name},1)"))];
    assert!(redraws(&s.p, g, |p| put(p, other)));
    assert!(redraws(&s.p, g, |p| drop(p.rename_window(other_book, "Gone").unwrap())), "the name no longer finds it");
    assert!(!redraws(&s.p, g, |p| column(p, other).units = "V".into()), "the cell reads the same");
    // A book that the link names appears.
    s.p.graph_mut(g).unwrap().layers[0].labels = vec![label("%([Later]Sheet1,A,1)".into())];
    assert!(redraws(&s.p, g, |p| {
        let later = p.add_workbook("");
        p.rename_window(later, "Later").unwrap();
        p.add_column(later, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
    }));
}

#[test]
fn a_master_page_draws_again() {
    let mut s = sample();
    let g = s.graph;
    s.p.graph_mut(g).unwrap().page.style.use_master_items = true;
    let add_master = |p: &mut Project| {
        let master = p.add_graph(Template::Line);
        p.rename_window(master, "Master").unwrap();
        master
    };
    assert!(redraws(&s.p, g, |p| {
        add_master(p);
    }));
    let master = add_master(&mut s.p);
    assert!(redraws(&s.p, g, |p| p.graph_mut(master).unwrap().page.width_pt += 1.0));
    assert!(redraws(&s.p, g, |p| drop(p.rename_window(master, "Plain").unwrap())));
    // The master's own label reads a cell of a third book.
    let name = s.p.column(s.other).unwrap().short_name.clone();
    let label = TextLabel::new(format!("%([Other]Sheet1,{name},1)"), 0.1, 0.1, Font::new("Arial", 12.0));
    s.p.graph_mut(master).unwrap().layers[0].labels = vec![label];
    let other = s.other;
    assert!(redraws(&s.p, g, |p| put(p, other)));
}

#[test]
fn a_named_column_that_appears_draws_again() {
    let mut s = sample();
    let (g, book, y) = (s.graph, s.book, s.y);
    let gone = s.p.workbook(book).unwrap().sheets[0].column(y).unwrap().clone();
    s.p.workbook_mut(book).unwrap().sheet_mut().columns.retain(|c| c.id != y);
    s.p.graph_mut(g).unwrap().layers[0].plots.truncate(1);
    let other_book = s.other_book;
    assert!(redraws(&s.p, g, |p| p.workbook_mut(other_book).unwrap().sheet_mut().columns.push(gone)));
    assert!(!redraws(&s.p, g, |p| {
        p.add_workbook("New");
    }));
}

#[test]
fn a_worksheet_alone_is_drawn_again_for_its_own_book_only() {
    let s = sample();
    let from = DrawnFrom::window(&s.p, s.book);
    let mut p = s.p.clone();
    put(&mut p, s.other);
    assert!(from.still(&p));
    put(&mut p, s.y);
    assert!(!from.still(&p));
}

#[test]
fn a_cell_named_in_a_layout_text_draws_again() {
    let s = sample();
    let (other, book) = (s.other, s.book);
    let name = s.p.column(other).unwrap().short_name.clone();
    for table in [false, true] {
        let from = DrawnFrom::text(&s.p, &format!("%([Other]Sheet1,{name},1)"), table);
        let mut p = s.p.clone();
        p.workbook_mut(book).unwrap().long_name = "Run 1".into();
        assert!(from.still(&p), "an edit of another book");
        put(&mut p, other);
        assert!(!from.still(&p), "the named cell");
    }
    let plain = DrawnFrom::text(&s.p, "E = 1", false);
    let mut p = s.p.clone();
    put(&mut p, other);
    assert!(plain.still(&p));
}

/// A picture that waits out of date (Actively Update Plots off) asks in every frame: the answer is kept until
/// the document changes again.
#[test]
fn an_out_of_date_answer_is_kept_for_the_revision() {
    let s = sample();
    let (y, other) = (s.y, s.other);
    let from = DrawnFrom::graph(&s.p, s.graph);
    let mut changed = Document::new(s.p.clone());
    changed.apply("Change", |p| put(p, y));
    // A document at the same revision whose project is as the picture's: comparing it would say "still right".
    let mut same = Document::new(s.p.clone());
    same.apply("Change", |p| put(p, other));
    assert_eq!(changed.revision(), same.revision());
    let mut drawn_at = 0;
    assert!(!from.current(&mut drawn_at, &changed));
    assert!(!from.current(&mut drawn_at, &same), "not compared again at the same revision");
    same.apply("Change again", |p| _ = p.add_workbook("More"));
    assert!(from.current(&mut drawn_at, &same), "compared again at the next one");
}
