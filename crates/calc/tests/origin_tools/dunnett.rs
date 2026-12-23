//! Tool table of Dunnett's many-to-one comparison against Origin's statistics library (`stats_anova_mean_comparison`
//! with type 6). The library gives, for every pair of levels, the mean difference (later level minus earlier) and the
//! standard error but no statistic or p-value, so only those two are compared, and only for the pairs that contain
//! the control (`args.ctrl_rows`: the rows of Origin's pair list that do). Argos's difference is `level - control`;
//! it is turned into Origin's sign (later minus earlier) by the pair order, and the rows come out in Origin's order.

use std::collections::BTreeMap;

use argos_calc::*;
use serde_json::Value;

use crate::origin_common::*;

pub fn run(tool: &str, book: &Book, args: &Value) -> Option<Result<Outputs, String>> {
    if tool != "dunnett_lib" {
        return None;
    }
    Some((|| {
        let cols: Vec<Vec<f64>> = (0..arg_f64(args, "k")? as usize)
            .map(|i| book.present(&serde_json::json!({ "c": ((b'A' + i as u8) as char).to_string() }), "c"))
            .collect::<Result<_, _>>()?;
        let groups: Vec<&[f64]> = cols.iter().map(Vec::as_slice).collect();
        let control = arg_f64(args, "control")? as usize;
        let a = anova_one_way(&groups).map_err(|e| format!("{e:?}"))?;
        let rows = a.compare_with_control(MeansComparison::Dunnett, control, arg_f64(args, "alpha")?);
        // Origin's pair index of (i < j) is j (j - 1) / 2 + i.
        let mut listed: Vec<(usize, f64, f64)> = rows
            .iter()
            .map(|c| {
                let (lo, hi) = (c.i.min(c.j), c.i.max(c.j));
                let sign = if c.j > c.i { 1.0 } else { -1.0 };
                (hi * (hi - 1) / 2 + lo, sign * c.diff, c.se)
            })
            .collect();
        listed.sort_by_key(|r| r.0);
        Ok(BTreeMap::from([
            ("pair".to_string(), listed.iter().map(|r| r.0 as f64).collect()),
            ("diff".to_string(), listed.iter().map(|r| r.1).collect()),
            ("se".to_string(), listed.iter().map(|r| r.2).collect()),
        ]))
    })())
}
