//! The column header's Copy Columns to... (T89, workbook-model.md "Copy Columns to").

use super::*;

#[test]
fn copy_columns_go_to_a_new_sheet_of_the_book_by_default() {
    // Origin 2016's colcopy with no destination (<new>!<new>) adds a sheet to the source's book
    // (measured 2026-12-02, re-workspace/scratch/t89/c8).
    let mut h = start(vec![data_file("copy-columns-sheet")]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = column_id(&h, "B");
    let book = project(&h).workbooks().next().unwrap().id;
    let books = project(&h).workbooks().count();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::CopyColumnsTo(vec![b]), &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(project(&h).workbooks().count(), books, "no new book");
    let wb = project(&h).workbook(book).unwrap();
    assert_eq!(wb.sheets.len(), 2, "a second sheet in the source's book");
    assert!(wb.sheets[1].name.starts_with("Sheet"), "{}", wb.sheets[1].name);
    assert_eq!(wb.sheets[1].columns[0].numeric().unwrap(), [2.5, 4.5, 6.5, 8.5]);
}

#[test]
fn copy_columns_to_a_new_book_in_one_undo_step() {
    let mut h = start(vec![data_file("copy-columns")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (b, c) = (column_id(&h, "B"), column_id(&h, "C"));
    let books = project(&h).workbooks().count();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::CopyColumnsTo(vec![b, c]), &ctx);
    settle(&mut h);
    assert!(h.state().copy_columns.is_some(), "the window opened");
    click(&mut h, "New book");
    click(&mut h, "OK");
    assert!(h.state().copy_columns.is_none(), "OK copies and closes");
    assert_eq!(project(&h).workbooks().count(), books + 1);
    let new = project(&h).workbooks().last().unwrap();
    let cols: Vec<(String, Vec<f64>)> =
        new.sheets[0].columns.iter().map(|c| (c.short_name.clone(), c.numeric().unwrap().to_vec())).collect();
    assert_eq!(cols, [("A".to_string(), vec![2.5, 4.5, 6.5, 8.5]), ("B".to_string(), vec![30.5, 20.5, 10.5, 0.5])]);
    assert_eq!(h.state().doc.undo_label(), Some("Copy columns"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().count(), books);
}

#[test]
fn column_copy_dialog_ignores_filtered_rows_by_default_and_can_include_them() {
    let mut h = start(vec![data_file("copy-columns-visible")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.edit("Filter rows", |p| p.set_row_filter(book, 0, "col(A) != 2")).unwrap();
    settle(&mut h);
    let source = project(&h).workbook(book).unwrap().clone();
    let open_copy = |h: &mut Harness<'static, ArgosApp>| {
        show_window(h, "Book1 - sample.csv");
        right_click_text(h, "B(Y1)");
        menu_entry(h, "Copy Columns to...").click();
        settle(h);
        assert!(h.query_by_label("Ignore Hidden Rows").is_some());
        click(h, "New book");
    };
    let copied = |h: &Harness<'static, ArgosApp>| {
        project(h).workbooks().last().unwrap().sheets[0].columns[0].numeric().unwrap().to_vec()
    };

    open_copy(&mut h);
    click(&mut h, "OK");
    assert_eq!(copied(&h), [2.5, 6.5, 8.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Copy columns"));
    assert_eq!(project(&h).workbook(book), Some(&source));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().count(), 1);

    open_copy(&mut h);
    click(&mut h, "Ignore Hidden Rows");
    click(&mut h, "OK");
    assert_eq!(copied(&h), [2.5, 4.5, 6.5, 8.5]);
    assert_eq!(project(&h).workbook(book), Some(&source));
}

/// The window's check box with this label (the worksheet's own label rows also say "Long Name" and "Units").
fn copy_box<'a>(h: &'a Harness<'static, ArgosApp>, label: &'a str) -> Option<egui_kittest::Node<'a>> {
    h.query(By::new().role(egui::accesskit::Role::CheckBox).label(label))
}

#[test]
fn copy_columns_window_follows_origins_control_order() {
    // Origin's Copy Columns to: Copy Data, Copy Format, Ignore Hidden Rows, then the collapsed Copy Labels group
    // (Long Name, Units, Comments, Parameters, User-Defined Parameters). With Copy Data cleared Ignore Hidden
    // Rows stays enabled (measured 2026-12-12, re-workspace/scratch/t89-copycols/dlg2 and dlg3).
    let mut h = start(vec![data_file("copy-columns-layout")]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = column_id(&h, "B");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::CopyColumnsTo(vec![b]), &ctx);
    settle(&mut h);
    for label in ["Copy Data", "Copy Format", "Ignore Hidden Rows"] {
        assert!(copy_box(&h, label).is_some(), "{label}");
    }
    assert!(h.query_by_label("Copy Labels").is_some());
    assert!(copy_box(&h, "Long Name").is_none(), "Copy Labels starts collapsed");
    click(&mut h, "Copy Labels");
    for label in ["Long Name", "Units", "Comments", "Parameters", "User-Defined Parameters"] {
        assert!(copy_box(&h, label).is_some(), "{label}");
    }
    let disabled = |h: &Harness<'static, ArgosApp>, l: &str| copy_box(h, l).unwrap().accesskit_node().is_disabled();
    assert!(disabled(&h, "Parameters"), "Argos has no system Parameters row");
    assert!(!disabled(&h, "User-Defined Parameters"));
    h.get(By::new().role(egui::accesskit::Role::CheckBox).label("Copy Data")).click();
    settle(&mut h);
    assert!(!disabled(&h, "Ignore Hidden Rows"), "Origin keeps it enabled without Copy Data");
}
