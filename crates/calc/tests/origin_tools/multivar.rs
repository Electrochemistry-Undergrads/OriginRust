//! Tool table of the multivariate and survival comparisons: Kaplan-Meier (`kaplanmeier`), k-means (`kmeans`) and
//! principal components (`pca`). Each tool returns more outputs than a case reads; a case compares the outputs its
//! profile names (the sheet cells it reads from Origin's report).

use std::collections::BTreeMap;

use argos_calc::{KmeansOptions, PcaOptions, RankTest, kaplan_meier, kmeans, pca, rank_test};
use serde_json::Value;

use crate::origin_common::*;

pub fn run(tool: &str, book: &Book, args: &Value) -> Option<Result<Outputs, String>> {
    Some(match tool {
        "kaplan" => kaplan(book, args),
        "kmeans" => kmeans_outputs(book, args),
        "pca" => pca_outputs(book, args),
        _ => return None,
    })
}

fn nan_or(x: Option<f64>) -> f64 {
    x.unwrap_or(f64::NAN)
}

/// Columns `time` (A), `censor` (B, 1 = censored) and optionally `group` (C): one sample per distinct group value,
/// in increasing order. Outputs per group `g` (from 1): `g<g>_S`, `_SE`, `_events`, `_risk` (one per case, in time
/// order; NaN where Origin shows `--`), `_q` (25, 50, 75 percent: estimate, lower, upper), `_mean` (mean, standard
/// error, lower, upper) and `_sf` (per case: S, upper, lower of the curve sheet, NaN where the curve has no step);
/// overall `counts` (n, events, censored per group) and, with two or more groups, `tests` (chi-square, df, p of the
/// log-rank, Breslow and Tarone-Ware tests).
fn kaplan(book: &Book, args: &Value) -> Result<Outputs, String> {
    let time = book.col(args, "time")?;
    let censor = book.col(args, "censor")?;
    let group = if args.get("group").is_some() { Some(book.col(args, "group")?) } else { None };
    let keys: Vec<f64> = match &group {
        Some(g) => {
            let mut k = g.clone();
            k.sort_by(f64::total_cmp);
            k.dedup();
            k
        }
        None => vec![0.0],
    };
    let samples: Vec<(Vec<f64>, Vec<bool>)> = keys
        .iter()
        .map(|&k| {
            let idx: Vec<usize> = (0..time.len()).filter(|&i| group.as_ref().is_none_or(|g| g[i] == k)).collect();
            (idx.iter().map(|&i| time[i]).collect(), idx.iter().map(|&i| censor[i] == 1.0).collect())
        })
        .collect();
    let conf = args["conf"].as_f64().unwrap_or(95.0);
    let mut out = Outputs::new();
    let mut counts = Vec::new();
    for (g, (t, c)) in samples.iter().enumerate() {
        let km = kaplan_meier(t, c, conf).map_err(|e| e.to_string())?;
        let at = |f: &dyn Fn(&argos_calc::SurvivalRow) -> f64| km.rows.iter().map(f).collect::<Vec<_>>();
        let g = g + 1;
        counts.extend([km.n as f64, km.events as f64, km.censored as f64]);
        out.insert(format!("g{g}_S"), at(&|r| nan_or(r.survival.map(|s| s.0))));
        out.insert(format!("g{g}_SE"), at(&|r| nan_or(r.survival.map(|s| s.1))));
        out.insert(format!("g{g}_events"), at(&|r| r.events as f64));
        out.insert(format!("g{g}_risk"), at(&|r| r.at_risk as f64));
        out.insert(
            format!("g{g}_q"),
            km.quartiles.iter().flat_map(|q| [nan_or(q.estimate), nan_or(q.lower), nan_or(q.upper)]).collect(),
        );
        out.insert(format!("g{g}_mean"), vec![km.mean, km.mean_se, km.mean_lower, km.mean_upper]);
        let sf = km
            .rows
            .iter()
            .flat_map(|r| {
                let step = r.survival.and_then(|_| km.steps.iter().find(|s| s.time == r.time));
                match step {
                    Some(s) => [s.survival, s.upper, s.lower],
                    None => [f64::NAN; 3],
                }
            })
            .collect();
        out.insert(format!("g{g}_sf"), sf);
    }
    out.insert("counts".into(), counts);
    if samples.len() >= 2 {
        let mut tests = Vec::new();
        for test in [RankTest::LogRank, RankTest::Breslow, RankTest::TaroneWare] {
            let r = rank_test(&samples, test).map_err(|e| e.to_string())?;
            tests.extend([r.chi_square, r.df as f64, r.p]);
        }
        out.insert("tests".into(), tests);
    }
    Ok(out)
}

