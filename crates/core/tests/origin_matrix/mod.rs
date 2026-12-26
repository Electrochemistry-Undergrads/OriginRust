//! The matrix side of the Origin comparisons, shared by the test targets that include it by path
//! (`crates/core/tests/it/origin_cases.rs` and `crates/plot/tests/it/origin_cases.rs`): the Origin command text of a case
//! (`w2m xy:=xcol ...`, `mshrink cols:=2 rows:=2`) is read here, so one string drives both Origin and Argos.
//! The including test declares `mod origin_common;` (the shared comparison) next to `mod origin_matrix;`.
#![allow(dead_code)]

use std::collections::BTreeMap;

use super::origin_common::*;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation};
use argos_core::matrix::{FlipDirection, MatrixSheet, Rotation};
use argos_core::matrix_convert::{ColumnParam, LabelSource, W2mOptions, XyLayout, worksheet_to_matrix, xyz_to_matrix};
use argos_core::matrix_expand::{ExpandOptions, ExpandOrder, expand_to_matrix, parse_factor};
use serde_json::Value;

/// The `key:=value` words of an Origin command line.
pub fn options(text: &str) -> BTreeMap<String, String> {
    text.split_whitespace()
        .filter_map(|w| w.trim_end_matches(';').split_once(":="))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

pub fn flag(o: &BTreeMap<String, String>, key: &str, default: bool) -> bool {
    o.get(key).map_or(default, |v| v != "0")
}

pub fn number(o: &BTreeMap<String, String>, key: &str, default: f64) -> Result<f64, String> {
    o.get(key).map_or(Ok(default), |v| v.parse::<f64>().map_err(|_| format!("{key}:={v} is not a number")))
}

pub fn w2m_options(o: &BTreeMap<String, String>) -> Result<W2mOptions, String> {
    let layout = match o.get("xy").map(String::as_str) {
        None | Some("noxy") => XyLayout::None,
        Some("xcol") => XyLayout::XAcrossColumns,
        Some("ycol") => XyLayout::YAcrossColumns,
        Some(other) => return Err(format!("xy:={other}")),
    };
    let label_key = if layout == XyLayout::YAcrossColumns { "ylabel" } else { "xlabel" };
    let labels = match o.get(label_key).map(String::as_str) {
        None | Some("none") => LabelSource::None,
        Some("row1") => LabelSource::FirstRow,
        Some("param") => LabelSource::Parameter(match o.get("param").map(String::as_str) {
            Some("L") | None => ColumnParam::LongName,
            Some("U") => ColumnParam::Units,
            Some("C") => ColumnParam::Comments,
            Some(user) => ColumnParam::User(user.to_string()),
        }),
        Some(other) => return Err(format!("{label_key}:={other}")),
    };
    let first = if layout == XyLayout::YAcrossColumns { "xcol" } else { "ycol" };
    Ok(W2mOptions {
        layout,
        labels,
        coords_in_first_column: flag(o, first, false),
        tolerance_percent: number(o, "tol", 5.0)?,
        linear_fit: flag(o, "lr", false),
        trim: flag(o, "trim", true),
    })
}

/// The worksheet of the case: every column of the book, with the label rows the arguments give
/// (`"longnames": {"B": "10"}`, `"units"`, `"comments"`).
pub fn columns(book: &Book, args: &Value) -> Vec<Column> {
    book.0
        .iter()
        .enumerate()
        .map(|(k, (letter, values))| {
            let mut c =
                Column::new(ColumnId(k as u64 + 1), letter, Designation::Y, ColumnData::numeric(values.clone()));
            let label = |key: &str| args[key][letter.as_str()].as_str().unwrap_or("").to_string();
            c.long_name = label("longnames");
            c.units = label("units");
            c.comments = label("comments");
            c
        })
        .collect()
}

pub fn matrix_of(book: &Book, args: &Value) -> Result<MatrixSheet, String> {
    if let Some(cmd) = args["xyz"].as_str() {
        let (x, y, z) = (book.col(args, "xc")?, book.col(args, "yc")?, book.col(args, "zc")?);
        let _ = cmd;
        return xyz_to_matrix(&x, &y, &z, "MSheet1").map_err(|e| e.to_string());
    }
    if !args["expand"].is_null() {
        let order = match args["order"].as_str() {
            Some("col") => ExpandOrder::Columns,
            _ => ExpandOrder::Rows,
        };
        let cols = columns(book, args);
        let refs: Vec<&Column> = cols.iter().collect();
        return parse_factor(&args["expand"].to_string())
            .and_then(|factor| expand_to_matrix(&refs, None, &ExpandOptions { factor, order }, "ExpandMat1"))
            .map(|(m, _)| m)
            .map_err(|e| e.to_string());
    }
    let cmd = args["w2m"].as_str().ok_or("the case has no w2m or xyz argument")?;
    let cols = columns(book, args);
    let refs: Vec<&Column> = cols.iter().collect();
    worksheet_to_matrix(&refs, &w2m_options(&options(cmd))?, "MSheet1").map_err(|e| e.to_string())
}

pub fn apply(m: MatrixSheet, op: &str) -> Result<MatrixSheet, String> {
    let name = op.split_whitespace().next().unwrap_or("").trim_end_matches(';');
    if name.is_empty() {
        return Ok(m);
    }
    let o = options(op);
    let count = |key: &str| number(&o, key, 2.0).map(|v| v as usize);
    match name {
        "mshrink" => m.shrink(count("cols")?, count("rows")?).map_err(|e| e.to_string()),
        "mexpand" => m.expand(count("cols")?, count("rows")?).map_err(|e| e.to_string()),
        "mtranspose" => Ok(m.transpose()),
        "mflip" => {
            let dir = match o.get("flip").map(String::as_str) {
                Some("vertical") => FlipDirection::Vertical,
                _ => FlipDirection::Horizontal,
            };
            Ok(m.flip(dir, flag(&o, "coord", false)))
        }
        "mrotate90" => Ok(m.rotate90(match o.get("degree").map(String::as_str) {
            Some("ccw90") => Rotation::Ccw90,
            Some("ccw180") => Rotation::Half,
            _ => Rotation::Cw90,
        })),
        other => Err(format!("operation {other}")),
    }
}
