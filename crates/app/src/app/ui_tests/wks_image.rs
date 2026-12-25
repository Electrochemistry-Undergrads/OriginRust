//! File > Export > Worksheet as Image... (T97, workbook-model.md 13k).

use super::*;
use crate::dialogs::export::Overwrite;
use crate::dialogs::worksheet_image::{Area, Sheets, WorksheetImageDialog};

#[test]
fn the_menu_item_is_enabled_and_the_picture_is_written_by_its_extension() {
    let mut h = start(vec![data_file("wks-image")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let menu = h.state().menu_context();
    assert!(matches!(
        crate::menus::resolve(&crate::menus::Cmd::ExportWorksheetImage, &menu),
        Ok(Action::ExportWorksheetImage(b)) if b == book
    ));
    let dir = std::env::temp_dir().join(format!("argos-wks-image-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // The item opens the window, which writes the chosen Image Type.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::ExportWorksheetImage(book), &ctx);
    settle(&mut h);
    let project = h.state().doc.project().clone();
    let window = dialog(&mut h);
    window.path = dir.display().to_string();
    for (ext, name) in [("png", "one"), ("pdf", "two"), ("svg", "three")] {
        window.ext = ext;
        window.file_name = name.into();
        window.write_all(&project, Overwrite::Replace).unwrap();
    }
    assert_eq!(files(&dir), ["one.png", "three.svg", "two.pdf"]);
    assert_eq!(&std::fs::read(dir.join("one.png")).unwrap()[1..4], b"PNG");
    assert!(std::fs::read(dir.join("two.pdf")).unwrap().starts_with(b"%PDF"));
    assert!(std::fs::read_to_string(dir.join("three.svg")).unwrap().contains(">2.5<"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Opens the window on the sample book and points it at a fresh folder.
fn open_window(h: &mut Harness<'static, ArgosApp>, book: WindowId, tag: &str) -> PathBuf {
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::ExportWorksheetImage(book), &ctx);
    settle(h);
    let dir = save_dir(tag);
    dialog(h).path = dir.display().to_string();
    dir
}

fn dialog<'a>(h: &'a mut Harness<'static, ArgosApp>) -> &'a mut WorksheetImageDialog {
    h.state_mut().export_sheet_image.as_mut().expect("the window is open")
}

fn files(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> =
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn worksheet_image_can_export_the_selected_cells_instead_of_the_whole_sheet() {
    let mut h = start(vec![data_file("wks-image-area")]);
    show_window(&mut h, "Book1 - sample.csv");
    select_block(&mut h, "4.5", "6.5");
    let book = h.state().active.unwrap();
    let revision = h.state().doc.revision();
    let dir = open_window(&mut h, book, "worksheet-image-area");
    dialog(&mut h).ext = "svg";
    dialog(&mut h).file_name = "whole".into();
    click(&mut h, "OK");
    assert!(std::fs::read_to_string(dir.join("whole.svg")).unwrap().contains(">2.5<"));

    open_window(&mut h, book, "worksheet-image-area-2");
    let dir = PathBuf::from(&dialog(&mut h).path);
    dialog(&mut h).ext = "svg";
    dialog(&mut h).file_name = "selection.svg".into();
    dialog(&mut h).area = Area::Selection;
    click(&mut h, "OK");
    let selected = std::fs::read_to_string(dir.join("selection.svg")).unwrap();
    for cell in [">4.5<", ">6.5<"] {
        assert!(selected.contains(cell), "{cell} missing");
    }
    for cell in [">2.5<", ">8.5<", ">20.5<", ">up<"] {
        assert!(!selected.contains(cell), "{cell} outside the selection");
    }
    assert!(h.state().export_sheet_image.is_none());
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn the_window_opens_as_origins_does_and_names_the_sheet_by_its_long_name() {
    let mut h = start(vec![data_file("wks-image-defaults")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let dir = open_window(&mut h, book, "worksheet-image-defaults");
    // A combo box holds its choice as its value.
    for value in ["Encapsulated Postscript (*.eps)", "Current Sheet", "Ask"] {
        assert!(h.query_by_value(value).is_some(), "{value}");
    }
    for label in ["Export Settings", "Image Size", "Image Settings"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    click(&mut h, "Export Settings");
    assert!(h.query_by_value("Whole").is_some(), "Export Area starts at Whole");
    click(&mut h, "OK");
    let sheet = project(&h).workbook(book).unwrap().sheet().name.clone();
    assert_eq!(files(&dir), [format!("[sample.csv]{sheet}.eps")]);
}

#[test]
fn ask_uses_origins_question_and_yes_replaces_while_no_renames() {
    let mut h = start(vec![data_file("wks-image-ask")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    for (answer, expected) in [("Yes", vec!["p.png"]), ("No", vec!["p.png", "p1.png"])] {
        let dir = open_window(&mut h, book, &format!("worksheet-image-ask-{answer}"));
        std::fs::write(dir.join("p.png"), b"old").unwrap();
        dialog(&mut h).ext = "png";
        dialog(&mut h).file_name = "p".into();
        click(&mut h, "OK");
        assert!(h.query_by_label_contains("Destination file already exists").is_some());
        assert_eq!(std::fs::read(dir.join("p.png")).unwrap(), b"old", "nothing is written before the answer");
        click(&mut h, answer);
        assert_eq!(files(&dir), expected);
        assert_eq!(std::fs::read(dir.join("p.png")).unwrap() == b"old", answer == "No");
        assert!(h.state().export_sheet_image.is_none());
    }
}

#[test]
fn select_sheets_takes_the_folder_the_project_or_the_ticked_sheets() {
    let mut h = start(vec![data_file("wks-image-sheets"), data_file("wks-image-sheets-2")]);
    let ids: Vec<WindowId> = project(&h).workbooks().map(|b| b.id).collect();
    let (first, second) = (ids[0], ids[1]);
    // The second book goes into a subfolder: Sheets in Folder leaves it, the recursive choice and the project do not.
    h.state_mut().doc.apply("Move to folder", |p| {
        p.root.windows.retain(|&w| w != second);
        p.root.folders.push(argos_core::project::Folder {
            name: "Sub".into(),
            windows: vec![second],
            ..Default::default()
        });
    });
    settle(&mut h);
    open_window(&mut h, first, "worksheet-image-sheets");
    let chosen = |h: &mut Harness<'static, ArgosApp>, sheets: Sheets| {
        dialog(h).sheets = sheets;
        let p = h.state().doc.project().clone();
        dialog(h).chosen(&p).into_iter().map(|c| c.0).collect::<Vec<_>>()
    };
    assert_eq!(chosen(&mut h, Sheets::Current), [first]);
    assert_eq!(chosen(&mut h, Sheets::Folder), [first]);
    assert_eq!(chosen(&mut h, Sheets::FolderRecursive), [first, second]);
    assert_eq!(chosen(&mut h, Sheets::Project), [first, second]);
    assert_eq!(chosen(&mut h, Sheets::Specified), [first], "the current sheet is ticked at first");
    settle(&mut h);
    let name = project(&h).workbook(second).unwrap().name.clone();
    let sheet = project(&h).workbook(second).unwrap().sheet().name.clone();
    click(&mut h, &format!("[{name}]{sheet}"));
    assert_eq!(chosen(&mut h, Sheets::Specified), [first, second]);
    dialog(&mut h).sheets = Sheets::Project;
    dialog(&mut h).ext = "png";
    dialog(&mut h).file_name = "Wks##".into();
    let dir = PathBuf::from(&dialog(&mut h).path);
    click(&mut h, "OK");
    assert_eq!(files(&dir), ["Wks01.png", "Wks02.png"]);
}

#[test]
fn export_area_visible_writes_the_cells_on_screen_with_their_labels() {
    let path = data_file("wks-image-visible");
    let mut text = String::from("t,up\n");
    for i in 1..=300 {
        text.push_str(&format!("{i},{}\n", 1000 + i));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let dir = open_window(&mut h, book, "worksheet-image-visible");
    dialog(&mut h).ext = "svg";
    dialog(&mut h).file_name = "v".into();
    dialog(&mut h).area = Area::Visible;
    click(&mut h, "OK");
    let svg = std::fs::read_to_string(dir.join("v.svg")).unwrap();
    assert!(svg.contains(">1001<") && svg.contains(">t<"), "the top rows and the long names");
    assert!(!svg.contains(">1300<"), "a row far below the view is left out");
}

#[test]
fn image_size_and_color_depth_reach_the_written_file() {
    let mut h = start(vec![data_file("wks-image-size")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let dir = open_window(&mut h, book, "worksheet-image-size");
    dialog(&mut h).ext = "png";
    dialog(&mut h).file_name = "s".into();
    dialog(&mut h).size =
        argos_plot::SheetImageSize { unit: argos_plot::SizeUnit::Pixel, by_height: false, value: Some(500.0) };
    click(&mut h, "Image Size");
    assert!(h.query_by_label_contains("Width 500 x Height").is_some(), "Pixel Size");
    click(&mut h, "OK");
    let bytes = std::fs::read(dir.join("s.png")).unwrap();
    assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), 500);
    assert_eq!(bytes[25], 3, "256 Colors, Origin's default depth for PNG: a palette picture");
}
