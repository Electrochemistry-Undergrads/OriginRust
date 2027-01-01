//! File > New > Notes and the Notes window (T154).

use super::*;

#[test]
fn a_notes_window_is_made_typed_in_and_its_edit_is_one_undo_step() {
    let mut h = start(vec![data_file("notes-window")]);
    menu_path(&mut h, &["File", "New", "Notes"]);
    let notes: Vec<_> = project(&h).notes().map(|n| (n.id, n.name.clone())).collect();
    assert_eq!(notes.len(), 1);
    let (id, name) = notes[0].clone();
    assert_eq!(name, "Notes1");
    assert_eq!(h.state().doc.undo_label(), Some("New notes"));
    settle(&mut h);
    h.query_all_by_role(egui::accesskit::Role::MultilineTextInput).last().expect("the text box").focus();
    settle(&mut h);
    h.event(egui::Event::Text("hello notes".into()));
    settle(&mut h);
    assert_eq!(project(&h).notes_window(id).unwrap().text, "", "nothing is written while typing");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(project(&h).notes_window(id).unwrap().text, "hello notes", "written when the box lets go");
    assert_eq!(h.state().doc.undo_label(), Some("Edit notes"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).notes_window(id).unwrap().text, "", "one undo step");
    // The toolbar button makes another.
    let action = menus::resolve(&menus::Cmd::NewNotes, &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).notes().count(), 2);
}

#[test]
fn add_notes_as_sheet_makes_a_text_sheet_edited_in_place_of_the_grid() {
    let entries = menus::sheet_tab_menu(&argos_core::Worksheet::new("Sheet1"));
    assert!(entries.iter().any(|e| matches!(e, menus::Entry::Item(i)
        if i.label == "Add Notes as Sheet" && i.cmd == Some(menus::Cmd::Sheet(SheetOp::AddNotes)))));
    let mut h = start(vec![data_file("notes-sheet")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Sheet { book, op: SheetOp::AddNotes }, &ctx);
    settle(&mut h);
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets.len(), 2);
    assert_eq!((b.active_sheet, b.sheets[1].name.as_str()), (1, "Notes"));
    assert_eq!(b.sheets[1].notes_text.as_deref(), Some(""));
    assert!(
        h.output()
            .shapes
            .iter()
            .any(|clipped| matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "Type a note"))
    );
    assert_eq!(h.state().doc.undo_label(), Some("Add Notes as Sheet"));
    h.query_all_by_role(egui::accesskit::Role::MultilineTextInput).last().expect("the text box").focus();
    settle(&mut h);
    h.event(egui::Event::Text("run notes".into()));
    settle(&mut h);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheets[1].notes_text.as_deref(), Some("run notes"));
    assert_eq!(h.state().doc.undo_label(), Some("Edit notes"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheets[1].notes_text.as_deref(), Some(""));
}

#[test]
fn add_graph_as_sheet_shows_the_picked_graph_in_the_workbook() {
    let mut h = start(vec![data_file("graph-sheet")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let graph = project(&h).graphs().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Sheet { book, op: SheetOp::AddGraph }, &ctx);
    settle(&mut h);
    assert!(h.state().graph_sheet_picker.is_some(), "the picker is open");
    h.get_by_label("Add Graph as Sheet").get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().graph_sheet_picker.is_none());
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets.len(), 2);
    assert_eq!((b.active_sheet, b.sheets[1].graph_sheet), (1, Some(graph)));
    assert_eq!(b.sheets[1].name, "Graph1");
    assert_eq!(h.state().doc.undo_label(), Some("Add Graph as Sheet"));
    // The graph window stays; deleting it leaves the sheet with a note.
    h.state_mut().doc.apply("drop graph", |p| p.windows.retain(|w| w.id() != graph));
    settle(&mut h);
    assert!(h.query_by_label("The graph this sheet showed was deleted.").is_some());
}

#[test]
fn insert_graph_puts_a_picture_of_the_graph_in_the_cell() {
    let mut h = start(vec![data_file("cell-graph")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let graph = project(&h).graphs().next().unwrap().id;
    let b = project(&h).workbook(book).unwrap().sheets[0].columns[1].id;
    let menu = menus::cell_menu_for((b, 0), Default::default());
    assert!(menu.iter().any(|e| matches!(e, menus::Entry::Item(i)
        if i.label == "Insert Graph..." && i.cmd == Some(menus::Cmd::InsertCellGraph { column: b, row: 0 }))));
    assert!(!menu.iter().any(|e| matches!(e, menus::Entry::Item(i) if i.label == "Remove Graph")));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::PickCellGraph { column: b, row: 0 }, &ctx);
    settle(&mut h);
    h.get_by_label("Insert Graph").get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheets[0].cell_graph(b, 0), Some(graph));
    assert_eq!(h.state().doc.undo_label(), Some("Insert Graph"));
    let menu = menus::cell_menu_for((b, 0), menus::CellState { graph: true, ..Default::default() });
    let remove = menu.iter().find_map(|e| match e {
        menus::Entry::Item(i) if i.label == "Remove Graph" => i.cmd.clone(),
        _ => None,
    });
    let action = menus::resolve(&remove.expect("Remove Graph"), &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheets[0].cell_graph(b, 0), None);
    assert_eq!(h.state().doc.undo_label(), Some("Remove Graph"));
}

#[test]
fn insert_sparklines_draws_a_columns_line_in_the_cell() {
    let mut h = start(vec![data_file("cell-sparkline")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let (b, c) = {
        let s = &project(&h).workbook(book).unwrap().sheets[0];
        (s.columns[1].id, s.columns[2].id)
    };
    let menu = menus::cell_menu_for((b, 5), Default::default());
    assert!(menu.iter().any(|e| matches!(e, menus::Entry::Item(i)
        if i.label == "Insert Sparklines..." && i.cmd == Some(menus::Cmd::InsertCellSparkline { column: b, row: 5 }))));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::PickCellSparkline { column: b, row: 5 }, &ctx);
    settle(&mut h);
    click(&mut h, "C - down");
    h.get_by_label("Insert Sparklines").get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheets[0].cell_sparkline(b, 5), Some(c));
    assert_eq!(h.state().doc.undo_label(), Some("Insert Sparklines"));
    h.state_mut().apply(Action::SetCellSparkline { column: b, row: 5, source: None }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheets[0].cell_sparkline(b, 5), None);
    assert_eq!(h.state().doc.undo_label(), Some("Remove Sparkline"));
}

