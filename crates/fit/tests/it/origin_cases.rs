//! Data-driven comparisons with Origin for the fitting crate: every fixture in `tests/data/origin/` is run here.
//!
//! The fixtures are made from the case files with `"crate": "fit"` in `tools/origin-ref/cases/` by
//! `tools/origin-ref/origin_cases.py` (see `tools/origin-ref/README.md`, "Data-driven comparisons"). [`run_tool`] maps
//! the tool name of a case to the Argos function and returns its outputs under the names the case file reads back
//! from Origin.

#[path = "../../../calc/tests/origin_common/mod.rs"]
mod origin_common;

use std::collections::BTreeMap;

use argos_fit::compare::{ModelSummary, Verdict, compare, rank};
use argos_fit::global::{GlobalDataset, GlobalOptions, GlobalWeighting, ParamOverride, dataset_param_name, fit_global};
use argos_fit::library;
use argos_fit::linear::{LinearOptions, PolyOptions, fit_linear, fit_polynomial};
use argos_fit::multi::{MultiOptions, fit_multiple};
use argos_fit::nlsf::{FitFunction, FitOptions, fit, fit_xyz};
use argos_fit::report::{FitReport, FitStatus, Weighting};
use argos_fit::xerr::{XErrOptions, fit_linear_xerr};
use origin_common::*;
use serde_json::Value;

fn put(out: &mut Outputs, name: &str, v: f64) {
    out.insert(name.to_string(), vec![v]);
}

fn letters(args: &Value, key: &str) -> Result<Vec<String>, String> {
    args[key]
        .as_array()
        .ok_or_else(|| format!("argument {key} is not a list of column letters"))?
        .iter()
        .map(|v| v.as_str().map(String::from).ok_or_else(|| format!("argument {key}: not a column letter")))
        .collect()
}

/// `fitMR`: Origin numbers the coefficients from 1 (the intercept, then the variables).
fn fitmr(book: &Book, args: &Value) -> Result<Outputs, String> {
    let xs: Vec<Vec<f64>> = letters(args, "x")?
        .iter()
        .map(|l| book.0.get(l).cloned().ok_or_else(|| format!("the book has no column {l}")))
        .collect::<Result<_, _>>()?;
    let y = book.col(args, "y")?;
    let opts = MultiOptions { fix_intercept: args["fix"].as_f64(), ..Default::default() };
    let r = fit_multiple(&xs, &[], &y, &opts).map_err(|e| e.to_string())?;
    let mut out = BTreeMap::new();
    for (i, p) in r.params.iter().enumerate() {
        let k = i + 1;
        put(&mut out, &format!("v{k}"), p.value);
        put(&mut out, &format!("e{k}"), p.std_error);
        put(&mut out, &format!("t{k}"), p.t_value);
        put(&mut out, &format!("p{k}"), p.prob_t);
    }
    let a = r.anova.as_ref().ok_or("no ANOVA table")?;
    put(&mut out, "SSE", r.stats.rss);
    put(&mut out, "SST", a.total_ss);
    put(&mut out, "ssr", a.model_ss);
    put(&mut out, "MSR", a.model_ms);
    put(&mut out, "MSE", a.error_ms);
    put(&mut out, "RMSE", r.stats.reduced_chi_sqr.sqrt());
    put(&mut out, "DOF", r.stats.dof as f64);
    put(&mut out, "COD", r.stats.r_squared);
    put(&mut out, "Rvalue", r.stats.pearson_r.ok_or("no r")?);
    put(&mut out, "Npts", r.stats.n_points as f64);
    put(&mut out, "Fvalue", a.f_value);
    put(&mut out, "PValue", a.prob_f);
    Ok(out)
}

fn verdict_text(v: Verdict, names: &[String; 2]) -> f64 {
    text_code(&match v {
        Verdict::Model(i) => names[i].clone(),
        Verdict::Inconclusive => "Inconclusive".into(),
        Verdict::NoConclusion => "No conclusion".into(),
    })
}

