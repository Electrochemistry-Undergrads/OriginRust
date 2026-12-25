//! Edit > Find in Project (F3, T95, workbook-model.md "Find in Project").

use super::*;
use crate::project_find::{Attr, Kind};

#[test]
fn f3_opens_find_a_click_selects_a_hit_and_a_double_click_goes_to_it() {
    let mut h = start(vec![data_file("find-project")]);
    show_window(&mut h, "Book1 - sample.csv");
    let c = column_id(&h, "C");
    let book = h.state().books.keys().next().copied().unwrap();
    h.state_mut().doc.apply("Label", |p| p.column_mut(c).unwrap().long_name = "Current density".into());
    // Select another column first, then search.
    click_text(&mut h, "B(Y1)");
    h.key_press(egui::Key::F3);
    settle(&mut h);
    assert!(h.state().find_project.is_some(), "F3 opens Find");
    h.state_mut().find_project.as_mut().unwrap().spec.text = "density".into();
    // The Find button (its label is also the window's title): run the same search.
    let snapshot = h.state().doc.project().clone();
    let root = snapshot.root.name.as_str();
    let root_label = By::new().role(egui::accesskit::Role::Label).value(root);
    let earlier_root_labels = h.query_all(root_label.clone()).count();
    h.state_mut().find_project.as_mut().unwrap().search(&snapshot, &[]);
    settle(&mut h);
    let hits = h.state().find_project.as_ref().unwrap().hits.clone().unwrap();
    // The column's long name, and the legend of the graph that opening the file made.
    let column = hits.iter().find(|h| h.element == "Column").expect("the column is found");
    assert_eq!(column.attribute, "Long Name");
    assert!(hits.iter().all(|h| h.element == "Column" || h.attribute == "Legend"), "{hits:?}");
    assert!(hits.iter().all(|hit| hit.folder == root));
    assert!(h.query(By::new().role(egui::accesskit::Role::Label).value("Folder")).is_some());
    assert_eq!(h.query_all(root_label).count(), earlier_root_labels + hits.len());
    assert!(h.query_by_label(&format!("Found: {}", hits.len())).is_some());
    let range = column.range.clone();
    let before = h.state().books.get(&book).unwrap().selected.clone();
    assert_ne!(before, [c]);
    // Origin 2016 (measured): a click selects the result row only; a double-click goes to the hit's window and
    // sheet and selects nothing in it; Find stays open.
    // Long enough after the last click that this one is not taken as its second half.
    pause(&mut h);
    click(&mut h, &range);
    let index = hits.iter().position(|hit| hit.range == range).unwrap();
    assert_eq!(h.state().find_project.as_ref().unwrap().selected, Some(index));
    assert_eq!(h.state().books.get(&book).unwrap().selected, before, "a click changes nothing else");
    show_window(&mut h, &range);
    assert_eq!(h.state().active, Some(book));
    assert_eq!(h.state().books.get(&book).unwrap().selected, before, "the column is not selected");
    assert!(h.state().find_project.is_some(), "Find stays open");
}

#[test]
fn comment_hits_open_the_sheet_and_follow_the_comments_checkbox() {
    let mut h = start(vec![data_file("find-project-comments")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Comment on sheet", |p| {
        let mut control = argos_core::Worksheet::new("Control");
        control.comments = "Check the signal\nBaseline after calibration".into();
        p.workbook_mut(book).unwrap().sheets.push(control);
    });
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().active_sheet, 0);

    h.key_press(egui::Key::F3);
    settle(&mut h);
    h.state_mut().find_project.as_mut().unwrap().spec.text = "calibration".into();
    settle(&mut h);
    let find = By::new().role(egui::accesskit::Role::Button).label("Find");
    h.get(find.clone()).click();
    settle(&mut h);
    assert!(has_label(&h, "Found: 1"));
    let result = &h.state().find_project.as_ref().unwrap().hits.as_ref().unwrap()[0];
    assert_eq!((result.element, &*result.attribute), ("Sheet", "Comments"));
    let range = result.range.clone();
    let first = project(&h).workbook(book).unwrap().active_sheet;
    // Long enough after the last click that this one is not taken as its second half.
    pause(&mut h);
    click(&mut h, &range);
    assert_eq!(project(&h).workbook(book).unwrap().active_sheet, first, "a click only selects the row");
    show_window(&mut h, &range);
    assert_eq!(project(&h).workbook(book).unwrap().active_sheet, 1);

    click(&mut h, "Select...");
    // The Comments boxes of Folder, Graph, Book, Sheet, Notes and Column, in that order.
    let comments = By::new().role(egui::accesskit::Role::CheckBox).label("Comments");
    h.query_all(comments).nth(3).expect("the sheet's box").click();
    settle(&mut h);
    click(&mut h, "OK");
    h.get(find).click();
    settle(&mut h);
    assert!(has_label(&h, "Found: 0"));
    click(&mut h, "Cancel");
    h.key_press(egui::Key::F3);
    settle(&mut h);
    let spec = &h.state().find_project.as_ref().unwrap().spec;
    assert!(!spec.has(Kind::Sheet, Attr::Comments));
}