#[test]
fn a_png_picture_in_a_cell_is_kept_in_the_project_and_removed_again() {
    let mut h = start(vec![data_file("cell-image")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let b = project(&h).workbook(book).unwrap().sheets[0].columns[1].id;
    let menu = menus::cell_menu_for((b, 1), Default::default());
    assert!(menu.iter().any(|e| matches!(e, menus::Entry::Item(i)
        if i.label == "Insert Images from Files..." && i.cmd == Some(menus::Cmd::InsertCellImage { column: b, row: 1 }))));
    // A 2 x 1 PNG made here (the file picker is the system's).
    let mut png = Vec::new();
    image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255])
        .unwrap()
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let ctx = h.ctx.clone();
    let png = std::sync::Arc::new(png);
    h.state_mut().apply(Action::SetCellImage { column: b, row: 1, png: Some(png.clone()) }, &ctx);
    settle(&mut h);
    let held = project(&h).workbook(book).unwrap().sheets[0].cell_image(b, 1).map(|i| i.png.clone());
    assert_eq!(held, Some(png));
    assert_eq!(h.state().doc.undo_label(), Some("Insert Image"));
    let menu = menus::cell_menu_for((b, 1), menus::CellState { image: true, ..Default::default() });
    let remove = menu.iter().find_map(|e| match e {
        menus::Entry::Item(i) if i.label == "Remove Image" => i.cmd.clone(),
        _ => None,
    });
    let action = menus::resolve(&remove.expect("Remove Image"), &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert!(project(&h).workbook(book).unwrap().sheets[0].cell_image(b, 1).is_none());
}

#[test]
fn insert_arrow_draws_across_the_cell_and_the_row_number_inserts_a_graph() {
    let mut h = start(vec![data_file("cell-arrow")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let (a, b) = {
        let s = &project(&h).workbook(book).unwrap().sheets[0];
        (s.columns[0].id, s.columns[1].id)
    };
    let menu = menus::cell_menu_for((b, 2), Default::default());
    let double = menu.iter().find_map(|e| match e {
        menus::Entry::Submenu(s) if s.label == "Insert Arrow" => s.entries.iter().find_map(|e| match e {
            menus::Entry::Item(i) if i.label == "Double Arrow" => i.cmd.clone(),
            _ => None,
        }),
        _ => None,
    });
    let ctx = h.ctx.clone();
    let action = menus::resolve(&double.expect("Double Arrow"), &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    let arrow = project(&h).workbook(book).unwrap().sheets[0].cell_arrow(b, 2);
    assert!(arrow.is_some_and(|x| x.double));
    assert_eq!(h.state().doc.undo_label(), Some("Insert Arrow"));
    // The row number's Insert Graph... goes to the row's first visible cell.
    let row = menus::row_menu(Some((a, 3)));
    assert!(row.iter().any(|e| matches!(e, menus::Entry::Item(i)
        if i.label == "Insert Graph..." && i.cmd == Some(menus::Cmd::InsertCellGraph { column: a, row: 3 }))));
    assert!(menus::row_menu(None).iter().any(|e| matches!(e, menus::Entry::Item(i)
        if i.label == "Insert Graph..." && i.cmd.is_none())));
}

#[test]
fn set_data_style_rich_text_turns_on_for_the_selected_cells() {
    let mut h = start(vec![data_file("cell-rich-text")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let b = project(&h).workbook(book).unwrap().sheets[0].columns[1].id;
    h.state_mut().doc.apply("markup", |p| {
        p.column_mut(b).unwrap().data =
            argos_core::ColumnData::text(vec!["x\\+(2) \\b(bold)".into(), "a".into(), "b".into(), "c".into()]);
    });
    settle(&mut h);
    right_click_text(&mut h, "x\\+(2) \\b(bold)");
    let menu = menus::cell_menu_for((b, 0), Default::default());
    let rich = menu.iter().find_map(|e| match e {
        menus::Entry::Submenu(s) if s.label == "Set Data Style" => s.entries.iter().find_map(|e| match e {
            menus::Entry::Item(i) if i.label == "Rich Text" => i.cmd.clone(),
            _ => None,
        }),
        _ => None,
    });
    assert_eq!(rich, Some(menus::Cmd::SetRichText(true)));
    let ctx = h.ctx.clone();
    let action = menus::resolve(&menus::Cmd::SetRichText(true), &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Set Data Style"));
    let sheet = &project(&h).workbook(book).unwrap().sheets[0];
    assert!(sheet.format_index().resolve(sheet, b, 0).rich_text, "the right-clicked cell is rich text");
    assert!(h.query_by_label("x\\+(2) \\b(bold)").is_none(), "the markup is no longer shown as typed");
}

#[test]
fn set_data_style_float_turns_on_for_the_selected_cells() {
    let mut h = start(vec![data_file("cell-float")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let b = project(&h).workbook(book).unwrap().sheets[0].columns[1].id;
    let menu = menus::cell_menu_for((b, 0), Default::default());
    let float = menu.iter().find_map(|e| match e {
        menus::Entry::Submenu(s) if s.label == "Set Data Style" => s.entries.iter().find_map(|e| match e {
            menus::Entry::Item(i) if i.label == "Float" => i.cmd.clone(),
            _ => None,
        }),
        _ => None,
    });
    assert_eq!(float, Some(menus::Cmd::SetFloat(true)));
    click_text(&mut h, "2.5");
    let ctx = h.ctx.clone();
    let action = menus::resolve(&menus::Cmd::SetFloat(true), &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Set Data Style"));
    let sheet = &project(&h).workbook(book).unwrap().sheets[0];
    assert!(sheet.format_index().resolve(sheet, b, 0).float);
}

/// Writes a picture file of `format` (`w` x `h` pixels) into a folder of this test and returns its path.
fn picture_path(tag: &str, name: &str, w: u32, h: u32, format: image::ImageFormat) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-pictures-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    let img = image::DynamicImage::from(image::RgbImage::from_fn(w, h, |x, _| image::Rgb([x as u8, 90, 200])));
    let mut bytes = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut bytes), format).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn insert_images_from_files_puts_a_picture_object_on_the_graph() {
    let entries = menus::graph_page_menu(0, (100.0, 80.0));
    assert!(entries.iter().any(|e| matches!(e, menus::Entry::Item(i)
        if i.label == "Insert Images From Files..."
            && i.cmd == Some(menus::Cmd::InsertGraphImage { layer: 0, page: (100.0, 80.0) }))));
    let mut h = start(vec![data_file("graph-picture")]);
    let graph = project(&h).graphs().next().unwrap().id;
    let ctx = h.ctx.clone();
    let shapes = project(&h).graph(graph).unwrap().layers[0].shapes.len();
    // A PNG, a JPEG and a BMP chosen together: each is a picture object, stored as PNG and drawn at its size.
    let paths = [
        picture_path("graph", "a.png", 40, 20, image::ImageFormat::Png),
        picture_path("graph", "b.jpg", 30, 10, image::ImageFormat::Jpeg),
        picture_path("graph", "c.bmp", 12, 8, image::ImageFormat::Bmp),
    ];
    h.state_mut().insert_graph_images(graph, 0, (100.0, 80.0), &paths, &ctx);
    settle(&mut h);
    let g = project(&h).graph(graph).unwrap();
    assert_eq!(g.layers[0].shapes.len(), shapes + 3, "one object for each file");
    let added = &g.layers[0].shapes[shapes..];
    let sizes: Vec<_> = added.iter().map(|s| s.picture.as_ref().map(|p| (p.width_px, p.height_px))).collect();
    assert_eq!(sizes, [Some((40, 20)), Some((30, 10)), Some((12, 8))]);
    for s in added {
        assert_eq!(s.kind, argos_core::shape::ShapeKind::Image);
        let png = &s.picture.as_ref().unwrap().png;
        assert!(image::load_from_memory_with_format(png, image::ImageFormat::Png).is_ok(), "drawn as PNG");
    }
    // Stepped from the clicked point: each lies further right and down, so none covers the other fully.
    let at: Vec<(f64, f64)> = added.iter().map(|s| (s.x1, s.y1)).collect();
    assert!(at[0] != at[1] && at[1] != at[2] && at[0] != at[2], "{at:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Insert Images"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graph(graph).unwrap().layers[0].shapes.len(), shapes, "one undo step takes all three");
}

#[test]
fn a_broken_file_among_graph_pictures_is_named_and_the_others_are_inserted() {
    let mut h = start(vec![data_file("graph-picture-broken")]);
    let graph = project(&h).graphs().next().unwrap().id;
    let ctx = h.ctx.clone();
    let shapes = project(&h).graph(graph).unwrap().layers[0].shapes.len();
    let broken = picture_path("graph-broken", "broken.png", 40, 20, image::ImageFormat::Png);
    std::fs::write(&broken, [1u8, 2, 3]).unwrap();
    let good = picture_path("graph-broken", "good.png", 40, 20, image::ImageFormat::Png);
    h.state_mut().insert_graph_images(graph, 0, (10.0, 10.0), &[broken.clone(), good], &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graph(graph).unwrap().layers[0].shapes.len(), shapes + 1);
    let status = h.state().status.clone();
    assert!(
        status.contains(&broken.display().to_string()) && status.contains("not a picture Argos can read"),
        "{status}"
    );
    assert!(!status.contains("good.png"), "{status}");
    // Only broken files: nothing changes.
    let before = h.state().doc.undo_label().map(str::to_string);
    h.state_mut().insert_graph_images(graph, 0, (0.0, 0.0), &[broken], &ctx);
    assert_eq!(project(&h).graph(graph).unwrap().layers[0].shapes.len(), shapes + 1);
    assert_eq!(h.state().doc.undo_label().map(str::to_string), before);
}

#[test]
fn several_graph_pictures_clicked_near_the_page_edge_stay_on_the_page_apart() {
    let mut h = start(vec![data_file("graph-picture-edge")]);
    let graph = project(&h).graphs().next().unwrap().id;
    let ctx = h.ctx.clone();
    let (w, page_h, shapes) = {
        let g = project(&h).graph(graph).unwrap();
        (g.page.width_pt, g.page.height_pt, g.layers[0].shapes.len())
    };
    // Right-clicked 30 pt from the right and bottom edges: the steps of 18 pt would carry the 2nd to 4th outside.
    let paths: Vec<_> =
        (0..4).map(|k| picture_path("graph-edge", &format!("edge{k}.png"), 40, 20, image::ImageFormat::Png)).collect();
    h.state_mut().insert_graph_images(graph, 0, (w - 30.0, page_h - 30.0), &paths, &ctx);
    settle(&mut h);
    let g = project(&h).graph(graph).unwrap();
    let frame = g.absolute_frame(0).unwrap();
    let added = &g.layers[0].shapes[shapes..];
    assert_eq!(added.len(), 4);
    // A shape's place is a fraction of its layer's frame: the page point of its top left corner.
    let corners: Vec<(f64, f64)> = added
        .iter()
        .map(|s| ((frame.left + s.x1 * frame.width) * w, (frame.top + s.y1 * frame.height) * page_h))
        .collect();
    for (k, &(x, y)) in corners.iter().enumerate() {
        assert!((0.0..w).contains(&x) && (0.0..page_h).contains(&y), "picture {k} at {:?}", (x, y));
        for &(ox, oy) in &corners[..k] {
            assert!((ox - x).abs() > 1e-6 || (oy - y).abs() > 1e-6, "two pictures at {:?}", (x, y));
        }
    }
}

#[test]
fn a_data_cell_takes_one_picture_file_of_any_of_the_formats_as_png() {
    let mut h = start(vec![data_file("cell-picture")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let b = project(&h).workbook(book).unwrap().sheets[0].columns[1].id;
    let ctx = h.ctx.clone();
    for (name, format) in [("cell.jpg", image::ImageFormat::Jpeg), ("cell.bmp", image::ImageFormat::Bmp)] {
        let path = picture_path("cell", name, 24, 16, format);
        h.state_mut().insert_cell_image(b, 2, &[path], &ctx);
        settle(&mut h);
        let held = project(&h).workbook(book).unwrap().sheets[0].cell_image(b, 2).map(|i| i.png.clone());
        let held = held.unwrap_or_else(|| panic!("{name} is in the cell"));
        let img = image::load_from_memory_with_format(&held, image::ImageFormat::Png).unwrap();
        assert_eq!((img.width(), img.height()), (24, 16), "{name} is kept as PNG");
    }
    // A file that is no picture leaves the cell as it was and is named.
    let bad = picture_path("cell", "bad.png", 2, 2, image::ImageFormat::Png);
    std::fs::write(&bad, b"no picture").unwrap();
    let before = project(&h).workbook(book).unwrap().sheets[0].cell_image(b, 2).map(|i| i.png.clone());
    h.state_mut().insert_cell_image(b, 2, std::slice::from_ref(&bad), &ctx);
    assert!(h.state().status.contains(&bad.display().to_string()), "{}", h.state().status);
    let after = project(&h).workbook(book).unwrap().sheets[0].cell_image(b, 2).map(|i| i.png.clone());
    assert_eq!(after, before);
}

#[test]
fn window_properties_list_a_books_dependents_and_a_graphs_books() {
    let mut h = start(vec![data_file("window-dependents")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let graph = project(&h).graphs().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::RenameWindow(book), &ctx);
    settle(&mut h);
    let graph_name = project(&h).graph(graph).unwrap().name.clone();
    assert!(h.query_by_label(&format!("Dependents: {graph_name}")).is_some(), "the graph plots the book");
    h.state_mut().rename = None;
    h.state_mut().apply(Action::RenameWindow(graph), &ctx);
    settle(&mut h);
    let book_name = project(&h).workbook(book).unwrap().name.clone();
    assert!(h.query_by_label(&format!("Plots data of: {book_name}")).is_some());
}

#[test]
fn a_report_previews_its_links_and_exports_html_with_the_graph() {
    // T439: a Notes window holding a cell link and a figure line.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut notes = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        p.add_column(b, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let y =
            p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![5.0, 7.5])).unwrap();
        let g = p.plot_columns(argos_core::template::Template::Line, &[y]).unwrap();
        let (book, graph) = (p.workbook(b).unwrap().name.clone(), p.graph(g).unwrap().name.clone());
        notes = p.add_notes();
        p.notes_mut(notes).unwrap().text = format!("# Result\nPeak: %([{book}]Sheet1,B,2) mA\n![The run]({graph})");
    });
    settle(&mut h);
    h.state_mut().apply(Action::Focus(notes), &ctx);
    settle(&mut h);
    h.get_by_label("Preview").click();
    settle(&mut h);
    h.get_by_label("Peak: 7.5 mA");
    h.get_by_label("The run");
    // The figure is the graph drawn (T459), named for screen readers.
    let graph_name = project(&h).graphs().next().unwrap().name.clone();
    assert!(h.query_by_label(&format!("Figure: {graph_name}")).is_some(), "the figure's picture");
    let dir = std::env::temp_dir().join(format!("argos-app-ui-report-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("run3.html");
    h.state_mut().apply(Action::ExportReportTo { notes, path: path.clone() }, &ctx);
    let html = std::fs::read_to_string(&path).unwrap();
    assert!(html.contains("<h1>Result</h1>") && html.contains("Peak: 7.5 mA"));
    let pngs: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "png"))
        .collect();
    assert_eq!(pngs.len(), 1, "the figure's graph beside the page");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_report_preview_shows_bold_lists_and_tables_formatted() {
    // T439: bold, a list and a table are formatted in the Preview, and their marks are not left in the text.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut notes = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        notes = p.add_notes();
        p.notes_mut(notes).unwrap().text =
            "**Bold** point\n- first\n- second\n\n| Name | Value |\n|---|---|\n| cell | **7** |".to_string();
    });
    settle(&mut h);
    h.state_mut().apply(Action::Focus(notes), &ctx);
    settle(&mut h);
    h.get_by_label("Preview").click();
    settle(&mut h);
    h.get_by_label("Bold");
    h.get_by_label("first");
    h.get_by_label("Value");
    h.get_by_label("7");
    assert!(h.query_by_label("**Bold** point").is_none(), "the mark is not shown as typed");
    assert!(h.query_by_label("- first").is_none(), "the list marker is not shown as typed");
}

#[test]
fn a_report_preview_wraps_long_items_spaces_paragraphs_and_keeps_headers_whole() {
    // T439 review: a long list item flows over lines, a blank line between paragraphs shows as space, and a
    // table header is not broken into narrow lines.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let long = "word ".repeat(120).trim_end().to_string();
    let text =
        format!("First paragraph.\n\nSecond paragraph.\n\n- {long}\n\n| Temperature (K) | n |\n|---|---|\n| 21 | 3 |");
    let mut notes = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        notes = p.add_notes();
        p.notes_mut(notes).unwrap().text = text.clone();
    });
    settle(&mut h);
    h.state_mut().apply(Action::Focus(notes), &ctx);
    settle(&mut h);
    h.get_by_label("Preview").click();
    settle(&mut h);
    let first = h.get_by_label("First paragraph.").rect();
    let second = h.get_by_label("Second paragraph.").rect();
    assert!(second.min.y - first.max.y > 10.0, "a blank line between paragraphs shows as space");
    let item = h.get_by_label(&long).rect();
    assert!(item.height() > 40.0, "a long list item wraps over lines (height {})", item.height());
    let header = h.get_by_label("Temperature (K)").rect();
    assert!(header.height() < 30.0, "a table header is not broken into lines (height {})", header.height());
}

#[test]
fn a_report_preview_formats_headings_and_scrolls_a_wide_table_sideways() {
    // T439 review: marks in headings are formatted, and a column past the window's edge can be reached.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let long = "word ".repeat(60).trim_end().to_string();
    let mut notes = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        notes = p.add_notes();
        p.notes_mut(notes).unwrap().text =
            format!("# **Run** 3\n## *Run* 4\n\n| Sample | Comment | Last |\n|---|---|---|\n| one | {long} | end |");
    });
    settle(&mut h);
    h.state_mut().apply(Action::Focus(notes), &ctx);
    settle(&mut h);
    h.get_by_label("Preview").click();
    settle(&mut h);
    let runs: Vec<egui::Rect> = h.query_all_by_label("Run").map(|n| n.rect()).collect();
    let [run, second] = runs[..] else { panic!("{runs:?}") };
    assert!(run.width() > second.width(), "the first level keeps the heading's size ({run:?}, {second:?})");
    assert!(h.get_by_label(&long).rect().height() < 30.0, "a cell is not wrapped");
    let edge = 1280.0;
    assert!(h.get_by_label("end").rect().min.x > edge, "the last column starts past the window");
    let over = h.get_by_label("one").rect().center();
    h.event(egui::Event::PointerMoved(over));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(-1e5, 0.0),
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(60);
    let end = h.get_by_label("end").rect();
    assert!(end.max.x < edge && end.min.x > run.min.x, "the last column is scrolled into view ({end:?})");
}

#[test]
fn auto_refresh_re_imports_a_changed_file_and_pauses_when_it_is_gone() {
    // T442: an imported CSV, File > Import > Auto Refresh... OK (60 s, only when changed).
    let path = data_file("auto-refresh");
    let mut h = start(vec![path.clone()]);
    let ctx = h.ctx.clone();
    // T442: the Project Explorer marks a book that refreshes, and only that one.
    h.state_mut().panels.set_pinned(PanelId::Explorer, true);
    settle(&mut h);
    let book = project(&h).workbooks().next().expect("the imported book").id;
    assert!(h.state().panels.explorer.refresh_marks.is_empty(), "no refresh, no mark");
    h.state_mut().apply(Action::AutoRefresh { book }, &ctx);
    settle(&mut h);
    // T534: keep the data out of the project file.
    h.get_by_label("Keep the data out of the project file").click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(project(&h).workbook(book).unwrap().refresh.is_some());
    assert!(project(&h).workbook(book).unwrap().skip_saving_data);
    assert_eq!(h.state().panels.explorer.refresh_marks, [(book, false)], "running");
    let rows = |h: &Harness<'static, ArgosApp>| project(h).workbook(book).unwrap().sheets[0].row_count();
    assert_eq!(rows(&h), 4);
    // The clock started with the frames shown so far; nothing is due for about a minute.
    let wait = h.state_mut().run_auto_refresh(0.0).expect("a clock");
    assert!((59.0..=61.0).contains(&wait), "{wait}");
    std::fs::write(&path, "t,up,down\n1,2.5,30.5\n2,4.5,20.5\n3,6.5,10.5\n4,8.5,0.5\n5,9.5,0.1\n").unwrap();
    h.state_mut().run_auto_refresh(30.0);
    assert_eq!(rows(&h), 4, "not due before 60 s");
    h.state_mut().run_auto_refresh(61.0);
    assert_eq!(rows(&h), 5, "re-imported once due");
    // Unchanged: nothing is read again (the undo step stays the last re-import).
    h.state_mut().doc.apply("mark", |p| p.workbook_mut(book).unwrap().long_name = "kept".into());
    h.state_mut().run_auto_refresh(122.0);
    assert_eq!(h.state().doc.undo_label(), Some("mark"));
    // The file is gone: the refresh pauses.
    std::fs::remove_file(&path).unwrap();
    h.state_mut().run_auto_refresh(183.0);
    assert!(project(&h).workbook(book).unwrap().refresh.unwrap().paused);
    settle(&mut h);
    assert_eq!(h.state().panels.explorer.refresh_marks, [(book, true)], "paused");
    assert_eq!(h.state_mut().run_auto_refresh(244.0), None, "a paused book has no clock");
}

#[test]
fn the_operation_tree_lists_a_books_linked_analysis_and_switches_its_mode() {
    // T443: a Smooth run with Recalculate Manual, the Object Manager on the workbook.
    use argos_core::analysis::{OutputTarget, Request, RowRange, Tool};
    use argos_core::column::RecalcMode;
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        let xs = (0..10).map(f64::from).collect();
        p.add_column(book, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(xs)).unwrap();
        let ys = (0..10).map(|i| f64::from(i * i)).collect();
        let y = p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(ys)).unwrap();
        let o = argos_calc::SmoothOptions {
            method: argos_calc::SmoothMethod::AdjacentAveraging { weighted: false },
            npts: 3,
            boundary: argos_calc::Boundary::None,
        };
        let req = Request { columns: vec![y], rows: RowRange::All, tool: Tool::Smooth(o) };
        p.analyze_linked(&req, &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
    });
    h.state_mut().apply(Action::Focus(book), &ctx);
    h.state_mut().panels.set_pinned(PanelId::Objects, true);
    settle(&mut h);
    let at = h.get_by_label("Smooth (Manual)").rect().center();
    right_click_at(&mut h, at);
    settle(&mut h);
    h.get_by_label("Auto").click();
    settle(&mut h);
    assert_eq!(project(&h).analysis_links[0].mode, RecalcMode::Auto);
    assert_eq!(h.state().doc.undo_label(), Some("Recalculate Mode"));
    h.get_by_label("Smooth (Auto)");
    let book_name = project(&h).workbook(book).unwrap().name.clone();
    h.get_by_label(&format!("Input: [{book_name}]Sheet1!B"));
    // Parameters... (T469): the smooth's points become 5 and it runs again.
    h.state_mut().apply(Action::OperationParams(0), &ctx);
    settle(&mut h);
    {
        let d = h.state_mut().op_params.as_mut().expect("the parameters window");
        let npts = d.fields.iter_mut().find(|(p, _)| p.ends_with("npts")).expect("a points field");
        npts.1 = serde_json::Value::from(5);
    }
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().op_params.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Operation Parameters"));
    let argos_core::analysis_link::LinkTool::Smooth(o) = &project(&h).analysis_links[0].tool else { panic!() };
    assert_eq!(o.npts, 5);
}

