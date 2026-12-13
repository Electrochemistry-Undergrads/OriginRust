//! The `smooth` tool of the case files (Origin's `smooth` X-Function) and the median filter.
//!
//! A case's `opts` is the option text of the Origin call (`method:=sg npts:=9 polyorder:=3 boundary:=reflect`);
//! the same text is read here, with Origin's defaults for what it leaves out. With `x` in the arguments Sheaf
//! gets the X column too (the methods that need X, and the FFT filter); `y` names the data column. `rows`
//! (a list of row numbers from 0) picks those rows of Sheaf's result, for the long series where only some rows
//! were read from Origin.

use std::collections::BTreeMap;

use crate::origin_common::*;
use serde_json::Value;
use sheaf_calc::*;

/// `key:=value` pairs of an option text.
fn options(text: &str) -> BTreeMap<&str, &str> {
    text.split_whitespace().filter_map(|w| w.split_once(":=")).collect()
}

fn number(opts: &BTreeMap<&str, &str>, key: &str, default: f64) -> Result<f64, String> {
    opts.get(key).map_or(Ok(default), |v| v.parse().map_err(|_| format!("option {key} is {v:?}")))
}

fn boundary(opts: &BTreeMap<&str, &str>) -> Result<Boundary, String> {
    match opts.get("boundary").copied() {
        None | Some("none") => Ok(Boundary::None),
        Some("reflect") => Ok(Boundary::Reflect),
        Some("repeat") => Ok(Boundary::Repeat),
        Some("periodic") => Ok(Boundary::Periodic),
        Some("extrap") => Ok(Boundary::Extrapolate),
        Some(other) => Err(format!("boundary {other:?}")),
    }
}

/// Sheaf's smoothing options for an Origin option text. Origin's defaults: Savitzky-Golay, 5 points, order 2,
/// percentile 50, span 0.1 of the points, binomial order 1.
fn smooth_options(text: &str) -> Result<SmoothOptions, String> {
    let opts = options(text);
    let span = if number(&opts, "prop", 1.0)? == 0.0 {
        LocalSpan::Points
    } else {
        LocalSpan::Proportion(number(&opts, "span", 0.1)?)
    };
    let method = match opts.get("method").copied() {
        None | Some("sg") => SmoothMethod::SavitzkyGolay { poly_order: number(&opts, "polyorder", 2.0)? as usize },
        Some("aav") => SmoothMethod::AdjacentAveraging { weighted: number(&opts, "weight", 0.0)? != 0.0 },
        Some("pf") => SmoothMethod::Percentile { percent: number(&opts, "percent", 50.0)? },
        Some("fft") => SmoothMethod::FftFilter,
        Some("lw") => SmoothMethod::Lowess { span },
        Some("le") => SmoothMethod::Loess { span },
        Some("bm") => SmoothMethod::Binomial { order: number(&opts, "order", 1.0)? as usize },
        Some(other) => return Err(format!("method {other:?}")),
    };
    Ok(SmoothOptions { method, npts: number(&opts, "npts", 5.0)? as usize, boundary: boundary(&opts)? })
}

fn picked(all: Vec<f64>, args: &Value) -> Outputs {
    let y = match args["rows"].as_array() {
        Some(rows) => rows.iter().filter_map(Value::as_u64).map(|r| all[r as usize]).collect(),
        None => all,
    };
    BTreeMap::from([("y".to_string(), y)])
}

pub fn run(tool: &str, book: &Book, args: &Value) -> Option<Result<Outputs, String>> {
    match tool {
        "smooth" => Some((|| {
            let opts = smooth_options(args["opts"].as_str().ok_or("no opts")?)?;
            let y = book.col(args, "y")?;
            let out =
                if args.get("x").is_some() { smooth_xy(&book.col(args, "x")?, &y, &opts) } else { smooth(&y, &opts) };
            Ok(picked(out, args))
        })()),
        "median_filter" => Some((|| {
            let text = args["opts"].as_str().ok_or("no opts")?;
            let opts = options(text);
            let edge = match boundary(&opts)? {
                Boundary::None => MedianEdge::Shrink,
                Boundary::Reflect => MedianEdge::Reflect,
                Boundary::Repeat => MedianEdge::Repeat,
                other => return Err(format!("boundary {other:?} has no median filter")),
            };
            let out = median_filter(&book.col(args, "y")?, number(&opts, "npts", 5.0)? as usize, edge)
                .ok_or("Sheaf returned no result")?;
            Ok(picked(out, args))
        })()),
        _ => None,
    }
}
