//! Tool table of the Distribution Fit (`distfit`) against Origin's report sheet. Origin's report prints every
//! number as text with 5 decimals, so the numbers are read from text cells and compared to 6e-6 absolute plus
//! 2e-7 relative. The case arguments name the families of each group of rows (`fams` for the parameter table,
//! `ks_fams`, `km_fams`, ... for the goodness-of-fit rows that are compared).

use std::collections::BTreeMap;

use argos_calc::*;
use serde_json::Value;

use crate::origin_common::*;

fn family(name: &str) -> Result<Family, String> {
    match name {
        "Normal" => Ok(Family::Normal),
        "Lognormal" => Ok(Family::Lognormal),
        "Exponential" => Ok(Family::Exponential),
        "Gamma" => Ok(Family::Gamma),
        "Weibull" => Ok(Family::Weibull),
        other => Err(format!("family {other}")),
    }
}

fn names(args: &Value, key: &str) -> Vec<String> {
    args[key].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// A p-value as the fixture holds it: the number, or the text of a table bound; NaN where there is none.
fn shown(p: Option<GofP>) -> f64 {
    match p {
        None => f64::NAN,
        Some(GofP::Value(v)) => v,
        Some(bound) => text_code(&format!("{}{}", bound.sign(), bound.value())),
    }
}

/// The decision cell of a row without a p: empty for the Weibull, `--` for the other families.
fn undecided(fam: &str) -> f64 {
    text_code(if fam == "Weibull" { "" } else { "--" })
}

/// Origin's decision text of a goodness-of-fit row at the 5 % level.
fn decision(fam: &str, p: f64) -> f64 {
    text_code(&if p > 0.05 { format!("Can't reject {fam}") } else { format!("Reject {fam}") })
}

pub fn run(tool: &str, book: &Book, args: &Value) -> Option<Result<Outputs, String>> {
    if tool != "distfit" {
        return None;
    }
    Some((|| {
        let data = book.present(&serde_json::json!({ "x": "A" }), "x")?;
        let fit = |f: &str| dist_fit(family(f)?, &data).map_err(|e| format!("{f}: {e:?}"));
        let mut out = BTreeMap::new();
        // Parameter table, in the order Origin lists the families and their parameters.
        let (mut pname, mut est, mut lo, mut hi) = (vec![], vec![], vec![], vec![]);
        for f in names(args, "fams") {
            let (fam, r) = (family(&f)?, fit(&f)?);
            for &i in fam.report_order() {
                pname.push(text_code(fam.param_names()[i]));
                est.push(r.params[i]);
                lo.push(r.limits[i].0);
                hi.push(r.limits[i].1);
            }
        }
        out.extend([("pname".into(), pname), ("est".into(), est), ("lo".into(), lo), ("hi".into(), hi)]);
        // Plain K-S: statistic, p and the decision (`--` without a statistic, which Origin prints below 3 numbers).
        let (mut s, mut p, mut d) = (vec![], vec![], vec![]);
        for f in names(args, "ks_fams") {
            match fit(&f)?.ks_plain {
                Some((ds, dp)) => (s.push(ds), p.push(dp), d.push(decision(&f, dp))),
                None => (s.push(f64::NAN), p.push(f64::NAN), d.push(text_code("--"))),
            };
        }
        out.extend([("ks_stat".into(), s), ("ks_p".into(), p), ("ks_dec".into(), d)]);
        // Modified K-S: statistic, p (a number or a table bound) and decision.
        let (mut s, mut p, mut d) = (vec![], vec![], vec![]);
        for f in names(args, "km_fams") {
            let k = fit(&f)?.ks_modified;
            s.push(k.map_or(f64::NAN, |k| k.0));
            p.push(shown(k.map(|k| k.1)));
            d.push(k.map_or_else(|| undecided(&f), |k| decision(&f, k.1.value())));
        }
        out.extend([("km_stat".into(), s), ("km_p".into(), p), ("km_dec".into(), d)]);
        // A-D: the same three.
        let (mut s, mut p, mut d) = (vec![], vec![], vec![]);
        for f in names(args, "ad_fams") {
            let r = fit(&f)?;
            s.push(r.ad);
            p.push(shown(r.ad_p));
            d.push(r.ad_p.map_or_else(|| undecided(&f), |k| decision(&f, k.value())));
        }
        out.extend([("ad_stat".into(), s), ("ad_p".into(), p), ("ad_dec".into(), d)]);
        Ok(out)
    })())
}
