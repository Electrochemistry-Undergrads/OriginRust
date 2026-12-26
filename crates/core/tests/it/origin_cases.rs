//! Data-driven comparisons with Origin for the document model: every fixture in `tests/data/origin/` is run here
//! (see `tools/origin-ref/README.md`, "Data-driven comparisons"; the shared comparison is
//! `crates/calc/tests/origin_common/mod.rs`, the matrix commands are read by `origin_matrix/mod.rs`).
//!
//! Matrix cases: the book holds a worksheet; its columns become a matrix with Origin's `w2m` (or `xyz_regular`),
//! an operation may follow (`mshrink`, `mexpand`, `mtranspose`, ...), and the matrix is read back through `m2w` as
//! XYZ columns (X const first, missing cells kept).

#[path = "../../../calc/tests/origin_common/mod.rs"]
mod origin_common;
#[path = "../origin_matrix/mod.rs"]
mod origin_matrix;
#[path = "../origin_rmdunnett/mod.rs"]
mod origin_rmdunnett;

use std::collections::BTreeMap;

use argos_core::column::Column;
use argos_core::matrix::MatrixSheet;
use argos_core::matrix_convert::{ColumnParam, LabelSource, XyLayout};
use argos_core::matrix_grid::{GridMethod, GridOptions};
use argos_core::{ColumnId, matrix_convert, matrix_grid};
use origin_common::*;
use origin_matrix::*;
use serde_json::Value;

/// What the case reads back: the size, and X, Y and Z of every cell in the order of `m2w ... option:=xconst`
/// (X stays while Y runs through the rows of that column).
fn read_back(m: &MatrixSheet) -> Outputs {
    let (mut x, mut y, mut z) = (Vec::new(), Vec::new(), Vec::new());
    for c in 0..m.cols {
        for r in 0..m.rows {
            x.push(m.x_at(c));
            y.push(m.y_at(r));
            z.push(m.value(r, c));
        }
    }
    BTreeMap::from([
        ("rows".into(), vec![m.rows as f64]),
        ("cols".into(), vec![m.cols as f64]),
        ("x".into(), x),
        ("y".into(), y),
        ("z".into(), z),
    ])
}

fn matrix(book: &Book, args: &Value) -> Result<Outputs, String> {
    let m = matrix_of(book, args)?;
    let m = apply(m, args["op"].as_str().unwrap_or(""))?;
    Ok(read_back(&m))
}