/// `fitcmpmodel`: the residual sums of squares, points and parameters of the two fits are inputs (as Origin held
/// them for the pair in the first run of these cases); AIC, BIC, the F test and the conclusions are computed here.
fn fitcmp(args: &Value) -> Result<Outputs, String> {
    let model = |i: u8| -> Result<ModelSummary, String> {
        Ok(ModelSummary {
            name: args[format!("func{i}")].as_str().unwrap_or("").to_string(),
            rss: arg_f64(args, &format!("rss{i}"))?,
            n: arg_f64(args, &format!("n{i}"))? as usize,
            params: arg_f64(args, &format!("k{i}"))? as usize,
        })
    };
    let (a, b) = (model(1)?, model(2)?);
    let r = compare(&a, &b);
    let names = [
        args["name1"].as_str().unwrap_or("Model1").to_string(),
        args["name2"].as_str().unwrap_or("Model2").to_string(),
    ];
    let flag = |k: &str| args[k].as_f64().unwrap_or(0.0) != 0.0;
    let mut out = BTreeMap::new();
    out.insert("rss".into(), vec![a.rss, b.rss]);
    out.insert("n".into(), vec![a.n as f64, b.n as f64]);
    out.insert("k".into(), vec![a.params as f64, b.params as f64]);
    out.insert("aic".into(), r.aic.to_vec());
    out.insert("weight".into(), r.aic_weight.to_vec());
    out.insert("bic".into(), r.bic.to_vec());
    out.insert("dbic".into(), r.bic_delta.to_vec());
    put(&mut out, "f", r.ftest.f);
    put(&mut out, "df1", r.ftest.df1 as f64);
    put(&mut out, "df2", r.ftest.df2 as f64);
    put(&mut out, "p", r.ftest.prob);
    let mut concl = Vec::new();
    if flag("aic") {
        concl.push(verdict_text(r.aic_verdict, &names));
    }
    if flag("bic") {
        concl.push(verdict_text(r.bic_verdict, &names));
    }
    if flag("ftest") {
        concl.push(verdict_text(r.ftest.verdict, &names));
    }
    out.insert("concl".into(), concl);
    Ok(out)
}

