//! Tool table of the Distribution Fit (`distfit`) against Origin's report sheet. Origin's report prints every
//! number as text with 5 decimals, so the numbers are read from text cells and compared to 6e-6 absolute plus
//! 2e-7 relative. The case arguments name the families of each group of rows (`fams` for the parameter table,
//! `ks_fams`, `km_fams`, ... for the goodness-of-fit rows that are compared).

use std::collections::BTreeMap;

use serde_json::Value;
use sheaf_calc::*;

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

/// Origin's decision text of a goodness-of-fit row at the 5 % level.
fn decision(fam: &str, p: f64) -> f64 {
    text_code(&if p < 0.05 { format!("Reject {fam}") } else { format!("Can't reject {fam}") })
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
        // Modified K-S: statistic of every row; the p as the table bound where Origin prints one, else the decision.
        let km: Vec<_> =
            names(args, "km_fams").iter().map(|f| fit(f).map(|r| r.ks_modified)).collect::<Result<_, _>>()?;
        out.insert("km_stat".into(), km.iter().map(|k| k.map_or(f64::NAN, |k| k.0)).collect());
        let bound = |p: f64| {
            text_code(if p > 0.15 {
                ">0.15"
            } else if p <= 0.01 {
                "<=0.01"
            } else {
                "between"
            })
        };
        let mut kmp = vec![];
        for f in names(args, "kmp_fams") {
            let p = fit(&f)?.ks_modified.and_then(|k| k.1).ok_or("no modified K-S p")?;
            kmp.push(bound(p));
        }
        out.insert("km_p".into(), kmp);
        let mut kmd = vec![];
        for f in names(args, "kmd_fams") {
            let p = fit(&f)?.ks_modified.and_then(|k| k.1).ok_or("no modified K-S p")?;
            kmd.push(decision(&f, p));
        }
        out.insert("km_dec".into(), kmd);
        // A-D: statistic of the rows with one, p of the Normal and Lognormal.
        let mut ad = vec![];
        for f in names(args, "ad_fams") {
            ad.push(fit(&f)?.ad);
        }
        out.insert("ad_stat".into(), ad);
        let mut adp = vec![];
        for f in names(args, "adp_fams") {
            adp.push(fit(&f)?.ad_p);
        }
        out.insert("ad_p".into(), adp);
        Ok(out)
    })())
}
