//! Origin comparisons of the descriptive statistics area: `colstats`, `stats`, the normality tests, the
//! frequency counts and the automatic bin range (case files `colstats`, `normtests`, `kslillie`, `freqcounts` and
//! `autobin`; see `tools/origin-ref/README.md`, "Data-driven comparisons").

use std::collections::BTreeMap;

use argos_calc::*;
use serde_json::Value;

use crate::origin_common::*;

pub fn run(tool: &str, book: &Book, args: &Value) -> Option<Result<Outputs, String>> {
    Some(match tool {
        "colstats" => Ok(colstats_outputs(book)),
        "stats_col" => stats_col_outputs(book, args),
        "normtests" => normtests_outputs(book, args),
        "freqcounts" => freqcounts_outputs(book, args),
        "autobin" => autobin_outputs(args),
        "percentiles" => Ok(percentile_outputs(book)),
        _ => return None,
    })
}

/// Column A's custom percentiles at the percents of column B, as the Percentiles box of Statistics on Columns.
fn percentile_outputs(book: &Book) -> Outputs {
    let present = |letter: &str| -> Vec<f64> {
        book.0.get(letter).map(|c| c.iter().copied().filter(|v| !v.is_nan()).collect()).unwrap_or_default()
    };
    let mut data = present("A");
    data.sort_by(f64::total_cmp);
    let pct = present("B").iter().map(|&p| percentile_origin(&data, p)).collect();
    Outputs::from([("pct".to_string(), pct)])
}

fn stat_fields(s: &Stats) -> [(&'static str, f64); 16] {
    [
        ("n", s.n as f64),
        ("mean", s.mean),
        ("sd", s.sd),
        ("sem", s.sem),
        ("min", s.min),
        ("q1", s.q1),
        ("median", s.median),
        ("q3", s.q3),
        ("max", s.max),
        ("iqr", s.iqr),
        ("sum", s.sum),
        ("variance", s.variance),
        ("skewness", s.skewness),
        ("kurtosis", s.kurtosis),
        ("cv", s.cv),
        ("missing", s.missing as f64),
    ]
}

/// Origin's `colstats`: one value per input column (in the order of the columns) for each statistic.
fn colstats_outputs(book: &Book) -> Outputs {
    let mut out = Outputs::new();
    for data in book.0.values() {
        for (name, v) in stat_fields(&stats(data)) {
            out.entry(name.to_string()).or_default().push(v);
        }
    }
    out
}

/// The `stats` X-Function of one column (the scalar results).
fn stats_col_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let s = stats(&book.col(args, "x")?);
    Ok(stat_fields(&s).into_iter().map(|(k, v)| (k.to_string(), vec![v])).collect())
}

fn one(out: &mut Outputs, name: &str, v: f64) {
    out.insert(name.to_string(), vec![v]);
}

/// Every normality test of one column.
fn normtests_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let x = book.present(args, "x")?;
    let mut out = Outputs::new();
    if let Some(r) = shapiro_wilk(&x) {
        one(&mut out, "sw_w", r.statistic);
        one(&mut out, "sw_p", r.p);
    }
    if let Some(d) = ks_distance(&x) {
        one(&mut out, "ks_d", d);
        one(&mut out, "lf_d", d);
    }
    if let Some(r) = kolmogorov_smirnov(&x) {
        one(&mut out, "ks_p", r.p);
    }
    if let Some(r) = lilliefors(&x) {
        one(&mut out, "lf_p", r.p);
    }
    if let Some(r) = anderson_darling(&x) {
        one(&mut out, "ad_a2", r.statistic);
        one(&mut out, "ad_p", r.p);
    }
    let k = dagostino(&x);
    let nan = TestResult { statistic: f64::NAN, p: f64::NAN };
    let (s, ku, o) = (k.skewness.unwrap_or(nan), k.kurtosis.unwrap_or(nan), k.omnibus.unwrap_or(nan));
    for (name, v) in [
        ("k2_skew_z", s.statistic),
        ("k2_skew_p", s.p),
        ("k2_kurt_z", ku.statistic),
        ("k2_kurt_p", ku.p),
        ("k2", o.statistic),
        ("k2_p", o.p),
    ] {
        one(&mut out, name, v);
    }
    if out.is_empty() {
        return Err("no normality test applies".into());
    }
    Ok(out)
}