/// `funcRank`: the names, sums of squares and parameter counts of the models are inputs (as Origin printed them);
/// the order (by BIC) and the two criteria are computed here.
fn fitrank(args: &Value) -> Result<Outputs, String> {
    let list = |key: &str| args[key].as_array().cloned().ok_or_else(|| format!("argument {key} is not a list"));
    let n = arg_f64(args, "n")? as usize;
    let models = list("names")?
        .iter()
        .zip(list("rss")?)
        .zip(list("k")?)
        .map(|((name, rss), k)| {
            Ok(ModelSummary {
                name: name.as_str().ok_or("a name")?.to_string(),
                rss: rss.as_f64().ok_or("a sum of squares")?,
                n,
                params: k.as_u64().ok_or("a parameter count")? as usize,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let rows = rank(&models);
    let mut out = BTreeMap::new();
    out.insert("order".into(), rows.iter().map(|r| text_code(&r.summary.name)).collect());
    out.insert("aic".into(), rows.iter().map(|r| r.aic).collect());
    out.insert("bic".into(), rows.iter().map(|r| r.bic).collect());
    Ok(out)
}

/// `NLFit` of one dataset: `x` is column A, `y` column B and the errors column C. `args.init` holds the starting
/// values Origin chose (without it Argos starts from its own); `fixed`, `lower` and `upper` are by parameter name.
fn nlsf(book: &Book, args: &Value) -> Result<Outputs, String> {
    let name = args["func"].as_str().ok_or("no function")?;
    let mut f = if let Some(formula) = args["formula"].as_str() {
        let names: Vec<&str> =
            args["params"].as_array().ok_or("no parameter names")?.iter().filter_map(Value::as_str).collect();
        FitFunction::from_formula("User defined", formula, &names).map_err(|e| e.to_string())?
    } else {
        library::get(name).ok_or_else(|| format!("no function {name}"))?
    };
    for (k, v) in args["fixed"].as_object().into_iter().flatten() {
        f = f.with_fixed(k, v.as_f64().ok_or("fixed value")?);
    }
    for (k, v) in args["lower"].as_object().into_iter().flatten() {
        f = f.with_bounds(k, v.as_f64(), None);
    }
    for (k, v) in args["upper"].as_object().into_iter().flatten() {
        f = f.with_bounds(k, None, v.as_f64());
    }
    // Start where Origin started, so that both programs follow the same path.
    for (k, v) in args["init"].as_object().into_iter().flatten() {
        if !f.params.iter().any(|p| &p.name == k && p.fixed) {
            f = f.with_initial(k, v.as_f64().ok_or("starting value")?);
        }
    }
    let col = |l: &str| book.0.get(l).cloned().ok_or(format!("the book has no column {l}"));
    let (x, y) = (col("A")?, col("B")?);
    let mut opts = FitOptions::default();
    if let Some(m) = args["max_iter"].as_u64() {
        opts.max_iterations = m as usize;
    }
    let errs = || col("C");
    match args["weight"].as_str() {
        Some("ins") if args["direct_weights"].as_bool() == Some(true) => {
            opts.weighting = Weighting::Direct(errs()?.iter().map(|e| 1.0 / (e * e)).collect());
        }
        Some("ins") => opts.weighting = Weighting::Instrumental(errs()?),
        Some("stat") => opts.weighting = Weighting::Statistical,
        _ => {}
    }
    let r = fit(&f, &x, &y, &opts).map_err(|e| e.to_string())?;
    nl_outputs(&r, args)
}

/// A global fit (`mode:=global`) of the datasets in columns B, C, ... against column A, with the errors in the
/// columns after them. `args.share` names the shared parameters, `args.init` holds Origin's starting value of every
/// parameter copy (`y0`, `y0_2`, ...) and `args.fixed` the values held. The parameter outputs list the distinct
/// copies in the order of `args.names` (dataset by dataset, a shared parameter once).
fn nlsf_global(book: &Book, args: &Value) -> Result<Outputs, String> {
    let f = library::get(args["func"].as_str().ok_or("no function")?).ok_or("unknown function")?;
    let col = |l: &str| book.0.get(l).cloned().ok_or(format!("the book has no column {l}"));
    let nd = args["nsets"].as_u64().ok_or("no nsets")? as usize;
    let x = col("A")?;
    let datasets: Vec<GlobalDataset> = (0..nd)
        .map(|d| Ok(GlobalDataset { x: x.clone(), y: col(&"BCD"[d..d + 1])? }))
        .collect::<Result<_, String>>()?;
    let share: Vec<&str> = args["share"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut o = GlobalOptions::new(f.params.iter().map(|p| share.contains(&p.name.as_str())).collect());
    for (j, p) in f.params.iter().enumerate() {
        for d in 0..nd {
            if share.contains(&p.name.as_str()) && d > 0 {
                continue;
            }
            let name = dataset_param_name(&p.name, d);
            let fixed = args["fixed"][&name].as_f64();
            let init = fixed.or(args["init"][&name].as_f64());
            o.overrides.push(ParamOverride { dataset: d, param: j, initial: init, fixed: fixed.map(|_| true) });
        }
    }
    if args["weight"].as_str() == Some("ins") {
        let errs = (0..nd).map(|d| col(&"ABCDEFG"[1 + nd + d..2 + nd + d])).collect::<Result<Vec<_>, _>>()?;
        o.weighting = GlobalWeighting::Instrumental(errs);
    }
    let g = fit_global(&f, &datasets, &o).map_err(|e| e.to_string())?;
    let r = &g.combined;
    let mut out = BTreeMap::new();
    let names: Vec<&str> = args["names"].as_array().ok_or("no names")?.iter().filter_map(Value::as_str).collect();
    let ps: Vec<_> =
        names.iter().map(|n| r.param(n).ok_or_else(|| format!("no parameter {n}"))).collect::<Result<_, _>>()?;
    out.insert("value".into(), ps.iter().map(|p| p.value).collect());
    out.insert("se".into(), ps.iter().map(|p| p.std_error).collect());
    out.insert("t".into(), ps.iter().map(|p| p.t_value).collect());
    out.insert("dep".into(), ps.iter().map(|p| p.dependency).collect());
    for n in &names {
        put(&mut out, &format!("i_{n}"), args["init"][*n].as_f64().unwrap_or(f64::NAN));
    }
    put(&mut out, "n", r.stats.n_points as f64);
    put(&mut out, "dof", r.stats.dof as f64);
    put(&mut out, "red_chi", r.stats.reduced_chi_sqr);
    put(&mut out, "rss", r.stats.rss);
    put(&mut out, "r2", r.stats.r_squared);
    put(&mut out, "adj_r2", r.stats.adj_r_squared);
    out.insert("ds_rss".into(), g.datasets.iter().map(|d| d.stats.rss).collect());
    out.insert("ds_r2".into(), g.datasets.iter().map(|d| d.stats.r_squared).collect());
    let a = r.anova.as_ref().ok_or("no ANOVA table")?;
    put(&mut out, "model_df", a.model_df as f64);
    put(&mut out, "error_df", a.error_df as f64);
    put(&mut out, "total_df", a.total_df as f64);
    put(&mut out, "model_ss", a.model_ss);
    put(&mut out, "total_ss", a.total_ss);
    put(&mut out, "utotal_ss", a.uncorrected_total_ss);
    put(&mut out, "f", a.f_value);
    Ok(out)
}

/// A surface fit `z = f(x, y)` on columns A, B and C, started from Origin's values when `args.init` has them.
fn surface(book: &Book, args: &Value) -> Result<Outputs, String> {
    let name = args["func"].as_str().ok_or("no function")?;
    let mut f = library::get(name).ok_or_else(|| format!("no function {name}"))?;
    for (k, v) in args["init"].as_object().into_iter().flatten() {
        f = f.with_initial(k, v.as_f64().ok_or("starting value")?);
    }
    let col = |l: &str| book.0.get(l).cloned().ok_or(format!("the book has no column {l}"));
    let r = fit_xyz(&f, &col("A")?, &col("B")?, &col("C")?, &FitOptions::default()).map_err(|e| e.to_string())?;
    nl_outputs(&r, args)
}

/// The numbers of a nonlinear fit report under the names the case files read back.
fn nl_outputs(r: &FitReport, args: &Value) -> Result<Outputs, String> {
    let mut out = BTreeMap::new();
    let by = |g: &dyn Fn(&argos_fit::report::Parameter) -> f64| r.params.iter().map(g).collect::<Vec<_>>();
    out.insert("value".into(), by(&|p| p.value));
    out.insert("se".into(), by(&|p| p.std_error));
    out.insert("t".into(), by(&|p| p.t_value));
    out.insert("prob".into(), by(&|p| p.prob_t));
    out.insert("dep".into(), by(&|p| p.dependency));
    for p in &r.params {
        put(&mut out, &format!("i_{}", p.name), args["init"][&p.name].as_f64().unwrap_or(f64::NAN));
    }
    put(&mut out, "niter", r.stats.iterations.map_or(f64::NAN, |i| i as f64));
    put(&mut out, "n", r.stats.n_points as f64);
    put(&mut out, "dof", r.stats.dof as f64);
    put(&mut out, "red_chi", r.stats.reduced_chi_sqr);
    put(&mut out, "rss", r.stats.rss);
    put(&mut out, "r2", r.stats.r_squared);
    put(&mut out, "adj_r2", r.stats.adj_r_squared);
    put(
        &mut out,
        "status",
        text_code(match r.status {
            FitStatus::Converged => "Succeeded(100)",
            FitStatus::MaxIterations => "Failed(-200)",
            _ => "other",
        }),
    );
    let a = r.anova.as_ref().ok_or("no ANOVA table")?;
    put(&mut out, "model_df", a.model_df as f64);
    put(&mut out, "total_df", a.total_df as f64);
    put(&mut out, "model_ss", a.model_ss);
    put(&mut out, "total_ss", a.total_ss);
    put(&mut out, "utotal_ss", a.uncorrected_total_ss);
    put(&mut out, "f", a.f_value);
    Ok(out)
}

fn xy(book: &Book) -> Result<(Vec<f64>, Vec<f64>), String> {
    let col = |l: &str| book.0.get(l).cloned().ok_or(format!("the book has no column {l}"));
    Ok((col("A")?, col("B")?))
}

/// `fitlr`: a straight line, intercept `a`, slope `b`, their errors and r.
fn fitlr(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = xy(book)?;
    let opts = LinearOptions {
        fix_intercept: args["fix_intercept"].as_f64(),
        fix_slope: args["fix_slope"].as_f64(),
        ..Default::default()
    };
    let r = fit_linear(&x, &y, &opts).map_err(|e| e.to_string())?;
    let mut out = BTreeMap::new();
    put(&mut out, "a", r.params[0].value);
    put(&mut out, "b", r.params[1].value);
    put(&mut out, "aerr", r.params[0].std_error);
    put(&mut out, "berr", r.params[1].std_error);
    put(&mut out, "r", r.stats.pearson_r.unwrap_or(f64::NAN));
    put(&mut out, "pts", r.stats.n_points as f64);
    Ok(out)
}

/// `fitpoly`: coefficients `c1..` (intercept first), their errors `e1..`, adjusted R-square, R-square (COD) and N.
fn fitpoly(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = xy(book)?;
    let order = args["order"].as_u64().ok_or("no order")? as usize;
    let opts = PolyOptions { fix_intercept: args["fix_intercept"].as_f64(), ..Default::default() };
    let r = fit_polynomial(&x, &y, order, &opts).map_err(|e| e.to_string())?;
    let mut out = BTreeMap::new();
    for (i, p) in r.params.iter().enumerate() {
        put(&mut out, &format!("c{}", i + 1), p.value);
        put(&mut out, &format!("e{}", i + 1), p.std_error);
    }
    put(&mut out, "AdjRSq", r.stats.adj_r_squared);
    put(&mut out, "RSqCOD", r.stats.r_squared);
    put(&mut out, "N", r.stats.n_points as f64);
    Ok(out)
}

/// The numbers of an `nlfit` of a line or polynomial: Origin's nltree and its report sheet, from our closed form.
fn fitlin_nl(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = xy(book)?;
    let weighting = match args["weight"].as_str() {
        Some("ins") => Weighting::Instrumental(book.0.get("C").cloned().ok_or("no error column C")?),
        Some("stat") => Weighting::Statistical,
        _ => Weighting::None,
    };
    let r: FitReport = match args["order"].as_u64() {
        Some(o) => fit_polynomial(&x, &y, o as usize, &PolyOptions { weighting, ..Default::default() }),
        None => fit_linear(&x, &y, &LinearOptions { weighting, ..Default::default() }),
    }
    .map_err(|e| e.to_string())?;
    let mut out = BTreeMap::new();
    put(&mut out, "ChiSqr", r.stats.reduced_chi_sqr);
    put(&mut out, "SSR", r.stats.rss);
    put(&mut out, "COD", r.stats.r_squared);
    put(&mut out, "r", r.stats.pearson_r.unwrap_or(f64::NAN));
    put(&mut out, "Dof", r.stats.dof as f64);
    put(&mut out, "FitStatus", if r.status == FitStatus::Exact { 100.0 } else { f64::NAN });
    out.insert("nl_params".into(), r.params.iter().flat_map(|p| [p.value, p.std_error, p.t_value, p.prob_t]).collect());
    let s = &r.stats;
    out.insert(
        "nl_stats".into(),
        vec![s.n_points as f64, s.dof as f64, s.reduced_chi_sqr, s.rss, s.r_squared, s.adj_r_squared],
    );
    let a = r.anova.as_ref().ok_or("no ANOVA table")?;
    out.insert("nl_error".into(), vec![a.error_df as f64, a.error_ss, a.error_ms]);
    out.insert("nl_total".into(), vec![a.total_df as f64, a.total_ss]);
    Ok(out)
}

/// Linear fit with X error. `flags` says which error columns are used (1: C for x, 2: D for y); an error
/// that is not given counts as 1, as in Origin's library.
fn linxerr(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = xy(book)?;
    let flags = arg_f64(args, "flags")? as u32;
    let errors = |bit: u32, letter: &str| match flags & bit {
        0 => Ok(vec![1.0; x.len()]),
        _ => book.0.get(letter).cloned().ok_or_else(|| format!("the book has no column {letter}")),
    };
    let opts = XErrOptions { confidence_level: arg_f64(args, "level")?, ..Default::default() };
    let r = fit_linear_xerr(&x, &y, &errors(1, "C")?, &errors(2, "D")?, &opts).map_err(|e| e.to_string())?;
    let mut out = BTreeMap::new();
    for (p, k) in r.params.iter().zip(["a", "b"]) {
        put(&mut out, k, p.value);
        put(&mut out, &format!("{k}e"), p.std_error);
        put(&mut out, &format!("{k}t"), p.t_value);
        put(&mut out, &format!("{k}p"), p.prob_t);
        put(&mut out, &format!("hw{k}"), (p.ucl - p.lcl) / 2.0);
    }
    put(&mut out, "n", r.stats.n_points as f64);
    put(&mut out, "dof", r.stats.dof as f64);
    put(&mut out, "rchi", r.stats.reduced_chi_sqr);
    put(&mut out, "ssr", r.stats.rss);
    put(&mut out, "rmse", r.stats.reduced_chi_sqr.sqrt());
    put(&mut out, "r", r.stats.pearson_r.ok_or("no r")?);
    put(&mut out, "c00", r.covariance[0]);
    put(&mut out, "c01", r.covariance[1]);
    put(&mut out, "c11", r.covariance[3]);
    Ok(out)
}

/// What Origin's routine returns for the same data: 0 for a line, -112 when the iteration does not stop.
fn linxerr_rc(book: &Book) -> Result<Outputs, String> {
    let (x, y) = xy(book)?;
    let col = |l: &str| book.0.get(l).cloned().ok_or_else(|| format!("the book has no column {l}"));
    let rc = match fit_linear_xerr(&x, &y, &col("C")?, &col("D")?, &XErrOptions::default()) {
        Ok(_) => 0.0,
        Err(e) if e.to_string().contains("did not converge") => -112.0,
        Err(e) => return Err(e.to_string()),
    };
    let mut out = BTreeMap::new();
    put(&mut out, "rc", rc);
    Ok(out)
}

/// The layout the helper `tools/origin-ref/numbers-ref.c` writes: seven numbers per parameter, then N, DOF, reduced chi-square,
/// SSR, R-square, adjusted R-square and R, then the ANOVA table.
fn lib_outputs(r: &FitReport) -> BTreeMap<String, Vec<f64>> {
    let mut out = BTreeMap::new();
    out.insert(
        "params".into(),
        r.params
            .iter()
            .flat_map(|p| {
                // The library leaves the error of a fixed parameter missing (Origin's report sheet shows 0, as
                // Argos). The limits are compared as their middle and half width.
                let se = if p.fixed { f64::NAN } else { p.std_error };
                [p.value, se, p.t_value, p.prob_t, (p.lcl + p.ucl) / 2.0, (p.ucl - p.lcl) / 2.0]
            })
            .collect(),
    );
    let s = &r.stats;
    let mut stats = vec![s.n_points as f64, s.dof as f64, s.reduced_chi_sqr, s.rss, s.r_squared, s.adj_r_squared];
    // Only the straight line has an R in Argos's report (and in Origin's).
    // The library's R has no sign (the report's, measured through fitlr, has the sign of the slope).
    stats.extend(s.pearson_r.map(f64::abs));
    out.insert("stats".into(), stats);
    if let Some(a) = r.anova.as_ref() {
        out.insert(
            "anova".into(),
            vec![
                a.model_df as f64,
                a.model_ss,
                a.model_ms,
                a.error_df as f64,
                a.error_ss,
                a.error_ms,
                a.total_df as f64,
                a.total_ss,
                a.f_value,
                a.prob_f,
            ],
        );
    }
    out
}

fn lib_weighting(book: &Book, args: &Value) -> Result<Weighting, String> {
    let c = || book.0.get("C").cloned().ok_or("no column C");
    Ok(match args["weight"].as_u64() {
        Some(1) => Weighting::Direct(c()?),
        Some(2) => Weighting::Instrumental(c()?),
        _ => Weighting::None,
    })
}

/// `ocmath_linear_fit` with every option: weighting, scaling, level, fixed intercept or slope ("0/0" means free).
fn linfit_lib(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = xy(book)?;
    let opts = LinearOptions {
        fix_intercept: args["fi"].as_f64(),
        fix_slope: args["fs"].as_f64(),
        weighting: lib_weighting(book, args)?,
        confidence_level: arg_f64(args, "conf")?,
        scale_errors_by_reduced_chi_sqr: args["chi"].as_u64() == Some(1),
    };
    Ok(lib_outputs(&fit_linear(&x, &y, &opts).map_err(|e| e.to_string())?))
}

fn polyfit_lib(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = xy(book)?;
    let order = args["order"].as_u64().ok_or("no order")? as usize;
    let opts = PolyOptions {
        fix_intercept: args["fi"].as_f64(),
        weighting: lib_weighting(book, args)?,
        confidence_level: arg_f64(args, "conf")?,
        scale_errors_by_reduced_chi_sqr: args["chi"].as_u64() == Some(1),
    };
    Ok(lib_outputs(&fit_polynomial(&x, &y, order, &opts).map_err(|e| e.to_string())?))
}

/// `ocmath_linear_fit_xyerror_york2003` on columns A, B with errors C (x) and D (y). The library fills N, DOF,
/// reduced chi-square and SSR of the statistics only.
fn xerr(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = xy(book)?;
    let sx = book.0.get("C").ok_or("no column C")?;
    let sy = book.0.get("D").ok_or("no column D")?;
    let opts = XErrOptions { confidence_level: arg_f64(args, "conf")?, ..Default::default() };
    let mut out = lib_outputs(&fit_linear_xerr(&x, &y, sx, sy, &opts).map_err(|e| e.to_string())?);
    if let Some(s) = out.get_mut("stats") {
        s.truncate(4);
    }
    Ok(out)
}

fn run_tool(tool: &str, book: &Book, args: &Value) -> Result<Outputs, String> {
    match tool {
        "linxerr" => linxerr(book, args),
        "linxerr_rc" => linxerr_rc(book),
        "linfit_lib" => linfit_lib(book, args),
        "polyfit_lib" => polyfit_lib(book, args),
        "xerr" => xerr(book, args),
        "fitmr" => fitmr(book, args),
        "fitrank" => fitrank(args),
        "fitcmp" => fitcmp(args),
        "nlsf" => nlsf(book, args),
        "nlsf_global" => nlsf_global(book, args),
        "surface" => surface(book, args),
        "fitlr" => fitlr(book, args),
        "fitpoly" => fitpoly(book, args),
        "fitlin_nl" => fitlin_nl(book, args),
        other => Err(format!("unknown tool {other}")),
    }
}

#[test]
fn every_origin_case_matches() {
    origin_common::run_fixtures(env!("CARGO_MANIFEST_DIR"), run_tool);
}
