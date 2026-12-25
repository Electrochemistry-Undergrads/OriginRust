//! Parts of the model that imported projects need (T744).

use crate::column::ColumnData;
use crate::format::NumberFormat;
use crate::graph::{ColorScale, FieldPlot, FieldSource, LevelTable};
use crate::template::{FieldTemplate, Template};
use crate::{Color, ColumnId, Designation, Project};
use std::collections::BTreeMap;

fn table() -> LevelTable {
    LevelTable {
        values: vec![0.0, 1.0, 5.0],
        colors: vec![Color::RED, Color::BLUE],
        below: Some(Color::BLACK),
        above: None,
        missing: None,
        lines: vec![1],
        labels: vec![[1.0, 2.0, 1.0]],
    }
}

#[test]
fn a_level_table_gives_a_colour_to_every_value() {
    let t = table();
    let colors = [-1.0, 0.0, 0.99, 1.0, 5.0, 5.1, f64::NAN].map(|v| t.color_of(v));
    let (red, blue) = (Some(Color::RED), Some(Color::BLUE));
    assert_eq!(colors, [Some(Color::BLACK), red, red, blue, blue, None, None]);
    assert!(t.is_valid());
    assert!(!LevelTable { colors: vec![Color::RED], ..table() }.is_valid());
    assert!(!LevelTable { values: vec![0.0, 0.0, 1.0], ..table() }.is_valid());
    assert!(!LevelTable { values: vec![0.0, f64::NAN, 1.0], ..table() }.is_valid());
}

/// A graph whose first layer has the heat map of two columns.
fn heat_map() -> (Project, crate::WindowId, [ColumnId; 2]) {
    let mut p = Project::new();
    let book = p.add_workbook("Book1");
    let ids = [1.0, 3.0].map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![v, v])).unwrap());
    let m = p.add_matrix_book("m");
    let made = p.plot_matrix(FieldTemplate::HeatMap, m, 0).unwrap();
    let mut field: FieldPlot = p.graph(made).unwrap().layers[0].field.clone().unwrap();
    field.source = FieldSource::Cells { columns: ids.to_vec(), first_row: 0, end_row: 2, rows_along_x: false };
    field.table = Some(table());
    field.scale = ColorScale { place: None, ..field.scale };
    let g = p.add_graph(Template::Line);
    p.graph_mut(g).unwrap().layers[0].field = Some(field);
    (p, g, ids)
}

#[test]
fn the_columns_of_a_heat_map_are_known_and_renumbered() {
    let (mut p, g, ids) = heat_map();
    let graph = p.graph_mut(g).unwrap();
    assert_eq!(graph.layers[0].field.as_ref().unwrap().referenced_columns(), ids);
    graph.remap_columns(&|id| ColumnId(id.0 + 100));
    let moved = ids.map(|id| ColumnId(id.0 + 100));
    assert_eq!(graph.layers[0].field.as_ref().unwrap().referenced_columns(), moved);
}

#[test]
fn an_empty_cell_shows_nothing_and_a_missing_number_two_dashes() {
    let mut p = Project::new();
    let book = p.add_workbook("Book1");
    let texts: BTreeMap<usize, String> = [(1, String::new()), (2, "note".to_string())].into();
    let data = ColumnData::mixed_with_blanks(vec![1.5, f64::NAN, f64::NAN, f64::NAN], texts);
    assert_eq!([0, 1, 2, 3].map(|r| data.is_empty_cell(r)), [false, true, false, false]);
    let c = p.add_column(book, 0, Designation::Y, data).unwrap();
    let c = p.column(c).unwrap();
    assert_eq!([0, 1, 2, 3].map(|r| c.cell_text(r)), ["1.5", "", "note", "--"]);
    assert_eq!([0, 1, 2, 3].map(|r| c.shown_text(r)), ["1.5", "", "note", "--"]);
    // A cell's own number format changes neither the empty cell nor the missing one.
    for format in [NumberFormat::General, NumberFormat::Decimal(2), NumberFormat::Scientific(2)] {
        assert_eq!([1, 3].map(|r| c.shown_text_as(r, format)), ["", "--"], "{format:?}");
    }
    assert_eq!(c.data.text_cell(1), None, "an empty cell is no text");
}

#[test]
fn small_numbers_are_shown_in_scientific_notation() {
    let mut p = Project::new();
    let book = p.add_workbook("Book1");
    let data = ColumnData::numeric(vec![0.00123, 0.000123, -0.0005, 0.0]);
    let c = p.add_column(book, 0, Designation::Y, data).unwrap();
    let shown = [0, 1, 2, 3].map(|r| p.column(c).unwrap().shown_text(r).to_string());
    assert_eq!(shown, ["0.00123", "1.23E-4", "-5E-4", "0"]);
}

#[test]
fn texts_that_are_formulas_become_cell_formulas() {
    let mut p = Project::new();
    let book = p.add_workbook("Book1");
    p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![2.0, 5.0])).unwrap();
    let texts: BTreeMap<usize, String> =
        [(0, "=A1*3".to_string()), (1, "=)(".to_string()), (2, "plain".to_string())].into();
    let data = ColumnData::mixed_with_blanks(vec![f64::NAN; 3], texts);
    let c = p.add_column(book, 0, Designation::Y, data).unwrap();
    assert_eq!(p.read_cell_formulas(book), 1, "one text cannot be read as a formula");
    assert_eq!(p.workbook(book).unwrap().sheets[0].cell_formulas.len(), 1);
    let c = p.column(c).unwrap();
    assert_eq!([0, 1, 2].map(|r| c.cell_text(r)), ["6", "=)(", "plain"]);
}

#[test]
fn units_with_their_own_brackets_get_no_second_pair() {
    let mut p = Project::new();
    let book = p.add_workbook("Book1");
    let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
    let title = |p: &mut Project, units: &str| {
        let column = p.column_mut(c).unwrap();
        (column.long_name, column.units) = ("Mass".into(), units.into());
        column.axis_title()
    };
    assert_eq!(title(&mut p, "g"), "Mass (g)");
    assert_eq!(title(&mut p, "[g]"), "Mass [g]");
    assert_eq!(title(&mut p, "(g)"), "Mass (g)");
}
