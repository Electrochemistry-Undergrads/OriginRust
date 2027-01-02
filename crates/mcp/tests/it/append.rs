//! MCP `append_sheets` (T846): one call makes the new sheet, a refusal changes nothing, one undo step takes it back.

use argos_core::column::{ColumnData, Designation};
use argos_core::{Document, Project};
use argos_mcp::exec::{Policy, Session, run_on_document};
use argos_mcp::roots::Roots;
use serde_json::{Value, json};

/// Sheet1: A = 1, 2, 3 and B = 10, 20. Sheet2: A = 4, 5, B = 40, 50 and C = x, y.
fn project() -> Project {
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
    p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0])).unwrap();
    p.workbook_mut(b).unwrap().sheets.push(argos_core::Worksheet::new("Sheet2"));
    p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![4.0, 5.0])).unwrap();
    p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![40.0, 50.0])).unwrap();
    p.add_column(b, 1, Designation::Y, ColumnData::text(vec!["x".into(), "y".into()])).unwrap();
    p
}

fn call(doc: &mut Document, session: &mut Session, args: Value) -> Value {
    let roots = Roots::new(&[std::env::temp_dir()]).unwrap();
    let policy = Policy::headless(roots);
    match run_on_document(doc, session, &policy, "append_sheets", &args) {
        Ok(out) => out.into_result(true),
        Err(e) => e.into_result(true),
    }
}

fn text(r: &Value) -> String {
    r["content"][0]["text"].as_str().unwrap_or("").to_string()
}

#[test]
fn append_sheets_makes_one_sheet_and_one_undo_step_takes_it_back() {
    let mut doc = Document::new(project());
    let mut session = Session::default();
    let before = doc.project().clone();
    let r = call(&mut doc, &mut session, json!({"by": "row", "identifier": "sheet"}));
    assert_eq!(r["isError"], false, "{r}");
    let result: Value = serde_json::from_str(&text(&r)).unwrap();
    // Reference by hand: five rows, A, B, C and the Source column.
    assert_eq!(
        (result["sheet"].as_str(), result["rows"].as_u64(), result["columns"].as_u64()),
        (Some("Append1"), Some(5), Some(4))
    );
    assert_eq!(doc.undo_label(), Some("AI: append_sheets Book1"));
    assert_eq!(doc.project().workbook(doc.project().workbooks().next().unwrap().id).unwrap().sheets.len(), 3);
    doc.undo().unwrap();
    assert_eq!(doc.project(), &before, "one undo step takes the sheet away");
}

#[test]
fn append_sheets_refusals_have_the_shared_text_and_change_nothing() {
    let mut doc = Document::new(project());
    let mut session = Session::default();
    let before = doc.project().clone();
    let revision = doc.revision();
    let cases = [
        (json!({"sheets": ["Sheet1"]}), "Append needs at least two sheets."),
        (json!({"sheets": ["Sheet1", "Nope"]}), "there is no sheet named Nope"),
        (
            json!({"by": "row", "end_of_column": true, "identifier": "sheet"}),
            "End of each column allows no identifier; choose Identifier None.",
        ),
        (json!({"end_of_column": true}), "End of each column works only By Row."),
        (
            json!({"by": "row", "match_names": true, "common_only": true, "end_of_column": true, "identifier": "none"}),
            "End of each column cannot be combined with Common columns only.",
        ),
        (
            json!({"by": "row", "identifier": "index", "index": "0-1"}),
            "The index must be two numbers as start:increment, for example 0:0.5.",
        ),
        (json!({"by": "sideways"}), "by is column or row, not sideways"),
    ];
    for (args, message) in cases {
        let r = call(&mut doc, &mut session, args.clone());
        assert_eq!(r["isError"], true, "{args}: {r}");
        assert_eq!(text(&r), message, "{args}");
        assert_eq!(doc.project(), &before, "{args}");
        assert_eq!(doc.revision(), revision, "{args}");
    }
}

