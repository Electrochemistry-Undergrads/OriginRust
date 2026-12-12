//! Tool table of the variance tests (`vartest1`, `vartest2`) against Origin's X-functions of the same names. The
//! confidence limits of the dialog reports are the limits of the X-function at `alpha = 1 - level`, so `varint1` and
//! `varint2` compare `variance_interval` and `ratio_interval` with those.

use std::collections::BTreeMap;

use serde_json::Value;
use sheaf_calc::*;

use crate::origin_common::*;

fn tail_of(args: &Value) -> Result<Tail, String> {
    match args["tail"].as_str() {
        Some("two") => Ok(Tail::Two),
        Some("upper") => Ok(Tail::Upper),
        Some("lower") => Ok(Tail::Lower),
        other => Err(format!("tail {other:?}")),
    }
}

fn out(list: &[(&str, f64)]) -> Outputs {
    list.iter().map(|(k, v)| (k.to_string(), vec![*v])).collect::<BTreeMap<_, _>>()
}

fn one_sample(book: &Book, args: &Value) -> Result<VarTest, String> {
    vartest_one(&book.present(args, "x")?, arg_f64(args, "var")?, tail_of(args)?, arg_f64(args, "alpha")?)
        .ok_or_else(|| "Sheaf returned no result".to_string())
}

fn two_sample(book: &Book, args: &Value) -> Result<VarTest, String> {
    vartest_two(&book.present(args, "x")?, &book.present(args, "y")?, 1.0, tail_of(args)?, arg_f64(args, "alpha")?)
        .ok_or_else(|| "Sheaf returned no result".to_string())
}

pub fn run(tool: &str, book: &Book, args: &Value) -> Option<Result<Outputs, String>> {
    Some(match tool {
        "vartest1" => one_sample(book, args)
            .map(|r| out(&[("chi", r.statistic), ("df", r.df.0), ("p", r.p), ("lcl", r.lcl), ("ucl", r.ucl)])),
        "vartest2" => two_sample(book, args).map(|r| {
            out(&[("f", r.statistic), ("df1", r.df.0), ("df2", r.df.1), ("p", r.p), ("lcl", r.lcl), ("ucl", r.ucl)])
        }),
        // The descriptive statistics of the one-sample report: count, mean, standard deviation, variance.
        "vardesc" => one_sample(book, args).map(|r| {
            let s = r.samples[0];
            out(&[("n", s.n as f64), ("mean", s.mean), ("sd", s.sd), ("var", r.estimate)])
        }),
        "varint1" => one_sample(book, args).and_then(|r| {
            let (lcl, ucl) = variance_interval(r.samples[0].n, r.estimate, tail_of(args)?, arg_f64(args, "level")?);
            Ok(out(&[("lcl", lcl), ("ucl", ucl)]))
        }),
        "varint2" => two_sample(book, args).and_then(|r| {
            let (n1, n2) = (r.samples[0].n, r.samples[1].n);
            let (lcl, ucl) = ratio_interval(n1, n2, r.estimate, tail_of(args)?, arg_f64(args, "level")?);
            Ok(out(&[("lcl", lcl), ("ucl", ucl)]))
        }),
        _ => return None,
    })
}