#[test]
fn a_cell_formula_is_typed_shown_in_the_formula_bar_and_follows_its_input() {
    // T448: =A1*10 typed into B1; the Formula Bar shows the formula when B1 is the current cell.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let (mut book, mut a, mut b) = (argos_core::WindowId(0), argos_core::ColumnId(0), argos_core::ColumnId(0));
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        a = p.add_column(book, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(vec![2.0, 3.0])).unwrap();
        b = p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![f64::NAN])).unwrap();
    });
    h.state_mut().apply(Action::Focus(book), &ctx);
    settle(&mut h);
    h.state_mut().apply(Action::SetCell { column: b, row: 0, text: "=A1*10".into() }, &ctx);
    settle(&mut h);
    let cell = |h: &Harness<'static, ArgosApp>| {
        argos_core::indexed::level_text(project(h).column(b).unwrap(), 0).unwrap_or_default()
    };
    assert_eq!(cell(&h), "20");
    assert_eq!(h.state().doc.undo_label(), Some("Cell Formula"));
    // An edit of A1 is followed in the same step.
    h.state_mut().apply(Action::SetCell { column: a, row: 0, text: "5".into() }, &ctx);
    assert_eq!(cell(&h), "50");
    // View > Formula Bar: it names the cell and shows the formula.
    h.state_mut().apply(Action::ToggleFormulaBar, &ctx);
    h.state_mut().books.get_mut(&book).unwrap().sel = crate::grid::Sel::Cells { anchor: (1, 0), end: (1, 0) };
    settle(&mut h);
    h.get_by_label("B1");
    assert!(h.query_all_by_value("=A1*10").next().is_some(), "the formula in the bar");
    // Fill Down (T455): B1's formula goes to B2 with its row shifted.
    h.get_by_label("Fill Down").click();
    settle(&mut h);
    assert_eq!(project(&h).cell_formula(b, 1), Some("A2*10"));
    assert_eq!(argos_core::indexed::level_text(project(&h).column(b).unwrap(), 1).as_deref(), Some("30"), "A2 is 3");
    assert_eq!(h.state().doc.undo_label(), Some("Fill Down"));
    // Fill Right (T630): B1's formula has no column on its right here, so nothing is filled.
    h.get_by_label("Fill Right").click();
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Fill Down"), "an edit with nothing to fill changes nothing");
    // Fill Block (T633): B2 typed over (its formula dropped), then B1:B2 selected (B1 has the formula) fills B2 again
    // from B1, in one undo step.
    h.state_mut().apply(Action::SetCell { column: b, row: 1, text: "0".into() }, &ctx);
    assert!(project(&h).cell_formula(b, 1).is_none());
    {
        let sheet = project(&h).workbook(book).unwrap().sheets[0].clone();
        h.state_mut().books.get_mut(&book).unwrap().select_cells(&sheet, (1, 0), (1, 1));
    }
    settle(&mut h);
    h.get_by_label("Fill Block").click();
    settle(&mut h);
    assert_eq!(project(&h).cell_formula(b, 1), Some("A2*10"));
    assert_eq!(h.state().doc.undo_label(), Some("Fill Block"));
    h.state_mut().books.get_mut(&book).unwrap().sel = crate::grid::Sel::Cells { anchor: (1, 0), end: (1, 0) };
    settle(&mut h);
    // A bad formula is refused and the cell keeps its formula.
    h.state_mut().apply(Action::SetCell { column: b, row: 0, text: "=A1 +* 2".into() }, &ctx);
    assert_eq!(project(&h).cell_formula(b, 0), Some("A1*10"));
    // Typing a value over it drops the formula.
    h.state_mut().apply(Action::SetCell { column: b, row: 0, text: "7".into() }, &ctx);
    assert!(project(&h).cell_formula(b, 0).is_none());
    assert_eq!(cell(&h), "7");
}

