//! T827: a picture is drawn again only when something it shows has changed. A picture that is drawn gets a new
//! texture, so the texture ids count the redraws. What draws a picture again is tested piece by piece in
//! argos-core (`drawn`); here each cached picture of the app is checked to follow that.

use argos_core::layout_page::LayoutContent;
use argos_core::{ColumnData, ColumnId, Designation};
use eframe::egui::TextureId;

use super::*;

/// The data file's book and graph, and a book "Other" that nothing uses.
fn setup(tag: &str) -> (Harness<'static, ArgosApp>, WindowId, WindowId, ColumnId) {
    let mut h = start(vec![data_file(tag)]);
    let (book, graph) = window_ids(&h);
    let mut unused = None;
    edit(&mut h, |p| {
        let id = p.add_workbook("Other");
        unused = Some(p.add_column(id, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap());
    });
    menu(&mut h, "Window", "Tile Vertically");
    (h, book, graph, unused.unwrap())
}

fn edit(h: &mut Harness<'static, ArgosApp>, change: impl FnOnce(&mut Project)) {
    h.state_mut().doc.apply("Test edit", change);
    settle(h);
}

fn set_cell(h: &mut Harness<'static, ArgosApp>, column: ColumnId, value: &str) {
    let value = value.to_string();
    edit(h, |p| {
        p.column_mut(column).unwrap().set_cell_text(0, &value);
    });
}

fn plotted(h: &Harness<'static, ArgosApp>) -> ColumnId {
    project(h).workbooks().next().unwrap().sheets[0].column_by_name("up").unwrap().id
}

fn picture(h: &Harness<'static, ArgosApp>, graph: WindowId) -> TextureId {
    h.state().graphs[&graph].picture().expect("a picture").0
}

#[test]
fn an_edit_of_an_unused_book_redraws_nothing_and_a_change_of_the_data_does() {
    let (mut h, _, graph, unused) = setup("redraw-graph");
    let up = plotted(&h);
    let first = picture(&h, graph);
    set_cell(&mut h, unused, "5");
    edit(&mut h, |p| {
        p.add_workbook("More");
    });
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(picture(&h, graph), first, "nothing the graph shows changed");

    set_cell(&mut h, up, "40");
    let edited = picture(&h, graph);
    assert_ne!(edited, first, "a plotted value");
    h.state_mut().doc.undo();
    settle(&mut h);
    let undone = picture(&h, graph);
    assert_ne!(undone, edited, "undo");
    h.state_mut().doc.redo();
    settle(&mut h);
    let redone = picture(&h, graph);
    assert_ne!(redone, undone, "redo");

    // The project replaced, as by opening, recovery and Revert: the same content keeps the picture.
    let mut other = project(&h).clone();
    h.state_mut().doc.replace(other.clone());
    settle(&mut h);
    let kept = picture(&h, graph);
    other.column_mut(up).unwrap().set_cell_text(0, "7");
    h.state_mut().doc.replace(other);
    settle(&mut h);
    assert_ne!(picture(&h, graph), kept, "another project with other values");

    // Window > Refresh draws whatever changed.
    let before = picture(&h, graph);
    menu(&mut h, "Window", "Refresh");
    assert_ne!(picture(&h, graph), before);
}

#[test]
fn cell_graphs_and_layout_pages_are_drawn_again_only_for_what_they_show() {
    let (mut h, book, graph, unused) = setup("redraw-others");
    let up = plotted(&h);
    let time = project(&h).workbooks().next().unwrap().sheets[0].column_by_name("t").unwrap().id;
    let mut layout = None;
    edit(&mut h, |p| {
        let id = p.add_layout();
        // The first value of "up".
        let name = p.workbook(book).unwrap().name.clone();
        let linked = LayoutContent::Text { text: format!("%([{name}]1,2,1)"), size: 20 };
        for (content, y) in
            [(LayoutContent::Graph { graph }, 0.05), (LayoutContent::Sheet { book, sheet: 0 }, 0.4), (linked, 0.75)]
        {
            p.layout_mut(id).unwrap().add_at(content, (0.1, y, 0.8, 0.2));
        }
        p.workbook_mut(book).unwrap().sheet_mut().set_cell_graph(time, 0, Some(graph));
        layout = Some(id);
    });
    let layout = layout.unwrap();
    menu(&mut h, "Window", "Tile Vertically");
    let pictures = |h: &Harness<'static, ArgosApp>| {
        let page = &h.state().layouts[&layout];
        [
            h.state().books[&book].cell_graph_picture(graph).expect("the graph in the cell"),
            page.picture_of(0).expect("the graph on the page"),
            page.picture_of(1).expect("the worksheet on the page"),
            page.picture_of(2).expect("the text on the page"),
        ]
    };
    let first = pictures(&h);
    set_cell(&mut h, unused, "5");
    assert_eq!(pictures(&h), first);
    set_cell(&mut h, up, "40");
    for (name, (now, was)) in
        ["cell", "graph item", "worksheet item", "linked text"].iter().zip(pictures(&h).iter().zip(first))
    {
        assert_ne!(*now, was, "{name}");
    }
}

