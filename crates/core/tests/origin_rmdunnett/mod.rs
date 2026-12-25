//! The Argos side of the suite `rmdunnett`: the Dunnett table of Origin's One-Way Repeated Measures ANOVA, run
//! through `Project::analyze` on the same subject, factor and data columns (so the level order, the subjects left
//! out and the refusals are compared too).

use std::collections::BTreeMap;

use argos_core::analysis::{MeansComparison, Request, RmAnovaSpec, RowRange, Tool};
use argos_core::{ColumnData, Designation, Project};
use serde_json::Value;

use crate::origin_common::*;

const NAMES: [&str; 10] = ["code", "pair", "diff", "se", "df", "t", "p", "alpha", "sig", "lcl"];

/// Origin's refusal (code -1) is compared with an error of Argos's, with every other output empty.
fn refused() -> Outputs {
    let mut out: Outputs = NAMES.iter().chain(&["ucl"]).map(|n| (n.to_string(), Vec::new())).collect();
    out.insert("code".into(), vec![-1.0]);
    out
}

pub fn run(book: &Book, args: &Value) -> Result<Outputs, String> {
    let col = |letter: &str| book.0.get(letter).cloned().ok_or(format!("no column {letter}"));
    let (subjects, factor, data) = (col("A")?, col("B")?, col("C")?);
    let labels: Option<Vec<String>> = args
        .get("labels")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect());
    let mut p = Project::new();
    let b = p.add_workbook("rm");
    let text = |v: &[f64], labels: Option<&[String]>| {
        ColumnData::text(
            v.iter()
                .map(|&x| match labels {
                    _ if x.is_nan() => String::new(),
                    Some(l) => l[x as usize - 1].clone(),
                    None => format!("{x}"),
                })
                .collect(),
        )
    };
    let mut add = |data: ColumnData| p.add_column(b, 0, Designation::Y, data).map_err(|e| e.to_string());
    let ids =
        vec![add(text(&factor, labels.as_deref()))?, add(ColumnData::numeric(data))?, add(text(&subjects, None))?];
    let mut spec = RmAnovaSpec::new(false);
    spec.descriptive = Vec::new();
    spec.comparisons = vec![MeansComparison::Dunnett];
    spec.control = arg_f64(args, "ctrl")? as usize;
    spec.comparison_alpha = arg_f64(args, "alpha")?;
    let request = Request { columns: ids, rows: RowRange::All, tool: Tool::RmAnova(spec) };
    let Ok(report) = p.analyze(&request) else {
        return Ok(refused());
    };
    let sheet = &p.workbook(report.book).ok_or("no book")?.sheets[report.new_sheet.ok_or("no result sheet")?];
    let start = sheet.columns.iter().position(|c| c.long_name == "Dunnett comparison").ok_or("no Dunnett block")?;
    let block = |name: &str| -> Result<Vec<f64>, String> {
        let c = sheet.columns[start..].iter().find(|c| c.long_name == name).ok_or(format!("no column {name}"))?;
        Ok(c.numeric().ok_or(format!("{name} is not numeric"))?.to_vec())
    };
    let diff = block("Difference")?;
    let rows = diff.len();
    // Origin numbers the pair (i < j) of its k levels in the order (0,1), (0,2), ..., (1,2), ...
    let k = rows + 1;
    let control = arg_f64(args, "ctrl")? as usize;
    let pair = (0..k)
        .filter(|&j| j != control)
        .map(|j| {
            let (lo, hi) = (j.min(control), j.max(control));
            (lo * k - lo * (lo + 1) / 2 + hi - lo - 1) as f64
        })
        .collect();
    Ok(BTreeMap::from([
        ("code".to_string(), vec![0.0]),
        ("pair".to_string(), pair),
        ("diff".to_string(), diff),
        ("se".to_string(), block("SE")?),
        ("df".to_string(), block("DF")?),
        ("t".to_string(), block("Statistic (t)")?),
        ("p".to_string(), block("Prob")?),
        ("alpha".to_string(), block("Alpha")?),
        ("sig".to_string(), block("Significant")?),
        ("lcl".to_string(), block("LCL")?),
        ("ucl".to_string(), block("UCL")?),
    ]))
}