#[test]
fn a_matrix_book_takes_a_sticky_note() {
    // T460: Window > Sticky Note on a matrix book shows the note's strip above the matrix.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut m = argos_core::WindowId(0);
    h.state_mut().doc.apply("matrix", |p| m = p.add_matrix_book(""));
    h.state_mut().apply(Action::Focus(m), &ctx);
    settle(&mut h);
    h.state_mut().apply(Action::AddStickyNote { window: m, sheet: false }, &ctx);
    settle(&mut h);
    assert!(project(&h).sticky_note(argos_core::sticky::NoteTarget::Window(m)).is_some());
    h.get_by_label("Note");
    h.get_by_label("Delete Note").click();
    settle(&mut h);
    assert!(project(&h).sticky_note(argos_core::sticky::NoteTarget::Window(m)).is_none());
}

#[test]
fn a_pdf_table_is_imported_into_a_workbook_without_the_text_dialog() {
    // T463: a small hand-written PDF with a 2 x 3 table, through File > Import.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let dir = std::env::temp_dir().join(format!("argos-app-ui-pdf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("table.pdf");
    let content = "BT /F1 10 Tf 72 700 Td (Time) Tj ET BT /F1 10 Tf 200 700 Td (Current) Tj ET\n\
        BT /F1 10 Tf 72 685 Td (1) Tj ET BT /F1 10 Tf 200 685 Td (0.5) Tj ET\n\
        BT /F1 10 Tf 72 670 Td (2) Tj ET BT /F1 10 Tf 200 670 Td (0.75) Tj ET\n";
    let pdf = format!(
        "%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >> endobj\n\
         4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> endobj\n\
         5 0 obj << /Length {} >> stream\n{content}endstream endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n",
        content.len()
    );
    std::fs::write(&path, pdf).unwrap();
    h.state_mut().apply(Action::Import(Some(path)), &ctx);
    settle(&mut h);
    assert!(h.state().import.is_none(), "no text import window for a PDF");
    let book = project(&h).workbooks().last().expect("the PDF's workbook");
    let sheet = &book.sheets[0];
    assert_eq!(sheet.name, "Page1");
    assert_eq!(sheet.columns.len(), 2);
    let text = |c: usize| {
        (0..3).map(|r| argos_core::indexed::level_text(&sheet.columns[c], r).unwrap_or_default()).collect::<Vec<_>>()
    };
    assert_eq!(text(0), ["Time", "1", "2"]);
    assert_eq!(text(1), ["Current", "0.5", "0.75"]);
    assert_eq!(book.source.as_ref().unwrap().importer, "pdf");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn replicates_are_grouped_summarized_and_plotted_as_mean_and_sd() {
    // T533: three replicate columns become a data set; Summarize and Plot makes Mean/SD/N and a graph with SD bars.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut book = argos_core::WindowId(0);
    let mut reps = Vec::new();
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        p.add_column(book, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        for v in [[1.0, 2.0], [3.0, 4.0], [5.0, 9.0]] {
            reps.push(
                p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v.to_vec())).unwrap(),
            );
        }
    });
    h.state_mut().apply(Action::GroupDataSet(reps.clone()), &ctx);
    settle(&mut h);
    h.state_mut().data_set.as_mut().expect("the name window").name = "Control".into();
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Group Data Set"));
    assert_eq!(project(&h).data_sets(book, 0).len(), 1);
    let graphs = project(&h).graphs().count();
    h.state_mut().apply(Action::SummarizeReplicates { book, plot: true, sem: false }, &ctx);
    settle(&mut h);
    let b = project(&h).workbook(book).unwrap();
    assert_eq!((b.sheets.len(), b.active_sheet), (2, 1), "the Summary sheet is shown");
    let mean = b.sheets[1].columns[1].id;
    assert_eq!(project(&h).numeric(mean).unwrap(), [3.0, 5.0]);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let g = project(&h).graphs().last().unwrap();
    assert!(g.layers[0].plots[0].y_error.is_some(), "the SDs are the error bars");
    let sd = project(&h).workbook(book).unwrap().sheets[1].columns[2].id;
    assert_eq!(g.layers[0].plots[0].y_error, Some(sd));
    // T590: Mean +/- SEM puts the SEM column under the bars.
    h.state_mut().apply(Action::SelectSheet { book, sheet: 0 }, &ctx);
    h.state_mut().apply(Action::SummarizeReplicates { book, plot: true, sem: true }, &ctx);
    settle(&mut h);
    let sem = project(&h).workbook(book).unwrap().sheets[2].columns[3].id;
    assert_eq!(project(&h).graphs().last().unwrap().layers[0].plots[0].y_error, Some(sem));
}

