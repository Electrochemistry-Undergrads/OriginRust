//! Tool table of the case files `xyzarea.json`, `wavelet.json` and `cwt.json` (and `kde2d.json`): XYZ surface
//! area, the discrete wavelet tools and the continuous wavelet transform.

use std::collections::BTreeMap;

use crate::origin_common::*;
use argos_calc::cwt::{CwtWavelet, cwt};
use argos_calc::kde2d::{Kde2dMethod, Kde2dOptions, density_2d};
use argos_calc::wavelet::{self, Extension, Threshold, Wavelet};
use argos_calc::xyzarea::xyz_surface_area;
use serde_json::Value;

pub fn run(tool: &str, book: &Book, args: &Value) -> Option<Result<Outputs, String>> {
    Some(match tool {
        "xyzarea" => xyzarea(book, args),
        "dwt" => dwt(book, args),
        "idwt" => idwt(book, args),
        "wtdenoise" => wtdenoise(book, args),
        "wtsmooth" => wtsmooth(book, args),
        "cwt" => cwt_coefficients(book, args),
        "kde2d" => kde2d(book, args),
        _ => return None,
    })
}

fn one(name: &str, v: Vec<f64>) -> Outputs {
    BTreeMap::from([(name.to_string(), v)])
}

fn xyzarea(book: &Book, _args: &Value) -> Result<Outputs, String> {
    let col = |k: &str| book.0.get(k).cloned().ok_or(format!("column {k}"));
    let r = xyz_surface_area(&col("A")?, &col("B")?, &col("C")?).map_err(|e| e.to_string())?;
    Ok(one("area", vec![r.area]))
}

fn index(args: &Value, key: &str) -> Result<usize, String> {
    args[key].as_u64().map(|v| v as usize).ok_or_else(|| format!("argument {key} is not an index"))
}

fn wavelet_of(args: &Value) -> Result<Wavelet, String> {
    match &args["type"] {
        Value::String(s) => Wavelet::parse(s).ok_or(format!("wavelet {s:?}")),
        _ => Wavelet::from_index(index(args, "type")?).ok_or("wavelet index".to_string()),
    }
}

fn extension_of(args: &Value) -> Result<Extension, String> {
    match &args["ext"] {
        Value::String(s) => Extension::parse(s).ok_or(format!("extension {s:?}")),
        _ => Extension::from_index(index(args, "ext")?).ok_or("extension index".to_string()),
    }
}

fn dwt(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (ca, cd) =
        wavelet::dwt(&book.col(args, "x")?, wavelet_of(args)?, extension_of(args)?).map_err(|e| format!("{e:?}"))?;
    Ok(BTreeMap::from([("ca".into(), ca), ("cd".into(), cd)]))
}

fn idwt(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (ca, cd) = (book.present(args, "ca")?, book.present(args, "cd")?);
    let y = wavelet::idwt(&ca, &cd, wavelet_of(args)?, extension_of(args)?).map_err(|e| format!("{e:?}"))?;
    Ok(one("out", y))
}

fn wtdenoise(book: &Book, args: &Value) -> Result<Outputs, String> {
    let threshold = match args["thrt"].as_str() {
        Some("custom") => Threshold::Custom(arg_f64(args, "thrd")?),
        Some("sqtwolog") => Threshold::SqtwoLog,
        other => return Err(format!("threshold type {other:?}")),
    };
    let level = index(args, "level")?;
    let y = wavelet::denoise(&book.col(args, "y")?, wavelet_of(args)?, extension_of(args)?, level, threshold)
        .map_err(|e| format!("{e:?}"))?;
    Ok(one("out", y))
}

fn wtsmooth(book: &Book, args: &Value) -> Result<Outputs, String> {
    let y = wavelet::smooth(&book.col(args, "y")?, wavelet_of(args)?, extension_of(args)?, arg_f64(args, "cutoff")?)
        .map_err(|e| format!("{e:?}"))?;
    Ok(one("out", y))
}

/// The coefficient columns, one per scale, as the CWTResults sheet is read: row by row.
fn cwt_coefficients(book: &Book, args: &Value) -> Result<Outputs, String> {
    let w = CwtWavelet::from_index(index(args, "type")?).ok_or("wavelet index")?;
    let cols = cwt(&book.present(args, "x")?, &book.present(args, "scales")?, w, arg_f64(args, "param")?)
        .map_err(|e| format!("{e:?}"))?;
    let rows = cols.first().map_or(0, Vec::len);
    Ok(one("coef", (0..rows).flat_map(|r| cols.iter().map(move |c| c[r])).collect()))
}

/// The 2D kernel density of two columns: the grid positions, the bandwidths and the matrix row by row.
fn kde2d(book: &Book, args: &Value) -> Result<Outputs, String> {
    let method = match args["method"].as_str() {
        Some("rot") => Kde2dMethod::RuleOfThumb,
        Some("bivariate") => Kde2dMethod::Bivariate,
        other => return Err(format!("2D density method {other:?}")),
    };
    let o = Kde2dOptions { method, ..Default::default() };
    let d = density_2d(&book.present(args, "x")?, &book.present(args, "y")?, &o).map_err(|e| e.to_string())?;
    Ok(BTreeMap::from([
        ("x".to_string(), d.x),
        ("y".to_string(), d.y),
        ("wx".to_string(), vec![d.wx]),
        ("wy".to_string(), vec![d.wy]),
        ("z".to_string(), d.z),
    ]))
}
