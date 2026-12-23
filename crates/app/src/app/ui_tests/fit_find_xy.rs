//! The Find X/Y page of the Fit window and the sheets it makes (T779).
use super::*;
use argos_core::column::FormulaState;

fn open_page(h: &mut Harness<'static, ArgosApp>, kind: FitKind) -> argos_core::WindowId {
    let book = project(h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind }, &ctx);
    settle(h);
    click(h, "Find X/Y");
    book
}

fn limits_boxes<'a>(h: &'a Harness<'static, ArgosApp>) -> Vec<egui_kittest::Node<'a>> {
    h.query_all_by_label("Calculate 95% Confidence Interval").collect()
}

fn type_values(h: &mut Harness<'static, ArgosApp>, label: &str, text: &str) {
    let b = h.get(By::new().role(egui::accesskit::Role::TextInput).label(label));
    b.focus();
    settle(h);
    type_into_text_window(h, text, true);
}

fn sheet<'a>(h: &'a Harness<'static, ArgosApp>, name: &str) -> &'a argos_core::Worksheet {
    let b = project(h).workbooks().next().unwrap();
    b.sheets.iter().find(|s| s.name == name).unwrap_or_else(|| {
        panic!("no sheet {name} in {:?}", b.sheets.iter().map(|s| s.name.clone()).collect::<Vec<_>>())
    })
}

fn numbers(s: &argos_core::Worksheet, column: usize) -> Vec<f64> {
    s.columns[column].numeric().unwrap().to_vec()
}

#[test]
fn the_page_makes_both_sheets_and_a_value_typed_there_is_computed() {
    let mut h = start(vec![data_file("findxy")]);
    let book = open_page(&mut h, FitKind::Linear);
    // Everything below a tick is greyed until it is set.
    assert!(limits_boxes(&h).iter().all(|b| b.accesskit_node().is_disabled()));
    click(&mut h, "Find X from Y");
    click(&mut h, "Find Y from X");
    assert_eq!(limits_boxes(&h).iter().filter(|b| b.accesskit_node().is_disabled()).count(), 0);
    limits_boxes(&h)[0].click();
    settle(&mut h);
    // A text that is no number keeps the window open and says why.
    type_values(&mut h, "Y Values", "5.5, 7,5x");
    click(&mut h, "Fit");
    assert!(h.query_by_label_contains("\"5x\" in the Y values is not a number").is_some());
    type_values(&mut h, "Y Values", "5.5, 9.5");
    type_values(&mut h, "X Values", "2.5");
    click(&mut h, "Fit");
    assert!(h.state().fit.is_none(), "the fit was written");
    // The data are y = 2x + 0.5 without scatter: the limits close on the value.
    let s = sheet(&h, "FitLinearFindXfromY1");
    assert_eq!(s.columns.len(), 4);
    let x = numbers(s, 1);
    assert!((x[0] - 2.5).abs() < 1e-9 && (x[1] - 4.5).abs() < 1e-9, "{x:?}");
    let input = s.columns[0].id;
    let y = sheet(&h, "FitLinearFindYfromX1");
    assert_eq!(y.columns.len(), 2, "no limits were asked for");
    assert!((numbers(y, 1)[0] - 5.5).abs() < 1e-9);
    // A value typed under the others is computed in the same undo step.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SetCell { column: input, row: 2, text: "0.5".into() }, &ctx);
    settle(&mut h);
    let s = sheet(&h, "FitLinearFindXfromY1");
    let x = numbers(s, 1);
    assert!(x.len() == 3 && x[2].abs() < 1e-9, "{x:?}");
    assert_eq!(s.columns[1].analysis.unwrap().state, FormulaState::Current);
    let undo = h.state().doc.undo_label().unwrap().to_string();
    menu(&mut h, "Edit", &format!("Undo {undo}"));
    assert_eq!(numbers(sheet(&h, "FitLinearFindXfromY1"), 1).len(), 2);
    menu(&mut h, "Edit", "Undo Fit");
    assert_eq!(project(&h).workbook(book).unwrap().sheets.len(), 1);
    assert!(project(&h).analysis_links.is_empty());
}

#[test]
fn the_page_follows_the_kind_of_fit() {
    let mut h = start(vec![data_file("findxykind")]);
    open_page(&mut h, FitKind::Linear);
    click(&mut h, "Find X from Y");
    let columns = |h: &Harness<'static, ArgosApp>| {
        let b = h.get(By::new().role(egui::accesskit::Role::SpinButton).label("Number of X Columns"));
        b.accesskit_node().is_disabled()
    };
    assert!(columns(&h), "a straight line has one X");
    click(&mut h, "Cancel");
    open_page(&mut h, FitKind::Polynomial);
    click(&mut h, "Find X from Y");
    assert!(!columns(&h));
    click(&mut h, "Cancel");
    open_page(&mut h, FitKind::LinearXError);
    click(&mut h, "Find X from Y");
    click(&mut h, "Find Y from X");
    assert!(limits_boxes(&h).iter().all(|b| b.accesskit_node().is_disabled()), "no limits with X errors");
    click(&mut h, "Cancel");
    // The operation's window has no settings to change: the table belongs to its fit.
    open_page(&mut h, FitKind::Polynomial);
    click(&mut h, "Find X from Y");
    click(&mut h, "Fit");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::OperationParams(0), &ctx);
    settle(&mut h);
    assert!(h.query_by_label("This operation has no settings.").is_some());
}