#[test]
fn compare_data_sets_runs_one_anova_over_the_pooled_replicates_in_one_undo_step() {
    // T588: two data sets of two replicates each; Compare Data Sets pools each set and shows the ANOVA report.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        let mut cols = Vec::new();
        for v in [[1.0, 2.0, 3.0], [2.0, 3.0, 4.0], [7.0, 8.0, 9.0], [8.0, 9.0, 10.0]] {
            cols.push(
                p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v.to_vec())).unwrap(),
            );
        }
        p.group_data_set(&cols[..2], "Control").unwrap();
        p.group_data_set(&cols[2..], "Drug").unwrap();
    });
    let sheets = project(&h).workbook(book).unwrap().sheets.len();
    h.state_mut().apply(Action::CompareDataSets(book), &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Compare Data Sets"));
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets.len(), sheets + 2, "the pooled values and the report");
    assert_eq!(b.sheets[sheets].name, "Data Set Values");
    assert_eq!(b.active_sheet, sheets + 1, "the report is shown");
    assert_eq!(project(&h).numeric(b.sheets[sheets].columns[1].id).unwrap(), [7.0, 8.0, 8.0, 9.0, 9.0, 10.0]);
    h.state_mut().doc.undo();
    assert_eq!(project(&h).workbook(book).unwrap().sheets.len(), sheets, "one undo step");
}