/// The matrix of the case written to a worksheet by `m2w` (the arguments' text), read as the columns of that sheet.
fn matrix_to_sheet(book: &Book, args: &Value) -> Result<Outputs, String> {
    use matrix_convert::{M2wMethod, XyzOrder, matrix_to_worksheet};
    let m = apply(matrix_of(book, args)?, args["op"].as_str().unwrap_or(""))?;
    let o = options(args["m2w"].as_str().ok_or("no m2w argument")?);
    let method = if o.get("method").map(String::as_str) == Some("xyz") {
        M2wMethod::Xyz {
            order: if o.get("option").map(String::as_str) == Some("yconst") {
                XyzOrder::YConstFirst
            } else {
                XyzOrder::XConstFirst
            },
            skip_missing: flag(&o, "trim", false),
        }
    } else {
        let layout = match o.get("xy").map(String::as_str) {
            Some("xcol") => XyLayout::XAcrossColumns,
            Some("ycol") => XyLayout::YAcrossColumns,
            _ => XyLayout::None,
        };
        let label_key = if layout == XyLayout::YAcrossColumns { "ylabel" } else { "xlabel" };
        let labels = match o.get(label_key).map(String::as_str) {
            Some("row1") => LabelSource::FirstRow,
            // The system parameter rows are the user parameters P1, P2, ... of Argos's columns; `sysparam:=pK`
            // is row K, a bare number n is row n + 1 (measured), and none given is P1.
            Some("syspara") => LabelSource::Parameter(ColumnParam::User(match o.get("sysparam") {
                None => "P1".to_string(),
                Some(v) => match v.trim_start_matches(['p', 'P']).parse::<usize>() {
                    Ok(k) if v.starts_with(['p', 'P']) => format!("P{k}"),
                    Ok(n) => format!("P{}", n + 1),
                    Err(_) => return Err(format!("sysparam:={v}")),
                },
            })),
            Some("userpara") => LabelSource::Parameter(ColumnParam::User(o.get("user").cloned().unwrap_or_default())),
            _ => LabelSource::None,
        };
        let first = if layout == XyLayout::YAcrossColumns { "xcol" } else { "ycol" };
        M2wMethod::Direct { layout, labels, coords_in_first_column: flag(&o, first, false) }
    };
    let mut next = 0;
    let ws = matrix_to_worksheet(&m, &method, "Sheet1", || {
        next += 1;
        ColumnId(next)
    });
    let mut out = Outputs::new();
    out.insert("ncols".into(), vec![ws.columns.len() as f64]);
    out.insert("nrows".into(), vec![ws.columns.iter().map(Column::len).max().unwrap_or(0) as f64]);
    let rows = ws.columns.iter().map(Column::len).max().unwrap_or(0);
    let mut cells = Vec::new();
    for r in 0..rows {
        for c in &ws.columns {
            cells.push(c.numeric().and_then(|v| v.get(r).copied()).unwrap_or(f64::NAN));
        }
    }
    out.insert("cells".into(), cells);
    // The coordinate written to a parameter row of each column (`"row": "p1"` is P1, otherwise a user parameter).
    if let Some(row) = args["row"].as_str() {
        let key = if row.len() == 2 && row.starts_with('p') { row.to_ascii_uppercase() } else { row.to_string() };
        for (k, c) in ws.columns.iter().enumerate() {
            out.insert(
                format!("lab{}", k + 1),
                vec![c.params.get(&key).and_then(|t| t.parse().ok()).unwrap_or(f64::NAN)],
            );
        }
    }
    Ok(out)
}

/// XYZ gridding of scattered points by the method named in `fn` (Origin's `xyz_tps` ...), into a `cols` x `rows`
/// matrix over the bounding box (0 or absent: the method's own default size).
fn grid(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y, z) = (book.col(args, "xc")?, book.col(args, "yc")?, book.col(args, "zc")?);
    let size = |key: &str| args[key].as_u64().unwrap_or(0) as usize;
    let method = match args["fn"].as_str().unwrap_or("") {
        "xyz_tps" => GridMethod::ThinPlateSpline,
        "xyz_shep" => GridMethod::Shepard,
        "xyz_renka" => GridMethod::RenkaCline,
        "xyz_sparse" => GridMethod::Sparse,
        other => return Err(format!("no Argos method for {other}")),
    };
    let mut opts = GridOptions { method, cols: size("cols"), rows: size("rows"), ..GridOptions::default() };
    // `xyz_sparse` alone makes 20 x 20; Argos's Sparse without a size takes the grid of the data instead.
    if method == GridMethod::Sparse && opts.cols == 0 {
        (opts.cols, opts.rows) = (20, 20);
    }
    let (m, _) = matrix_grid::xyz_gridding(&x, &y, &z, &opts, "MSheet1").map_err(|e| e.to_string())?;
    Ok(read_back(&m))
}

fn run_tool(tool: &str, book: &Book, args: &Value) -> Result<Outputs, String> {
    match tool {
        "grid" => grid(book, args),
        "matrix" => matrix(book, args),
        "matrix_to_sheet" => matrix_to_sheet(book, args),
        "rm_dunnett" => origin_rmdunnett::run(book, args),
        other => Err(format!("no Argos side for tool {other}")),
    }
}

#[test]
fn every_origin_case_matches() {
    run_fixtures(env!("CARGO_MANIFEST_DIR"), run_tool);
}