#[test]
fn within_uses_the_explorer_folder_and_preserves_the_selected_scope() {
    use crate::project_find::FindScope;
    use argos_core::project::Folder;

    let mut h = start(vec![data_file("find-within")]);
    let ctx = h.ctx.clone();
    h.state_mut().doc.apply("Arrange folders", |p| {
        let root_book = p.workbooks().next().unwrap().id;
        let books = [root_book, p.add_workbook(""), p.add_workbook("")];
        for id in books {
            p.workbook_mut(id).unwrap().long_name = "scope check".into();
        }
        p.root.folders = vec![Folder {
            name: "Trials".into(),
            windows: vec![books[1]],
            folders: vec![Folder { name: "Repeat".into(), windows: vec![books[2]], ..Folder::default() }],
            ..Folder::default()
        }];
    });
    h.state_mut().apply(Action::GoToFolder(vec![0]), &ctx);
    settle(&mut h);
    h.key_press(egui::Key::F3);
    settle(&mut h);
    let path = format!("/{}/Trials/", project(&h).root.name);
    assert!(has_label(&h, &path));
    h.state_mut().find_project.as_mut().unwrap().spec.text = "scope check".into();
    settle(&mut h);
    let find = By::new().role(egui::accesskit::Role::Button).label("Find");
    h.get(find.clone()).click();
    settle(&mut h);
    assert!(has_label(&h, "Found: 3"));
    let hits = h.state().find_project.as_ref().unwrap().hits.as_ref().unwrap();
    let folders: Vec<_> = hits.iter().map(|hit| hit.folder.as_str()).collect();
    assert_eq!(folders, [project(&h).root.name.as_str(), "Trials", "Repeat"]);
    assert!(h.query(By::new().role(egui::accesskit::Role::Label).value("Repeat")).is_some());

    h.get_by_value("Entire Project").click();
    settle(&mut h);
    click(&mut h, "Active Folder");
    h.get(find.clone()).click();
    settle(&mut h);
    assert!(has_label(&h, "Found: 1"));

    h.get_by_value("Active Folder").click();
    settle(&mut h);
    click(&mut h, "Active Folder and Subfolders");
    h.get(find).click();
    settle(&mut h);
    assert!(has_label(&h, "Found: 2"));
    let child = project(&h).root.folders[0].folders[0].windows[0];
    let range = format!("[{}]", project(&h).workbook(child).unwrap().name);
    assert!(h.state().menu_context().windows.iter().all(|(id, _)| *id != child));
    show_window(&mut h, &range);
    assert_eq!(h.state().panels.explorer.folder, [0, 0]);
    assert_eq!(h.state().active, Some(child));
    assert!(h.state().menu_context().windows.iter().any(|(id, _)| *id == child));
    click(&mut h, "Cancel");
    h.key_press(egui::Key::F3);
    settle(&mut h);
    assert_eq!(h.state().find_project.as_ref().unwrap().spec.within, FindScope::ActiveFolderAndSubfolders);
}