#[test]
fn the_undo_step_is_named_after_the_book_and_the_first_sheets() {
    let project = project();
    let label = argos_mcp::exec::undo_label("append_sheets", &json!({"sheets": ["Sheet1", "Sheet2"]}), &project);
    assert_eq!(label, "AI: append_sheets Book1 Sheet1 +1");
    assert_eq!(argos_mcp::exec::undo_label("append_sheets", &json!({}), &project), "AI: append_sheets Book1");
}

#[test]
fn append_sheets_takes_the_list_in_its_order_and_names() {
    let mut doc = Document::new(project());
    let mut session = Session::default();
    let r = call(&mut doc, &mut session, json!({"sheets": ["Sheet2", "Sheet1"], "by": "row", "identifier": "sheet"}));
    assert_eq!(r["isError"], false, "{r}");
    let result: Value = serde_json::from_str(&text(&r)).unwrap();
    assert_eq!(result["rows"], 5);
    // Sheet2 first: A = 4, 5 then 1, 2, 3; the Source column names the sheets in that order.
    let made = &doc.project().workbooks().next().unwrap().sheets[2];
    assert_eq!(cell_values(&made.columns[0]), ["4", "5", "1", "2", "3"]);
    assert_eq!(cell_values(&made.columns[3]), ["Sheet2", "Sheet2", "Sheet1", "Sheet1", "Sheet1"]);
    assert_eq!(doc.undo_label(), Some("AI: append_sheets Book1 Sheet2 +1"));
}

/// The cells of a column as text, "--" for a missing number.
fn cell_values(c: &argos_core::Column) -> Vec<String> {
    (0..c.len())
        .map(|r| match c.data.text_cell(r) {
            Some(t) => t.to_string(),
            None => match c.numeric().and_then(|v| v.get(r).copied()) {
                Some(x) if !x.is_nan() => x.to_string(),
                _ => "--".to_string(),
            },
        })
        .collect()
}

#[test]
fn end_of_column_alone_needs_no_identifier_and_the_identifier_default_is_sheet() {
    let mut doc = Document::new(project());
    let mut session = Session::default();
    let r = call(&mut doc, &mut session, json!({"by": "row", "end_of_column": true}));
    assert_eq!(r["isError"], false, "{r}");
    let result: Value = serde_json::from_str(&text(&r)).unwrap();
    assert_eq!((result["rows"].as_u64(), result["columns"].as_u64()), (Some(5), Some(3)), "no Source column");
    doc.undo().unwrap();

    let r = call(&mut doc, &mut session, json!({"by": "row"}));
    let result: Value = serde_json::from_str(&text(&r)).unwrap();
    assert_eq!(result["columns"], 4, "the default identifier is the sheet name");
}

#[test]
fn the_index_is_read_only_when_the_identifier_is_index() {
    let mut doc = Document::new(project());
    let mut session = Session::default();
    let r = call(&mut doc, &mut session, json!({"by": "row", "index": "0-1"}));
    assert_eq!(r["isError"], false, "a bad index does not block the sheet identifier: {r}");
    doc.undo().unwrap();
    let r = call(&mut doc, &mut session, json!({"by": "row", "identifier": "index", "index": "0-1"}));
    assert_eq!(r["isError"], true, "{r}");
}

#[test]
fn a_sheet_name_with_a_comma_is_one_name_and_is_never_split() {
    let mut p = project();
    let b = p.workbooks().next().unwrap().id;
    p.workbook_mut(b).unwrap().sheets[0].name = "Run".into();
    p.workbook_mut(b).unwrap().sheets[1].name = "1".into();
    let mut doc = Document::new(p);
    let mut session = Session::default();
    let before = doc.project().clone();
    let r = call(&mut doc, &mut session, json!({"sheets": ["Run,1", "Run"]}));
    assert_eq!(r["isError"], true, "two other sheets must not stand in for the one named: {r}");
    assert!(text(&r).contains("there is no sheet named Run,1"), "{}", text(&r));
    assert_eq!(doc.project(), &before);
}
