//! Tool table of the cross tabulation against Origin's `crosstab` X-function (report sheet cells). Every case gives
//! the table as `args.table` (rows of counts); the Origin side builds the same table from text levels or raw
//! number columns in `pre`.

use argos_calc::*;
use serde_json::Value;

use crate::origin_common::*;

fn table(args: &Value) -> Result<Crosstab, String> {
    let rows: Vec<Vec<usize>> = args["table"]
        .as_array()
        .ok_or("args.table")?
        .iter()
        .map(|r| r.as_array().unwrap_or(&vec![]).iter().filter_map(|v| v.as_u64().map(|v| v as usize)).collect())
        .collect();
    Crosstab::new(rows).map_err(|e| format!("{e:?}"))
}

fn test3(t: &ChiSquareTest) -> Vec<f64> {
    vec![t.statistic, t.df, t.p]
}

fn kappa7(t: &Crosstab) -> Result<Vec<f64>, String> {
    let k = t.kappa(0.05).ok_or("no kappa")?;
    Ok(vec![k.value, k.se, k.lcl, k.ucl, k.z, k.p_one_sided, k.p_two_sided])
}

fn ratios(t: &Crosstab, alpha: f64) -> Result<(Vec<f64>, Vec<f64>), String> {
    let o = t.odds_ratio(alpha).ok_or("no odds ratio")?;
    let rr = t.relative_risks(alpha).ok_or("no relative risks")?;
    Ok((vec![o.value, o.lcl, o.ucl], rr.iter().flat_map(|r| [r.value, r.lcl, r.ucl]).collect()))
}

/// The Cochran-Mantel-Haenszel block of the report: `args.strata` lists `[a, b, c, d]` of each layer.
fn cmh_outputs(args: &Value) -> Result<Outputs, String> {
    let strata: Vec<[[f64; 2]; 2]> = args["strata"]
        .as_array()
        .ok_or("args.strata")?
        .iter()
        .map(|l| {
            let v: Vec<f64> = l.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
            [[v[0], v[1]], [v[2], v[3]]]
        })
        .collect();
    let m = cmh(&strata, arg_f64(args, "alpha")?).ok_or("Argos returned no Cochran-Mantel-Haenszel result")?;
    let chi = |t: &ChiSquareTest| vec![t.statistic, t.df, t.p];
    Ok(Outputs::from([
        ("cmh".to_string(), chi(&m.corrected)),
        ("bd".to_string(), chi(&m.breslow_day)),
        ("tarone".to_string(), chi(&m.tarone)),
        ("or".to_string(), vec![m.odds_ratio, m.odds_ratio_limits.0, m.odds_ratio_limits.1]),
        ("lnor".to_string(), vec![m.log_odds_ratio(), m.log_odds_ratio_se]),
    ]))
}

pub fn run(tool: &str, _book: &Book, args: &Value) -> Option<Result<Outputs, String>> {
    if !tool.starts_with("ct_") {
        return None;
    }
    Some((|| {
        if tool == "ct_cmh" {
            return cmh_outputs(args);
        }
        if tool == "ct_levels" {
            // `levels` text levels against two, alternating (one number each), as the Origin side builds them.
            let n = args["levels"].as_u64().ok_or("args.levels")? as usize;
            let t = Crosstab::new((0..n).map(|i| if i % 2 == 0 { vec![0, 1] } else { vec![1, 0] }).collect())
                .map_err(|e| format!("{e:?}"))?;
            return Ok(Outputs::from([("pearson".to_string(), test3(&t.pearson()))]));
        }
        let t = table(args)?;
        let mut out = Outputs::new();
        let mut put = |k: &str, v: Vec<f64>| out.insert(k.to_string(), v);
        match tool {
            "ct_fisher" => {
                let f = t.fisher().ok_or("no Fisher test")?;
                put("fisher_lr", vec![f.p_less, f.p_greater]);
                put("fisher_two", vec![f.p_two_sided]);
            }
            "ct_yates" => {
                put("yates", test3(&t.yates().ok_or("no Yates test")?));
            }
            "ct_ratio" => {
                let (o, rr) = ratios(&t, arg_f64(args, "alpha")?)?;
                put("odds", o);
                put("rr", rr);
            }
            "ct_num2x2" => {
                put("pearson", test3(&t.pearson()));
                put("lr", test3(&t.likelihood_ratio()));
                put("linear", test3(&t.linear_association(&[1.0, 2.0], &[1.0, 2.0]).ok_or("no linear association")?));
                put("cont", test3(&t.yates().ok_or("no Yates test")?));
                let f = t.fisher().ok_or("no Fisher test")?;
                put("fisher_lr", vec![f.p_less, f.p_greater]);
                put("fisher_two", vec![f.p_two_sided]);
                put("kappa", kappa7(&t)?[..5].to_vec());
                put("kappa_p1", vec![kappa7(&t)?[5]]);
                put("kappa_p2", vec![kappa7(&t)?[6]]);
                put("bowker", test3(&t.bowker().ok_or("no Bowker test")?));
            }
            "ct_kappa" => {
                put("pearson", vec![t.pearson().statistic]);
                put("lr", vec![t.likelihood_ratio().statistic]);
                put("kappa", kappa7(&t)?[..5].to_vec());
                put("kappa_p1", vec![kappa7(&t)?[5]]);
                put("kappa_p2", vec![kappa7(&t)?[6]]);
                put("bowker", test3(&t.bowker().ok_or("no Bowker test")?));
            }
            "ct_resid" => {
                let cells = |f: &dyn Fn(usize, usize) -> f64| {
                    (0..t.rows()).flat_map(|i| (0..t.cols()).map(move |j| (i, j))).map(|(i, j)| f(i, j)).collect()
                };
                put("residual", cells(&|i, j| t.residual(i, j)));
                put("std_residual", cells(&|i, j| t.std_residual(i, j)));
                put("adj_residual", cells(&|i, j| t.adj_residual(i, j)));
            }
            other => return Err(format!("no crosstab tool {other}")),
        }
        Ok(out)
    })())
}