#[test]
fn a_deleted_graph_leaves_no_picture_in_its_cell_and_undo_brings_it_back() {
    let (mut h, book, graph, _) = setup("redraw-deleted");
    let time = project(&h).workbooks().next().unwrap().sheets[0].column_by_name("t").unwrap().id;
    edit(&mut h, |p| {
        p.workbook_mut(book).unwrap().sheet_mut().set_cell_graph(time, 0, Some(graph));
    });
    assert!(h.state().books[&book].cell_graph_picture(graph).is_some(), "the graph in the cell");
    edit(&mut h, |p| {
        p.remove_window(graph);
    });
    assert!(h.state().books[&book].cell_graph_picture(graph).is_none(), "a deleted graph shows no picture");
    h.state_mut().doc.undo();
    settle(&mut h);
    assert!(h.state().books[&book].cell_graph_picture(graph).is_some(), "Undo brings the picture back");
}

#[test]
fn a_deleted_graphs_cell_menu_still_removes_the_graph_from_the_cell() {
    let (mut h, book, graph, _) = setup("redraw-deleted-menu");
    let time = project(&h).workbooks().next().unwrap().sheets[0].column_by_name("t").unwrap().id;
    edit(&mut h, |p| {
        p.workbook_mut(book).unwrap().sheet_mut().set_cell_graph(time, 0, Some(graph));
    });
    edit(&mut h, |p| {
        p.remove_window(graph);
    });
    // The cell keeps its reference to the deleted graph, so the cell menu still offers Remove Graph (T827).
    assert_eq!(project(&h).workbook(book).unwrap().sheets[0].cell_graph(time, 0), Some(graph));
    let menu = menus::cell_menu_for((time, 0), menus::CellState { graph: true, ..Default::default() });
    let remove = menu.iter().find_map(|e| match e {
        menus::Entry::Item(i) if i.label == "Remove Graph" => i.cmd.clone(),
        _ => None,
    });
    let action = menus::resolve(&remove.expect("Remove Graph"), &h.state().menu_context()).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheets[0].cell_graph(time, 0), None);
}

#[test]
fn graph_sheets_and_report_figures_are_drawn_again_only_for_what_they_show() {
    let (mut h, book, graph, unused) = setup("redraw-sheet");
    let up = plotted(&h);
    let mut notes = None;
    edit(&mut h, |p| {
        let b = p.workbook_mut(book).unwrap();
        b.active_sheet = b.add_graph_sheet(graph, "Graph1");
        let id = p.add_notes();
        let name = p.graph(graph).unwrap().name.clone();
        p.notes_mut(id).unwrap().text = format!("![A figure]({name})");
        notes = Some(id);
    });
    let notes = notes.unwrap();
    h.state_mut().workspace.activate(notes);
    settle(&mut h);
    h.state_mut().notes.entry(notes).or_default().preview = true;
    menu(&mut h, "Window", "Tile Vertically");
    let pictures = |h: &Harness<'static, ArgosApp>| {
        [
            h.state().books[&book].graph_sheet_picture(graph).expect("the graph sheet"),
            h.state().notes[&notes].figure_picture(graph).expect("the figure"),
        ]
    };
    let first = pictures(&h);
    set_cell(&mut h, unused, "5");
    assert_eq!(pictures(&h), first);
    set_cell(&mut h, up, "40");
    for (name, (now, was)) in ["graph sheet", "figure"].iter().zip(pictures(&h).iter().zip(first)) {
        assert_ne!(*now, was, "{name}");
    }
}

