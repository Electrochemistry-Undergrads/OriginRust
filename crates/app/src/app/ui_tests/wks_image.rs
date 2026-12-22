//! File > Export > Worksheet as Image... (T97, workbook-model.md 13k).

use super::*;
use crate::dialogs::worksheet_image::write_worksheet_image;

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
    let project = h.state().doc.project().clone();
    let sheet = project.workbook(book).unwrap().sheet();
    let png = write_worksheet_image(sheet, &dir.join("one"), None).unwrap();
    assert_eq!(png.extension().unwrap(), "png", "no extension: PNG");
    assert_eq!(&std::fs::read(&png).unwrap()[1..4], b"PNG");
    let pdf = write_worksheet_image(sheet, &dir.join("two.PDF"), None).unwrap();
    assert!(std::fs::read(pdf).unwrap().starts_with(b"%PDF"));
    let svg = write_worksheet_image(sheet, &dir.join("three.svg"), None).unwrap();
    assert!(std::fs::read_to_string(svg).unwrap().contains(">2.5<"));
    assert!(write_worksheet_image(sheet, &dir.join("four.wmf"), None).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn worksheet_image_can_export_the_selected_cells_instead_of_the_whole_sheet() {
    let mut h = start(vec![data_file("wks-image-area")]);
    show_window(&mut h, "Book1 - sample.csv");
    select_block(&mut h, "4.5", "6.5");
    let book = h.state().active.unwrap();
    let revision = h.state().doc.revision();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::ExportWorksheetImage(book), &ctx);
    settle(&mut h);

    let dir = save_dir("worksheet-image-area");
    let svg = |h: &Harness<'static, ArgosApp>, name: &str| {
        let sheet = project(h).workbook(book).unwrap().sheet();
        let dialog = h.state().export_sheet_image.as_ref().unwrap();
        let path = dialog.write(sheet, &dir.join(name)).unwrap();
        std::fs::read_to_string(path).unwrap()
    };
    assert!(svg(&h, "whole.svg").contains(">2.5<"));
    click(&mut h, "Selection");
    let selected = svg(&h, "selection.svg");
    for cell in [">4.5<", ">6.5<"] {
        assert!(selected.contains(cell), "{cell} missing");
    }
    for cell in [">2.5<", ">8.5<", ">20.5<", ">up<"] {
        assert!(!selected.contains(cell), "{cell} outside the selection");
    }
    click(&mut h, "Cancel");
    assert!(h.state().export_sheet_image.is_none());
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn sheets_in_book_offers_overwrite_existing_and_turns_off_the_export_area() {
    // T97, workbook-model 13k.4: Select Sheet(s) Current Sheet / Sheets in Book; Overwrite Existing only for the book.
    let mut h = start(vec![data_file("wks-image-book")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::ExportWorksheetImage(book), &ctx);
    settle(&mut h);
    assert!(h.query_by_label_contains("Current Sheet").is_some());
    assert!(is_disabled(&h, "Auto Rename") && !is_disabled(&h, "Whole"), "one sheet: no overwrite choice");
    h.get_by_label_contains("Sheets in Book").click();
    settle(&mut h);
    assert!(h.state().export_sheet_image.as_ref().unwrap().all_sheets);
    assert!(!is_disabled(&h, "Auto Rename") && is_disabled(&h, "Whole"), "the book: whole sheets, overwrite choice");
    click(&mut h, "Skip");
    use crate::dialogs::worksheet_image::Overwrite;
    assert_eq!(h.state().export_sheet_image.as_ref().unwrap().overwrite, Overwrite::Skip);
    click(&mut h, "Cancel");
    assert!(h.state().export_sheet_image.is_none());
}