#[test]
fn survival_data_sets_give_a_kaplan_meier_report_and_curves_in_one_undo_step() {
    // T589: two columns grouped as survival data (1 = event, 0 = censored) against an X of days.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut book = argos_core::WindowId(0);
    let mut cols = Vec::new();
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        let x = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        p.add_column(book, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(x)).unwrap();
        for v in [[1.0, 0.0, 1.0, f64::NAN, f64::NAN, f64::NAN], [f64::NAN, f64::NAN, f64::NAN, 1.0, 1.0, 0.0]] {
            cols.push(
                p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v.to_vec())).unwrap(),
            );
        }
        p.group_survival_set(&cols[1..], "Drug").unwrap();
    });
    h.state_mut().apply(Action::GroupDataSet(vec![cols[0]]), &ctx);
    settle(&mut h);
    h.state_mut().data_set.as_mut().expect("the name window").name = "Placebo".into();
    h.get_by_label("Survival data (1 = event, 0 = censored)").click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(project(&h).survival_sets(book, 0).len(), 2);
    let (sheets, graphs) = (project(&h).workbook(book).unwrap().sheets.len(), project(&h).graphs().count());
    h.state_mut().apply(Action::SurvivalDataSets(book), &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Kaplan-Meier of Survival Data Sets"));
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets.len(), sheets + 2, "the stacked subjects and the report");
    assert_eq!(b.sheets[sheets].name, "Survival Data");
    assert_eq!(b.active_sheet, sheets + 1, "the report is shown");
    assert_eq!(project(&h).graphs().count(), graphs + 1, "the survival curves");
    h.state_mut().doc.undo();
    assert_eq!(project(&h).workbook(book).unwrap().sheets.len(), sheets, "one undo step");
}