/// The graph pictures painted in the last frame, by the name their texture was loaded under.
fn painted_graphs(h: &Harness<'static, ArgosApp>) -> std::collections::BTreeSet<String> {
    let shapes = h.output().shapes.clone();
    let meshes = h.ctx.tessellate(shapes, h.output().pixels_per_point);
    let textures = h.ctx.tex_manager();
    let textures = textures.read();
    meshes
        .iter()
        .filter_map(|m| match &m.primitive {
            eframe::egui::epaint::Primitive::Mesh(mesh) => textures.meta(mesh.texture_id),
            _ => None,
        })
        .filter(|meta| meta.name.starts_with("graph-"))
        .map(|meta| meta.name.clone())
        .collect()
}

#[test]
fn a_graph_sheet_moved_or_deleted_does_not_leave_its_picture_to_another() {
    let (mut h, book, first, _) = setup("redraw-two-sheets");
    let up = plotted(&h);
    let (mut second, mut report) = (None, None);
    edit(&mut h, |p| {
        second = Some(p.plot_columns(argos_core::template::Template::Scatter, &[up]).unwrap());
        let id = p.add_workbook("Report");
        let b = p.workbook_mut(id).unwrap();
        let at = b.add_graph_sheet(first, "First");
        b.add_graph_sheet(second.unwrap(), "Second");
        b.active_sheet = at;
        report = Some(id);
    });
    let (second, report) = (second.unwrap(), report.unwrap());
    // Only the graph sheet paints a graph.
    for id in [first, second] {
        h.state_mut().workspace.hide(id);
    }
    h.state_mut().workspace.activate(report);
    settle(&mut h);
    let sheet = project(&h).workbook(report).unwrap().active_sheet;
    let name = |g: WindowId| std::collections::BTreeSet::from([format!("graph-{}", g.0)]);
    assert_eq!(painted_graphs(&h), name(first));
    assert_ne!(book, report);

    // The second graph sheet takes the place of the first: moved in front of it, then the first deleted.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::MoveSheet { book: report, from: sheet + 1, to: sheet }, &ctx);
    h.state_mut().doc.apply("Test edit", |p| p.workbook_mut(report).unwrap().active_sheet = sheet);
    settle(&mut h);
    assert_eq!(painted_graphs(&h), name(second), "moved");
    h.state_mut().doc.undo();
    settle(&mut h);
    h.state_mut().doc.apply("Test edit", |p| p.workbook_mut(report).unwrap().active_sheet = sheet);
    settle(&mut h);
    assert_eq!(painted_graphs(&h), name(first), "undone");
    h.state_mut().apply(Action::Sheet { book: report, op: SheetOp::Delete }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(report).unwrap().active_sheet, sheet);
    assert_eq!(painted_graphs(&h), name(second), "deleted");
}

#[test]
fn a_report_figure_is_drawn_again_at_another_interface_scale() {
    let (mut h, _, graph, _) = setup("redraw-figure-scale");
    // Wide enough that the figure is as wide as it gets (480 points) at both scales.
    h.set_size(eframe::egui::vec2(1800.0, 1200.0));
    let mut notes = None;
    edit(&mut h, |p| {
        let id = p.add_notes();
        let name = p.graph(graph).unwrap().name.clone();
        p.notes_mut(id).unwrap().text = format!("![A figure]({name})");
        notes = Some(id);
    });
    let notes = notes.unwrap();
    h.state_mut().workspace.activate(notes);
    settle(&mut h);
    h.state_mut().notes.entry(notes).or_default().preview = true;
    h.state_mut().workspace.toggle_maximise(notes);
    settle(&mut h);
    let width = |h: &Harness<'static, ArgosApp>| {
        let id = h.state().notes[&notes].figure_picture(graph).expect("the figure");
        h.ctx.tex_manager().read().meta(id).expect("its texture").size[0]
    };
    let before = width(&h) as f32 / h.ctx.pixels_per_point();
    h.ctx.set_zoom_factor(1.5);
    settle(&mut h);
    let after = width(&h) as f32 / h.ctx.pixels_per_point();
    assert!((before - after).abs() < 1.0, "as sharp as before: {before} and {after} points");
}