fn all_columns(book: &Book) -> Vec<Vec<f64>> {
    book.0.values().cloned().collect()
}

/// Every column of the book is a variable. Outputs follow Origin's report sheet: per variable `mean`, `sd`, `count`,
/// `missing`, the `anova` row (df between, MS between, df error, MS error, F, p); per cluster (row-major over the
/// variables for the centres) `initial`, `centre`, `size`, `ss`, `mean_dist`, `max_dist`; the `cdist` matrix; and
/// `member` (cluster from 1 and distance per input row, NaN for a case left out; also as `cluster` and `dist`).
fn kmeans_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let k = arg_f64(args, "k")? as usize;
    let r = kmeans(&all_columns(book), &KmeansOptions { clusters: k, max_passes: 100 }).map_err(|e| e.to_string())?;
    let per = |f: &dyn Fn(&argos_calc::Cluster) -> f64| r.clusters.iter().map(f).collect::<Vec<_>>();
    let flat = |f: &dyn Fn(&argos_calc::Cluster) -> &Vec<f64>| r.clusters.iter().flat_map(|c| f(c).clone()).collect();
    let mut out = BTreeMap::from([
        ("mean".into(), r.mean.clone()),
        ("sd".into(), r.sd.clone()),
        ("count".into(), r.count.iter().map(|&n| n as f64).collect()),
        ("missing".into(), r.missing.iter().map(|&n| n as f64).collect()),
        ("initial".into(), flat(&|c| &c.initial)),
        ("centre".into(), flat(&|c| &c.centre)),
        ("size".into(), per(&|c| c.count as f64)),
        ("ss".into(), per(&|c| c.sum_squares)),
        ("mean_dist".into(), per(&|c| c.mean_distance)),
        ("max_dist".into(), per(&|c| c.max_distance)),
        ("cdist".into(), r.centre_distances.iter().flatten().copied().collect()),
        (
            "anova".into(),
            r.anova.iter().flat_map(|v| [v.df_between, v.ms_between, v.df_error, v.ms_error, v.f, v.p]).collect(),
        ),
    ]);
    out.insert("cluster".into(), r.membership.iter().map(|m| m.map_or(f64::NAN, |m| (m.0 + 1) as f64)).collect());
    out.insert("dist".into(), r.membership.iter().map(|m| m.map_or(f64::NAN, |m| m.1)).collect());
    out.insert(
        "member".into(),
        r.membership
            .iter()
            .flat_map(|m| match m {
                Some((c, d)) => [(*c + 1) as f64, *d],
                None => [f64::NAN; 2],
            })
            .collect(),
    );
    Ok(out)
}

/// Every column of the book is a variable; `mtype` 0 is the correlation matrix, 1 the covariance matrix, `missing` 0
/// listwise and 1 pairwise, `npc` the components kept, `std` divides the scores by the root of the eigenvalue.
/// Outputs: per variable `count`, `missing`, `mean`, `sd`, `eigen`, `percent`; `loadings` (a row per variable, a
/// column per component), `scores` (a row per input row), and for the covariance matrix `tests` (chi-square, df, p
/// of the first `variables - 1` equality tests; the last row of Origin's table is empty).
fn pca_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let options = PcaOptions {
        correlation: args["mtype"].as_i64() == Some(0),
        pairwise: args["missing"].as_i64() == Some(1),
        components: arg_f64(args, "npc")? as usize,
        standardize_scores: args["std"].as_bool().unwrap_or(false),
    };
    let a = pca(&all_columns(book), &options).map_err(|e| e.to_string())?;
    let p = a.mean.len();
    let rows = a.scores.first().map_or(0, Vec::len);
    let mut out = BTreeMap::from([
        ("count".into(), a.count.iter().map(|&n| n as f64).collect()),
        ("missing".into(), a.missing.iter().map(|&n| n as f64).collect()),
        ("mean".into(), a.mean.clone()),
        ("sd".into(), a.sd.clone()),
        ("eigen".into(), a.eigenvalues.clone()),
        ("percent".into(), a.percent.clone()),
        ("loadings".into(), (0..p).flat_map(|v| a.loadings.iter().map(move |c| c[v])).collect()),
        ("scores".into(), (0..rows).flat_map(|r| a.scores.iter().map(move |c| c[r])).collect()),
    ]);
    if let Some(t) = &a.tests {
        out.insert("tests".into(), t.iter().take(p - 1).flat_map(|t| [t.chi_square, t.df, t.p]).collect());
    }
    Ok(out)
}
