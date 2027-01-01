//! File > New > Matrix and the matrix window (T192 slice 2).

use super::*;
use argos_core::format::NumberFormat;

#[test]
fn a_matrix_is_made_shown_and_a_typed_cell_is_one_undo_step() {
    // An empty project, so that no other window lies over the new one.
    let mut h = start(Vec::new());
    menu_path(&mut h, &["File", "New", "Matrix..."]);
    let books: Vec<_> = project(&h).matrix_books().map(|m| (m.id, m.name.clone())).collect();
    assert_eq!(books.len(), 1);
    let (id, name) = books[0].clone();
    assert_eq!(name, "MBook1");
    assert_eq!(h.state().doc.undo_label(), Some("New matrix"));
    let sheet = |h: &Harness<'static, ArgosApp>| project(h).matrix_sheet(id, 0).unwrap().clone();
    assert_eq!((sheet(&h).rows, sheet(&h).cols), (32, 32), "Origin's default size");
    settle(&mut h);
    // The grid shows the column numbers and the missing values (only those in view are laid out).
    assert!(has_label(&h, "3") && has_label(&h, "--"), "column numbers and empty cells are drawn");
    // A double click on the first cell edits it; Enter writes it.
    let cell = h.get_all_by_label("--").next().expect("a cell").rect().center();
    double_click_at(&mut h, cell);
    assert_eq!(h.state().matrices.get(&id).and_then(|m| m.editing_cell()), Some((0, 0, 0)), "the first cell is edited");
    h.event(egui::Event::Text("2.5".into()));
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(sheet(&h).value(0, 0), 2.5);
    assert_eq!(h.state().doc.undo_label(), Some("Edit matrix cell"));
    assert!(has_label(&h, "2.5"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert!(sheet(&h).value(0, 0).is_nan(), "one undo step");
    // Text that is not a number changes nothing.
    h.state_mut().apply(Action::SetMatrixCell { id, sheet: 0, row: 1, col: 1, value: Some(-4.0) }, &ctx);
    settle(&mut h);
    assert_eq!(sheet(&h).value(1, 1), -4.0);
    // The Standard toolbar's New Matrix makes another book.
    let action = menus::resolve(&menus::Cmd::NewMatrix, &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).matrix_books().count(), 2);
}

#[test]
fn the_matrix_menu_transforms_sets_values_converts_and_plots_the_active_sheet() {
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NewMatrix, &ctx);
    settle(&mut h);
    let id = project(&h).matrix_books().next().unwrap().id;
    let sheet = |h: &Harness<'static, ArgosApp>| project(h).matrix_sheet(id, 0).unwrap().clone();
    assert_eq!(h.state().menu_context().kind, menus::WindowKind::Matrix, "the new matrix window is active");
    // Set Matrix Values... with a formula in i and j.
    menu_path(&mut h, &["Matrix", "Set Matrix Values..."]);
    h.query_all_by_role(egui::accesskit::Role::TextInput).last().expect("the formula box").focus();
    settle(&mut h);
    h.event(egui::Event::Text("i*100+j".into()));
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(sheet(&h).value(0, 1), 102.0, "row 1, column 2");
    assert_eq!(h.state().doc.undo_label(), Some("Set Matrix Values"));
    // Transpose swaps rows and columns, one undo step.
    menu_path(&mut h, &["Matrix", "Transpose"]);
    assert_eq!(sheet(&h).value(1, 0), 102.0);
    assert_eq!(h.state().doc.undo_label(), Some("Transpose Matrix"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(sheet(&h).value(0, 1), 102.0);
    // Flip Horizontal mirrors the columns.
    menu_path(&mut h, &["Matrix", "Flip", "Horizontal"]);
    assert_eq!(sheet(&h).value(0, 31), 101.0);
    // Convert to Worksheet makes a workbook of the cells.
    let books = project(&h).workbooks().count();
    let action = menus::resolve(&menus::Cmd::Matrix(menus::MatrixCmd::ToWorksheet), &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().count(), books + 1);
    // Plot > Contour/Heat Map > Heat Map of the active matrix.
    show_window(&mut h, "MBook1");
    let graphs = project(&h).graphs().count();
    let action =
        menus::resolve(&menus::Cmd::PlotField(argos_core::template::FieldTemplate::HeatMap), &h.state().menu_context())
            .unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    assert!(project(&h).graphs().last().unwrap().layers[0].field.is_some(), "a heat map layer");
}

#[test]
fn worksheet_convert_to_matrix_direct_and_xyz_gridding_make_matrix_books() {
    // The Worksheet menu has both items.
    let mut found = Vec::new();
    for m in menus::bar(menus::WindowKind::Workbook) {
        fn walk(entries: &[menus::Entry], found: &mut Vec<menus::Cmd>) {
            for e in entries {
                match e {
                    menus::Entry::Item(i) => found.extend(i.cmd.clone()),
                    menus::Entry::Submenu(s) => walk(&s.entries, found),
                    _ => {}
                }
            }
        }
        walk(&m.entries, &mut found);
    }
    for xyz in [false, true] {
        assert!(found.contains(&menus::Cmd::ConvertToMatrix { xyz }), "Convert to Matrix xyz={xyz}");
    }
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    h.state_mut().doc.apply("Data", |p| {
        let book = p.add_workbook("grid");
        // A 3 x 2 grid of XYZ points, and two plain columns.
        let xs = vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0];
        let ys = vec![10.0, 10.0, 10.0, 20.0, 20.0, 20.0];
        let zs = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        for (d, v) in [(Designation::X, xs), (Designation::Y, ys), (Designation::Z, zs)] {
            p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap();
        }
    });
    settle(&mut h);
    let book = project(&h).workbooks().next().unwrap().id;
    let cols: Vec<argos_core::ColumnId> =
        project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    h.state_mut().apply(Action::XyzGridding { book, columns: cols.clone() }, &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Convert to Matrix"));
    let m = project(&h).matrix_books().next().expect("a matrix book").sheets[0].clone();
    assert_eq!((m.cols, m.rows), (3, 2), "X across the columns, Y down the rows");
    assert_eq!((m.x_from, m.x_to, m.y_from, m.y_to), (1.0, 3.0, 10.0, 20.0));
    assert_eq!(m.value(1, 2), 6.0);
    // Direct: the two first columns become two matrix columns of six rows.
    h.state_mut().apply(Action::ConvertToMatrix { book, columns: cols[..2].to_vec() }, &ctx);
    settle(&mut h);
    let m = project(&h).matrix_books().nth(1).expect("a second matrix book").sheets[0].clone();
    assert_eq!((m.cols, m.rows), (2, 6));
    assert_eq!(m.value(5, 1), 20.0);
}

#[test]
fn analysis_mathematics_inverse_writes_the_inverse_to_a_new_matrix_book() {
    use argos_core::matrix_project::MatrixOp;
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut id = argos_core::WindowId(0);
    h.state_mut().doc.apply("Matrix", |p| {
        id = p.add_matrix_book("");
        p.apply_matrix_op(id, 0, &MatrixOp::SetDimensions { rows: 2, cols: 2, ranges: None }).unwrap();
        p.apply_matrix_op(id, 0, &MatrixOp::SetValues("i==j ? 2 : 1".into())).unwrap();
    });
    settle(&mut h);
    // The menu item is in the matrix bar's Analysis menu.
    let analysis = menus::bar(menus::WindowKind::Matrix).iter().find(|m| m.label == "&Analysis").expect("Analysis");
    let has_inverse = analysis.entries.iter().any(|e| match e {
        menus::Entry::Submenu(s) => s.entries.iter().any(
            |e| matches!(e, menus::Entry::Item(i) if i.cmd == Some(menus::Cmd::Matrix(menus::MatrixCmd::Inverse))),
        ),
        _ => false,
    });
    assert!(has_inverse, "Analysis > Mathematics > Inverse...");
    h.state_mut().apply(Action::MatrixCmd { id, cmd: menus::MatrixCmd::Inverse }, &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Matrix Inverse"));
    let book = project(&h).matrix_books().nth(1).expect("a new matrix book").clone();
    assert_eq!((book.long_name.as_str(), book.sheets[0].name.as_str()), ("", "Inversed1"), "as Origin's minverse");
    let inv = book.sheets[0].clone();
    // [[2, 1], [1, 2]]^-1 = [[2, -1], [-1, 2]] / 3
    for (r, c, v) in [(0, 0, 2.0 / 3.0), (0, 1, -1.0 / 3.0), (1, 0, -1.0 / 3.0), (1, 1, 2.0 / 3.0)] {
        assert!((inv.value(r, c) - v).abs() < 1e-12, "{r},{c}: {}", inv.value(r, c));
    }
}

#[test]
fn two_d_fft_and_ifft_round_trip_through_new_matrix_books() {
    use argos_core::matrix_project::MatrixOp;
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut id = argos_core::WindowId(0);
    h.state_mut().doc.apply("Matrix", |p| {
        id = p.add_matrix_book("");
        p.apply_matrix_op(id, 0, &MatrixOp::SetDimensions { rows: 2, cols: 3, ranges: None }).unwrap();
        p.apply_matrix_op(id, 0, &MatrixOp::SetValues("i*3+j-3".into())).unwrap();
    });
    settle(&mut h);
    let a: Vec<f64> = project(&h).matrix_sheet(id, 0).unwrap().values().to_vec();
    assert_eq!(a, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    h.state_mut().apply(Action::MatrixCmd { id, cmd: menus::MatrixCmd::Fft2 }, &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("2D FFT"));
    let fft = project(&h).matrix_books().nth(1).expect("the FFT book").clone();
    let names: Vec<&str> = fft.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Real", "Imaginary", "Amplitude", "Phase", "Power"]);
    assert_eq!(fft.sheets[0].value(0, 0), 21.0, "the zero frequency is the sum");
    assert!((fft.sheets[2].value(0, 1) - 12f64.sqrt()).abs() < 1e-12, "|-3 + 1.732i|");
    // The inverse of that book gives the data back.
    h.state_mut().apply(Action::MatrixCmd { id: fft.id, cmd: menus::MatrixCmd::Ifft2 }, &ctx);
    settle(&mut h);
    let back = project(&h).matrix_books().nth(2).expect("the IFFT book").sheets[0].clone();
    for (k, v) in a.iter().enumerate() {
        assert!((back.values()[k] - v).abs() < 1e-12, "{k}: {}", back.values()[k]);
    }
}

#[test]
fn a_binary_2d_array_is_imported_with_origins_options_into_the_active_sheet_or_a_new_book() {
    use crate::dialogs::import_bin2d::{ImportBin2dDialog, import_bin2d};
    use argos_core::matrix_project::MatrixOp;
    use argos_io::bin2d::{Bin2dOptions, Sign};
    let dir = std::env::temp_dir().join(format!("argos-bin2d-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("frame.bin");
    let bytes: Vec<u8> = (0..6).flat_map(|k| (k as f32 * 0.5).to_le_bytes()).collect();
    std::fs::write(&path, bytes).unwrap();
    let mut h = start(Vec::new());
    // The options window starts at Origin's defaults.
    let d = ImportBin2dDialog::new(path.clone(), None).unwrap();
    assert_eq!(d.options, Bin2dOptions::default());
    let opts = Bin2dOptions { cols: 3, bytes: 4, sign: Sign::Float, ..Bin2dOptions::default() };
    // No matrix window: a new book named after the file.
    import_bin2d(&mut h.state_mut().doc, &path, &opts, None).unwrap();
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Import Binary 2D Array"));
    let book = project(&h).matrix_books().next().expect("a matrix book");
    assert_eq!(book.long_name, "frame");
    let s = &book.sheets[0];
    assert_eq!((s.cols, s.rows, s.value(1, 2)), (3, 2, 2.5));
    // Into an existing sheet: its ranges and names stay (measured in Origin).
    let mut id = argos_core::WindowId(0);
    h.state_mut().doc.apply("Matrix", |p| {
        id = p.add_matrix_book("keep me");
        p.apply_matrix_op(id, 0, &MatrixOp::SetDimensions { rows: 4, cols: 5, ranges: Some((5.0, 7.0, -1.0, 1.0)) })
            .unwrap();
    });
    let t = Bin2dOptions { transpose: true, ..opts };
    let done = import_bin2d(&mut h.state_mut().doc, &path, &t, Some((id, 0))).unwrap();
    assert!(!done.partial);
    let b = project(&h).matrix_book(id).unwrap();
    let s = &b.sheets[0];
    assert_eq!((b.long_name.as_str(), s.rows, s.cols, s.value(2, 1)), ("keep me", 3, 2, 2.5));
    assert_eq!((s.x_from, s.x_to, s.y_from, s.y_to), (5.0, 7.0, -1.0, 1.0));
    // A refused type adds nothing.
    let bad = Bin2dOptions { bytes: 2, ..opts };
    assert!(import_bin2d(&mut h.state_mut().doc, &path, &bad, None).is_err());
    assert_eq!(project(&h).matrix_books().count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_imported_picture_becomes_a_matrix_of_gray_levels() {
    let dir = std::env::temp_dir().join(format!("argos-import-image-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("photo.png");
    // 3 x 2 pixels: a gray ramp on top, white below.
    let rgb: Vec<u8> = [0u8, 100, 200, 255, 255, 255].iter().flat_map(|&v| [v, v, v]).collect();
    let mut bytes = Vec::new();
    let enc = image::codecs::png::PngEncoder::new(&mut bytes);
    image::ImageEncoder::write_image(enc, &rgb, 3, 2, image::ExtendedColorType::Rgb8).unwrap();
    std::fs::write(&path, bytes).unwrap();
    let mut h = start(Vec::new());
    crate::matrix_view::import_image(&mut h.state_mut().doc, &path).unwrap();
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Import Image"));
    let book = project(&h).matrix_books().next().expect("a matrix book");
    // Origin's impImage (measured): short name the stem, long name the file name, sheet the stem,
    // X 0..cols-1 and Y 0..rows-1.
    assert_eq!((book.name.as_str(), book.long_name.as_str()), ("photo", "photo.png"));
    let s = &book.sheets[0];
    assert_eq!((s.cols, s.rows, s.name.as_str()), (3, 2, "photo"));
    assert_eq!((s.x_from, s.x_to, s.y_from, s.y_to), (0.0, 2.0, 0.0, 1.0));
    assert_eq!((s.value(0, 0), s.value(0, 1), s.value(0, 2), s.value(1, 0)), (0.0, 100.0, 200.0, 255.0));
    // The same file again: the next free name, as Origin's photo1.
    crate::matrix_view::import_image(&mut h.state_mut().doc, &path).unwrap();
    assert_eq!(project(&h).matrix_books().nth(1).unwrap().name, "photo1");
    let not_a_picture = dir.join("notes.png");
    std::fs::write(&not_a_picture, b"hello").unwrap();
    assert!(crate::matrix_view::import_image(&mut h.state_mut().doc, &not_a_picture).is_err());
    assert_eq!(project(&h).matrix_books().count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_image_menu_adjusts_and_filters_the_active_matrix_in_place() {
    use argos_core::matrix_image::ImageOp;
    use argos_core::matrix_project::MatrixOp;
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut id = argos_core::WindowId(0);
    h.state_mut().doc.apply("Matrix", |p| {
        id = p.add_matrix_book("");
        p.apply_matrix_op(id, 0, &MatrixOp::SetDimensions { rows: 3, cols: 3, ranges: None }).unwrap();
        p.apply_matrix_op(id, 0, &MatrixOp::SetValues("i==2 && j==2 ? 9 : 0".into())).unwrap();
    });
    settle(&mut h);
    assert!(menus::bar(menus::WindowKind::Matrix).iter().any(|m| m.label == "&Image"), "the matrix bar has Image");
    // Smooth runs at once, in place, as one undo step.
    h.state_mut().apply(Action::ImageCmd { id, cmd: menus::ImageCmd::Smooth }, &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Image Smooth"));
    assert_eq!(project(&h).matrix_sheet(id, 0).unwrap().value(1, 1), 1.0);
    assert_eq!(project(&h).matrix_books().count(), 1, "no new book");
    // Brightness opens its window; OK adds 10 % of the range: i + j runs 2..6, so 0.4.
    h.state_mut().doc.apply("ramp", |p| {
        p.apply_matrix_op(id, 0, &MatrixOp::SetValues("i+j".into())).unwrap();
    });
    h.state_mut().apply(Action::ImageCmd { id, cmd: menus::ImageCmd::Brightness }, &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Image Brightness"));
    let v = project(&h).matrix_sheet(id, 0).unwrap().value(1, 1);
    assert!((v - 4.4).abs() < 1e-12, "the default is 10 % of the range: {v}");
    // The other operations run through the same in-place path.
    let band = ImageOp::ToBinary { low: 2.0, high: 7.0 };
    crate::dialogs::matrix_ops::apply_image(&mut h.state_mut().doc, id, 0, &band).unwrap();
    let s = project(&h).matrix_sheet(id, 0).unwrap().clone();
    assert!(s.values().iter().all(|v| *v == 1.0), "every cell is in the band: {:?}", s.values());
}

#[test]
fn image_levels_crop_resize_and_subtract_change_the_active_matrix() {
    use crate::dialogs::matrix_ops::{apply_image, subtract_image};
    use argos_core::matrix_image::ImageOp;
    use argos_core::matrix_project::MatrixOp;
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let (mut a, mut b) = (argos_core::WindowId(0), argos_core::WindowId(0));
    h.state_mut().doc.apply("Matrices", |p| {
        for id in [&mut a, &mut b] {
            *id = p.add_matrix_book("");
            p.apply_matrix_op(*id, 0, &MatrixOp::SetDimensions { rows: 2, cols: 2, ranges: None }).unwrap();
            p.apply_matrix_op(*id, 0, &MatrixOp::SetValues("i*10+j".into())).unwrap();
        }
    });
    settle(&mut h);
    // Subtract opens its window with the other book chosen.
    h.state_mut().apply(Action::ImageCmd { id: a, cmd: menus::ImageCmd::Subtract }, &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Image Subtract"));
    assert!(project(&h).matrix_sheet(a, 0).unwrap().values().iter().all(|v| *v == 0.0));
    subtract_image(&mut h.state_mut().doc, b, 0, b).unwrap();
    let doc = &mut h.state_mut().doc;
    apply_image(doc, b, 0, &ImageOp::Resize { rows: 4, cols: 4, bilinear: true }).unwrap();
    apply_image(doc, b, 0, &ImageOp::Crop { rows: (0, 1), cols: (2, 3) }).unwrap();
    apply_image(doc, b, 0, &ImageOp::Levels { input: (-1.0, 1.0), output: (0.0, 10.0) }).unwrap();
    let s = project(&h).matrix_sheet(b, 0).unwrap().clone();
    assert_eq!((s.rows, s.cols), (2, 2));
    assert!(s.values().iter().all(|v| *v == 5.0), "zeros map to the middle of the output: {:?}", s.values());
    assert_eq!(h.state().doc.undo_label(), Some("Image Levels"));
}

#[test]
fn a_colour_picture_imports_as_rgb_sheets_that_turn_gray_or_split() {
    let dir = std::env::temp_dir().join(format!("argos-import-rgb-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("flag.png");
    let rgb: Vec<u8> = vec![255, 0, 0, 0, 255, 0];
    let mut bytes = Vec::new();
    let enc = image::codecs::png::PngEncoder::new(&mut bytes);
    image::ImageEncoder::write_image(enc, &rgb, 2, 1, image::ExtendedColorType::Rgb8).unwrap();
    std::fs::write(&path, bytes).unwrap();
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    crate::matrix_view::import_image(&mut h.state_mut().doc, &path).unwrap();
    settle(&mut h);
    let book = project(&h).matrix_books().next().unwrap().clone();
    let names: Vec<&str> = book.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Red", "Green", "Blue"]);
    h.state_mut().apply(Action::ImageCmd { id: book.id, cmd: menus::ImageCmd::ColorToGray }, &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Color to Gray"));
    let gray = project(&h).matrix_books().nth(1).expect("a gray book").sheets[0].clone();
    assert!((gray.value(0, 0) - 2.0 / 8.0 * 255.0).abs() < 1e-9 && (gray.value(0, 1) - 5.0 / 8.0 * 255.0).abs() < 1e-9);
    h.state_mut().apply(Action::ImageCmd { id: book.id, cmd: menus::ImageCmd::RgbSplit }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).matrix_books().count(), 5, "three one-channel books more");
    // A book without colour sheets refuses, and adds nothing.
    let gray_id = gray_book(&h);
    h.state_mut().apply(Action::ImageCmd { id: gray_id, cmd: menus::ImageCmd::RgbSplit }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).matrix_books().count(), 5);
    let _ = std::fs::remove_dir_all(&dir);
}

fn gray_book(h: &Harness<'static, ArgosApp>) -> argos_core::WindowId {
    project(h).matrix_books().nth(1).unwrap().id
}

#[test]
fn polar_contour_items_plot_three_selected_columns_in_a_polar_layer() {
    let ctx_cols = |h: &Harness<'static, ArgosApp>| -> Vec<argos_core::ColumnId> {
        project(h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.id).collect()
    };
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    h.state_mut().doc.apply("Data", |p| {
        let book = p.add_workbook("polar");
        let th: Vec<f64> = (0..24).map(|k| f64::from(k % 6) * 60.0).collect();
        let r: Vec<f64> = (0..24).map(|k| f64::from(k / 6 + 1)).collect();
        let z: Vec<f64> = r.iter().map(|v| v * v).collect();
        for (d, v) in [(Designation::X, th), (Designation::Y, r), (Designation::Z, z)] {
            p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap();
        }
    });
    settle(&mut h);
    let cols = ctx_cols(&h);
    // r(X) theta(Y) swaps the first two columns; fewer than three columns are refused.
    {
        let mut c = h.state().menu_context();
        c.book = project(&h).workbooks().next().map(|b| b.id);
        c.selected = &cols;
        let action = menus::resolve(&menus::Cmd::PolarContour { theta_first: false }, &c).unwrap();
        assert!(matches!(action, Action::PolarContour { theta, r, .. } if theta == cols[1] && r == cols[0]));
        c.selected = &cols[..2];
        assert!(menus::resolve(&menus::Cmd::PolarContour { theta_first: true }, &c).is_err(), "three columns needed");
    }
    h.state_mut().apply(Action::PolarContour { theta: cols[0], r: cols[1], z: cols[2] }, &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("New graph"));
    let g = project(&h).graphs().next().expect("a polar contour graph");
    assert!(g.layers[0].coords.polar().is_some() && g.layers[0].field.is_some());
}

#[test]
fn ternary_contour_plots_four_selected_columns_in_a_ternary_layer() {
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    h.state_mut().doc.apply("Data", |p| {
        let book = p.add_workbook("ternary");
        let a = vec![100.0, 0.0, 0.0, 50.0, 50.0, 0.0, 34.0];
        let b = vec![0.0, 100.0, 0.0, 50.0, 0.0, 50.0, 33.0];
        let c: Vec<f64> = a.iter().zip(&b).map(|(x, y)| 100.0 - x - y).collect();
        let z: Vec<f64> = a.clone();
        for v in [a, b, c, z] {
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        }
    });
    settle(&mut h);
    let cols: Vec<argos_core::ColumnId> =
        project(&h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.id).collect();
    {
        let mut c = h.state().menu_context();
        c.book = project(&h).workbooks().next().map(|b| b.id);
        c.selected = &cols[..3];
        assert!(menus::resolve(&menus::Cmd::TernaryContour, &c).is_err(), "four columns needed");
        c.selected = &cols;
        let action = menus::resolve(&menus::Cmd::TernaryContour, &c).unwrap();
        assert!(matches!(action, Action::TernaryContour { a, z, .. } if a == cols[0] && z == cols[3]));
    }
    h.state_mut().apply(Action::TernaryContour { a: cols[0], b: cols[1], c: cols[2], z: cols[3] }, &ctx);
    settle(&mut h);
    let g = project(&h).graphs().next().expect("a ternary contour graph");
    assert!(g.layers[0].coords.ternary().is_some() && g.layers[0].field.is_some());
}

#[test]
fn a_contour_of_scattered_points_has_its_own_pages_in_plot_details() {
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    h.state_mut().doc.apply("Data", |p| {
        let book = p.add_workbook("points");
        let x = vec![0.0, 4.0, 4.0, 0.0, 2.0, 1.0];
        let y = vec![0.0, 0.0, 4.1, 4.0, 2.0, 3.0];
        let z = vec![0.0, 1.0, 2.0, 3.0, 9.0, 4.0];
        for (d, v) in [(Designation::X, x), (Designation::Y, y), (Designation::Z, z)] {
            p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap();
        }
        for v in [vec![0.0, 4.0, 4.0], vec![0.0, 0.0, 4.0]] {
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        }
    });
    settle(&mut h);
    let cols: Vec<argos_core::ColumnId> =
        project(&h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.id).collect();
    h.state_mut().apply(
        Action::PlotField {
            template: argos_core::template::FieldTemplate::ContourFill,
            matrix: None,
            xyz: Some((cols[0], cols[1], cols[2])),
        },
        &ctx,
    );
    settle(&mut h);
    let graph = project(&h).graphs().next().expect("a contour graph").id;
    let xyz = |h: &Harness<'static, ArgosApp>| {
        project(h).graph(graph).unwrap().layers[0].field.as_ref().map(|f| (f.fill, f.xyz)).unwrap()
    };
    let before = xyz(&h);
    // A double click on the plot opens Plot Details on it.
    h.state_mut().apply(Action::GraphProperties { graph, layer: 0, tab: PropsTab::Plots, plot: None }, &ctx);
    settle(&mut h);
    click(&mut h, "Show Grid Lines");
    click(&mut h, "Show Data Points");
    click(&mut h, "Color Fill");
    assert!(!xyz(&h).0 && xyz(&h).1.show_triangles && xyz(&h).1.show_points);
    click(&mut h, "Contouring Info");
    click(&mut h, "Custom Boundary");
    let book = project(&h).workbooks().next().unwrap().title();
    for (list, column) in [("Boundary X Data", "D"), ("Boundary Y Data", "E")] {
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, list).click();
        settle(&mut h);
        click(&mut h, &format!("{book} / Sheet1: {column}"));
    }
    let b = xyz(&h).1.boundary.unwrap();
    assert_eq!((b.x, b.y, b.z), (Some(cols[3]), Some(cols[4]), None));
    click(&mut h, "OK");
    // One undo step takes everything back.
    assert_eq!(h.state().doc.undo_label(), Some("Change graph settings"));
    h.state_mut().doc.undo();
    assert_eq!(xyz(&h), before);
    // The layer above it in the tree keeps its own pages.
    h.state_mut().doc.redo();
    h.state_mut().apply(Action::GraphProperties { graph, layer: 0, tab: PropsTab::Plots, plot: None }, &ctx);
    settle(&mut h);
    click(&mut h, "Contouring Info");
    click(&mut h, "Data Boundary");
    assert_eq!(xyz(&h).1.boundary, None);
    click(&mut h, "Layer 1");
    assert!(h.query_by_label("Contouring Info").is_none());
    click(&mut h, "Cancel");
    assert!(xyz(&h).1.boundary.is_some(), "Cancel takes the change back");
}

#[test]
fn profiles_cut_a_row_or_column_into_a_workbook_and_line_graph() {
    use argos_core::matrix_project::MatrixOp;
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut id = argos_core::WindowId(0);
    h.state_mut().doc.apply("Matrix", |p| {
        id = p.add_matrix_book("");
        p.apply_matrix_op(id, 0, &MatrixOp::SetDimensions { rows: 3, cols: 4, ranges: Some((0.0, 3.0, 10.0, 30.0)) })
            .unwrap();
        p.apply_matrix_op(id, 0, &MatrixOp::SetValues("i*10+j".into())).unwrap();
    });
    settle(&mut h);
    // Image Profiles opens on the active matrix; OK cuts row 1.
    h.state_mut().apply(Action::Profile { book: Some(id), graph: None }, &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Profile"));
    let book = project(&h).workbooks().next().expect("the profile workbook").clone();
    let cols = &book.sheet().columns;
    assert_eq!(cols[0].numeric().unwrap(), [0.0, 1.0, 2.0, 3.0], "X of each column");
    assert_eq!(cols[1].numeric().unwrap(), [11.0, 12.0, 13.0, 14.0], "row 1's values");
    let g = project(&h).graphs().next().expect("a line graph");
    assert_eq!(g.layers[0].plots[0].y, cols[1].id);
    // A column cut directly, and a cut past the edge is refused.
    let doc = &mut h.state_mut().doc;
    doc.edit("Profile", |p| p.matrix_profile(id, 0, false, 3)).unwrap();
    assert!(doc.edit("Profile", |p| p.matrix_profile(id, 0, true, 3)).is_err());
    let b2 = project(&h).workbooks().nth(1).unwrap().clone();
    assert_eq!(b2.sheet().columns[0].numeric().unwrap(), [10.0, 20.0, 30.0], "Y of each row");
    assert_eq!(b2.sheet().columns[1].numeric().unwrap(), [14.0, 24.0, 34.0]);
    // Contour Profiles of a graph that shows the matrix opens on that matrix.
    let graph = h.state_mut().doc.edit("Heat", |p| p.plot_matrix(argos_core::template::FieldTemplate::HeatMap, id, 0));
    h.state_mut().apply(Action::Profile { book: None, graph: Some(graph.unwrap()) }, &ctx);
    settle(&mut h);
    assert!(h.state().matrix_dialog.as_ref().is_some_and(|d| d.book == id), "the profile window is for that matrix");
}

#[test]
fn matrix_menu_statistics_writes_the_seven_numbers_to_the_results_log() {
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NewMatrix, &ctx);
    settle(&mut h);
    let id = project(&h).matrix_books().next().unwrap().id;
    // Two numbers in the first row and one in the second; the other 1021 cells are missing.
    for (row, col, value) in [(0, 0, 1.0), (0, 1, 2.0), (1, 0, 6.0)] {
        h.state_mut().apply(Action::SetMatrixCell { id, sheet: 0, row, col, value: Some(value) }, &ctx);
    }
    settle(&mut h);
    let undo_before = h.state().doc.undo_label().map(str::to_string);
    let results_before = h.state().logs.results.len();
    menu_path(&mut h, &["Matrix", "Statistics"]);
    assert_eq!(h.state().logs.results.len(), results_before + 1, "one result block is written");
    let block = h.state().logs.results.last().unwrap();
    assert_eq!(block.title, "Matrix Statistics of [MBook1]MSheet1");
    let line = |label: &str| {
        let prefix = format!("{label}\t");
        block.lines.iter().find_map(|l| l.strip_prefix(&prefix)).map(str::to_string)
    };
    assert_eq!(line("N").as_deref(), Some("3"));
    assert_eq!(line("Missing").as_deref(), Some("1021"));
    assert_eq!(line("Mean").as_deref(), Some("3"));
    assert_eq!(line("SD").as_deref(), Some("2.64575"));
    assert_eq!(line("Minimum").as_deref(), Some("1"));
    assert_eq!(line("Maximum").as_deref(), Some("6"));
    assert_eq!(line("Sum").as_deref(), Some("9"));
    assert_eq!(h.state().doc.undo_label().map(str::to_string), undo_before, "statistics change nothing");
}

/// A new matrix window with four numbers: 100 and 200 in the first row, 300 and 1/3 in the second.
fn matrix_with_four_cells(h: &mut Harness<'static, ArgosApp>) -> argos_core::WindowId {
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NewMatrix, &ctx);
    settle(h);
    let id = project(h).matrix_books().next().unwrap().id;
    for (row, col, value) in [(0, 0, 100.0), (0, 1, 200.0), (1, 0, 300.0), (1, 1, 1.0 / 3.0)] {
        h.state_mut().apply(Action::SetMatrixCell { id, sheet: 0, row, col, value: Some(value) }, &ctx);
    }
    settle(h);
    id
}

/// A press and release at `at` with the given modifiers held (a Shift-click, say).
fn click_with(h: &mut Harness<'static, ArgosApp>, at: egui::Pos2, modifiers: egui::Modifiers) {
    pause(h);
    h.event(egui::Event::PointerMoved(at));
    h.step();
    for pressed in [true, false] {
        h.input_mut().modifiers = modifiers;
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers });
        h.step();
    }
    h.input_mut().modifiers = egui::Modifiers::NONE;
    settle(h);
}

/// The number of a column or row header: the header with the least x (rows) or y (columns) among the labels.
fn header_at(h: &Harness<'static, ArgosApp>, number: &str, columns: bool) -> egui::Pos2 {
    let rect = h
        .query_all_by_label(number)
        .map(|n| n.rect())
        .min_by(|a, b| {
            let (ka, kb) = if columns { (a.min.y, b.min.y) } else { (a.min.x, b.min.x) };
            ka.total_cmp(&kb)
        })
        .expect("a header");
    rect.center()
}

#[test]
fn a_click_and_a_shift_click_select_cells_and_ctrl_c_copies_them_as_text() {
    let mut h = start(Vec::new());
    let id = matrix_with_four_cells(&mut h);
    let shown = NumberFormat::default().format(1.0 / 3.0);
    // A click selects one cell; Shift+click extends the block from it to the cell at the bottom right.
    let first = h.get_by_label("100").rect().center();
    click_with(&mut h, first, egui::Modifiers::NONE);
    assert_eq!(
        h.state().matrices.get(&id).and_then(|m| m.selection()).map(|b| (b.anchor, b.end)),
        Some(((0, 0), (0, 0)))
    );
    let last = h.get_by_label(&shown).rect().center();
    click_with(&mut h, last, egui::Modifiers::SHIFT);
    // Ctrl+C is the copy event: the block goes to the private copy with full digits, and to the clipboard.
    h.event(egui::Event::Copy);
    settle(&mut h);
    assert_eq!(h.state().copied, "100\t200\n300\t0.3333333333333333", "rows and cells, the number read back exactly");
    assert_eq!(h.state().doc.undo_label(), Some("Edit matrix cell"), "a copy is no undo step");
}

#[test]
fn a_copy_of_matrix_cells_forgets_the_formulas_of_an_earlier_worksheet_copy() {
    // T492: the stored formulas belong to the copy of worksheet cells; a copy of matrix cells replaces that copy,
    // so a paste of the same text into the worksheet gives the value, not the formula.
    let mut h = start(Vec::new());
    let id = matrix_with_four_cells(&mut h);
    h.state_mut().copied_formulas = Some(argos_core::clipboard::CopiedFormulas {
        book: id,
        text: "100".into(),
        first_row: 0,
        columns: vec![0],
        names: vec!["A".into()],
        cells: vec![(0, 0, "A1*2".into())],
    });
    let first = h.get_by_label("100").rect().center();
    click_with(&mut h, first, egui::Modifiers::NONE);
    h.event(egui::Event::Copy);
    settle(&mut h);
    assert_eq!(h.state().copied, "100");
    assert!(h.state().copied_formulas.is_none(), "a matrix copy keeps no worksheet formulas");
}

#[test]
fn a_click_on_a_column_number_selects_the_column_and_edit_copy_copies_all_its_rows() {
    let mut h = start(Vec::new());
    let _id = matrix_with_four_cells(&mut h);
    let column = header_at(&h, "2", true);
    click_with(&mut h, column, egui::Modifiers::NONE);
    menu_path(&mut h, &["Edit", "Copy"]);
    let text = h.state().copied.clone();
    assert_eq!(text.lines().count(), 32, "one line for each row of the matrix");
    assert_eq!(text.lines().next(), Some("200"), "the first row of column 2");
}

#[test]
fn a_drag_over_two_cells_selects_the_block_between_them() {
    let mut h = start(Vec::new());
    let id = matrix_with_four_cells(&mut h);
    let from = h.get_by_label("100").rect().center();
    let to = h.get_by_label("200").rect().center();
    pause(&mut h);
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    h.event(egui::Event::PointerMoved(to));
    settle(&mut h);
    h.event(egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    settle(&mut h);
    let block = h.state().matrices.get(&id).and_then(|m| m.selection()).expect("a selection");
    assert_eq!((block.anchor, block.end), ((0, 0), (0, 1)), "from the first cell to the second");
}

#[test]
fn a_double_click_still_edits_and_ctrl_c_in_the_editor_copies_nothing_from_the_matrix() {
    let mut h = start(Vec::new());
    let id = matrix_with_four_cells(&mut h);
    let cell = h.get_by_label("300").rect().center();
    double_click_at(&mut h, cell);
    assert_eq!(h.state().matrices.get(&id).and_then(|m| m.editing_cell()), Some((0, 1, 0)), "the cell is edited");
    h.event(egui::Event::Copy);
    settle(&mut h);
    assert_eq!(h.state().copied, "", "the editor's own copy, not the matrix's");
}

#[test]
fn copy_with_no_selection_copies_nothing() {
    let mut h = start(Vec::new());
    let _id = matrix_with_four_cells(&mut h);
    h.event(egui::Event::Copy);
    settle(&mut h);
    assert_eq!(h.state().copied, "", "nothing is selected");
}
