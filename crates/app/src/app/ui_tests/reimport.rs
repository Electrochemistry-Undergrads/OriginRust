//! File > Import > Re-Import Directly (T98, workbook-model.md "Re-Import").

use super::*;

#[test]
fn reimport_directly_reads_the_changed_file_into_the_same_columns() {
    let path = data_file("reimport");
    let mut h = start(vec![path.clone()]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let b = column_id(&h, "B");
    let menu = h.state().menu_context();
    assert!(crate::menus::resolve(&crate::menus::Cmd::Reimport(false), &menu).is_ok(), "an imported book");
    // The file changes: new values, one row more and a fourth column.
    std::fs::write(&path, "t,up,down,extra\n1,3.5,30.5,9\n2,5.5,20.5,9\n3,7.5,10.5,9\n4,9.5,0.5,9\n5,11.5,-9.5,9\n")
        .unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Reimport { book, choose: false }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).column(b).unwrap().numeric().unwrap(), [3.5, 5.5, 7.5, 9.5, 11.5]);
    assert_eq!(project(&h).workbook(book).unwrap().sheet().columns.len(), 3, "the extra column is not added");
    assert_eq!(h.state().doc.undo_label(), Some("Re-import"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).column(b).unwrap().numeric().unwrap(), [2.5, 4.5, 6.5, 8.5]);
}

#[test]
fn reimport_directly_reuses_ascii_options_after_project_reload() {
    let path = csv_file("reimport-options", "source", "Metadata\nx;y\n1;2\n2;7\n3;15\n");
    let saved = path.with_file_name("saved-import.argos");
    let mut h = start(vec![]);
    h.state_mut().start_import(Some(vec![path.clone()]), ImportPick::Single);
    settle(&mut h);
    h.state_mut().import.as_mut().unwrap().edit_options(|kind, opts, _| {
        *kind = argos_io::ImportKind::Ascii;
        opts.delimiter = argos_io::ascii::Delimiter::Semicolon;
        opts.header_lines = Some(2);
        opts.long_name_line = Some(2);
        opts.rows.first = 2;
        opts.rows.last = 2;
    });
    settle(&mut h);
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let (book, y) = (b.id, b.sheet().columns[1].id);
    assert_eq!(b.sheet().columns[1].numeric().unwrap(), [7.0]);
    argos_io::project_file::save(project(&h), &saved).unwrap();

    std::fs::write(&path, "New metadata\nx;y\n1;20\n2;70\n3;150\n").unwrap();
    let mut h = start(vec![saved]);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Reimport { book, choose: false }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).column(y).unwrap().numeric().unwrap(), [70.0]);
    assert_eq!(project(&h).column(y).unwrap().long_name, "y");
    assert_eq!(h.state().doc.undo_label(), Some("Re-import"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).column(y).unwrap().numeric().unwrap(), [7.0]);
}

#[test]
fn reimport_with_changed_options_starts_from_the_saved_settings_and_keeps_the_new_ones() {
    // T98: Re-Import... opens the import window with the book's own settings (semicolons, two header lines,
    // the second row only); changing them re-reads the file into the same columns, one undo step.
    let path = csv_file("reimport-change", "source", "Metadata\nx;y\n1;2\n2;7\n3;15\n");
    let mut h = start(vec![]);
    h.state_mut().start_import(Some(vec![path.clone()]), ImportPick::Single);
    settle(&mut h);
    h.state_mut().import.as_mut().unwrap().edit_options(|kind, opts, _| {
        *kind = argos_io::ImportKind::Ascii;
        opts.delimiter = argos_io::ascii::Delimiter::Semicolon;
        opts.header_lines = Some(2);
        opts.long_name_line = Some(2);
        opts.rows.first = 2;
        opts.rows.last = 2;
    });
    settle(&mut h);
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let (book, y) = (b.id, b.sheet().columns[1].id);
    assert_eq!(project(&h).column(y).unwrap().numeric().unwrap(), [7.0]);
    // The first import's notes (a header line not imported) are closed.
    h.state_mut().message = None;

    // The file is where it was: the window opens on it at once, as Origin's.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Reimport { book, choose: true }, &ctx);
    settle(&mut h);
    let d = h.state().import.as_ref().expect("the import window");
    assert_eq!(d.reimport_into, Some(book));
    assert_eq!(d.delimiter(), argos_io::ascii::Delimiter::Semicolon, "the saved settings, not <last used>");
    // All rows this time.
    h.state_mut().import.as_mut().unwrap().edit_options(|_, opts, _| {
        opts.rows.first = 1;
        opts.rows.last = 0;
    });
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().import.is_none());
    assert_eq!(project(&h).workbooks().count(), 1, "no new book");
    assert_eq!(project(&h).column(y).unwrap().numeric().unwrap(), [2.0, 7.0, 15.0]);
    assert_eq!(h.state().doc.undo_label(), Some("Re-import"));
    assert!(h.state().status.starts_with("Re-imported"), "{}", h.state().status);
    // The changed settings are kept: Re-Import Directly reads all rows again.
    std::fs::write(&path, "Metadata\nx;y\n1;3\n2;8\n").unwrap();
    h.state_mut().apply(Action::Reimport { book, choose: false }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).column(y).unwrap().numeric().unwrap(), [3.0, 8.0]);
    h.state_mut().apply(Action::Undo, &ctx);
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).column(y).unwrap().numeric().unwrap(), [7.0]);
}