/// The options of a `freqcounts` call written as in LabTalk (`inc:=2 min:=0 max:=8 outleft:=1`).
fn freqcounts_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let opts: BTreeMap<&str, &str> =
        args["opts"].as_str().unwrap_or("").split_whitespace().filter_map(|w| w.split_once(":=")).collect();
    if opts.contains_key("bins") {
        return Err("Argos has no custom bin list".into());
    }
    if (opts.contains_key("cmin") || opts.contains_key("cmax")) && args["ignore_closed"].as_bool() != Some(true) {
        return Err("Argos has no closed end rows (cmin, cmax)".into());
    }
    let num = |k: &str| opts.get(k).map(|v| v.parse::<f64>().map_err(|e| format!("{k}: {e}"))).transpose();
    let size = match (num("inc")?, num("intervals")?) {
        (_, Some(n)) if opts.get("stepby") == Some(&"1") => BinSize::Count(n as usize),
        (Some(w), _) => BinSize::Width(w),
        _ => BinSize::Auto,
    };
    let o = FreqOptions {
        min: num("min")?,
        max: num("max")?,
        size,
        below: opts.get("outleft") == Some(&"1"),
        above: opts.get("outright") == Some(&"1"),
    };
    let data: Vec<f64> = if args["data"].as_str() == Some("pow2") {
        // The value v appears 2^v times, v = 0 .. 10 (filled by a loop in Origin).
        (0..=10).flat_map(|v| std::iter::repeat_n(f64::from(v), 1 << v)).collect()
    } else {
        book.col(args, "x")?
    };
    let f = freq_counts(&data, &o).ok_or("Argos returned no result")?;
    let sentinel = |mut v: Vec<f64>| {
        // One cell past the last row: Origin shows nothing there, so a row Argos adds or drops is noticed.
        if args["exact_rows"].as_bool() != Some(true) {
            v.push(f64::NAN);
        }
        v
    };
    let percent = opts.get("show") == Some(&"percent");
    let scale = if percent { 100.0 } else { 1.0 };
    let rel = |v: Vec<f64>| v.into_iter().map(|r| r * scale).collect::<Vec<_>>();
    let mut out = BTreeMap::from([
        ("center".into(), sentinel(f.rows.iter().map(|r| r.center).collect())),
        ("end".into(), sentinel(f.rows.iter().map(|r| r.end).collect())),
        ("count".into(), sentinel(f.rows.iter().map(|r| r.count as f64).collect())),
        ("cum".into(), sentinel(f.cumulative().iter().map(|&c| c as f64).collect())),
    ]);
    if args["pct"].as_bool() == Some(true) {
        out.insert("pct".into(), sentinel(rel(f.relative())));
        out.insert("cum_pct".into(), sentinel(rel(f.cumulative_relative())));
    }
    Ok(out)
}

/// Origin's automatic bin range for `n` values between `lo` and `hi`: the size from the rule, and the edges for the
/// size Origin chose (`inc`, given in the case), as the earlier test compared them.
fn autobin_outputs(args: &Value) -> Result<Outputs, String> {
    let (lo, hi, inc) = (arg_f64(args, "lo")?, arg_f64(args, "hi")?, arg_f64(args, "inc")?);
    let n = arg_f64(args, "n")? as usize;
    let (first, last) = auto_bin_range(lo, hi, inc);
    Ok(BTreeMap::from([
        ("size".into(), vec![auto_bin_size(n, lo, hi)]),
        ("first".into(), vec![first]),
        ("last".into(), vec![last]),
    ]))
}