#[test]
fn two_way_anova_of_data_sets_stacks_data_set_by_row_in_one_undo_step() {
    // T591: two data sets of two replicates over three rows; the report of the indexed data is shown.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        let mut cols = Vec::new();
        for v in [[1.0, 4.0, 7.0], [2.0, 5.0, 9.0], [3.0, 8.0, 12.0], [4.0, 9.0, 13.0]] {
            cols.push(
                p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v.to_vec())).unwrap(),
            );
        }
        p.group_data_set(&cols[..2], "Control").unwrap();
        p.group_data_set(&cols[2..], "Drug").unwrap();
    });
    let sheets = project(&h).workbook(book).unwrap().sheets.len();
    h.state_mut().apply(Action::TwoWayDataSets(book), &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Two-Way ANOVA of Data Sets"));
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets.len(), sheets + 2, "the indexed values and the report");
    assert_eq!(b.sheets[sheets].name, "Grouped Values");
    assert_eq!(b.active_sheet, sheets + 1, "the report is shown");
    h.state_mut().doc.undo();
    assert_eq!(project(&h).workbook(book).unwrap().sheets.len(), sheets, "one undo step");
}

#[test]
fn pdf_tables_asks_for_the_pages_and_reads_only_those() {
    // T601: File > Import > PDF Tables with a two-page PDF; the window takes "2", so one sheet, Page2.
    let mut h = start(Vec::new());
    let dir = std::env::temp_dir().join(format!("argos-app-ui-pdf-pages-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("two.pdf");
    let page = |k: u32| format!("BT /F1 10 Tf 72 700 Td (page) Tj ET BT /F1 10 Tf 200 700 Td ({k}) Tj ET\n");
    let (c1, c2) = (page(1), page(2));
    let pdf = format!(
        "%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 5 0 R >> >> /Contents 6 0 R >> endobj\n\
         4 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 5 0 R >> >> /Contents 7 0 R >> endobj\n\
         5 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> endobj\n\
         6 0 obj << /Length {} >> stream\n{c1}endstream endobj\n\
         7 0 obj << /Length {} >> stream\n{c2}endstream endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n",
        c1.len(),
        c2.len()
    );
    std::fs::write(&path, pdf).unwrap();
    let books = project(&h).workbooks().count();
    h.state_mut().start_import(Some(vec![path]), ImportPick::Pdf);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().count(), books, "nothing is read before OK");
    h.state_mut().pdf_pages.as_mut().expect("the pages window").pages = "2".into();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().pdf_pages.is_none());
    let book = project(&h).workbooks().last().expect("the PDF's workbook");
    let names: Vec<&str> = book.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Page2"]);
    assert!(
        book.source.as_ref().unwrap().options.as_deref().is_some_and(|o| o.contains("\"2\"")),
        "kept for Re-Import"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn flash_fill_is_offered_after_two_typed_examples_and_fills_in_one_undo_step() {
    // T602: names in A; typing the last names of the first two rows in B offers to fill the other rows.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut b = argos_core::ColumnId(0);
    h.state_mut().doc.apply("data", |p| {
        let book = p.add_workbook("");
        let names = ["John Smith", "Mary Lee", "Ann Kim", "Bo Park"].iter().map(|s| s.to_string()).collect();
        p.add_column(book, 0, argos_core::Designation::X, argos_core::ColumnData::text(names)).unwrap();
        b = p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::text(Vec::new())).unwrap();
    });
    h.state_mut().apply(Action::SetCell { column: b, row: 0, text: "Smith".into() }, &ctx);
    settle(&mut h);
    assert!(h.state().flash_hint.is_none(), "one example is not enough");
    h.state_mut().apply(Action::SetCell { column: b, row: 1, text: "Lee".into() }, &ctx);
    settle(&mut h);
    assert!(h.state().flash_hint.is_some(), "the suggestion is offered");
    h.get_by_label("Fill Suggested Rows").click();
    settle(&mut h);
    assert!(h.state().flash_hint.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Flash Fill"));
    let c = project(&h).column(b).unwrap();
    let texts: Vec<String> = (0..4).map(|r| argos_core::indexed::level_text(c, r).unwrap_or_default()).collect();
    assert_eq!(texts, ["Smith", "Lee", "Kim", "Park"]);
    // Numbers typed do not raise it, and No Thanks closes it.
    h.state_mut().doc.undo();
    h.state_mut().apply(Action::SetCell { column: b, row: 2, text: "x".into() }, &ctx);
    settle(&mut h);
    if h.state().flash_hint.is_some() {
        h.get_by_label("No Thanks").click();
        settle(&mut h);
    }
    assert!(h.state().flash_hint.is_none());
}

#[test]
fn column_statistics_of_data_sets_describe_each_pooled_set_in_one_undo_step() {
    // T618: one data set of two replicates is enough; the statistics sheet is shown.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        let mut cols = Vec::new();
        for v in [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]] {
            cols.push(
                p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v.to_vec())).unwrap(),
            );
        }
        p.group_data_set(&cols, "Control").unwrap();
    });
    let sheets = project(&h).workbook(book).unwrap().sheets.len();
    h.state_mut().apply(Action::DataSetStatistics(book), &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Column Statistics of Data Sets"));
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets.len(), sheets + 2, "the pooled values and the statistics");
    assert_eq!(b.active_sheet, sheets + 1, "the statistics are shown");
    let stats = &b.sheets[sheets + 1];
    let mean = stats.columns.iter().find(|c| c.long_name == "Mean").expect("a Mean column");
    assert_eq!(project(&h).numeric(mean.id).unwrap()[0], 3.5);
    assert!(stats.columns.iter().any(|c| c.long_name.contains("CL of Mean")), "the CI");
    h.state_mut().doc.undo();
    assert_eq!(project(&h).workbook(book).unwrap().sheets.len(), sheets, "one undo step");
}

