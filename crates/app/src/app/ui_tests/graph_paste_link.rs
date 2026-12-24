//! Edit > Paste Link and Paste Link Transpose in a graph, and Paste Link in the Text window (T756).

use super::*;
use crate::actions::{CellOp, CopyKind};
use argos_core::graph::TextLabel;

fn copy(h: &mut Harness<'static, ArgosApp>, from: (usize, usize), to: (usize, usize), op: CellOp) {
    let ctx = h.ctx.clone();
    let book = project(h).workbooks().next().unwrap().id;
    let source = sheet(h).clone();
    h.state_mut().books.entry(book).or_default().select_cells(&source, from, to);
    h.state_mut().apply(Action::Cells { book, op }, &ctx);
    settle(h);
}

fn graph(h: &Harness<'static, ArgosApp>) -> WindowId {
    project(h).graphs().next().unwrap().id
}

fn labels(h: &Harness<'static, ArgosApp>) -> Vec<TextLabel> {
    project(h).graph(graph(h)).unwrap().layers[0].labels.clone()
}

/// The text a label shows on the page.
fn shown(h: &Harness<'static, ArgosApp>, label: &TextLabel) -> String {
    project(h).resolve_label_links(&label.text, label.table).into_owned()
}

#[test]
fn paste_link_puts_a_copied_cell_on_the_graph_and_the_text_follows_it() {
    let mut h = start(vec![data_file("graph-link-cell")]);
    let ctx = h.ctx.clone();
    click(&mut h, "Edit");
    assert!(!entry_enabled(&h, "Paste Link") && !entry_enabled(&h, "Paste Link Transpose"), "nothing is copied");
    close_menus(&mut h);
    let before = labels(&h).len();

    copy(&mut h, (1, 0), (1, 0), CellOp::Copy(CopyKind::Plain));
    menu(&mut h, "Edit", "Paste Link");
    let all = labels(&h);
    assert_eq!(all.len(), before + 1);
    let label = all.last().unwrap();
    let book = project(&h).workbooks().next().unwrap().name.clone();
    let sheet_name = sheet(&h).name.clone();
    assert!(!label.table);
    assert_eq!(project(&h).resolve_label_links(&format!("%([{book}]\"{sheet_name}\",B,1,W)"), false), "2.5");
    assert_eq!(shown(&h, label), "2.5");
    assert_eq!(h.state().doc.undo_label(), Some("Paste Link"));

    // The text follows the cell, and its undo.
    let b = column_id(&h, "B");
    let drawn = |h: &Harness<'static, ArgosApp>| argos_plot::render_svg(project(h), graph(h)).unwrap();
    assert!(!drawn(&h).contains("77.25"));
    h.state_mut().apply(Action::SetCell { column: b, row: 0, text: "77.25".into() }, &ctx);
    settle(&mut h);
    assert!(drawn(&h).contains("77.25"), "the drawn graph shows the new value");
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(shown(&h, &labels(&h)[before]), "2.5");
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(labels(&h).len(), before, "one undo step for the paste");

    // A Cut leaves nothing to link to.
    copy(&mut h, (1, 1), (1, 1), CellOp::Cut);
    click(&mut h, "Edit");
    assert!(!entry_enabled(&h, "Paste Link"));
}

#[test]
fn a_copied_block_becomes_a_linked_table_as_copied_or_transposed() {
    let mut h = start(vec![data_file("graph-link-table")]);
    let ctx = h.ctx.clone();
    let id = graph(&h);
    copy(&mut h, (1, 0), (2, 2), CellOp::Copy(CopyKind::Plain));
    menu(&mut h, "Edit", "Paste Link");
    let table = labels(&h).pop().unwrap();
    assert!(table.table);
    assert_eq!(shown(&h, &table), "2.5\t30.5\n4.5\t20.5\n6.5\t10.5");
    // The page's right-click menu puts it at the clicked point.
    let entries = menus::graph_page_menu(0, (100.0, 80.0));
    assert!(entries.iter().any(|e| matches!(e, menus::Entry::Item(i) if i.label == "Paste Link Transpose"
        && i.cmd == Some(menus::Cmd::PasteLinkInGraph { at: Some((0, (100.0, 80.0))), transpose: true }))));
    h.state_mut().apply(Action::PasteLinkInGraph { graph: id, at: Some((0, (100.0, 80.0))), transpose: true }, &ctx);
    settle(&mut h);
    let turned = labels(&h).pop().unwrap();
    assert_eq!(shown(&h, &turned), "2.5\t4.5\t6.5\n30.5\t20.5\t10.5");
    assert_eq!(h.state().doc.undo_label(), Some("Paste Link Transpose"));
    let g = project(&h).graph(id).unwrap();
    let f = g.absolute_frame(0).unwrap();
    let page = ((f.left + turned.x * f.width) * g.page.width_pt, (f.top + turned.y * f.height) * g.page.height_pt);
    assert!((page.0 - 100.0).abs() < 1e-6 && (page.1 - 80.0).abs() < 1e-6, "{page:?}");

    // Too many cells: said, and nothing pasted.
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Long column", |p| {
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 2000])).unwrap();
    });
    let (count, step) = (labels(&h).len(), h.state().doc.revision());
    copy(&mut h, (3, 0), (3, 1999), CellOp::Copy(CopyKind::Plain));
    menu(&mut h, "Edit", "Paste Link");
    assert_eq!((labels(&h).len(), h.state().doc.revision()), (count, step));
    assert!(h.state().status.contains("2000 cells"), "{}", h.state().status);
}

