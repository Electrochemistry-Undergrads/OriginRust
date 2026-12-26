//! Data-driven comparisons with Origin for the expression crate: every fixture in `tests/data/origin/` is run here.
//!
//! The fixtures are made from the case files with `"crate": "expr"` in `tools/origin-ref/cases/` by
//! `tools/origin-ref/origin_cases.py` (see `tools/origin-ref/README.md`, "Data-driven comparisons"). A case is one
//! column formula: Origin sets it on a new column (`csetvalue`, or `col(n) = ...;` when it holds a double quote), and
//! Argos evaluates it for the same rows over the same cells. `args.texts` holds the text cells by column letter.

#[path = "../../../calc/tests/origin_common/mod.rs"]
mod origin_common;

use argos_expr::{ColumnRef, Expr, Host, Value as Cell};
use origin_common::*;
use serde_json::Value;

/// One column: its numbers (NaN for a missing or text cell) and its text cells.
struct Column {
    letter: String,
    numbers: Vec<f64>,
    texts: Vec<Option<String>>,
}

struct Sheet(Vec<Column>);

impl Sheet {
    /// A text cell that reads as a number is a number, as in a Text & Numeric column of Origin.
    fn new(book: &Book, args: &Value) -> Sheet {
        let columns = book.0.iter().map(|(letter, values)| {
            let mut numbers = values.clone();
            let mut texts = vec![None; numbers.len()];
            let typed = args["texts"][letter].as_array();
            for (row, cell) in typed.into_iter().flatten().enumerate() {
                match cell.as_str() {
                    // Not typed: the cell stays a numeric missing value, `--` as text.
                    None | Some("") => {}
                    Some(s) => match s.parse::<f64>() {
                        Ok(v) => numbers[row] = v,
                        Err(_) => texts[row] = Some(s.to_string()),
                    },
                }
            }
            Column { letter: letter.clone(), numbers, texts }
        });
        Sheet(columns.collect())
    }

    fn column(&self, r: &ColumnRef) -> Option<&Column> {
        match r {
            ColumnRef::Short(name) => self.0.iter().find(|c| c.letter.eq_ignore_ascii_case(name)),
            ColumnRef::Index(k) => self.0.get(k.checked_sub(1)?),
            _ => None,
        }
    }
}

impl Host for Sheet {
    fn variable(&self, _: &str) -> Option<f64> {
        None
    }
    fn cell(&self, col: &ColumnRef, row: usize) -> Option<f64> {
        self.column(col)?.numbers.get(row).copied()
    }
    fn has_column(&self, col: &ColumnRef) -> bool {
        self.column(col).is_some()
    }
    fn column_data(&self, col: &ColumnRef) -> Option<&[f64]> {
        Some(&self.column(col)?.numbers)
    }
    fn text_cell(&self, col: &ColumnRef, row: usize) -> Option<String> {
        self.column(col)?.texts.get(row)?.clone()
    }
    fn column_has_text(&self, col: &ColumnRef) -> bool {
        self.column(col).is_some_and(|c| c.texts.iter().any(Option::is_some))
    }
}

/// `formula`: the column the formula fills. Where the case sets `refuse_ok` and Argos refuses the formula, its column
/// is empty, which is what Origin shows for a formula it cannot compile.
fn formula(book: &Book, args: &Value) -> Result<Outputs, String> {
    let source = args["f"].as_str().ok_or("no formula")?;
    let rows = arg_f64(args, "n")? as usize;
    let text = args["text"].as_bool() == Some(true);
    let sheet = Sheet::new(book, args);
    let values = Expr::parse(source).and_then(|e| e.eval_values(&sheet, rows));
    let cells: Vec<f64> = match values {
        Ok(values) => values
            .into_iter()
            .map(|v| match v {
                Cell::Num(x) if text => text_code(&if x.is_nan() { String::new() } else { x.to_string() }),
                Cell::Num(x) => x,
                // The dump of an output column read as numbers shows a text that is a number as that number.
                Cell::Text(s) if !text => s.parse().unwrap_or(f64::NAN),
                Cell::Text(s) => text_code(&s),
            })
            .collect(),
        Err(_) if args["refuse_ok"].as_bool() == Some(true) => {
            vec![if text { text_code("") } else { f64::NAN }; rows]
        }
        Err(e) => return Err(e.to_string()),
    };
    Ok([("r".to_string(), cells)].into())
}

fn run_tool(tool: &str, book: &Book, args: &Value) -> Result<Outputs, String> {
    match tool {
        "formula" => formula(book, args),
        _ => Err(format!("unknown tool {tool}")),
    }
}

#[test]
fn every_origin_case_matches() {
    run_fixtures(env!("CARGO_MANIFEST_DIR"), run_tool);
}