#[test]
fn the_data_connector_shows_the_subset_and_disconnect_keeps_the_data() {
    // T625: a two-page PDF imported with page 2; the connector names it, Change Subset... reads page 1 instead,
    // and Disconnect forgets the file in one undo step.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let dir = std::env::temp_dir().join(format!("argos-app-ui-connector-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("two.pdf");
    let page = |k: u32| format!("BT /F1 10 Tf 72 700 Td (page) Tj ET BT /F1 10 Tf 200 700 Td ({k}) Tj ET\n");
    let (c1, c2) = (page(1), page(2));
    let pdf = format!(
        "%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 5 0 R >> >> /Contents 6 0 R >> endobj\n\
         4 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 5 0 R >> >> /Contents 7 0 R >> endobj\n\
         5 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> endobj\n\
         6 0 obj << /Length {} >> stream\n{c1}endstream endobj\n\
         7 0 obj << /Length {} >> stream\n{c2}endstream endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n",
        c1.len(),
        c2.len()
    );
    std::fs::write(&path, pdf).unwrap();
    h.state_mut().start_import(Some(vec![path]), ImportPick::Pdf);
    settle(&mut h);
    h.state_mut().pdf_pages.as_mut().expect("the pages window").pages = "2".into();
    h.get_by_label("OK").click();
    settle(&mut h);
    let book = project(&h).workbooks().last().unwrap().id;
    let books = project(&h).workbooks().count();
    h.state_mut().apply(Action::DataConnector(book), &ctx);
    settle(&mut h);
    h.get_by_label("Pages 2");
    h.get_by_label("Change Subset...").click();
    settle(&mut h);
    let d = h.state_mut().pdf_pages.as_mut().expect("the pages window again");
    assert_eq!((d.pages.as_str(), d.reimport_into), ("2", Some(book)));
    d.pages = "1".into();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(project(&h).numeric(b.sheets[0].columns[1].id).unwrap(), [1.0], "the same book now holds page 1");
    assert_eq!(project(&h).workbooks().count(), books, "no new workbook");
    h.state_mut().apply(Action::DataConnector(book), &ctx);
    settle(&mut h);
    h.get_by_label("Disconnect").click();
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Disconnect Data Connector"));
    let b = project(&h).workbook(book).unwrap();
    assert!(b.source.is_none() && !b.sheets[0].columns.is_empty(), "the data stays, the link goes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_sheets_cell_formula_follows_inserted_rows_and_breaks_on_a_deleted_column() {
    // T629: Sheet2's =Sheet1!B2+1 follows a row inserted above B2 in Sheet1 and becomes #REF! when B is deleted.
    use crate::actions::CellOp;
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let (mut book, mut b, mut s2) = (argos_core::WindowId(0), argos_core::ColumnId(0), argos_core::ColumnId(0));
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        p.add_column(book, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(vec![1.0, 2.0, 3.0]))
            .unwrap();
        b = p
            .add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![10.0, 20.0, 30.0]))
            .unwrap();
        p.workbook_mut(book).unwrap().sheets.push(argos_core::worksheet::Worksheet::new("Sheet2"));
        s2 =
            p.add_column(book, 1, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![f64::NAN])).unwrap();
    });
    let s1 = project(&h).workbook(book).unwrap().sheets[0].name.clone();
    h.state_mut().apply(Action::SetCell { column: s2, row: 0, text: format!("={s1}!B2+1") }, &ctx);
    settle(&mut h);
    let cell = |h: &Harness<'static, ArgosApp>| {
        argos_core::indexed::level_text(project(h).column(s2).unwrap(), 0).unwrap_or_default()
    };
    assert_eq!(cell(&h), "21");
    // Insert a row above Sheet1's row 2 in A and B (cells (0..=1, 1)).
    h.state_mut().apply(Action::Focus(book), &ctx);
    settle(&mut h);
    let sheet = project(&h).workbook(book).unwrap().sheets[0].clone();
    h.state_mut().books.entry(book).or_default().select_cells(&sheet, (0, 1), (1, 1));
    h.state_mut().apply(Action::Cells { book, op: CellOp::Insert }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).cell_formula(s2, 0), Some(format!("{s1}!B3+1").as_str()));
    assert_eq!(cell(&h), "21", "still the 20 that moved to row 3");
    // Deleting B breaks the reference; the cell is left empty.
    h.state_mut().doc.apply("Delete columns", |p| crate::app::delete_columns(p, &[b]));
    settle(&mut h);
    assert_eq!(project(&h).cell_formula(s2, 0), Some("#REF!+1"));
    assert_eq!(cell(&h), "");
}

#[test]
fn the_graph_maker_makes_a_graph_from_its_slots() {
    // T640: Plot > Graph Maker... on a sheet; X = t, Y = a and b, Color = z, Line + Symbol; Create Graph.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let (mut book, mut ids) = (argos_core::WindowId(0), Vec::new());
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        for v in [vec![1.0, 2.0, 3.0], vec![4.0, 5.0, 6.0], vec![7.0, 8.0, 9.0], vec![0.1, 0.5, 0.9]] {
            ids.push(p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v)).unwrap());
        }
    });
    h.state_mut().apply(Action::Focus(book), &ctx);
    settle(&mut h);
    menu_path(&mut h, &["Plot", "Graph Maker (by Columns)..."]);
    assert!(h.state().graph_maker.is_some(), "the window is open");
    h.state_mut().graph_maker.as_mut().unwrap().set_slots(Some(ids[0]), vec![ids[1], ids[2]], Some(ids[3]), 2);
    settle(&mut h);
    // T644: a drop follows the boxes' rule: Y adds once, Color refuses text, X replaces.
    {
        let d = h.state_mut().graph_maker.as_mut().unwrap();
        use crate::dialogs::graph_maker::Slot;
        assert!(d.drop_into(Slot::Y, ids[1]).is_ok(), "already a Y: no change");
        assert_eq!(d.current_spec().ys, [ids[1], ids[2]]);
        assert!(d.drop_into(Slot::Group, ids[3]).is_ok());
        assert_eq!(d.current_spec().group, Some(ids[3]));
        d.set_group(None);
    }
    settle(&mut h);
    assert!(h.query_by_label("Or drag a column onto a slot:").is_some(), "the drag row is shown");
    // T643: the window shows a preview of that graph without adding it to the project.
    let graphs = project(&h).graphs().count();
    assert!(h.state().graph_maker.as_ref().unwrap().has_preview(), "a preview is drawn");
    assert!(h.query_by_label("Graph Maker preview").is_some(), "the preview picture is named");
    assert_eq!(project(&h).graphs().count(), graphs, "the preview adds no graph");
    h.get_by_label("Create Graph").click();
    settle(&mut h);
    assert!(h.state().graph_maker.is_none(), "closed after making the graph");
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let g = project(&h).graphs().last().unwrap();
    let plots = &g.layers[0].plots;
    assert_eq!(plots.len(), 2);
    assert!(plots.iter().all(|p| p.x == Some(ids[0]) && p.color_from == Some(ids[3])));
    assert_eq!(h.state().doc.undo_label(), Some("Graph Maker"));
    // T641: grouped by column D (0.1, 0.5, 0.9: three categories), one Y: three plots from a new sheet.
    h.state_mut().apply(Action::Focus(book), &ctx);
    settle(&mut h);
    menu_path(&mut h, &["Plot", "Graph Maker (by Columns)..."]);
    let d = h.state_mut().graph_maker.as_mut().unwrap();
    d.set_slots(Some(ids[0]), vec![ids[1]], None, 0);
    d.set_group(Some(ids[3]));
    settle(&mut h);
    h.get_by_label("Create Graph").click();
    settle(&mut h);
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers[0].plots.len(), 3, "one plot per category");
    assert_eq!(project(&h).workbook(book).unwrap().sheets.len(), 2, "the split rows' sheet");
    // T642: panels by column D instead: three panels, one plot each.
    h.state_mut().apply(Action::Focus(book), &ctx);
    settle(&mut h);
    menu_path(&mut h, &["Plot", "Graph Maker (by Columns)..."]);
    let d = h.state_mut().graph_maker.as_mut().unwrap();
    d.set_slots(Some(ids[0]), vec![ids[1]], None, 0);
    d.set_panel(Some(ids[3]));
    settle(&mut h);
    h.get_by_label("Create Graph").click();
    settle(&mut h);
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers.len(), 3, "one panel per category");
    assert!(g.layers.iter().all(|l| l.plots.len() == 1));
}
