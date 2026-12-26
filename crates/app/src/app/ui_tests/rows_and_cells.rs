//! Rows that move, cells that are written over, and mirrors that are not sorted (T821).

use super::*;
use crate::actions::{CellOp, SheetOp};

/// Fill and Replace end the formula of a cell, also where they write the value it shows; Clear does too.
#[test]
fn fill_replace_and_clear_end_a_cell_formula() {
    let mut h = start(vec![data_file("rows-and-cells")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let (a, b) = {
        let s = &project(&h).workbook(book).unwrap().sheets[0];
        (s.columns[0].id, s.columns[1].id)
    };
    let ctx = h.ctx.clone();
    let value = |h: &Harness<'static, ArgosApp>| project(h).column(b).unwrap().cell_text(0);
    let cell_b1 = |h: &mut Harness<'static, ArgosApp>| {
        let sheet = project(h).workbook(book).unwrap().sheets[0].clone();
        h.state_mut().books.get_mut(&book).unwrap().select_cells(&sheet, (1, 0), (1, 0));
    };
    type Write = fn(&mut Harness<'static, ArgosApp>, argos_core::WindowId, &egui::Context);
    let writes: [(Write, &str); 3] = [
        (|h, book, ctx| h.state_mut().apply(Action::Cells { book, op: CellOp::Fill("8".into()) }, ctx), "8"),
        (|h, book, ctx| h.state_mut().apply(Action::Cells { book, op: CellOp::Clear }, ctx), "--"),
        (
            |h, _, _| {
                settle(h);
                ctrl(h, egui::Key::H);
                for label in ["Find what (Enter -- for missing value):", "Replace with:"] {
                    h.get_by_label(label).focus();
                    settle(h);
                    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
                    h.event(egui::Event::Text("8".into()));
                    settle(h);
                }
                click(h, "Replace All");
            },
            "8",
        ),
    ];
    for (write, want) in writes {
        h.state_mut().apply(Action::SetCell { column: a, row: 0, text: "4".into() }, &ctx);
        h.state_mut().apply(Action::SetCell { column: b, row: 0, text: "=A1*2".into() }, &ctx);
        assert_eq!((value(&h).as_str(), project(&h).cell_formula(b, 0)), ("8", Some("A1*2")));
        cell_b1(&mut h);
        write(&mut h, book, &ctx);
        settle(&mut h);
        assert_eq!((value(&h).as_str(), project(&h).cell_formula(b, 0)), (want, None));
        h.state_mut().apply(Action::SetCell { column: a, row: 0, text: "6".into() }, &ctx);
        assert_eq!(value(&h), want, "what was written stays");
    }
}

/// Every sort and the row filter say why a mirror sheet keeps its order, and leave it as it is.
#[test]
fn a_mirror_sheet_says_where_to_sort_it() {
    let mut h = start(vec![data_file("mirror-sort")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Sheet { book, op: SheetOp::Mirror }, &ctx);
    settle(&mut h);
    let sheets = &project(&h).workbook(book).unwrap().sheets;
    let source = format!("[Book1]{}", sheets[0].name);
    let columns: Vec<_> = sheets[1].columns.iter().map(|c| c.id).collect();
    let before = project(&h).clone();
    for action in [
        Action::SortSheet { column: columns[0], descending: true },
        Action::SortColumns { columns: columns[..2].to_vec(), descending: true },
        Action::SortRange { columns: columns[..2].to_vec(), descending: true },
    ] {
        h.state_mut().apply(action, &ctx);
        let (title, text) = h.state_mut().message.take().expect("a message");
        assert!(title.starts_with("Could not sort") && text.contains(&source), "{title}: {text}");
        assert!(project(&h) == &before);
        assert_eq!(h.state().doc.undo_label(), Some("Mirror sheet"));
    }
}

/// Re-Import keeps a formula beside the file's columns, ends one where the file has a value, and says so.
#[test]
fn re_import_says_that_it_ended_a_formula() {
    let mut h = start(vec![data_file("rows-reimport")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().doc.apply("Add column", |p| {
        let data = argos_core::ColumnData::numeric(vec![]);
        p.add_column(book, 0, argos_core::Designation::Y, data).unwrap();
    });
    let columns: Vec<_> = project(&h).workbook(book).unwrap().sheets[0].columns.iter().map(|c| c.id).collect();
    let (b, own) = (columns[1], *columns.last().unwrap());
    for (column, text) in [(b, "=1+1"), (own, "=sum(A1:A4)")] {
        h.state_mut().apply(Action::SetCell { column, row: 0, text: text.into() }, &ctx);
    }
    h.state_mut().apply(Action::Reimport { book, choose: false }, &ctx);
    settle(&mut h);
    let status = h.state().status.clone();
    assert!(status.contains("1 cell link(s) or formula(s) ended"), "{status}");
    let shown = |c| project(&h).column(c).unwrap().cell_text(0);
    assert_eq!((shown(b).as_str(), shown(own).as_str()), ("2.5", "10"));
    assert_eq!((project(&h).cell_formula(b, 0), project(&h).cell_formula(own, 0)), (None, Some("sum(A1:A4)")));
}
