//! Peak finding (`pkfind`, method `max`) and the peak chain (`integ1` over the rows the chain chose).

use crate::origin_common::*;
use argos_calc::*;
use serde_json::Value;
use std::collections::BTreeMap;

pub fn run(tool: &str, book: &Book, args: &Value) -> Option<Result<Outputs, String>> {
    match tool {
        "pkfind" | "pkfind_feet" | "pkfind_probe" => Some(pkfind(book, args)),
        "peak_chain" => Some(peak_chain(book, args)),
        "pa_int" => Some(pa_int(book, args)),
        "epw" => Some(epw(book, args)),
        "pa_anchors" => Some(pa_anchors(book, args)),
        _ => None,
    }
}

/// The options named like Origin's: `npts`, `dir` (p, n, b), `filter` (none, h, num) with `value`, `smooth`,
/// `fheight` and `hwidth` (null = not given).
fn options(args: &Value) -> Result<PeakOptions, String> {
    let direction = match args["dir"].as_str() {
        Some("p") => PeakDirection::Positive,
        Some("n") => PeakDirection::Negative,
        Some("b") => PeakDirection::Both,
        other => return Err(format!("dir {other:?}")),
    };
    let value = arg_f64(args, "value")?;
    let filter = match args["filter"].as_str() {
        Some("none") => PeakFilter::None,
        Some("h") => PeakFilter::Height(value),
        Some("num") => PeakFilter::Number(value as usize),
        other => return Err(format!("filter {other:?}")),
    };
    Ok(PeakOptions {
        npts: arg_f64(args, "npts")? as usize,
        direction,
        filter,
        smooth_points: arg_f64(args, "smooth")? as usize,
        foot_height: arg_f64(args, "fheight")?,
        max_half_width: args["hwidth"].as_f64(),
    })
}

/// A list padded with missing values to `nmax` entries, as Origin's output columns are read.
fn padded(mut v: Vec<f64>, nmax: usize) -> Vec<f64> {
    v.resize(nmax.max(v.len()), f64::NAN);
    v
}

fn pkfind(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = (book.col(args, "x")?, book.col(args, "y")?);
    let nmax = arg_f64(args, "nmax")? as usize;
    let r = find_peaks(&x, &y, &options(args)?);
    let rows = |v: &[usize]| padded(v.iter().map(|&r| r as f64).collect(), nmax);
    let at = |v: &[usize]| padded(v.iter().map(|&r| x[r - 1]).collect(), nmax);
    Ok(BTreeMap::from([
        ("center".into(), rows(&r.rows)),
        ("center_x".into(), padded(r.x.clone(), nmax)),
        ("center_y".into(), padded(r.y.clone(), nmax)),
        ("left".into(), rows(&r.left)),
        ("right".into(), rows(&r.right)),
        ("left_x".into(), at(&r.left)),
        ("right_x".into(), at(&r.right)),
    ]))
}

/// The three peaks of the generated data of `origin_peakchain.rs`: Argos finds the peaks and their limits
/// (baseline through (0, 0.05) and (20, 0.25), height filter 0.2); Origin integrates the corrected curve over
/// the rows given in the arguments, and the rows Argos chose are compared with them.
fn peak_chain(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = (book.col(args, "x")?, book.col(args, "y")?);
    let o = ChainOptions {
        baseline: ChainBaseline::Anchors(vec![(0.0, 0.05), (20.0, 0.25)], InterpMethod::Linear),
        find: FindOptions { filter: PeakFilter::Height(0.2), ..Default::default() },
        ..Default::default()
    };
    let r = analyze_peaks(&x, &y, &o).map_err(|e| format!("{e:?}"))?;
    let k = arg_f64(args, "peak")? as usize;
    let p = r.peaks.get(k).ok_or_else(|| format!("Argos found {} peaks, no peak {k}", r.peaks.len()))?;
    Ok(BTreeMap::from([
        ("npeaks".into(), vec![r.peaks.len() as f64]),
        ("left".into(), vec![(p.left_index + 1) as f64]),
        ("right".into(), vec![(p.right_index + 1) as f64]),
        ("area".into(), vec![p.area]),
        ("x0".into(), vec![p.center]),
        ("y0".into(), vec![p.height]),
        ("dx".into(), vec![p.fwhm]),
    ]))
}

/// Origin's Peak Analyzer, goal Integrate Peaks with its defaults (Constant baseline at the minimum, automatic
/// peak search): the rows of Integration_Result1 (limits, area, width, centre, height).
fn pa_int(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = (book.col(args, "x")?, book.col(args, "y")?);
    let o = ChainOptions { baseline: ChainBaseline::ConstantStat(BaselineStat::Minimum), ..Default::default() };
    let r = analyze_peaks(&x, &y, &o).map_err(|e| format!("{e:?}"))?;
    let col = |f: &dyn Fn(&PeakInfo) -> f64| r.peaks.iter().map(f).collect::<Vec<_>>();
    Ok(BTreeMap::from([
        ("area".into(), col(&|p| p.area)),
        ("left_x".into(), col(&|p| p.left_x)),
        ("right_x".into(), col(&|p| p.right_x)),
        ("fwhm".into(), col(&|p| p.fwhm)),
        ("center_x".into(), col(&|p| p.center)),
        ("height".into(), col(&|p| p.height)),
    ]))
}

/// The End Points Weighted baseline at every row (`end` is the fraction, as Origin's library function takes it).
fn epw(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = (book.col(args, "x")?, book.col(args, "y")?);
    let o = ChainOptions {
        baseline: ChainBaseline::EndPointsWeighted { end_percent: arg_f64(args, "end")? * 100.0 },
        ..Default::default()
    };
    let r = analyze_peaks(&x, &y, &o).map_err(|e| format!("{e:?}"))?;
    Ok(BTreeMap::from([("baseline".into(), r.baseline)]))
}

/// The User Defined (2nd Derivative) anchor points at the Auto settings.
fn pa_anchors(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = (book.col(args, "x")?, book.col(args, "y")?);
    let rows = argos_calc::second_derivative_anchors(&x, &y, arg_f64(args, "npts")? as usize);
    Ok(BTreeMap::from([
        ("anchor_x".into(), rows.iter().map(|&i| x[i]).collect()),
        ("anchor_y".into(), rows.iter().map(|&i| y[i]).collect()),
    ]))
}
