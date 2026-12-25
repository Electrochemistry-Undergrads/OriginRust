//! Origin comparisons of the signal tools: `interp1`, `interp1xy` (suites `interp`, `bspline`), `differentiate`,
//! `integ1`, `subtract_ref` and `mathtool` (`curvemath`) and `normalize`. The cases are in
//! `tools/origin-ref/cases/{interp,bspline,differentiate,integ,curvemath,normalize}.json`.
//!
//! Each case passes the options of the Origin call as the string `opts` (`method:=spline boundary:=natural ...`);
//! it is read here with the defaults of Origin's dialog, so a case that leaves an option out gets that default on
//! both sides.

use std::collections::BTreeMap;

use argos_calc::*;
use serde_json::Value;

use crate::origin_common::*;

/// The `name:=value` words of `args.opts`.
fn opts(args: &Value) -> BTreeMap<&str, &str> {
    args["opts"].as_str().unwrap_or("").split_whitespace().filter_map(|w| w.split_once(":=")).collect()
}

fn opt_f64(o: &BTreeMap<&str, &str>, key: &str) -> Result<Option<f64>, String> {
    o.get(key).map(|v| v.parse::<f64>().map_err(|e| format!("{key}: {e}"))).transpose()
}

fn interp_options(o: &BTreeMap<&str, &str>) -> Result<InterpOptions, String> {
    let method = match o.get("method").copied().unwrap_or("linear") {
        "linear" => InterpMethod::Linear,
        "spline" => InterpMethod::CubicSpline,
        "akima" => InterpMethod::Akima,
        "bspline" => InterpMethod::BSpline,
        other => return Err(format!("method {other}")),
    };
    let boundary = match o.get("boundary").copied().unwrap_or("notaknot") {
        "natural" => SplineBoundary::Natural,
        "notaknot" => SplineBoundary::NotAKnot,
        other => return Err(format!("boundary {other}")),
    };
    let extrapolation = match o.get("option").copied().unwrap_or("extrap") {
        "extrap" => Extrapolation::Extrapolate,
        "miss" => Extrapolation::Missing,
        "repeat" => Extrapolation::Repeat,
        other => return Err(format!("option {other}")),
    };
    let smoothing = opt_f64(o, "sf")?.unwrap_or(0.0);
    Ok(InterpOptions { method, boundary, extrapolation, smoothing })
}

fn interp1_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let o = opts(args);
    let (x, y, at) = (book.col(args, "x")?, book.col(args, "y")?, book.col(args, "ix")?);
    let at: Vec<f64> = at.into_iter().take(args["nt"].as_u64().ok_or("nt")? as usize).collect();
    Ok(BTreeMap::from([("y".into(), interp1(&x, &y, &at, &interp_options(&o)?))]))
}

fn interp1xy_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let o = opts(args);
    let (x, y) = (book.col(args, "x")?, book.col(args, "y")?);
    let n = args["npts"].as_u64().ok_or("npts")? as usize;
    let (gx, gy) = interp1xy(&x, &y, n, opt_f64(&o, "xmin")?, opt_f64(&o, "xmax")?, &interp_options(&o)?);
    Ok(BTreeMap::from([("x".into(), gx), ("y".into(), gy)]))
}

fn differentiate_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let o = opts(args);
    let int = |k: &str, d: usize| opt_f64(&o, k).map(|v| v.map_or(d, |v| v as usize));
    let options = DiffOptions {
        order: int("order", 1)?,
        smooth: opt_f64(&o, "smooth")?.unwrap_or(0.0) != 0.0,
        poly: int("poly", 2)?,
        npts: int("npts", 20)?,
    };
    Ok(BTreeMap::from([("d".into(), differentiate(&book.col(args, "x")?, &book.col(args, "y")?, &options))]))
}

/// The row range of an Origin range suffix such as `[11:61]`.
fn row_range(args: &Value) -> Result<Option<(usize, usize)>, String> {
    let s = args["rng"].as_str().unwrap_or("").trim();
    if s.is_empty() {
        return Ok(None);
    }
    let (a, b) = s.trim_matches(['[', ']']).split_once(':').ok_or(format!("range {s}"))?;
    let n = |t: &str| t.parse::<usize>().map_err(|e| format!("range {s}: {e}"));
    Ok(Some((n(a)?, n(b)?)))
}

fn integ1_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let o = opts(args);
    let area_type = match o.get("type").copied().unwrap_or("math") {
        "abs" => AreaType::Absolute,
        _ => AreaType::Mathematical,
    };
    let options = IntegrateOptions {
        area_type,
        end_point_baseline: opt_f64(&o, "baseline")?.unwrap_or(0.0) != 0.0,
        rows: row_range(args)?,
    };
    let r = integrate(&book.col(args, "x")?, &book.col(args, "y")?, &options).ok_or("Argos returned no result")?;
    Ok(BTreeMap::from([
        ("area".into(), vec![r.area]),
        ("x1".into(), vec![r.x1]),
        ("x2".into(), vec![r.x2]),
        ("i1".into(), vec![r.i1 as f64]),
        ("i2".into(), vec![r.i2 as f64]),
        ("y0".into(), vec![r.peak_height]),
        ("x0".into(), vec![r.peak_x]),
        ("dx".into(), vec![r.width]),
        ("cum".into(), r.cumulative),
    ]))
}