#[test]
fn folder_comments_are_searchable_and_the_hit_activates_its_folder() {
    use argos_core::project::Folder;

    let mut h = start(vec![data_file("find-folder-comments")]);
    h.state_mut().doc.apply("Add trial folder", |p| {
        p.root.folders.push(Folder {
            name: "Trials".into(),
            comments: "Retest the signal\nVerify sample preparation".into(),
            ..Folder::default()
        });
    });
    settle(&mut h);
    let before = project(&h).clone();
    h.key_press(egui::Key::F3);
    settle(&mut h);
    h.state_mut().find_project.as_mut().unwrap().spec.text = "preparation".into();
    settle(&mut h);
    let find = By::new().role(egui::accesskit::Role::Button).label("Find");
    h.get(find.clone()).click();
    settle(&mut h);
    assert!(has_label(&h, "Found: 1"));
    let hit = &h.state().find_project.as_ref().unwrap().hits.as_ref().unwrap()[0];
    assert_eq!((hit.element, &*hit.attribute), ("Folder", "Comments"));
    assert_eq!(hit.folder, "Trials");
    let path = hit.range.clone();
    show_window(&mut h, &path);
    assert_eq!(h.state().panels.explorer.folder, [0]);
    assert!(has_label(&h, &path));

    click(&mut h, "Select...");
    let comments = By::new().role(egui::accesskit::Role::CheckBox).label("Comments");
    h.query_all(comments).next().expect("the folder's box").click();
    settle(&mut h);
    click(&mut h, "OK");
    h.get(find).click();
    settle(&mut h);
    assert!(has_label(&h, "Found: 0"));
    assert_eq!(project(&h), &before);
}

#[test]
fn notes_filters_are_independent_and_a_cell_note_hit_selects_its_cell() {
    let mut h = start(vec![data_file("find-project-notes")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    let column = column_id(&h, "B");
    let sheet = project(&h).workbook(book).unwrap().sheet().name.clone();
    let note = h.state_mut().doc.apply("Notes fixture", |p| {
        let note = p.add_notes();
        let window = p.notes_mut(note).unwrap();
        window.long_name = "Calibration log".into();
        window.text = "First run\nCalibration finished".into();
        p.workbook_mut(book).unwrap().sheet_mut().set_note(column, 2, "Ran calibration twice");
        note
    });
    h.key_press(egui::Key::F3);
    settle(&mut h);
    h.state_mut().find_project.as_mut().unwrap().spec.text = "calibration".into();
    settle(&mut h);
    let find = By::new().role(egui::accesskit::Role::Button).label("Find");
    h.get(find.clone()).click();
    settle(&mut h);
    assert!(has_label(&h, "Found: 3"));

    click(&mut h, "Notes Content");
    h.get(find.clone()).click();
    settle(&mut h);
    let hits = h.state().find_project.as_ref().unwrap().hits.as_ref().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].element, &*hits[0].attribute), ("Notes", "Long Name"));

    h.get(By::new().role(egui::accesskit::Role::CheckBox).label("Notes")).click();
    settle(&mut h);
    click(&mut h, "Notes Content");
    h.get(find).click();
    settle(&mut h);
    let hits = h.state().find_project.as_ref().unwrap().hits.as_ref().unwrap();
    assert_eq!(hits.len(), 2);
    let cell = hits.iter().find(|hit| hit.element == "Cell").unwrap();
    assert_eq!(cell.range, format!("[Book1]{sheet}!B3"));
    assert_eq!(cell.attribute, "Note");
    let cell_range = cell.range.clone();
    let note_range = hits.iter().find(|hit| hit.element == "Notes").unwrap().range.clone();
    show_window(&mut h, &cell_range);
    assert_eq!(h.state().active, Some(book));
    assert_eq!(h.state().books[&book].active_cell(), Some((1, 2)));
    show_window(&mut h, &note_range);
    assert_eq!(h.state().active, Some(note));
}

#[test]
fn select_metadata_greys_what_cannot_be_searched_and_cancel_undoes_it() {
    let mut h = start(vec![data_file("find-select")]);
    h.key_press(egui::Key::F3);
    settle(&mut h);
    let before = h.state().find_project.as_ref().unwrap().spec.clone();
    click(&mut h, "Select...");
    let box_of = |label: &'static str| By::new().role(egui::accesskit::Role::CheckBox).label(label);
    for greyed in ["Filters", "Parameters"] {
        assert!(h.get(box_of(greyed)).accesskit_node().is_disabled(), "{greyed}");
    }
    click(&mut h, "Clear All");
    assert!(h.state().find_project.as_ref().unwrap().spec.include.is_empty());
    click(&mut h, "Select All");
    let spec = h.state().find_project.as_ref().unwrap().spec.clone();
    assert!(spec.has(Kind::Column, Attr::Categories) && spec.has(Kind::Folder, Attr::InfoVariables));
    assert!(!spec.has(Kind::Column, Attr::Filters));
    // Cancel of Select Metadata puts the ticks back and leaves Find open.
    h.query_all(By::new().role(egui::accesskit::Role::Button).label("Cancel")).last().unwrap().click();
    settle(&mut h);
    assert_eq!(h.state().find_project.as_ref().unwrap().spec, before);
}