#[test]
fn paste_link_in_the_text_window_inserts_the_cell_at_the_caret() {
    let mut h = start(vec![data_file("graph-link-text")]);
    let ctx = h.ctx.clone();
    let id = graph(&h);
    let count = labels(&h).len();
    h.state_mut().doc.apply("Label", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        let font = l.new_label_font();
        l.labels.push(TextLabel::new("E = ", 0.3, 0.3, font));
    });
    h.state_mut().apply(Action::EditText { graph: id, layer: 0, label: count }, &ctx);
    settle(&mut h);
    assert!(is_disabled(&h, "Paste Link"), "no cell is copied");
    h.state_mut().text_dialog = None;
    copy(&mut h, (1, 0), (1, 1), CellOp::Copy(CopyKind::Plain));
    h.state_mut().apply(Action::EditText { graph: id, layer: 0, label: count }, &ctx);
    settle(&mut h);
    assert!(is_disabled(&h, "Paste Link"), "one cell only");
    h.state_mut().text_dialog = None;
    copy(&mut h, (1, 1), (1, 1), CellOp::Copy(CopyKind::Plain));
    h.state_mut().apply(Action::EditText { graph: id, layer: 0, label: count }, &ctx);
    settle(&mut h);
    click(&mut h, "Paste Link");
    // The caret stays behind the link.
    h.event(egui::Event::Text(" V".into()));
    settle(&mut h);
    click(&mut h, "OK");
    let label = labels(&h)[count].clone();
    assert!(label.text.starts_with("E = %([") && label.text.ends_with(",B,2,W) V"), "{}", label.text);
    assert_eq!(shown(&h, &label), "E = 4.5 V");
}

#[test]
fn a_copied_or_cut_column_label_is_nothing_to_link_to() {
    let mut h = start(vec![data_file("graph-link-label-cell")]);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    let c = column_id(&h, "C");
    let count = labels(&h).len();
    for op in [CellOp::Copy(CopyKind::Plain), CellOp::Cut] {
        copy(&mut h, (1, 0), (1, 0), CellOp::Copy(CopyKind::Plain));
        click(&mut h, "Edit");
        assert!(entry_enabled(&h, "Paste Link"), "a data cell is copied");
        close_menus(&mut h);
        h.state_mut().books.get_mut(&book).unwrap().sel = Sel::Label { column: c, row: LabelRow::LongName };
        h.state_mut().apply(Action::Cells { book, op: op.clone() }, &ctx);
        settle(&mut h);
        assert_eq!(h.state().copied, "down", "the label was copied: {op:?}");
        click(&mut h, "Edit");
        assert!(!entry_enabled(&h, "Paste Link") && !entry_enabled(&h, "Paste Link Transpose"), "{op:?}");
        close_menus(&mut h);
        assert!(crate::cell_link_clip::single(project(&h)).is_none(), "the Text window's Paste Link: {op:?}");
    }
    assert_eq!(labels(&h).len(), count);
}

#[test]
fn paste_link_is_grey_while_a_copied_column_is_gone_and_an_empty_cell_is_refused() {
    let mut h = start(vec![data_file("graph-link-gone")]);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    let live = |h: &mut Harness<'static, ArgosApp>| {
        click(h, "Edit");
        let live = entry_enabled(h, "Paste Link");
        close_menus(h);
        live
    };
    let add = |h: &mut Harness<'static, ArgosApp>| {
        let add = |p: &mut Project| p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![8.0, f64::NAN]));
        h.state_mut().doc.edit("Add column", add).unwrap();
        settle(h);
    };
    add(&mut h);
    copy(&mut h, (3, 0), (3, 0), CellOp::Copy(CopyKind::Plain));
    assert!(live(&mut h));
    // Undo takes the column away; another new column is not the one that was copied.
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert!(!live(&mut h), "the copied column is gone");
    h.state_mut().apply(Action::Redo, &ctx);
    settle(&mut h);
    assert!(live(&mut h), "it is back");
    h.state_mut().apply(Action::Undo, &ctx);
    add(&mut h);
    assert!(!live(&mut h), "a new column is another one");

    // A row past the end of the data shows nothing.
    let (count, revision) = (labels(&h).len(), h.state().doc.revision());
    copy(&mut h, (3, 3), (3, 3), CellOp::Copy(CopyKind::Plain));
    menu(&mut h, "Edit", "Paste Link");
    assert_eq!((labels(&h).len(), h.state().doc.revision()), (count, revision));
    assert!(h.state().status.contains("cell is empty"), "{}", h.state().status);

    // A graph without a layer has no place for a text.
    let id = graph(&h);
    h.state_mut().doc.apply("No layer", |p| p.graph_mut(id).unwrap().layers.clear());
    settle(&mut h);
    assert!(!live(&mut h), "no layer");
}