#[test]
fn a_book_made_in_argos_has_no_reimport() {
    let mut h = start(vec![]);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NewWorkbook, &ctx);
    settle(&mut h);
    let menu = h.state().menu_context();
    assert!(crate::menus::resolve(&crate::menus::Cmd::Reimport(false), &menu).is_err());
}

#[test]
fn books_of_the_other_importers_reimport_too() {
    // A JCAMP-DX spectrum (one of the importers after T646): Re-Import Directly reads the changed file again.
    let dir = std::env::temp_dir().join(format!("argos-reimport-jdx-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("spec.jdx");
    let write = |y: [f64; 2]| {
        let text = format!(
            "##TITLE=spec\n##JCAMP-DX=4.24\n##DATA TYPE=INFRARED SPECTRUM\n##XUNITS=1/CM\n##YUNITS=ABSORBANCE\n\
             ##NPOINTS=2\n##XYPOINTS=(XY..XY)\n1,{}\n2,{}\n##END=\n",
            y[0], y[1]
        );
        std::fs::write(&path, text).unwrap();
    };
    write([0.5, 0.25]);
    let mut h = start(vec![path.clone()]);
    settle(&mut h);
    let book = h.state().books.keys().next().copied().unwrap();
    let wb = project(&h).workbook(book).unwrap();
    assert_eq!(wb.source.as_ref().unwrap().importer, "jcamp");
    let label = format!("{} - {}", wb.name, wb.long_name);
    show_window(&mut h, &label);
    let ys = |h: &Harness<'static, ArgosApp>| {
        project(h).workbook(book).unwrap().sheet().columns[1].numeric().unwrap().to_vec()
    };
    assert_eq!(ys(&h), [0.5, 0.25]);
    let menu = h.state().menu_context();
    assert!(crate::menus::resolve(&crate::menus::Cmd::Reimport(false), &menu).is_ok(), "an imported spectrum");
    write([0.75, 0.125]);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Reimport { book, choose: false }, &ctx);
    settle(&mut h);
    assert_eq!(ys(&h), [0.75, 0.125]);
}

#[test]
fn vamas_xps_books_reimport_all_spectra_and_undo() {
    let dir = std::env::temp_dir().join(format!("argos-reimport-vamas-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("xps.vms");
    let original = include_str!("../../../../io/tests/fixtures/vamas/xps.vms");
    std::fs::write(&path, original).unwrap();
    let mut h = start(vec![path.clone()]);
    settle(&mut h);
    let book = h.state().books.keys().next().copied().unwrap();
    let wb = project(&h).workbook(book).unwrap();
    assert_eq!(wb.source.as_ref().unwrap().importer, "vamas");
    assert_eq!(wb.sheets.len(), 2);
    let label = format!("{} - {}", wb.name, wb.long_name);
    show_window(&mut h, &label);
    let menu = h.state().menu_context();
    assert!(crate::menus::resolve(&crate::menus::Cmd::Reimport(false), &menu).is_ok());
    let ys = |h: &Harness<'static, ArgosApp>| {
        project(h).workbook(book).unwrap().sheets[0].columns[1].numeric().unwrap().to_vec()
    };
    assert_eq!(ys(&h), [10.0, 20.0, 30.0]);
    // Only the first block's signal changes; all spectra still come from this source.
    let changed = original.replacen("\n10\n1\n20\n", "\n11\n1\n20\n", 1);
    assert_ne!(changed, original);
    std::fs::write(&path, changed).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Reimport { book, choose: false }, &ctx);
    settle(&mut h);
    assert_eq!(ys(&h), [11.0, 20.0, 30.0]);
    assert_eq!(project(&h).workbook(book).unwrap().sheets.len(), 2);
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(ys(&h), [10.0, 20.0, 30.0]);
}