fn curve_op(args: &Value) -> Result<CurveOp, String> {
    match args["op"].as_str() {
        Some("sub") => Ok(CurveOp::Subtract),
        Some("add") => Ok(CurveOp::Add),
        Some("mul") => Ok(CurveOp::Multiply),
        Some("div") => Ok(CurveOp::Divide),
        Some("pow") => Ok(CurveOp::Power),
        other => Err(format!("operator {other:?}")),
    }
}

fn curve_ref_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let r = curve_math_ref(
        &book.col(args, "x")?,
        &book.col(args, "y")?,
        &book.col(args, "rx")?,
        &book.col(args, "ry")?,
        curve_op(args)?,
        arg_bool(args, "common")?,
    )
    .ok_or("Argos returned no result")?;
    Ok(BTreeMap::from([("x".into(), r.x), ("y".into(), r.y)]))
}

fn curve_const_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let y = curve_math_const(&book.col(args, "y")?, curve_op(args)?, arg_f64(args, "c")?);
    Ok(BTreeMap::from([("x".into(), book.col(args, "x")?), ("y".into(), y)]))
}

fn normalize_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let o = opts(args);
    let method = match o.get("method").copied() {
        Some("specify") => NormalizeMethod::Divide(opt_f64(&o, "val")?.ok_or("val")?),
        Some("range") => NormalizeMethod::ZeroToOne,
        Some("range100") => NormalizeMethod::ZeroToHundred,
        Some("snd") => NormalizeMethod::ZScore,
        Some("max") => NormalizeMethod::Max,
        Some("min") => NormalizeMethod::Min,
        Some("mean") => NormalizeMethod::Mean,
        Some("median") => NormalizeMethod::Median,
        Some("sd") => NormalizeMethod::Sd,
        Some("norm") => NormalizeMethod::Norm,
        Some("mode") => NormalizeMethod::Mode,
        Some("sum") => NormalizeMethod::Sum,
        other => return Err(format!("method {other:?}")),
    };
    Ok(BTreeMap::from([("y".into(), normalize(&book.col(args, "y")?, method))]))
}

pub fn run(tool: &str, book: &Book, args: &Value) -> Option<Result<Outputs, String>> {
    Some(match tool {
        "interp1" => interp1_outputs(book, args),
        "interp1xy" => interp1xy_outputs(book, args),
        "differentiate" => differentiate_outputs(book, args),
        "integ1" => integ1_outputs(book, args),
        "subtract_ref" | "mathtool_ref" => curve_ref_outputs(book, args),
        "mathtool_const" => curve_const_outputs(book, args),
        "normalize" => normalize_outputs(book, args),
        "dfilter" => dfilter_outputs(book, args),
        _ => return None,
    })
}

/// IIR Filter at Fs 100 Hz with the dialog's ripple (1 dB) and attenuation (80 dB): the filtered signal of column A.
fn dfilter_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    use argos_calc::{FilterResponse, IirMethod, IirSpec};
    let y = book.0.get("A").ok_or("no column A")?;
    let text = |k: &str| args[k].as_str().ok_or(format!("no {k}"));
    let (response, cutoff, cutoff2) = match text("type")? {
        "low" => (FilterResponse::LowPass, "wn", None),
        "high" => (FilterResponse::HighPass, "wn", None),
        "bandpass" => (FilterResponse::BandPass, "wn1", Some("wn2")),
        _ => (FilterResponse::BandStop, "wn1", Some("wn2")),
    };
    let method = match text("method")? {
        "butter" => IirMethod::Butterworth,
        "cheby1" => IirMethod::Chebyshev1,
        "cheby2" => IirMethod::Chebyshev2,
        _ => IirMethod::Elliptic,
    };
    let spec = IirSpec {
        response,
        method,
        order: Some(args["order"].as_u64().ok_or("no order")? as usize),
        sample_frequency: Some(100.0),
        cutoff: Some(arg_f64(args, cutoff)?),
        cutoff2: cutoff2.map(|k| arg_f64(args, k)).transpose()?,
        forward_backward: args["filtfilt"].as_u64() == Some(1),
        ..IirSpec::default()
    };
    let filter = spec.design(None).map_err(|e| e.to_string())?;
    let out = spec.apply(&filter, y).map_err(|e| e.to_string())?;
    Ok(Outputs::from([("y".to_string(), out)]))
}
